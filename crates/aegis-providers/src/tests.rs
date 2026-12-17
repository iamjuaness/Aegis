use super::*;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::AtomicBool,
    time::Duration,
};

struct Tmp(PathBuf);
impl Tmp {
    fn new(name: &str) -> Self {
        let d = std::env::temp_dir().join(format!("aegis-prov-{}-{name}", std::process::id()));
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

#[test]
fn tool_is_found_on_path_by_name_only() {
    let shell = if cfg!(windows) { "cmd" } else { "sh" };
    assert!(tool::find(shell).is_some());
    assert!(tool::find("aegis-no-such-tool").is_none());
    // A path is never accepted: the program comes from PATH only.
    assert!(tool::find("/bin/sh").is_none());
    assert!(tool::find(r"C:\Windows\System32\cmd").is_none());
}

#[test]
fn tool_run_gives_exit_code_and_output() {
    let ok = tool::run(
        &["cargo".into(), "--version".into()],
        Duration::from_secs(60),
    )
    .unwrap();
    assert!(ok.success, "{ok:?}");
    assert!(ok.output.contains("cargo"));
    assert_eq!(ok.command, "cargo --version");
    let bad = tool::run(
        &["cargo".into(), "--no-such-flag".into()],
        Duration::from_secs(60),
    )
    .unwrap();
    assert!(!bad.success);
    let missing = tool::run(&["aegis-no-such-tool".into()], Duration::from_secs(5));
    assert!(missing.is_err());
}

#[test]
fn trash_folder_is_measured_and_emptied() {
    let t = Tmp::new("trash");
    let trash = t.0.join("Trash");
    fs::create_dir_all(trash.join("files/folder")).unwrap();
    fs::create_dir_all(trash.join("info")).unwrap();
    fs::write(trash.join("files/a.txt"), [1u8; 100]).unwrap();
    fs::write(trash.join("files/folder/b.txt"), [2u8; 200]).unwrap();
    fs::write(trash.join("info/a.txt.trashinfo"), "[Trash Info]").unwrap();
    assert_eq!(trash::query_dir(&trash).files, 2);
    let o = trash::empty_dir(&trash).unwrap();
    assert_eq!((o.files, o.failed), (2, 0));
    assert_eq!(trash::query_dir(&trash), trash::TrashInfo::default());
    // The structure of the trash stays.
    assert!(trash.join("files").is_dir() && trash.join("info").is_dir());
    assert_eq!(fs::read_dir(trash.join("info")).unwrap().count(), 0);
}

#[cfg(unix)]
#[test]
fn trash_that_is_a_link_is_refused() {
    let t = Tmp::new("trash-link");
    let real = t.0.join("real");
    fs::create_dir_all(real.join("files")).unwrap();
    fs::write(real.join("files/keep.txt"), "x").unwrap();
    let link = t.0.join("Trash");
    std::os::unix::fs::symlink(&real, &link).unwrap();
    assert!(trash::empty_dir(&link).is_err());
    assert!(real.join("files/keep.txt").exists());
}

#[cfg(windows)]
#[test]
fn recycle_bin_can_be_read() {
    // Read only: a test never empties the Recycle Bin of the user.
    trash::query().unwrap();
}

#[test]
fn docker_sizes_are_parsed() {
    assert_eq!(docker::parse_size("0B"), Some(0));
    assert_eq!(docker::parse_size("1.5GB"), Some(1_500_000_000));
    assert_eq!(docker::parse_size("734.2MB (100%)"), Some(734_200_000));
    assert_eq!(docker::parse_size("12kB"), Some(12_000));
    assert_eq!(docker::parse_size("abc"), None);
    let df = r#"{"Active":"1","Reclaimable":"2GB (50%)","Size":"4GB","TotalCount":"3","Type":"Images"}
{"Active":"0","Reclaimable":"1.25GB","Size":"1.25GB","TotalCount":"40","Type":"Build Cache"}"#;
    assert_eq!(docker::parse_df(df), Some(1_250_000_000));
    assert_eq!(docker::parse_df("not json"), None);
}

fn tree_of(root: &Path) -> aegis_analyzer::Tree {
    let mut b = aegis_analyzer::TreeBuilder::default();
    aegis_scanner::scan(
        &[root.to_path_buf()],
        &Default::default(),
        &AtomicBool::new(false),
        |batch| batch.iter().for_each(|e| b.push(e)),
        |_| {},
    )
    .unwrap();
    b.finish()
}

#[test]
fn duplicates_need_the_same_contents() {
    let t = Tmp::new("dups");
    let big = |n: u8| {
        let mut v = vec![n; 200 * 1024];
        v[150 * 1024] = 9; // after the first pass
        v
    };
    fs::create_dir_all(t.0.join("a/b")).unwrap();
    fs::write(t.0.join("one.bin"), big(1)).unwrap();
    fs::write(t.0.join("a/copy.bin"), big(1)).unwrap();
    fs::write(t.0.join("a/b/copy2.bin"), big(1)).unwrap();
    // Same size and same first 64 KiB, different end: not a duplicate.
    let mut other = big(1);
    other[199 * 1024] = 7;
    fs::write(t.0.join("a/other.bin"), other).unwrap();
    // Same size, different start.
    fs::write(t.0.join("a/b/diff.bin"), big(2)).unwrap();
    // Under the minimum size.
    fs::write(t.0.join("s1.txt"), "same").unwrap();
    fs::write(t.0.join("s2.txt"), "same").unwrap();
    let tree = tree_of(&t.0);
    let d = duplicates::find(&tree, 1024, &AtomicBool::new(false));
    assert_eq!(d.groups.len(), 1, "{d:?}");
    let g = &d.groups[0];
    assert_eq!(g.paths.len(), 3);
    assert!(g
        .paths
        .iter()
        .all(|p| p.ends_with("one.bin") || p.ends_with("copy.bin") || p.ends_with("copy2.bin")));
    assert_eq!(d.wasted, 2 * 200 * 1024);
    assert!(!d.cancelled);
    // A stop before the start gives an empty, cancelled result.
    let d = duplicates::find(&tree, 1024, &AtomicBool::new(true));
    assert!(d.cancelled && d.groups.is_empty());
}

#[test]
fn a_hard_link_is_not_a_duplicate() {
    let t = Tmp::new("hardlink");
    fs::write(t.0.join("a.bin"), vec![5u8; 4096]).unwrap();
    fs::hard_link(t.0.join("a.bin"), t.0.join("b.bin")).unwrap();
    let tree = tree_of(&t.0);
    let d = duplicates::find(&tree, 1, &AtomicBool::new(false));
    assert!(d.groups.is_empty(), "{d:?}");
}
