//! File operations of a cleanup: empty a folder by quarantine or by direct deletion, restore
//! and purge a quarantine. The caller must validate the target first (aegis-application):
//! these functions do not know rules or policies.
//!
//! The target folder itself stays; only its contents go. No function follows a symlink or a
//! junction: a link is moved or removed as a link.
use aegis_platform::{allocated_size, is_link_like};
use serde::{Deserialize, Serialize};
use std::{
    fs, io,
    path::{Path, PathBuf},
};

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

/// Size of a file or a folder tree. Links count as 0 and are not followed.
pub fn size_of(path: &Path) -> Size {
    let mut s = Size::default();
    let mut stack = vec![path.to_path_buf()];
    while let Some(p) = stack.pop() {
        let Ok(md) = fs::symlink_metadata(&p) else {
            continue;
        };
        if is_link_like(&md) {
            continue;
        }
        if md.is_dir() {
            if let Ok(rd) = fs::read_dir(&p) {
                stack.extend(rd.flatten().map(|e| e.path()));
            }
        } else {
            s.files += 1;
            s.logical += md.len();
            s.allocated += allocated_size(&p, &md);
        }
    }
    s
}

fn children(dir: &Path) -> io::Result<Vec<PathBuf>> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir)?
        .map(|e| e.map(|e| e.path()))
        .collect::<io::Result<_>>()?;
    v.sort();
    Ok(v)
}

/// Deletes everything inside `dir`. Items in use or without permission stay and are reported.
pub fn delete_contents(dir: &Path) -> io::Result<Outcome> {
    let mut out = Outcome::default();
    for c in children(dir)? {
        remove_tree(&c, &mut out);
    }
    Ok(out)
}

