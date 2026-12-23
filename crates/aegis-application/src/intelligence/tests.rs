use super::*;
use aegis_analyzer::TreeBuilder;
use aegis_scanner::{Entry, EntryKind};
use std::collections::HashSet;

const MIB: u64 = 1 << 20;

fn home() -> PathBuf {
    PathBuf::from(if cfg!(windows) {
        r"C:\Users\u"
    } else {
        "/home/u"
    })
}

fn env() -> Env {
    Env {
        os: Os::current(),
        dirs: [("home".to_string(), home())].into(),
    }
}

fn catalog() -> Catalog {
    let os = if cfg!(windows) { "windows" } else { "linux" };
    let text = r#"
[[app]]
id = "tool"
name = "Tool"
os = "OS"
paths = ["{home}/tool/tool.bin"]
processes = ["tool.exe"]

[[rule]]
id = "tool.cache"
version = 3
provider = "test"
os = "OS"
kind = "cache"
safety = "Safe"
risk = "low"
method = "direct_delete"
confidence = 95
app = "tool"
close_app = true
name = { en = "a", es = "a" }
reason = { en = "a", es = "a" }
locations = ["{home}/tool/*/Cache"]
examples = ["{home}/tool/p/Cache"]

[[rule]]
id = "tool.orphan"
version = 1
provider = "test"
os = "OS"
kind = "residual"
safety = "Review"
risk = "medium"
method = "quarantine"
confidence = 60
app = "tool"
when = "uninstalled"
name = { en = "a", es = "a" }
reason = { en = "a", es = "a" }
locations = ["{home}/tool"]
examples = ["{home}/tool"]

[[rule]]
id = "big.cache"
version = 1
provider = "test"
os = "OS"
kind = "cache"
safety = "Safe"
risk = "low"
method = "direct_delete"
confidence = 90
name = { en = "a", es = "a" }
reason = { en = "a", es = "a" }
locations = ["{home}/big"]
examples = ["{home}/big"]

[[rule]]
id = "sys"
version = 1
provider = "test"
os = "OS"
kind = "protected"
safety = "Protected"
risk = "high"
method = "none"
confidence = 100
name = { en = "a", es = "a" }
reason = { en = "a", es = "a" }
locations = ["{home}/sys"]
examples = ["{home}/sys"]
"#
    .replace("\"OS\"", &format!("\"{os}\""));
    Catalog::parse(1, &[("t.toml", &text)]).unwrap()
}

/// home/
///   tool/p/Cache/a.bin (60 MiB), tool/p/Cache/x/Cache/b.bin (10 MiB)
///   big/h.bin (100 MiB, hard link), big/k.bin (1 MiB)
///   sys/s.bin (5 MiB)
///   docs/d.bin (500 MiB): no rule
fn tree() -> Tree {
    let h = home();
    let mut b = TreeBuilder::default();
    let mut add = |id: u32, parent: Option<u32>, rel: &str, size: u64, shared: bool| {
        b.push(&Entry {
            id,
            parent,
            path: if rel.is_empty() {
                h.clone()
            } else {
                h.join(rel)
            },
            kind: if size == 0 {
                EntryKind::Dir
            } else {
                EntryKind::File
            },
            depth: 0,
            logical_size: size,
            allocated_size: size,
            identity: None,
            shared,
            modified: 0,
        })
    };
    add(0, None, "", 0, false);
    add(1, Some(0), "tool", 0, false);
    add(2, Some(1), "tool/p", 0, false);
    add(3, Some(2), "tool/p/Cache", 0, false);
    add(4, Some(3), "tool/p/Cache/a.bin", 60 * MIB, false);
    add(5, Some(3), "tool/p/Cache/x", 0, false);
    add(6, Some(5), "tool/p/Cache/x/Cache", 0, false);
    add(7, Some(6), "tool/p/Cache/x/Cache/b.bin", 10 * MIB, false);
    add(8, Some(0), "big", 0, false);
    add(9, Some(8), "big/h.bin", 100 * MIB, true);
    add(10, Some(8), "big/k.bin", MIB, false);
    add(11, Some(0), "sys", 0, false);
    add(12, Some(11), "sys/s.bin", 5 * MIB, false);
    add(13, Some(0), "docs", 0, false);
    add(14, Some(13), "docs/d.bin", 500 * MIB, false);
    // Empty cache folder: no finding.
    add(15, Some(1), "tool/q", 0, false);
    add(16, Some(15), "tool/q/Cache", 0, false);
    b.finish()
}

