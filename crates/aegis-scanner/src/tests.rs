use super::*;
use std::sync::atomic::AtomicBool;

struct Tree(PathBuf);
impl Tree {
    fn new(name: &str) -> Self {
        let d = std::env::temp_dir().join(format!("aegis-scan-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Tree(d)
    }
}
impl Drop for Tree {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run(root: &Path, opts: &ScanOptions, cancel: &AtomicBool) -> (ScanSummary, Vec<Entry>) {
    let mut all = Vec::new();
    let s = scan(
        &[root.to_path_buf()],
        opts,
        cancel,
        |b| all.extend(b),
        |_| {},
    )
    .unwrap();
    (s, all)
}

#[test]
fn scans_recursively_with_sizes() {
    let t = Tree::new("rec");
    std::fs::create_dir_all(t.0.join("a/b")).unwrap();
    std::fs::write(t.0.join("x.bin"), vec![0u8; 100]).unwrap();
    std::fs::write(t.0.join("a/y.bin"), vec![0u8; 200]).unwrap();
    std::fs::write(t.0.join("a/b/z.bin"), vec![0u8; 300]).unwrap();
    let (s, entries) = run(&t.0, &ScanOptions::default(), &AtomicBool::new(false));
    assert_eq!(s.metrics.files, 3);
    assert_eq!(s.metrics.dirs, 3); // raiz + a + b
    assert_eq!(s.metrics.logical_bytes, 600);
    assert_eq!(s.metrics.errors, 0);
    assert!(!s.cancelled);
    // Tamano asignado distinto del logico: archivos pequenos ocupan al menos un bloque/cluster.
    assert!(
        s.metrics.allocated_bytes >= 3 * 512
            && s.metrics.allocated_bytes != s.metrics.logical_bytes
    );
    // Nada fuera del alcance.
    let root = std::fs::canonicalize(&t.0).unwrap();
    assert!(entries.iter().all(|e| e.path.starts_with(&root)));
}

#[test]
fn same_result_with_one_or_many_workers() {
    let t = Tree::new("workers");
    for i in 0..20 {
        let d = t.0.join(format!("d{i}"));
        std::fs::create_dir_all(&d).unwrap();
        for j in 0..10 {
            std::fs::write(d.join(format!("f{j}")), vec![1u8; j + 1]).unwrap();
        }
    }
    let c = AtomicBool::new(false);
    let one = run(
        &t.0,
        &ScanOptions {
            workers: 1,
            ..Default::default()
        },
        &c,
    )
    .0
    .metrics;
    let many = run(
        &t.0,
        &ScanOptions {
            workers: 8,
            batch_size: 7,
            ..Default::default()
        },
        &c,
    )
    .0
    .metrics;
    assert_eq!(
        (one.files, one.dirs, one.logical_bytes),
        (200, 21, many.logical_bytes)
    );
    assert_eq!((many.files, many.dirs), (200, 21));
}

#[cfg(unix)]
#[test]
fn does_not_follow_symlinks() {
    let t = Tree::new("sym");
    let outside = Tree::new("sym-outside");
    std::fs::write(outside.0.join("secret"), "x").unwrap();
    std::os::unix::fs::symlink(&outside.0, t.0.join("link")).unwrap();
    let (s, entries) = run(&t.0, &ScanOptions::default(), &AtomicBool::new(false));
    assert_eq!(s.metrics.files, 0);
    assert_eq!(s.metrics.skipped, 1);
    assert!(entries.iter().any(|e| e.kind == EntryKind::Link));
    assert!(entries.iter().all(|e| !e.path.ends_with("secret")));
}

#[cfg(unix)]
#[test]
fn unreadable_dir_is_reported_not_fatal() {
    use std::os::unix::fs::PermissionsExt;
    let t = Tree::new("perm");
    std::fs::write(t.0.join("ok"), "x").unwrap();
    let locked = t.0.join("locked");
    std::fs::create_dir(&locked).unwrap();
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
    let readable = std::fs::read_dir(&locked).is_ok(); // root ignora permisos
    let (s, _) = run(&t.0, &ScanOptions::default(), &AtomicBool::new(false));
    std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(s.metrics.files, 1);
    if !readable {
        assert_eq!(s.metrics.errors, 1);
        assert!(s.errors[0].path.ends_with("locked"));
    }
}

#[test]
fn cancel_stops_early() {
    let t = Tree::new("cancel");
    for i in 0..50 {
        let d = t.0.join(format!("d{i}"));
        std::fs::create_dir_all(&d).unwrap();
        for j in 0..20 {
            std::fs::write(d.join(format!("f{j}")), "x").unwrap();
        }
    }
    let cancel = AtomicBool::new(false);
    let mut seen = 0;
    let s = scan(
        std::slice::from_ref(&t.0),
        &ScanOptions {
            workers: 2,
            batch_size: 10,
            ..Default::default()
        },
        &cancel,
        |b| {
            seen += b.len();
            cancel.store(true, Relaxed);
        },
        |_| {},
    )
    .unwrap();
    assert!(s.cancelled);
    assert!(seen < 1050, "debio cortar antes de ver todo: {seen}");
}

#[test]
fn validates_roots() {
    let t = Tree::new("roots");
    std::fs::write(t.0.join("f"), "x").unwrap();
    std::fs::create_dir(t.0.join("sub")).unwrap();
    assert!(validate_roots(&[]).is_err());
    assert!(validate_roots(&[t.0.join("nope")]).is_err());
    assert!(validate_roots(&[t.0.join("f")]).is_err());
    assert!(validate_roots(&[t.0.clone(), t.0.join("sub")]).is_err());
    assert_eq!(
        validate_roots(&[t.0.clone(), t.0.clone()]).unwrap().len(),
        1
    );
}

#[test]
fn ids_are_dense_and_parents_come_first() {
    let t = Tree::new("ids");
    std::fs::create_dir_all(t.0.join("a/b")).unwrap();
    std::fs::write(t.0.join("a/b/z"), "x").unwrap();
    let (_, mut entries) = run(&t.0, &ScanOptions::default(), &AtomicBool::new(false));
    entries.sort_by_key(|e| e.id);
    for (i, e) in entries.iter().enumerate() {
        assert_eq!(e.id as usize, i);
        match e.parent {
            None => assert_eq!(e.depth, 0),
            Some(p) => {
                assert!(p < e.id);
                assert_eq!(e.path.parent().unwrap(), entries[p as usize].path);
            }
        }
    }
}

#[test]
fn a_pause_stops_the_scan_and_does_not_count_as_time() {
    let d = std::env::temp_dir().join(format!("aegis-pause-{}", std::process::id()));
    std::fs::create_dir_all(d.join("a")).unwrap();
    std::fs::write(d.join("a/f"), "x").unwrap();
    let p = Arc::new(Pause::default());
    p.set(true);
    p.set(true);
    let opts = ScanOptions {
        pause: Some(p.clone()),
        ..Default::default()
    };
    let t = Instant::now();
    let s = std::thread::scope(|s| {
        let h = s.spawn(|| {
            scan(
                std::slice::from_ref(&d),
                &opts,
                &AtomicBool::new(false),
                |_| {},
                |_| {},
            )
        });
        std::thread::sleep(Duration::from_millis(400));
        assert!(!h.is_finished());
        p.set(false);
        h.join().unwrap().unwrap()
    });
    assert!(t.elapsed() >= Duration::from_millis(400));
    assert_eq!(s.metrics.files, 1);
    assert!(s.metrics.elapsed_ms < 350);
    std::fs::remove_dir_all(d).unwrap();
}
