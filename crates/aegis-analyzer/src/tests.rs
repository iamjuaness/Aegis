use super::*;

fn e(id: u32, parent: Option<u32>, path: &str, kind: EntryKind, size: u64) -> Entry {
    Entry {
        id,
        parent,
        path: PathBuf::from(path),
        kind,
        depth: 0,
        logical_size: size,
        allocated_size: size.div_ceil(4096) * 4096,
        identity: None,
        shared: false,
        modified: 0,
    }
}

/// root/
///   a/ x.jpg(5000) y.JPG(100)
///   b/ c/ z.zip(20000)
///   r.txt(10)
fn sample() -> Tree {
    use EntryKind::*;
    let mut b = TreeBuilder::default();
    // Out of order on purpose: the scanner sends batches in any order.
    for x in [
        e(6, Some(5), "/root/b/c/z.zip", File, 20000),
        e(0, None, "/root", Dir, 0),
        e(2, Some(1), "/root/a/x.jpg", File, 5000),
        e(1, Some(0), "/root/a", Dir, 0),
        e(3, Some(1), "/root/a/y.JPG", File, 100),
        e(4, Some(0), "/root/b", Dir, 0),
        e(5, Some(4), "/root/b/c", Dir, 0),
        e(7, Some(0), "/root/r.txt", File, 10),
    ] {
        b.push(&x);
    }
    b.finish()
}

fn q(node: u32) -> Query {
    Query {
        node,
        limit: 100,
        ..Default::default()
    }
}

#[test]
fn aggregates_sizes_and_counts() {
    let t = sample();
    let r = t.node(0).unwrap();
    assert_eq!(r.logical, 25110);
    assert_eq!(r.files, 4);
    assert_eq!(r.dirs, 3);
    assert_eq!(t.node(4).unwrap().logical, 20000);
    assert_eq!(t.roots(), &[0]);
    assert_eq!(t.path(6).unwrap(), PathBuf::from("/root/b/c/z.zip"));
}

#[test]
fn children_sorted_biggest_first_and_paged() {
    let t = sample();
    let p = t.query(&q(0)).unwrap();
    assert_eq!(p.total, 3);
    let names: Vec<_> = p.rows.iter().map(|r| r.name.as_str()).collect();
    assert_eq!(names, ["b", "a", "r.txt"]);
    assert!(p.rows[0].rel.is_none());
    let page = t
        .query(&Query {
            offset: 1,
            limit: 1,
            ..q(0)
        })
        .unwrap();
    assert_eq!((page.total, page.rows[0].name.as_str()), (3, "a"));
    let by_name = t
        .query(&Query {
            sort: Some(SortKey::Name),
            asc: true,
            ..q(0)
        })
        .unwrap();
    assert_eq!(by_name.rows[0].name, "a");
    let dirs = t
        .query(&Query {
            dirs_only: true,
            ..q(0)
        })
        .unwrap();
    assert_eq!(dirs.total, 2);
}

#[test]
fn filters_and_search_are_flat_over_the_subtree() {
    let t = sample();
    let jpg = t
        .query(&Query {
            exts: vec!["jpg".into()],
            ..q(0)
        })
        .unwrap();
    // Extensions compare lowercase: y.JPG matches.
    assert_eq!(jpg.total, 2);
    assert_eq!(jpg.rows[0].rel.as_deref(), Some("a"));
    let archives = t
        .query(&Query {
            category: Some(Category::Archives),
            ..q(0)
        })
        .unwrap();
    assert_eq!(archives.rows[0].name, "z.zip");
    let big = t
        .query(&Query {
            min_size: 5000,
            ..q(0)
        })
        .unwrap();
    assert_eq!(big.total, 2);
    let found = t
        .query(&Query {
            search: "C".into(),
            ..q(0)
        })
        .unwrap();
    // Matches the dir "c" only; search is case-insensitive.
    assert_eq!(found.total, 1);
    assert_eq!(found.rows[0].name, "c");
    // Only inside the given node.
    let in_a = t
        .query(&Query {
            category: Some(Category::Archives),
            ..q(1)
        })
        .unwrap();
    assert_eq!(in_a.total, 0);
    assert!(t.query(&q(99)).is_none());
}

