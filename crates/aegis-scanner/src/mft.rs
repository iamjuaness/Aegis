//! Fast scan of a whole NTFS volume. It reads the Master File Table ($MFT) in big blocks
//! instead of opening every folder, so it is much faster than the walk. It needs
//! administrator rights to open the volume. When anything fails, the caller walks the folders.
//!
//! The parser works on byte buffers only, so the tests run on every system.
use crate::{Entry, EntryKind};
use std::path::PathBuf;

/// Record number of the root folder of a volume.
const ROOT: u32 = 5;
const ATTR_END: u32 = 0xFFFF_FFFF;
const REPARSE: u32 = 0x400;
/// A record number uses the low 48 bits of a file reference.
const REF_MASK: u64 = 0xFFFF_FFFF_FFFF;
/// Seconds between 1601-01-01 and 1970-01-01.
const EPOCH_DIFF: u64 = 11_644_473_600;

#[derive(Clone, Copy, Default)]
pub(crate) struct Rec {
    in_use: bool,
    dir: bool,
    attrs: u32,
    mtime: u32,
    size: u64,
    alloc: u64,
}

/// One name of a record. A file with hard links has several.
pub(crate) struct Name {
    rec: u32,
    parent: u32,
    at: u32,
    len: u16,
}

/// A fact that one record tells. A worker makes them; `Mft::apply` keeps them.
enum Ev {
    Base {
        rec: u32,
        dir: bool,
    },
    Std {
        rec: u32,
        mtime: u32,
        attrs: u32,
    },
    Name {
        rec: u32,
        parent: u32,
        at: u32,
        len: u16,
    },
    Data {
        rec: u32,
        size: u64,
        alloc: u64,
    },
}

/// The facts of a group of records, and the text of their names.
#[derive(Default)]
pub(crate) struct Batch {
    evs: Vec<Ev>,
    text: String,
}

#[derive(Default)]
pub(crate) struct Mft {
    recs: Vec<Rec>,
    names: Vec<Name>,
    text: String,
}

fn le16(b: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?))
}
fn le32(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}
fn le64(b: &[u8], o: usize) -> Option<u64> {
    Some(u64::from_le_bytes(b.get(o..o + 8)?.try_into().ok()?))
}

/// Puts back the last two bytes of each 512-byte block of the record. NTFS replaces them
/// with a check value when it writes the record. False when a block does not match.
fn fixups(rec: &mut [u8]) -> bool {
    let (Some(off), Some(count)) = (le16(rec, 4), le16(rec, 6)) else {
        return false;
    };
    let (off, count) = (off as usize, count as usize);
    if count < 2 || off + count * 2 > rec.len() || count * 512 > rec.len() + 512 {
        return false;
    }
    let usn = [rec[off], rec[off + 1]];
    for i in 1..count {
        let end = i * 512;
        if end > rec.len() || rec[end - 2..end] != usn {
            return false;
        }
        rec[end - 2] = rec[off + i * 2];
        rec[end - 1] = rec[off + i * 2 + 1];
    }
    true
}

fn unix_secs(filetime: u64) -> u32 {
    (filetime / 10_000_000)
        .saturating_sub(EPOCH_DIFF)
        .min(u32::MAX as u64) as u32
}

/// Reads one record. `fix` is false when the record has its check values in place already.
/// A broken record gives nothing. `index` is the number of the record in the MFT.
pub(crate) fn parse_record(buf: &mut [u8], index: u32, fix: bool, out: &mut Batch) {
    if buf.get(..4) != Some(b"FILE") || (fix && !fixups(buf)) {
        return;
    }
    let (Some(flags), Some(base), Some(first)) =
        (le16(buf, 0x16), le64(buf, 0x20), le16(buf, 0x14))
    else {
        return;
    };
    if flags & 1 == 0 {
        return;
    }
    let base = (base & REF_MASK) as u32;
    // An extension record adds attributes to its base record.
    let rec = if base == 0 { index } else { base };
    if base == 0 {
        out.evs.push(Ev::Base {
            rec,
            dir: flags & 2 != 0,
        });
    }
    let mut off = first as usize;
    while let Some(ty) = le32(buf, off) {
        let len = le32(buf, off + 4).unwrap_or(0) as usize;
        if ty == ATTR_END || len < 16 || off + len > buf.len() {
            break;
        }
        attribute(ty, &buf[off..off + len], rec, out);
        off += len;
    }
}

