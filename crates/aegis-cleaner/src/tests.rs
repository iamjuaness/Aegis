use super::*;

struct Tmp(PathBuf);
impl Tmp {
    fn new(name: &str) -> Self {
        let d = std::env::temp_dir().join(format!("aegis-clean-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        Tmp(fs::canonicalize(&d).unwrap())
    }
}
impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// cache/a.bin (100), cache/sub/b.bin (200), cache/sub/deep/c.bin (300, read-only)
fn fill(dir: &Path) {
    fs::create_dir_all(dir.join("sub/deep")).unwrap();
    fs::write(dir.join("a.bin"), [1u8; 100]).unwrap();
    fs::write(dir.join("sub/b.bin"), [2u8; 200]).unwrap();
    let c = dir.join("sub/deep/c.bin");
    fs::write(&c, [3u8; 300]).unwrap();
    let mut p = fs::metadata(&c).unwrap().permissions();
    p.set_readonly(true);
    fs::set_permissions(&c, p).unwrap();
}

fn manifest(origin: &Path) -> Manifest {
    Manifest {
        version: 1,
        operation: 7,
        origin: origin.to_path_buf(),
        rule: "test.cache".into(),
        rule_version: 1,
        reason: "test".into(),
        created: 0,
    }
}

/// A directory link: a symlink on Unix, a junction on Windows (no special privilege).
fn dir_link(link: &Path, target: &Path) -> bool {
    #[cfg(unix)]
    return std::os::unix::fs::symlink(target, link).is_ok();
    #[cfg(windows)]
    return std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .output()
        .is_ok_and(|o| o.status.success());
}

#[test]
fn delete_empties_the_folder_and_keeps_it() {
    let t = Tmp::new("del");
    let c = t.0.join("cache");
    fill(&c);
    let out = delete_contents(&c).unwrap();
    assert_eq!((out.files, out.failed), (3, 0), "{:?}", out.errors);
    assert!(out.bytes >= 600);
    assert!(c.is_dir() && fs::read_dir(&c).unwrap().next().is_none());
}

#[test]
fn links_are_removed_or_moved_but_never_followed() {
    let t = Tmp::new("link");
    let outside = t.0.join("personal");
    fs::create_dir_all(&outside).unwrap();
    fs::write(outside.join("thesis.docx"), b"keep").unwrap();
    for quarantine in [false, true] {
        let c = t.0.join(format!("cache{quarantine}"));
        fs::create_dir_all(&c).unwrap();
        if !dir_link(&c.join("trap"), &outside) {
            eprintln!("skip: cannot create a directory link");
            return;
        }
        if quarantine {
            let op = t.0.join("q-op");
            let out = quarantine_contents(&c, &op, &manifest(&c)).unwrap();
            assert_eq!((out.files, out.failed), (0, 0));
            assert!(fs::symlink_metadata(op.join(PAYLOAD).join("trap")).is_ok());
        } else {
            let out = delete_contents(&c).unwrap();
            assert_eq!(out.failed, 0, "{:?}", out.errors);
        }
        assert!(fs::read_dir(&c).unwrap().next().is_none());
        assert_eq!(fs::read(outside.join("thesis.docx")).unwrap(), b"keep");
    }
}

#[test]
fn quarantine_and_restore_give_back_the_same_files() {
    let t = Tmp::new("qr");
    let c = t.0.join("cache");
    fill(&c);
    let op = t.0.join("q").join("op-7");
    fs::create_dir_all(op.parent().unwrap()).unwrap();
    let out = quarantine_contents(&c, &op, &manifest(&c)).unwrap();
    assert_eq!((out.files, out.failed), (3, 0));
    assert!(fs::read_dir(&c).unwrap().next().is_none());
    assert_eq!(read_manifest(&op).unwrap(), manifest(&c));
    // A second operation cannot reuse the folder.
    assert!(quarantine_contents(&c, &op, &manifest(&c)).is_err());

    let back = restore(&op, &c).unwrap();
    assert_eq!((back.files, back.failed), (3, 0));
    assert_eq!(fs::read(c.join("sub/deep/c.bin")).unwrap(), [3u8; 300]);
    assert!(!op.exists(), "an empty quarantine folder goes");
}

#[test]
fn restore_keeps_items_that_exist_again() {
    let t = Tmp::new("conflict");
    let c = t.0.join("cache");
    fill(&c);
    let op = t.0.join("op");
    quarantine_contents(&c, &op, &manifest(&c)).unwrap();
    // The application made a new a.bin and a new sub/ meanwhile.
    fs::write(c.join("a.bin"), b"new").unwrap();
    fs::create_dir(c.join("sub")).unwrap();
    let back = restore(&op, &c).unwrap();
    assert_eq!(back.failed, 1, "{:?}", back.errors);
    assert_eq!(back.files, 2, "sub/ merges into the new folder");
    assert_eq!(fs::read(c.join("a.bin")).unwrap(), b"new");
    assert!(op.join(PAYLOAD).join("a.bin").exists());
    // Purge removes what is left: a.bin and the manifest.
    let p = purge(&op).unwrap();
    assert_eq!((p.files, p.failed), (2, 0));
    assert!(!op.exists());
}

#[cfg(windows)]
#[test]
fn items_in_use_stay_and_are_reported() {
    use std::os::windows::fs::OpenOptionsExt;
    let t = Tmp::new("lock");
    let c = t.0.join("cache");
    fill(&c);
    // No sharing: like a file that a running program holds.
    let _lock = fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(c.join("sub/b.bin"))
        .unwrap();
    let op = t.0.join("op");
    let out = quarantine_contents(&c, &op, &manifest(&c)).unwrap();
    // sub/ cannot move as a whole, so its other items move one by one.
    assert_eq!((out.files, out.failed), (2, 1), "{:?}", out.errors);
    assert!(c.join("sub/b.bin").exists());
    assert!(op.join(PAYLOAD).join("sub/deep/c.bin").exists());
    let del = delete_contents(&c).unwrap();
    assert_eq!((del.files, del.failed), (0, 1));
}

#[test]
fn size_counts_files_below() {
    let t = Tmp::new("size");
    fill(&t.0);
    let s = size_of(&t.0);
    assert_eq!((s.files, s.logical), (3, 600));
    assert!(s.allocated >= s.logical);
}
