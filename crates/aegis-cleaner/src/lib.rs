//! File operations of a cleanup: empty a folder by quarantine or by direct deletion, restore
//! and purge a quarantine. The caller must validate the target first (aegis-application):
//! these functions do not know rules or policies.
//!
//! The target folder itself stays; only its contents go. No function follows a symlink or a
//! junction: a link is moved or removed as a link. Each folder stays pinned while the work in it
//! runs (`aegis_platform::Pin`), so no other program can redirect a path in the middle.
//!
//! `expect` is the identity that the validation saw. When another item has the path now, the
//! functions refuse it.
use aegis_core::FileIdentity;
use aegis_platform::{allocated_size, is_link_like, rename_new, NativePlatform, Pin, Platform};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    ffi::{OsStr, OsString},
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering::Relaxed},
        Arc, Condvar, Mutex,
    },
};

/// Threads of a deletion.
const WORKERS: usize = 8;

/// Item errors kept in an outcome. The counter `failed` is not limited.
const MAX_ERRORS: usize = 100;
pub const MANIFEST: &str = "manifest.json";
pub const PAYLOAD: &str = "payload";

#[derive(Debug, Clone, Serialize)]
pub struct ItemError {
    pub path: PathBuf,
    pub message: String,
}

/// Real result of an operation: what was moved or deleted, and what failed.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Outcome {
    pub files: u64,
    /// Bytes on disk.
    pub bytes: u64,
    pub failed: u64,
    pub errors: Vec<ItemError>,
}

impl Outcome {
    fn merge(&mut self, o: Outcome) {
        self.files += o.files;
        self.bytes += o.bytes;
        self.failed += o.failed;
        self.errors.extend(o.errors);
        self.errors.truncate(MAX_ERRORS);
    }

    fn fail(&mut self, path: &Path, e: impl ToString) {
        self.failed += 1;
        if self.errors.len() < MAX_ERRORS {
            self.errors.push(ItemError {
                path: path.to_path_buf(),
                message: e.to_string(),
            });
        }
    }
}

/// Written in the quarantine folder before any move. It does not depend on the database.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manifest {
    pub version: u32,
    pub operation: i64,
    /// Folder that the contents came from.
    pub origin: PathBuf,
    pub rule: String,
    pub rule_version: u32,
    pub reason: String,
    /// Seconds since the Unix epoch.
    pub created: u64,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
pub struct Size {
    pub files: u64,
    pub logical: u64,
    pub allocated: u64,
}

/// Calls `f` for each file at or below `path`. Links are not followed and not reported.
fn walk(path: &Path, mut f: impl FnMut(&Path, &fs::Metadata)) {
    let Ok(md) = fs::symlink_metadata(path) else {
        return;
    };
    let mut stack = vec![(path.to_path_buf(), md)];
    while let Some((p, md)) = stack.pop() {
        if is_link_like(&md) {
            continue;
        }
        if md.is_dir() {
            if let Ok(rd) = fs::read_dir(&p) {
                // The list already has the metadata on Windows: no system call for each file.
                stack.extend(
                    rd.flatten()
                        .filter_map(|e| Some((e.path(), e.metadata().ok()?))),
                );
            }
        } else {
            f(&p, &md);
        }
    }
}

/// Size of a file or a folder tree. Links count as 0 and are not followed.
pub fn size_of(path: &Path) -> Size {
    let mut s = Size::default();
    walk(path, |p, md| {
        s.files += 1;
        s.logical += md.len();
        s.allocated += allocated_size(p, md);
    });
    s
}

/// Fingerprint of what a quarantine holds: the path and the size of each file. A different
/// value later means that something added, removed or changed a file in it.
// shortcut: a change that keeps the size is not seen; hash the contents if that matters, but
// a quarantine can hold tens of GB.
pub fn fingerprint(op_dir: &Path) -> String {
    let payload = op_dir.join(PAYLOAD);
    let mut all = Vec::new();
    walk(&payload, |p, md| {
        let rel = p.strip_prefix(&payload).unwrap_or(p);
        all.push((rel.to_string_lossy().into_owned(), md.len()));
    });
    all.sort_unstable();
    let mut h = Sha256::new();
    for (p, n) in all {
        h.update(p.as_bytes());
        h.update([0]);
        h.update(n.to_le_bytes());
    }
    h.finalize().iter().map(|b| format!("{b:02x}")).collect()
}