fn attribute(ty: u32, a: &[u8], rec: u32, out: &mut Batch) {
    let resident = a[8] == 0;
    match ty {
        // $STANDARD_INFORMATION: times and flags.
        0x10 if resident => {
            let Some(v) = le16(a, 0x14).map(usize::from) else {
                return;
            };
            if let (Some(m), Some(f)) = (le64(a, v + 8), le32(a, v + 0x20)) {
                out.evs.push(Ev::Std {
                    rec,
                    mtime: unix_secs(m),
                    attrs: f,
                });
            }
        }
        // $FILE_NAME: parent and name. The DOS short name (namespace 2) is skipped.
        0x30 if resident => {
            let Some(v) = le16(a, 0x14).map(usize::from) else {
                return;
            };
            let (Some(parent), Some(nl), Some(ns)) = (le64(a, v), a.get(v + 0x40), a.get(v + 0x41))
            else {
                return;
            };
            let parent = parent & REF_MASK;
            if *ns == 2 || parent > u32::MAX as u64 {
                return;
            }
            let Some(units) = a.get(v + 0x42..v + 0x42 + *nl as usize * 2) else {
                return;
            };
            let at = out.text.len() as u32;
            out.text.extend(
                char::decode_utf16(
                    units
                        .iter()
                        .step_by(2)
                        .zip(units.iter().skip(1).step_by(2))
                        .map(|(lo, hi)| u16::from_le_bytes([*lo, *hi])),
                )
                .map(|c| c.unwrap_or('\u{FFFD}')),
            );
            out.evs.push(Ev::Name {
                rec,
                parent: parent as u32,
                at,
                len: (out.text.len() as u32 - at) as u16,
            });
        }
        // $DATA without a name: the size of the file.
        0x80 if a[9] == 0 => {
            if resident {
                out.evs.push(Ev::Data {
                    rec,
                    size: le32(a, 0x10).unwrap_or(0) as u64,
                    alloc: 0,
                });
            } else if le64(a, 0x10) == Some(0) {
                let mut alloc = le64(a, 0x28).unwrap_or(0);
                // A compressed or sparse file: the size on disk is in another field.
                if le16(a, 0x22).unwrap_or(0) > 0 {
                    if let Some(c) = le64(a, 0x40) {
                        alloc = c;
                    }
                }
                out.evs.push(Ev::Data {
                    rec,
                    size: le64(a, 0x30).unwrap_or(0),
                    alloc,
                });
            }
        }
        _ => {}
    }
}

impl Mft {
    pub(crate) fn with_records(n: usize) -> Mft {
        Mft {
            recs: vec![Rec::default(); n],
            ..Mft::default()
        }
    }

    /// Keeps the facts of a batch.
    pub(crate) fn apply(&mut self, b: Batch) {
        let shift = self.text.len() as u32;
        self.text.push_str(&b.text);
        for ev in b.evs {
            match ev {
                Ev::Base { rec, dir } => {
                    if let Some(r) = self.recs.get_mut(rec as usize) {
                        r.in_use = true;
                        r.dir = dir;
                    }
                }
                Ev::Std { rec, mtime, attrs } => {
                    if let Some(r) = self.recs.get_mut(rec as usize) {
                        r.mtime = mtime;
                        r.attrs |= attrs;
                    }
                }
                Ev::Name {
                    rec,
                    parent,
                    at,
                    len,
                } => {
                    if (rec as usize) < self.recs.len() {
                        self.names.push(Name {
                            rec,
                            parent,
                            at: at + shift,
                            len,
                        });
                    }
                }
                Ev::Data { rec, size, alloc } => {
                    if let Some(r) = self.recs.get_mut(rec as usize) {
                        r.size = size;
                        r.alloc = alloc;
                    }
                }
            }
        }
    }

    /// Reads one record with its check values still in place, and keeps what it tells.
    #[cfg(test)]
    pub(crate) fn parse(&mut self, buf: &mut [u8], index: u32) {
        let mut b = Batch::default();
        parse_record(buf, index, true, &mut b);
        self.apply(b);
    }

