//! Scanner de solo lectura: productor-consumidor con workers de recorrido y un consumidor que agrupa
//! en lotes. No sigue symlinks ni reparse points y no sale del alcance de las raices dadas.
use aegis_core::{AegisError, FileIdentity};
use aegis_platform::{allocated_size, is_link_like};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering::Relaxed},
        mpsc::sync_channel,
        Arc, Condvar, Mutex,
    },
    time::{Duration, Instant},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum EntryKind {
    File,
    Dir,
    /// Symlink o reparse point: se registra pero no se sigue.
    Link,
}

#[derive(Debug, Clone, Serialize)]
pub struct Entry {
    /// Dense id in discovery order. A parent always has a lower id than its children.
    pub id: u32,
    /// Id of the parent directory. Roots have no parent.
    pub parent: Option<u32>,
    pub path: PathBuf,
    pub kind: EntryKind,
    pub depth: u32,
    pub logical_size: u64,
    pub allocated_size: u64,
    /// Solo disponible sin costo extra en Unix; en Windows se completa bajo demanda.
    pub identity: Option<FileIdentity>,
    /// File with more than one hard link. Deleting this path does not free its space.
    pub shared: bool,
    /// Last write time in seconds since the Unix epoch. 0 when unknown.
    pub modified: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct ScanError {
    pub path: PathBuf,
    pub message: String,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Metrics {
    pub files: u64,
    pub dirs: u64,
    pub skipped: u64,
    pub errors: u64,
    pub logical_bytes: u64,
    pub allocated_bytes: u64,
    pub elapsed_ms: u64,
    pub entries_per_sec: u64,
}

mod journal;
#[cfg(any(windows, test))]
mod mft;
pub use journal::{changes, mark, Changed, Mark};

/// Stops a scan for some time. The threads wait and keep what they have.
#[derive(Debug, Default)]
pub struct Pause {
    since: Mutex<Option<Instant>>,
    on: AtomicBool,
    lost_ms: AtomicU64,
}

impl Pause {
    pub fn set(&self, on: bool) {
        let mut since = self.since.lock().unwrap_or_else(|e| e.into_inner());
        match (on, since.take()) {
            (true, old) => *since = old.or(Some(Instant::now())),
            (false, Some(t)) => {
                self.lost_ms
                    .fetch_add(t.elapsed().as_millis() as u64, Relaxed);
            }
            (false, None) => {}
        }
        self.on.store(on, Relaxed);
    }

    fn wait(&self, cancel: &AtomicBool) {
        while self.on.load(Relaxed) && !cancel.load(Relaxed) {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ScanSummary {
    pub metrics: Metrics,
    pub cancelled: bool,
    pub errors: Vec<ScanError>,
    /// How the scan ran, when it matters: the reason why the MFT was not used.
    pub note: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ScanOptions {
    pub workers: usize,
    /// No cruzar a otro volumen (Linux: /proc, montajes). Por defecto activo.
    pub one_filesystem: bool,
    pub batch_size: usize,
    /// Maximo de errores detallados guardados; el contador total no se limita.
    pub max_errors: usize,
    /// Windows: read the MFT of a whole NTFS volume (fast, needs administrator rights). When it
    /// is not possible, the scan walks the folders.
    pub use_mft: bool,
    /// Lets the user stop the scan for some time.
    pub pause: Option<Arc<Pause>>,
}

impl ScanOptions {
    fn wait(&self, cancel: &AtomicBool) {
        if let Some(p) = &self.pause {
            p.wait(cancel);
        }
    }

    /// Writes the time and the speed. The time of a pause does not count.
    fn stamp(&self, m: &mut Metrics, start: Instant) {
        let lost = self.pause.as_ref().map_or(0, |p| p.lost_ms.load(Relaxed));
        m.elapsed_ms = (start.elapsed().as_millis() as u64).saturating_sub(lost);
        m.entries_per_sec = (m.files + m.dirs) * 1000 / m.elapsed_ms.max(1);
    }
}

impl Default for ScanOptions {
    fn default() -> Self {
        Self {
            workers: std::thread::available_parallelism().map_or(4, |n| n.get().min(8)),
            one_filesystem: true,
            batch_size: 1000,
            max_errors: 1000,
            use_mft: true,
            pause: None,
        }
    }
}

/// Valida y normaliza las raices: existen, son directorios, absolutas y sin solaparse.
pub fn validate_roots(roots: &[PathBuf]) -> Result<Vec<PathBuf>, AegisError> {
    if roots.is_empty() {
        return Err(AegisError::Denied("no roots to scan".into()));
    }
    let mut out = Vec::new();
    for r in roots {
        let c = std::fs::canonicalize(r)
            .map_err(|e| AegisError::Io(format!("{}: {e}", r.display())))?;
        if !c.is_dir() {
            return Err(AegisError::Denied(format!(
                "{} is not a directory",
                c.display()
            )));
        }
        out.push(c);
    }
    out.sort();
    out.dedup();
    for (i, a) in out.iter().enumerate() {
        if out
            .iter()
            .enumerate()
            .any(|(j, b)| i != j && a.starts_with(b))
        {
            return Err(AegisError::Denied(format!(
                "root is inside another root: {}",
                a.display()
            )));
        }
    }
    Ok(out)
}

enum Msg {
    Entry(Entry),
    Err(ScanError),
    Skipped,
}

struct Job {
    /// Entry id of this directory.
    id: u32,
    path: PathBuf,
    depth: u32,
    /// Volumen de la raiz (solo Unix); 0 = no comprobar.
    dev: u64,
}

#[cfg(unix)]
fn dev_of(md: &std::fs::Metadata) -> u64 {
    std::os::unix::fs::MetadataExt::dev(md)
}
#[cfg(not(unix))]
fn dev_of(_: &std::fs::Metadata) -> u64 {
    0
}

#[cfg(unix)]
fn identity_of(md: &std::fs::Metadata) -> Option<FileIdentity> {
    use std::os::unix::fs::MetadataExt;
    Some(FileIdentity {
        volume: md.dev(),
        file_id: md.ino(),
    })
}
#[cfg(not(unix))]
fn identity_of(_: &std::fs::Metadata) -> Option<FileIdentity> {
    None
}

fn modified_secs(md: &std::fs::Metadata) -> u32 {
    md.modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs().min(u32::MAX as u64) as u32)
}

#[cfg(unix)]
fn is_shared(md: &std::fs::Metadata) -> bool {
    md.is_file() && std::os::unix::fs::MetadataExt::nlink(md) > 1
}
// shortcut: Windows gives the link count only through an open handle (one more system call for
// each file), so hard links are not detected. Add it if stores with hard links (pnpm) need it.
#[cfg(not(unix))]
fn is_shared(_: &std::fs::Metadata) -> bool {
    false
}

struct Queue {
    stack: Mutex<Vec<Job>>,
    cv: Condvar,
    /// Directorios encolados o en proceso; 0 = recorrido terminado.
    pending: AtomicUsize,
    /// Next entry id.
    next_id: AtomicU32,
}

fn worker(
    q: &Queue,
    tx: std::sync::mpsc::SyncSender<Msg>,
    cancel: &AtomicBool,
    opts: &ScanOptions,
) {
    loop {
        opts.wait(cancel);
        let job = {
            let mut s = q.stack.lock().unwrap();
            loop {
                if cancel.load(Relaxed) {
                    return;
                }
                if let Some(j) = s.pop() {
                    break j;
                }
                if q.pending.load(Relaxed) == 0 {
                    return;
                }
                s = q.cv.wait_timeout(s, Duration::from_millis(50)).unwrap().0;
            }
        };
        walk_dir(q, &tx, &job, opts.one_filesystem);
        if q.pending.fetch_sub(1, Relaxed) == 1 {
            q.cv.notify_all();
        }
    }
}

fn entry(id: u32, parent: u32, path: PathBuf, depth: u32, md: &std::fs::Metadata) -> Entry {
    let (kind, logical, alloc) = if is_link_like(md) {
        (EntryKind::Link, 0, 0)
    } else if md.is_dir() {
        (EntryKind::Dir, 0, 0)
    } else {
        (EntryKind::File, md.len(), allocated_size(&path, md))
    };
    Entry {
        id,
        parent: Some(parent),
        path,
        kind,
        depth,
        logical_size: logical,
        allocated_size: alloc,
        identity: identity_of(md),
        shared: is_shared(md),
        modified: modified_secs(md),
    }
}

/// The entries of one folder, and the items that Aegis could not read. The caller sets the
/// ids. `depth` is the depth of the folder.
pub fn list(dir: &Path, depth: u32) -> std::io::Result<(Vec<Entry>, Vec<ScanError>)> {
    let (mut out, mut bad) = (Vec::new(), Vec::new());
    for de in std::fs::read_dir(dir)? {
        // DirEntry::metadata does not follow links.
        match de.and_then(|d| Ok((d.path(), d.metadata()?))) {
            Ok((path, md)) => out.push(entry(0, 0, path, depth + 1, &md)),
            Err(e) => bad.push(ScanError {
                path: dir.to_path_buf(),
                message: e.to_string(),
            }),
        }
    }
    Ok((out, bad))
}

fn walk_dir(q: &Queue, tx: &std::sync::mpsc::SyncSender<Msg>, job: &Job, one_fs: bool) {
    let err = |path: &Path, e: std::io::Error| {
        let _ = tx.send(Msg::Err(ScanError {
            path: path.to_path_buf(),
            message: e.to_string(),
        }));
    };
    let rd = match std::fs::read_dir(&job.path) {
        Ok(rd) => rd,
        Err(e) => return err(&job.path, e), // permisos u otro: se registra y se continua
    };
    for de in rd {
        let de = match de {
            Ok(d) => d,
            Err(e) => {
                err(&job.path, e);
                continue;
            }
        };
        let path = de.path();
        // DirEntry::metadata no sigue symlinks.
        let md = match de.metadata() {
            Ok(m) => m,
            Err(e) => {
                err(&path, e);
                continue;
            }
        };
        let depth = job.depth + 1;
        let id = q.next_id.fetch_add(1, Relaxed);
        let e = entry(id, job.id, path, depth, &md);
        match e.kind {
            EntryKind::Link => {
                let _ = tx.send(Msg::Skipped);
            }
            EntryKind::Dir => {
                if one_fs && job.dev != 0 && dev_of(&md) != job.dev {
                    let _ = tx.send(Msg::Skipped);
                    continue;
                }
                q.pending.fetch_add(1, Relaxed);
                q.stack.lock().unwrap().push(Job {
                    id,
                    path: e.path.clone(),
                    depth,
                    dev: job.dev,
                });
                q.cv.notify_one();
            }
            EntryKind::File => {}
        }
        if tx.send(Msg::Entry(e)).is_err() {
            return; // consumidor termino
        }
    }
}

/// The drive letter when the only root is the root folder of a volume (`\\?\C:\`).
#[cfg(windows)]
fn volume_letter(roots: &[PathBuf]) -> Option<char> {
    match roots {
        [r] if r.components().count() == 2 => drive_letter(r),
        _ => None,
    }
}

#[cfg(windows)]
fn drive_letter(path: &Path) -> Option<char> {
    use std::path::{Component, Prefix};
    let Component::Prefix(p) = path.components().next()? else {
        return None;
    };
    match p.kind() {
        Prefix::VerbatimDisk(d) | Prefix::Disk(d) => Some(d as char),
        _ => None,
    }
}

/// Recorre las raices. `on_batch` recibe entradas en lotes; `on_progress`, metricas cada ~200 ms.
/// Se detiene pronto si `cancel` pasa a true. Archivos inaccesibles no abortan el analisis.
pub fn scan(
    roots: &[PathBuf],
    opts: &ScanOptions,
    cancel: &AtomicBool,
    mut on_batch: impl FnMut(Vec<Entry>),
    // Only the MFT scan of Windows lends it.
    #[cfg_attr(not(windows), allow(unused_mut))] mut on_progress: impl FnMut(&Metrics),
) -> Result<ScanSummary, AegisError> {
    let roots = validate_roots(roots)?;
    #[allow(unused_mut)]
    let mut note = None;
    #[cfg(windows)]
    if let Some(letter) = opts.use_mft.then(|| volume_letter(&roots)).flatten() {
        let r = mft::scan_volume(
            letter,
            roots[0].clone(),
            opts,
            cancel,
            &mut on_batch,
            &mut on_progress,
        );
        match r {
            Ok(summary) => return Ok(summary),
            Err(e) => note = Some(format!("The MFT was not used: {e}")),
        }
    }
    let (mut m, mut first, mut starts) = (Metrics::default(), Vec::new(), Vec::new());
    for (id, r) in (0u32..).zip(&roots) {
        let md = std::fs::symlink_metadata(r)
            .map_err(|e| AegisError::Io(format!("{}: {e}", r.display())))?;
        first.push(Entry {
            parent: None,
            kind: EntryKind::Dir,
            ..entry(id, 0, r.clone(), 0, &md)
        });
        starts.push(Start {
            id,
            path: r.clone(),
            depth: 0,
        });
    }
    m.dirs = first.len() as u64;
    let next_id = first.len() as u32;
    on_batch(first);
    let mut sum = walk(starts, next_id, m, opts, cancel, on_batch, on_progress);
    sum.note = note;
    Ok(sum)
}

/// A folder for `walk`. Its own entry is known already.
#[derive(Debug, Clone)]
pub struct Start {
    pub id: u32,
    pub path: PathBuf,
    pub depth: u32,
}

/// Reads everything below the start folders. The new entries get the ids from `first_id` up.
/// `m` holds the totals of the entries that the caller has already.
pub fn walk(
    starts: Vec<Start>,
    first_id: u32,
    mut m: Metrics,
    opts: &ScanOptions,
    cancel: &AtomicBool,
    mut on_batch: impl FnMut(Vec<Entry>),
    mut on_progress: impl FnMut(&Metrics),
) -> ScanSummary {
    let start = Instant::now();
    let mut errors = Vec::new();
    let mut batch = Vec::with_capacity(opts.batch_size);
    let mut last = Instant::now();
    let q = Queue {
        pending: AtomicUsize::new(starts.len()),
        stack: Mutex::new(
            starts
                .into_iter()
                .map(|s| Job {
                    dev: std::fs::symlink_metadata(&s.path).map_or(0, |md| dev_of(&md)),
                    id: s.id,
                    path: s.path,
                    depth: s.depth,
                })
                .collect(),
        ),
        cv: Condvar::new(),
        next_id: AtomicU32::new(first_id),
    };

    // Canal acotado: si el consumidor se atrasa, los workers esperan (backpressure).
    let (tx, rx) = sync_channel::<Msg>(opts.workers * 256);
    let mut tally = |msg: Msg, m: &mut Metrics, batch: &mut Vec<Entry>| match msg {
        Msg::Entry(e) => {
            match e.kind {
                EntryKind::Dir => m.dirs += 1,
                EntryKind::File => m.files += 1,
                EntryKind::Link => {}
            }
            m.logical_bytes += e.logical_size;
            m.allocated_bytes += e.allocated_size;
            batch.push(e);
        }
        Msg::Err(e) => {
            m.errors += 1;
            if errors.len() < opts.max_errors {
                errors.push(e);
            }
        }
        Msg::Skipped => m.skipped += 1,
    };

    std::thread::scope(|s| {
        for _ in 0..opts.workers.max(1) {
            let tx = tx.clone();
            let q = &q;
            s.spawn(move || worker(q, tx, cancel, opts));
        }
        drop(tx);
        for msg in rx {
            tally(msg, &mut m, &mut batch);
            if batch.len() >= opts.batch_size {
                on_batch(std::mem::take(&mut batch));
            }
            if last.elapsed() >= Duration::from_millis(200) {
                last = Instant::now();
                opts.stamp(&mut m, start);
                on_progress(&m);
            }
        }
    });
    if !batch.is_empty() {
        on_batch(batch);
    }
    opts.stamp(&mut m, start);
    on_progress(&m);
    ScanSummary {
        metrics: m,
        cancelled: cancel.load(Relaxed),
        errors,
        note: None,
    }
}

#[cfg(test)]
mod tests;