fn changed() -> io::Error {
    io::Error::other("the item changed after the check")
}

/// Pins `dir` and compares it with the folder that the validation saw.
fn pin(dir: &Path, expect: Option<FileIdentity>) -> io::Result<Pin> {
    let p = Pin::open(dir)?;
    if expect.is_some_and(|e| e != p.identity()) {
        return Err(changed());
    }
    Ok(p)
}

/// The pinned parent folder of an item, and the name of the item.
fn split(item: &Path) -> io::Result<(Pin, &OsStr)> {
    match (item.parent(), item.file_name()) {
        (Some(up), Some(name)) => Ok((Pin::open(up)?, name)),
        _ => Err(io::Error::other("the item has no name")),
    }
}

fn is(path: &Path, expect: Option<FileIdentity>) -> bool {
    expect.is_none_or(|e| NativePlatform.file_identity(path).is_ok_and(|now| now == e))
}

/// Deletes everything inside `dir`. Items in use or without permission stay and are reported.
pub fn delete_contents(dir: &Path, expect: Option<FileIdentity>) -> io::Result<Outcome> {
    let dir = pin(dir, expect)?;
    let names = dir.names()?;
    Ok(remove_all(dir, names, &Progress::default()))
}

/// Windows refuses to remove a read-only item (Cargo git objects are read-only).
fn remove_with(p: &Path, f: fn(&Path) -> io::Result<()>) -> io::Result<()> {
    match f(p) {
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
            let mut perm = fs::symlink_metadata(p)?.permissions();
            if !perm.readonly() {
                return Err(e);
            }
            #[allow(clippy::permissions_set_readonly_false)]
            perm.set_readonly(false);
            fs::set_permissions(p, perm)?;
            f(p)
        }
        r => r,
    }
}

#[cfg(windows)]
fn link_to_dir(md: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    md.file_attributes() & 0x10 != 0 // FILE_ATTRIBUTE_DIRECTORY
}
#[cfg(not(windows))]
fn link_to_dir(_: &fs::Metadata) -> bool {
    false // Unix removes any symlink with unlink.
}

/// Files and bytes that a deletion removed until now. The UI reads it while the deletion runs.
#[derive(Debug, Default)]
pub struct Progress {
    pub files: AtomicU64,
    pub bytes: AtomicU64,
}

/// Removes one item that is not a real folder. True when it is a real folder.
fn remove_leaf(dir: &Pin, name: &OsStr, out: &mut Outcome, progress: &Progress) -> bool {
    let p = dir.at(name);
    let shown = || dir.path().join(name);
    let md = match fs::symlink_metadata(&p) {
        Ok(m) => m,
        Err(e) => {
            out.fail(&shown(), e);
            return false;
        }
    };
    if is_link_like(&md) {
        // Remove the link itself. A directory link (junction) needs remove_dir on Windows.
        let r = if link_to_dir(&md) {
            fs::remove_dir(&p)
        } else {
            fs::remove_file(&p)
        };
        if let Err(e) = r {
            out.fail(&shown(), e);
        }
        return false;
    }
    if md.is_dir() {
        return true;
    }
    let size = allocated_size(&p, &md);
    match remove_with(&p, |p| fs::remove_file(p)) {
        Ok(()) => {
            out.files += 1;
            out.bytes += size;
            progress.files.fetch_add(1, Relaxed);
            progress.bytes.fetch_add(size, Relaxed);
        }
        Err(e) => out.fail(&shown(), e),
    }
    false
}

/// A folder that a deletion works in. It keeps the folders above it pinned. When the last
/// item below it is done, the folder itself goes, while its parent is still pinned.
struct Node {
    pin: Option<Pin>,
    /// None for the folder that must stay.
    parent: Option<(Arc<Node>, OsString)>,
}

impl Node {
    fn pin(&self) -> &Pin {
        self.pin
            .as_ref()
            .expect("the pin lives as long as the node")
    }
}

impl Drop for Node {
    fn drop(&mut self) {
        self.pin = None;
        if let Some((up, name)) = &self.parent {
            // Fails when an item below stayed; that item has its own error already.
            let _ = remove_with(&up.pin().at(name), |p| fs::remove_dir(p));
        }
    }
}