    /// Entries in breadth-first order: a parent always has a lower id than its children.
    /// Records that the root does not reach (deleted parents) are left out.
    pub(crate) fn entries(&self, root: PathBuf, mut sink: impl FnMut(Entry)) {
        let n = self.recs.len();
        let usable = |nm: &Name| {
            nm.rec != ROOT
                && (nm.parent as usize) < n
                && self.recs[nm.rec as usize].in_use
                && self.recs[nm.parent as usize].dir
        };
        // Names grouped by parent record, and the number of names of each record.
        let mut start = vec![0u32; n + 2];
        let mut links = vec![0u8; n];
        for nm in self.names.iter().filter(|nm| usable(nm)) {
            start[nm.parent as usize + 1] += 1;
            links[nm.rec as usize] = links[nm.rec as usize].saturating_add(1);
        }
        for i in 0..=n {
            start[i + 1] += start[i];
        }
        let mut fill = start.clone();
        let mut order = vec![0u32; start[n + 1] as usize];
        for (i, nm) in self.names.iter().enumerate() {
            if usable(nm) {
                let f = &mut fill[nm.parent as usize];
                order[*f as usize] = i as u32;
                *f += 1;
            }
        }
        let root_rec = self.recs.get(ROOT as usize).copied().unwrap_or_default();
        sink(Entry {
            id: 0,
            parent: None,
            path: root,
            kind: EntryKind::Dir,
            depth: 0,
            logical_size: 0,
            allocated_size: 0,
            identity: None,
            shared: false,
            modified: root_rec.mtime,
        });
        let mut expanded = vec![false; n];
        expanded[ROOT as usize] = true;
        // Each item: name index, id of the parent, depth.
        let mut queue: Vec<(u32, u32, u32)> = Vec::new();
        let kids = |rec: u32, parent: u32, depth: u32, q: &mut Vec<(u32, u32, u32)>| {
            let (a, b) = (
                start[rec as usize] as usize,
                start[rec as usize + 1] as usize,
            );
            q.extend(order[a..b].iter().map(|&i| (i, parent, depth)));
        };
        kids(ROOT, 0, 1, &mut queue);
        let mut i = 0;
        while i < queue.len() {
            let (ni, parent, depth) = queue[i];
            i += 1;
            let id = i as u32;
            let nm = &self.names[ni as usize];
            let r = self.recs[nm.rec as usize];
            let link = r.attrs & REPARSE != 0;
            let kind = if link {
                EntryKind::Link
            } else if r.dir {
                EntryKind::Dir
            } else {
                EntryKind::File
            };
            let file = kind == EntryKind::File;
            sink(Entry {
                id,
                parent: Some(parent),
                path: PathBuf::from(&self.text[nm.at as usize..nm.at as usize + nm.len as usize]),
                kind,
                depth,
                logical_size: if file { r.size } else { 0 },
                allocated_size: if file { r.alloc } else { 0 },
                identity: None,
                shared: file && links[nm.rec as usize] > 1,
                modified: r.mtime,
            });
            if kind == EntryKind::Dir && !expanded[nm.rec as usize] {
                expanded[nm.rec as usize] = true;
                kids(nm.rec, id, depth + 1, &mut queue);
            }
        }
    }
}

#[cfg(windows)]
pub(crate) use volume::scan_volume;

#[cfg(windows)]
mod volume {
    use super::*;
    use crate::{Metrics, ScanOptions, ScanSummary};
    use std::{
        fs::File,
        io::{self, Read, Seek, SeekFrom},
        os::windows::{fs::OpenOptionsExt, io::AsRawHandle},
        sync::atomic::{AtomicBool, Ordering::Relaxed},
        time::{Duration, Instant},
    };
    use windows_sys::Win32::System::IO::DeviceIoControl;

    /// Bytes that one read takes. A multiple of every record and cluster size.
    const CHUNK: usize = 8 << 20;
    /// Reads are in whole blocks of this size, at offsets that are multiples of it.
    const BLOCK: usize = 4096;
    const IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS: u32 = 0x0056_0000;

    fn bad(msg: &str) -> io::Error {
        io::Error::other(msg.to_string())
    }

    fn open(path: &str) -> io::Result<File> {
        std::fs::OpenOptions::new()
            .read(true)
            .share_mode(7)
            .open(path)
    }

