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