/// Folders that wait for a worker, and the number of folders that are not finished.
#[derive(Default)]
struct Queue {
    waiting: Vec<(Arc<Node>, OsString)>,
    open: usize,
    out: Outcome,
}

/// Removes the items `names` of `root` and everything below them. Many workers: most of the
/// time of a deletion is a wait for the file system.
fn remove_all(root: Pin, names: Vec<OsString>, progress: &Progress) -> Outcome {
    let state = Mutex::new(Queue::default());
    let wake = Condvar::new();
    let lock = || state.lock().unwrap_or_else(|e| e.into_inner());
    let add = |node: &Arc<Node>, names: Vec<OsString>, out: &mut Outcome| {
        for name in names {
            if remove_leaf(node.pin(), &name, out, progress) {
                let mut s = lock();
                s.waiting.push((node.clone(), name));
                s.open += 1;
                wake.notify_one();
            }
        }
    };
    let root = Arc::new(Node {
        pin: Some(root),
        parent: None,
    });
    let mut first = Outcome::default();
    add(&root, names, &mut first);
    std::thread::scope(|s| {
        for _ in 0..WORKERS {
            s.spawn(|| {
                let mut out = Outcome::default();
                loop {
                    let mut st = lock();
                    let next = loop {
                        if let Some(d) = st.waiting.pop() {
                            break Some(d);
                        }
                        if st.open == 0 {
                            break None;
                        }
                        st = wake.wait(st).unwrap_or_else(|e| e.into_inner());
                    };
                    let Some((up, name)) = next else {
                        st.out.merge(out);
                        return;
                    };
                    drop(st);
                    // A link that took the place of the folder is refused here.
                    match up.pin().child(&name) {
                        Ok(pin) => {
                            let node = Arc::new(Node {
                                pin: Some(pin),
                                parent: Some((up, name)),
                            });
                            match node.pin().names() {
                                Ok(names) => add(&node, names, &mut out),
                                Err(e) => out.fail(node.pin().path(), e),
                            }
                        }
                        Err(e) => out.fail(&up.pin().path().join(&name), e),
                    }
                    let mut st = lock();
                    st.open -= 1;
                    if st.open == 0 {
                        wake.notify_all();
                    }
                }
            });
        }
    });
    let q = state.into_inner().unwrap_or_else(|e| e.into_inner());
    first.merge(q.out);
    first
}

/// Moves the item `name` from `src` to `dst`. When the item exists in `dst` as a folder, or
/// when a folder cannot move as a whole (a file in it is in use), its items move one by one.
fn move_item(src: &Pin, dst: &Pin, name: &OsStr, expect: Option<FileIdentity>, out: &mut Outcome) {
    let (from, to) = (src.at(name), dst.at(name));
    let shown = src.path().join(name);
    let md = match fs::symlink_metadata(&from) {
        Ok(m) => m,
        Err(e) => return out.fail(&shown, e),
    };
    if !is(&from, expect) {
        return out.fail(&shown, changed());
    }
    let real_dir = md.is_dir() && !is_link_like(&md);
    match fs::symlink_metadata(&to) {
        Err(_) => {
            let size = size_of(&from);
            match rename_new(&from, &to) {
                Ok(()) if !is(&to, expect) => {
                    // Another item took the name just before the move: give it back.
                    let back = rename_new(&to, &from);
                    return out.fail(&shown, back.err().unwrap_or_else(changed));
                }
                Ok(()) => {
                    out.files += size.files;
                    out.bytes += size.allocated;
                    return;
                }
                Err(e) if !real_dir || cross_device(&e) => return out.fail(&shown, e),
                Err(_) => {
                    if let Err(e) = fs::create_dir(&to) {
                        return out.fail(&dst.path().join(name), e);
                    }
                }
            }
        }
        Ok(d) if real_dir && d.is_dir() && !is_link_like(&d) => {}
        Ok(_) => return out.fail(&shown, "the destination already exists"),
    }
    let inside = src.child(name).and_then(|s| Ok((s, dst.child(name)?)));
    let (s, d) = match inside {
        Ok((s, _)) if expect.is_some_and(|e| e != s.identity()) => {
            return out.fail(&shown, changed())
        }
        Ok(p) => p,
        Err(e) => return out.fail(&shown, e),
    };
    match s.names() {
        Ok(names) => {
            for n in names {
                move_item(&s, &d, &n, None, out);
            }
        }
        Err(e) => return out.fail(&shown, e),
    }
    drop(s);
    let _ = fs::remove_dir(&from);
}