    /// Where the bytes of the volume are: the volume itself, or the disk that holds it.
    /// On some systems the volume refuses reads (error 50) but the disk allows them.
    enum Source {
        Volume(File),
        Disk { file: File, base: u64 },
    }

    impl Source {
        fn open(letter: char) -> io::Result<Source> {
            let mut vol = open(&format!(r"\\.\{letter}:"))?;
            if vol.read_exact(&mut [0u8; BLOCK]).is_ok() {
                return Ok(Source::Volume(vol));
            }
            // The volume must be on one disk. A volume on several disks is not read here.
            let mut out = [0u8; 64];
            let mut got = 0u32;
            // SAFETY: `out` is valid for its length and the handle belongs to `vol`.
            let ok = unsafe {
                DeviceIoControl(
                    vol.as_raw_handle(),
                    IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS,
                    std::ptr::null(),
                    0,
                    out.as_mut_ptr().cast(),
                    out.len() as u32,
                    &mut got,
                    std::ptr::null_mut(),
                )
            };
            if ok == 0 {
                return Err(io::Error::last_os_error());
            }
            let (Some(n), Some(disk), Some(at)) = (le32(&out, 0), le32(&out, 8), le64(&out, 16))
            else {
                return Err(bad("short disk extents"));
            };
            if n != 1 {
                return Err(bad("the volume is on several disks"));
            }
            Ok(Source::Disk {
                file: open(&format!(r"\\.\PhysicalDrive{disk}"))?,
                base: at,
            })
        }

        /// Reads `buf.len()` bytes at `at` (both multiples of BLOCK) in the volume.
        fn read_at(&mut self, at: u64, buf: &mut [u8]) -> io::Result<()> {
            let (f, pos) = match self {
                Source::Volume(f) => (f, at),
                Source::Disk { file, base } => (file, *base + at),
            };
            f.seek(SeekFrom::Start(pos))?;
            f.read_exact(buf)
        }
    }

    /// The runs of a non-resident attribute: (first cluster, length in clusters).
    fn runs(a: &[u8]) -> Option<Vec<(u64, u64)>> {
        let mut off = le16(a, 0x20)? as usize;
        let (mut lcn, mut out) = (0i64, Vec::new());
        while let Some(&h) = a.get(off) {
            if h == 0 {
                break;
            }
            let (ln, on) = ((h & 0xF) as usize, (h >> 4) as usize);
            let len = a.get(off + 1..off + 1 + ln)?;
            let delta = a.get(off + 1 + ln..off + 1 + ln + on)?;
            let l = len.iter().rev().fold(0u64, |v, b| v << 8 | *b as u64);
            // A sparse run has no offset: it holds no data. The MFT has none.
            if on == 0 {
                return None;
            }
            let mut d = delta.iter().rev().fold(0i64, |v, b| v << 8 | *b as i64);
            if delta.last().is_some_and(|b| b & 0x80 != 0) {
                d -= 1i64 << (on * 8);
            }
            lcn += d;
            out.push((u64::try_from(lcn).ok()?, l));
            off += 1 + ln + on;
        }
        Some(out)
    }

    struct Layout {
        rec: usize,
        cluster: u64,
        runs: Vec<(u64, u64)>,
        size: u64,
    }