fn remove_file(p: &Path) -> io::Result<()> {
    match fs::remove_file(p) {
        // Windows refuses to delete a read-only file (Cargo git objects are read-only).
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
            let mut perm = fs::symlink_metadata(p)?.permissions();
            if !perm.readonly() {
                return Err(e);
            }
            #[allow(clippy::permissions_set_readonly_false)]
            perm.set_readonly(false);
            fs::set_permissions(p, perm)?;
            fs::remove_file(p)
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

fn remove_tree(p: &Path, out: &mut Outcome) {
    let md = match fs::symlink_metadata(p) {
        Ok(m) => m,
        Err(e) => return out.fail(p, e),
    };
    if is_link_like(&md) {
        // Remove the link itself. A directory link (junction) needs remove_dir on Windows.
        let r = if link_to_dir(&md) {
            fs::remove_dir(p)
        } else {
            fs::remove_file(p)
        };
        if let Err(e) = r {
            out.fail(p, e);
        }
        return;
    }
    if md.is_dir() {
        match children(p) {
            Ok(kids) => kids.iter().for_each(|k| remove_tree(k, out)),
            Err(e) => return out.fail(p, e),
        }
        // Fails when an item below stayed; that item has its own error already.
        let _ = fs::remove_dir(p);
        return;
    }
    let size = allocated_size(p, &md);
    match remove_file(p) {
        Ok(()) => {
            out.files += 1;
            out.bytes += size;
        }
        Err(e) => out.fail(p, e),
    }
}

/// Moves `src` to `dst`. When `dst` is a folder that exists, or when a folder cannot move as
/// a whole (a file in it is in use), it moves the items one by one into `dst`.
fn move_tree(src: &Path, dst: &Path, out: &mut Outcome) {
    let md = match fs::symlink_metadata(src) {
        Ok(m) => m,
        Err(e) => return out.fail(src, e),
    };
    let real_dir = md.is_dir() && !is_link_like(&md);
    let dst_md = fs::symlink_metadata(dst).ok();
    if dst_md.is_none() {
        let size = size_of(src);
        match fs::rename(src, dst) {
            Ok(()) => {
                out.files += size.files;
                out.bytes += size.allocated;
                return;
            }
            Err(e) if !real_dir || cross_device(&e) => return out.fail(src, e),
            Err(_) => {
                if let Err(e) = fs::create_dir(dst) {
                    return out.fail(dst, e);
                }
            }
        }
    } else if !real_dir || !dst_md.is_some_and(|m| m.is_dir() && !is_link_like(&m)) {
        return out.fail(src, "the destination already exists");
    }
    match children(src) {
        Ok(kids) => {
            for k in kids {
                let name = k.file_name().expect("read_dir gives named items");
                move_tree(&k, &dst.join(name), out);
            }
        }
        Err(e) => return out.fail(src, e),
    }
    let _ = fs::remove_dir(src);
}

fn cross_device(e: &io::Error) -> bool {
    // Windows ERROR_NOT_SAME_DEVICE = 17, Unix EXDEV = 18.
    e.raw_os_error() == Some(if cfg!(windows) { 17 } else { 18 })
}

/// Moves everything inside `dir` to `op_dir/payload`. `op_dir` must not exist: each
/// operation has its own folder. The manifest is written before the first move.
pub fn quarantine_contents(dir: &Path, op_dir: &Path, manifest: &Manifest) -> io::Result<Outcome> {
    fs::create_dir(op_dir)?;
    let payload = op_dir.join(PAYLOAD);
    fs::create_dir(&payload)?;
    let json = serde_json::to_vec_pretty(manifest).map_err(io::Error::other)?;
    fs::write(op_dir.join(MANIFEST), json)?;
    let mut out = Outcome::default();
    for c in children(dir)? {
        let name = c.file_name().expect("read_dir gives named items");
        move_tree(&c, &payload.join(name), &mut out);
    }
    Ok(out)
}

/// Moves `item` itself (a file or a folder) to `op_dir/payload/<name>`. A restore moves it back
/// into its parent folder. The manifest is written before the move.
pub fn quarantine_item(item: &Path, op_dir: &Path, manifest: &Manifest) -> io::Result<Outcome> {
    let name = item
        .file_name()
        .ok_or_else(|| io::Error::other("the item has no name"))?;
    fs::create_dir(op_dir)?;
    let payload = op_dir.join(PAYLOAD);
    fs::create_dir(&payload)?;
    let json = serde_json::to_vec_pretty(manifest).map_err(io::Error::other)?;
    fs::write(op_dir.join(MANIFEST), json)?;
    let mut out = Outcome::default();
    move_tree(item, &payload.join(name), &mut out);
    Ok(out)
}

/// Deletes `item` itself (a file or a folder) for good. Items in use stay and are reported.
pub fn delete_item(item: &Path) -> Outcome {
    let mut out = Outcome::default();
    remove_tree(item, &mut out);
    out
}

pub fn read_manifest(op_dir: &Path) -> io::Result<Manifest> {
    serde_json::from_slice(&fs::read(op_dir.join(MANIFEST))?).map_err(io::Error::other)
}

/// Moves the quarantined items back to `origin` (the caller checks that it agrees with the
/// manifest and the audit log). An item that exists again at the origin stays in quarantine
/// and is reported. The quarantine folder goes when it is empty.
pub fn restore(op_dir: &Path, origin: &Path) -> io::Result<Outcome> {
    fs::create_dir_all(origin)?;
    let payload = op_dir.join(PAYLOAD);
    let mut out = Outcome::default();
    for c in children(&payload)? {
        let name = c.file_name().expect("read_dir gives named items");
        move_tree(&c, &origin.join(name), &mut out);
    }
    if children(&payload)?.is_empty() {
        fs::remove_dir_all(op_dir)?;
    }
    Ok(out)
}

/// Deletes a quarantine folder for good.
pub fn purge(op_dir: &Path) -> io::Result<Outcome> {
    let out = delete_contents(op_dir)?;
    if out.failed == 0 {
        fs::remove_dir(op_dir)?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