fn report(installed: bool, running: bool) -> Report {
    let c = catalog();
    let env = env();
    let bin = home().join("tool").join("tool.bin");
    let procs: HashSet<String> = if running {
        HashSet::from(["tool.exe".to_string()])
    } else {
        HashSet::new()
    };
    let apps = detect_apps(&c, &env, |p| installed && p == bin, &procs);
    analyze(&tree(), &c, &env, apps, &Default::default())
}

fn find<'a>(r: &'a Report, rule: &str) -> &'a Finding {
    r.findings.iter().find(|f| f.rule == rule).unwrap()
}

#[test]
fn every_finding_has_its_rule_and_unknown_data_is_left_out() {
    let r = report(true, false);
    let rules: Vec<&str> = r.findings.iter().map(|f| f.rule.as_str()).collect();
    assert_eq!(rules, ["tool.cache", "big.cache", "sys"]);
    assert!(r.findings.iter().all(|f| !f.path.ends_with("docs")));
    let c = find(&r, "tool.cache");
    assert_eq!((c.rule_version, c.node), (3, 3));
    assert_eq!(
        c.evidence[0],
        Evidence::Location {
            pattern: "{home}/tool/*/Cache".into()
        }
    );
    assert!(matches!(
        &c.evidence[1],
        Evidence::AppInstalled { path: Some(_), .. }
    ));
}

#[test]
fn nested_locations_and_hard_links_count_once() {
    let r = report(true, false);
    // The inner Cache folder is part of the outer finding, not a second finding.
    assert_eq!(find(&r, "tool.cache").reclaimable, 70 * MIB);
    let big = find(&r, "big.cache");
    assert_eq!(big.reclaimable, MIB);
    assert!(big
        .evidence
        .contains(&Evidence::HardLinks { bytes: 100 * MIB }));
    assert_eq!(find(&r, "sys").reclaimable, 0);
    assert_eq!(r.totals.cleanable, 71 * MIB);
    assert_eq!(r.totals.recommended, 70 * MIB);
    assert_eq!(r.totals.protected, 5 * MIB);
}

#[test]
fn small_findings_are_not_recommended() {
    let r = report(true, false);
    assert!(find(&r, "tool.cache").recommended);
    assert!(!find(&r, "big.cache").recommended);
    assert!(!find(&r, "sys").recommended);
}

#[test]
fn a_profile_changes_only_the_selection() {
    let chosen =
        |r: &mut Report, p| {
            r.select(p);
            let sum: u64 = r
                .findings
                .iter()
                .filter(|f| f.recommended)
                .map(|f| f.reclaimable)
                .sum();
            assert_eq!(sum, r.totals.recommended);
            assert!(r.findings.iter().all(|f| !f.recommended
                || matches!(f.safety, SafetyClass::Safe | SafetyClass::Conditional)));
            let ids = r.findings.iter().filter(|f| f.recommended);
            ids.map(|f| f.rule.clone()).collect::<Vec<_>>()
        };
    let mut r = report(true, false);
    assert_eq!(chosen(&mut r, Profile::Careful), ["tool.cache"]);
    assert_eq!(chosen(&mut r, Profile::Balanced), ["tool.cache"]);
    let all = chosen(&mut r, Profile::Advanced);
    assert_eq!(all, ["tool.cache", "big.cache"]);
    // The cache of an open program is conditional: the careful profile leaves it.
    let mut r = report(true, true);
    assert!(chosen(&mut r, Profile::Careful).is_empty());
    assert_eq!(chosen(&mut r, Profile::Balanced), ["tool.cache"]);
    // Data of a removed program needs a review: no profile selects it.
    let mut r = report(false, false);
    let all = chosen(&mut r, Profile::Advanced);
    assert!(!all.contains(&"tool.orphan".to_string()));
}