    /// Where the MFT is: the size of a record, the runs of the MFT, its real size.
    fn locate(src: &mut Source) -> io::Result<Layout> {
        let mut boot = vec![0u8; BLOCK];
        src.read_at(0, &mut boot)?;
        if &boot[3..11] != b"NTFS    " {
            return Err(bad("not NTFS"));
        }
        let cluster = le16(&boot, 0x0B).unwrap_or(0) as u64 * boot[0x0D] as u64;
        let mft_at = le64(&boot, 0x30).unwrap_or(0).saturating_mul(cluster);
        let c = boot[0x40] as i8;
        let rec = if c > 0 {
            c as u64 * cluster
        } else {
            1u64 << -(c as i32)
        } as usize;
        if cluster == 0
            || rec < 1024
            || !CHUNK.is_multiple_of(rec)
            || !(CHUNK as u64).is_multiple_of(cluster)
            || !mft_at.is_multiple_of(BLOCK as u64)
        {
            return Err(bad("unexpected NTFS layout"));
        }
        // Record 0 describes the MFT itself.
        let mut r = vec![0u8; rec.max(BLOCK)];
        src.read_at(mft_at, &mut r)?;
        r.truncate(rec);
        if r.get(..4) != Some(b"FILE") || !fixups(&mut r) {
            return Err(bad("the MFT record is not valid"));
        }
        let mut off = le16(&r, 0x14).unwrap_or(0) as usize;
        while let Some(ty) = le32(&r, off) {
            let len = le32(&r, off + 4).unwrap_or(0) as usize;
            if ty == ATTR_END || len < 16 || off + len > r.len() {
                break;
            }
            let a = &r[off..off + len];
            if ty == 0x80 && a[8] != 0 && a[9] == 0 {
                let size = le64(a, 0x30).ok_or_else(|| bad("short attribute"))?;
                let runs = runs(a).ok_or_else(|| bad("bad runs"))?;
                // A very fragmented MFT continues in other records: use the walk then.
                if runs.iter().map(|r| r.1).sum::<u64>() * cluster < size {
                    return Err(bad("the MFT has more runs than record 0 holds"));
                }
                return Ok(Layout {
                    rec,
                    cluster,
                    runs,
                    size,
                });
            }
            off += len;
        }
        Err(bad("no data in the MFT record"))
    }

    /// Scans the volume `letter`. `root` is the canonical path of its root folder. Nothing
    /// is sent to `on_batch` before the whole MFT is read, so a failure leaves no trace.
    pub(crate) fn scan_volume(
        letter: char,
        root: PathBuf,
        opts: &ScanOptions,
        cancel: &AtomicBool,
        on_batch: &mut impl FnMut(Vec<Entry>),
        on_progress: &mut impl FnMut(&Metrics),
    ) -> io::Result<ScanSummary> {
        let start = Instant::now();
        let mut src = Source::open(letter)?;
        let Layout {
            rec,
            cluster,
            runs,
            size,
        } = locate(&mut src)?;
        let count = (size / rec as u64) as usize;
        if count > u32::MAX as usize / 2 {
            return Err(bad("too many records"));
        }
        let mut mft = Mft::with_records(count);
        let mut buf = vec![0u8; CHUNK];
        let mut index = 0u32;
        'runs: for (lcn, clusters) in runs {
            let (mut at, mut left) = (lcn * cluster, clusters * cluster);
            while left > 0 {
                opts.wait(cancel);
                if cancel.load(Relaxed) {
                    break 'runs;
                }
                let n = (left as usize).min(CHUNK);
                if !n.is_multiple_of(rec) || !n.is_multiple_of(BLOCK) {
                    return Err(bad("a run does not hold whole records"));
                }
                src.read_at(at, &mut buf[..n])?;
                let mut b = Batch::default();
                for r in buf[..n].chunks_exact_mut(rec) {
                    if index as usize >= count {
                        break;
                    }
                    parse_record(r, index, true, &mut b);
                    index += 1;
                }
                mft.apply(b);
                at += n as u64;
                left -= n as u64;
            }
        }
        if mft.names.is_empty() {
            return Err(bad("no names in the MFT"));
        }
        let mut m = Metrics::default();
        let mut batch = Vec::with_capacity(opts.batch_size);
        let mut last = Instant::now();
        if !cancel.load(Relaxed) {
            mft.entries(root, |e| {
                match e.kind {
                    EntryKind::Dir => m.dirs += 1,
                    EntryKind::File => m.files += 1,
                    EntryKind::Link => m.skipped += 1,
                }
                m.logical_bytes += e.logical_size;
                m.allocated_bytes += e.allocated_size;
                batch.push(e);
                if batch.len() >= opts.batch_size {
                    on_batch(std::mem::take(&mut batch));
                    if last.elapsed() >= Duration::from_millis(200) {
                        last = Instant::now();
                        opts.stamp(&mut m, start);
                        on_progress(&m);
                    }
                }
            });
        }
        if !batch.is_empty() {
            on_batch(batch);
        }
        opts.stamp(&mut m, start);
        on_progress(&m);
        Ok(ScanSummary {
            metrics: m,
            cancelled: cancel.load(Relaxed),
            errors: Vec::new(),
            note: Some("Read from the MFT.".into()),
        })
    }
}

#[cfg(test)]
mod tests;