fn cross_device(e: &io::Error) -> bool {
    // Windows ERROR_NOT_SAME_DEVICE = 17, Unix EXDEV = 18.
    e.raw_os_error() == Some(if cfg!(windows) { 17 } else { 18 })
}

/// Makes the folder of an operation. The manifest is on the disk, complete, before the first
/// move: a power loss leaves the whole manifest or none.
fn prepare(op_dir: &Path, manifest: &Manifest) -> io::Result<Pin> {
    fs::create_dir(op_dir)?;
    let payload = op_dir.join(PAYLOAD);
    fs::create_dir(&payload)?;
    let json = serde_json::to_vec_pretty(manifest).map_err(io::Error::other)?;
    let tmp = op_dir.join("manifest.tmp");
    let mut f = fs::File::create(&tmp)?;
    f.write_all(&json)?;
    f.sync_all()?;
    drop(f);
    rename_new(&tmp, &op_dir.join(MANIFEST))?;
    Pin::open(op_dir)?.sync()?;
    Pin::open(&payload)
}

/// Moves everything inside `dir` to `op_dir/payload`. `op_dir` must not exist: each
/// operation has its own folder.
pub fn quarantine_contents(
    dir: &Path,
    expect: Option<FileIdentity>,
    op_dir: &Path,
    manifest: &Manifest,
) -> io::Result<Outcome> {
    let dir = pin(dir, expect)?;
    let payload = prepare(op_dir, manifest)?;
    let mut out = Outcome::default();
    for name in dir.names()? {
        move_item(&dir, &payload, &name, None, &mut out);
    }
    Ok(out)
}

/// Moves `item` itself (a file or a folder) to `op_dir/payload/<name>`. A restore moves it back
/// into its parent folder.
pub fn quarantine_item(
    item: &Path,
    expect: Option<FileIdentity>,
    op_dir: &Path,
    manifest: &Manifest,
) -> io::Result<Outcome> {
    let (up, name) = split(item)?;
    let payload = prepare(op_dir, manifest)?;
    let mut out = Outcome::default();
    move_item(&up, &payload, name, expect, &mut out);
    Ok(out)
}

/// Deletes `item` itself (a file or a folder) for good. Items in use stay and are reported.
pub fn delete_item(item: &Path, expect: Option<FileIdentity>) -> io::Result<Outcome> {
    let (up, name) = split(item)?;
    if !is(&up.at(name), expect) {
        return Err(changed());
    }
    let names = vec![name.to_os_string()];
    Ok(remove_all(up, names, &Progress::default()))
}

pub fn read_manifest(op_dir: &Path) -> io::Result<Manifest> {
    serde_json::from_slice(&fs::read(op_dir.join(MANIFEST))?).map_err(io::Error::other)
}

/// Moves the quarantined items back to `origin` (the caller checks that it agrees with the
/// manifest and the audit log). An item that exists again at the origin stays in quarantine
/// and is reported. The quarantine folder goes when it is empty.
pub fn restore(op_dir: &Path, origin: &Path) -> io::Result<Outcome> {
    fs::create_dir_all(origin)?;
    let to = Pin::open(origin)?;
    let payload = Pin::open(&op_dir.join(PAYLOAD))?;
    let mut out = Outcome::default();
    for name in payload.names()? {
        move_item(&payload, &to, &name, None, &mut out);
    }
    if payload.names()?.is_empty() {
        drop(payload);
        fs::remove_dir_all(op_dir)?;
    }
    Ok(out)
}

/// Deletes a quarantine folder for good. It can run again after an interruption.
pub fn purge(op_dir: &Path, progress: &Progress) -> io::Result<Outcome> {
    let dir = Pin::open(op_dir)?;
    // The manifest goes last: until then, an interruption leaves a quarantine with a name.
    let (last, names) = dir.names()?.into_iter().partition(|n| n == MANIFEST);
    let mut out = remove_all(dir, names, progress);
    if out.failed == 0 {
        out.merge(remove_all(Pin::open(op_dir)?, last, progress));
    }
    if out.failed == 0 {
        fs::remove_dir(op_dir)?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