#[test]
fn treemap_limits_items_and_merges_the_rest() {
    let t = sample();
    let m = t.treemap(0, 2, 2, Metric::Logical).unwrap();
    assert_eq!(m.value, 25110);
    assert_eq!(m.children.len(), 3); // b, a, other
    assert_eq!(m.children[0].id, Some(4));
    assert_eq!(m.children[2].id, None);
    assert_eq!(m.children[2].value, 10);
    assert_eq!(m.children[0].children[0].id, Some(5)); // depth 2
    assert!(m.children[0].children[0].children.is_empty());
    let count = t.treemap(0, 1, 10, Metric::Count).unwrap();
    assert_eq!(count.value, 4);
}

#[test]
fn stats_by_extension_and_category() {
    let t = sample();
    let s = t.stats(0, 10).unwrap();
    assert_eq!(s.extensions[0].ext, "zip");
    let jpg = s.extensions.iter().find(|x| x.ext == "jpg").unwrap();
    assert_eq!((jpg.files, jpg.logical), (2, 5100));
    let img = s
        .categories
        .iter()
        .find(|c| c.category == Category::Images)
        .unwrap();
    assert_eq!(img.files, 2);
    let total: u64 = s.categories.iter().map(|c| c.logical).sum();
    assert_eq!(total, 25110);
}

#[test]
fn missing_ids_do_not_break_the_tree() {
    let mut b = TreeBuilder::default();
    b.push(&e(0, None, "/r", EntryKind::Dir, 0));
    b.push(&e(3, Some(2), "/r/gone/f", EntryKind::File, 7)); // parent 2 never arrived
    let t = b.finish();
    assert_eq!(t.node(0).unwrap().logical, 0);
    assert!(t.node(2).is_none());
    assert_eq!(t.query(&q(0)).unwrap().total, 0);
}

#[test]
fn case_insensitive_contains() {
    assert!(contains_ci("Program Files", "files"));
    assert!(contains_ci("ÁRBOL.txt", "árbol"));
    assert!(!contains_ci("ab", "abc"));
}

#[test]
fn walk_visits_with_parent_state_and_prunes() {
    let t = sample();
    let mut seen = Vec::new();
    // State = depth. Skip the children of "b".
    t.walk(&0u32, |id, name, &d| {
        seen.push((id, name.to_string(), d));
        (name != "b").then_some(d + 1)
    });
    seen.sort();
    let names: Vec<_> = seen.iter().map(|(_, n, d)| format!("{n}@{d}")).collect();
    assert_eq!(
        names,
        ["/root@0", "a@1", "x.jpg@2", "y.JPG@2", "b@1", "r.txt@1"]
    );
}

#[test]
fn shared_files_are_summed() {
    let mut b = TreeBuilder::default();
    let mut f = e(1, Some(0), "/s/a", EntryKind::File, 5000);
    f.shared = true;
    b.push(&e(0, None, "/s", EntryKind::Dir, 0));
    b.push(&f);
    b.push(&e(2, Some(0), "/s/b", EntryKind::File, 100));
    let t = b.finish();
    assert_eq!(t.shared_allocated(0), 8192);
    assert_eq!(t.shared_allocated(1), 8192);
    assert_eq!(t.shared_allocated(2), 0);
}

#[test]
fn mark_cleaned_updates_the_node_and_its_ancestors() {
    let mut t = sample();
    // b/ holds c/ and z.zip (20000 bytes, 20480 on disk). 100 bytes stay.
    t.mark_cleaned(4, 1, 100, 4096);
    let b = t.node(4).unwrap();
    assert_eq!(
        (b.files, b.logical, b.allocated, b.dirs, b.has_children),
        (1, 100, 4096, 0, false)
    );
    let r = t.node(0).unwrap();
    assert_eq!((r.files, r.logical, r.dirs), (4, 5210, 2));
}

/// Name, kind, size and totals of each entry, by path. The ids can be different.
fn shape(t: &Tree) -> std::collections::BTreeMap<PathBuf, (u64, u64, u32, u32)> {
    let mut out = std::collections::BTreeMap::new();
    let mut stack = t.roots().to_vec();
    while let Some(i) = stack.pop() {
        let r = t.node(i).unwrap();
        out.insert(
            t.path(i).unwrap(),
            (r.logical, r.allocated, r.files, r.dirs),
        );
        stack.extend(t.children(i).map(|(k, _)| k));
    }
    out
}

fn full(root: &std::path::Path) -> Tree {
    let mut b = TreeBuilder::default();
    aegis_scanner::scan(
        &[root.to_path_buf()],
        &Default::default(),
        &Default::default(),
        |l| l.iter().for_each(|e| b.push(e)),
        |_| {},
    )
    .unwrap();
    b.finish()
}