#[test]
fn an_unknown_profile_is_the_careful_one() {
    assert_eq!(Profile::parse(None), Profile::Balanced);
    assert_eq!(Profile::parse(Some("balanced")), Profile::Balanced);
    assert_eq!(Profile::parse(Some("advanced")), Profile::Advanced);
    assert_eq!(Profile::parse(Some("other")), Profile::Careful);
}

#[test]
fn a_running_app_makes_its_cache_conditional() {
    let r = report(true, true);
    let c = find(&r, "tool.cache");
    assert_eq!(c.safety, SafetyClass::Conditional);
    assert!(c
        .evidence
        .contains(&Evidence::AppRunning { app: "Tool".into() }));
}

#[test]
fn an_uninstalled_app_leaves_residual_data_for_review() {
    let r = report(false, false);
    let o = find(&r, "tool.orphan");
    assert_eq!(
        (o.safety, o.node, o.recommended),
        (SafetyClass::Review, 1, false)
    );
    assert!(matches!(&o.evidence[1], Evidence::AppNotFound { checked, .. } if checked.len() == 1));
    assert!(r.findings.iter().all(|f| f.rule != "tool.cache"));
    assert_eq!(r.totals.review, 70 * MIB);
}

#[test]
fn reports_are_reproducible() {
    let a = serde_json::to_string(&report(true, false)).unwrap();
    let b = serde_json::to_string(&report(true, false)).unwrap();
    assert_eq!(a, b);
}

#[test]
fn builtin_catalog_loads() {
    assert_eq!(super::catalog().version, aegis_rules::CATALOG_VERSION);
}

#[test]
fn only_files_whose_names_all_go_away_free_space() {
    let d = std::env::temp_dir().join(format!("aegis-links-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("store")).unwrap();
    std::fs::create_dir_all(d.join("mods/sub")).unwrap();
    let data = vec![1u8; 8192];
    // `a` is in the store too. `b` has its two names in `mods`. `c` has one name.
    std::fs::write(d.join("store/a"), &data).unwrap();
    std::fs::hard_link(d.join("store/a"), d.join("mods/a")).unwrap();
    std::fs::write(d.join("mods/b"), &data).unwrap();
    std::fs::hard_link(d.join("mods/b"), d.join("mods/sub/b")).unwrap();
    std::fs::write(d.join("mods/c"), &data).unwrap();
    let mut b = TreeBuilder::default();
    aegis_scanner::scan(
        std::slice::from_ref(&d),
        &Default::default(),
        &AtomicBool::new(false),
        |l| l.iter().for_each(|e| b.push(e)),
        |_| {},
    )
    .unwrap();
    let mut t = b.finish();
    let root = t.roots()[0];
    let id = |t: &Tree, name: &str| t.children(root).find(|c| c.1 == name).unwrap().0;
    let (mods, store) = (id(&t, "mods"), id(&t, "store"));
    for n in [mods, store, root] {
        check_node(&mut t, n, &AtomicBool::new(false));
    }
    assert_eq!(t.shared_allocated(mods), 8192 + 8192);
    assert_eq!(t.shared_allocated(store), 8192);
    assert_eq!(t.shared_allocated(root), 8192 + 8192);
    assert!(t.unchecked_files(mods).is_none(), "one check is enough");
    // After a change, the old check is not valid.
    t.mark_cleaned(mods, 0, 0, 0);
    assert_eq!(t.shared_allocated(mods), 0);
    std::fs::remove_dir_all(d).unwrap();
}