fn small_disk(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("aegis-refresh-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    for p in ["a/one", "a/two/deep", "b", "gone/x"] {
        std::fs::create_dir_all(d.join(p)).unwrap();
    }
    for (p, n) in [
        ("a/one/f", 5000),
        ("a/two/deep/g", 9000),
        ("b/h.log", 10),
        ("gone/x/i", 7000),
        ("top", 3),
    ] {
        std::fs::write(d.join(p), vec![1u8; n]).unwrap();
    }
    std::fs::canonicalize(d).unwrap()
}

/// Changes of each type: grow, delete, create, replace by a folder with the same name, move.
fn change_disk(d: &std::path::Path) {
    use std::fs::*;
    write(d.join("b/h.log"), vec![1u8; 50_000]).unwrap();
    remove_dir_all(d.join("gone")).unwrap();
    create_dir_all(d.join("new/inner")).unwrap();
    write(d.join("new/inner/j"), vec![1u8; 12_000]).unwrap();
    remove_file(d.join("top")).unwrap();
    // `a/one` goes away and `a/two` takes its name.
    remove_dir_all(d.join("a/one")).unwrap();
    rename(d.join("a/two"), d.join("a/one")).unwrap();
    write(d.join("a/one/deep/k"), vec![1u8; 100]).unwrap();
}

fn check_refresh(t: &mut Tree, root: &std::path::Path, ch: &[aegis_scanner::Changed]) {
    let s = t.refresh(ch, &Default::default(), &Default::default(), |_| {});
    let want = full(root);
    assert_eq!(shape(t), shape(&want));
    let r = want.node(want.roots()[0]).unwrap();
    assert_eq!(s.metrics.files, r.files as u64);
    assert_eq!(s.metrics.dirs, r.dirs as u64 + 1);
    assert_eq!(s.metrics.logical_bytes, r.logical);
}

#[test]
fn refresh_gives_the_same_tree_as_a_complete_scan() {
    let d = small_disk("list");
    let mut t = full(&d);
    let b = t.find(&d.join("b")).unwrap().0;
    change_disk(&d);
    let c = |p: &str, whole| aegis_scanner::Changed {
        path: if p.is_empty() { d.clone() } else { d.join(p) },
        whole,
    };
    let ch = [
        c("", false),
        c("b", false),
        c("new", true),
        c("new/inner", true),
        c("a", false),
        c("a/one", true),
        c("a/one/deep", false),
    ];
    check_refresh(&mut t, &d, &ch);
    // An entry that stays keeps its id: the views do not lose their position.
    assert_eq!(t.find(&d.join("b")), Some((b, true)));
    // Again, after a cleanup that left something in a folder.
    t.mark_cleaned(b, 1, 5, 4096);
    std::fs::write(d.join("b/late"), "x").unwrap();
    check_refresh(&mut t, &d, &[c("b", false)]);
    std::fs::remove_dir_all(d).unwrap();
}

/// The real journal of the volume. Without one (Linux, FAT) there is nothing to test.
#[test]
fn the_journal_finds_each_change() {
    let d = small_disk("journal");
    let Some(m) = aegis_scanner::mark(&d) else {
        eprintln!("skipped: the volume of the temp folder has no journal");
        return;
    };
    let mut t = full(&d);
    change_disk(&d);
    let ch = aegis_scanner::changes(&m).unwrap();
    check_refresh(&mut t, &d, &ch);
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn filters_and_sorts_by_date() {
    let mut b = TreeBuilder::default();
    b.push(&e(0, None, "/r", EntryKind::Dir, 0));
    for (id, name, modified) in [(1, "/r/old", 100), (2, "/r/new", 900), (3, "/r/none", 0)] {
        b.push(&Entry {
            modified,
            ..e(id, Some(0), name, EntryKind::File, 10)
        });
    }
    let t = b.finish();
    let names = |x: &Query| -> Vec<String> {
        let p = t.query(x).unwrap();
        p.rows.into_iter().map(|r| r.name).collect()
    };
    let to = |modified_to| Query {
        modified_to,
        ..q(0)
    };
    assert_eq!(names(&to(100)), ["old"]);
    assert_eq!(
        names(&Query {
            modified_from: 101,
            ..q(0)
        }),
        ["new"]
    );
    let by_date = Query {
        sort: Some(SortKey::Modified),
        ..q(0)
    };
    assert_eq!(names(&by_date), ["new", "old", "none"]);
}
