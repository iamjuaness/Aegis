use super::*;

/// Known folders of a fake user `u` on the os that runs the tests.
fn env() -> Env {
    let d: &[(&str, &str)] = if cfg!(windows) {
        &[
            ("home", r"C:\Users\u"),
            ("local_app_data", r"C:\Users\u\AppData\Local"),
            ("app_data", r"C:\Users\u\AppData\Roaming"),
            ("temp", r"C:\Users\u\AppData\Local\Temp"),
            ("cache", r"C:\Users\u\AppData\Local"),
            ("config", r"C:\Users\u\AppData\Roaming"),
            ("data", r"C:\Users\u\AppData\Roaming"),
            ("windows", r"C:\Windows"),
            ("program_files", r"C:\Program Files"),
            ("program_files_x86", r"C:\Program Files (x86)"),
            ("program_data", r"C:\ProgramData"),
            ("system_drive", r"C:\"),
        ]
    } else {
        &[
            ("home", "/home/u"),
            ("cache", "/home/u/.cache"),
            ("config", "/home/u/.config"),
            ("data", "/home/u/.local/share"),
            ("temp", "/tmp"),
        ]
    };
    Env {
        os: Os::current(),
        dirs: d.iter().map(|(k, v)| (k.to_string(), v.into())).collect(),
    }
}

fn apps(cat: &Catalog, env: &Env, installed: &[&str]) -> Vec<AppStatus> {
    detect_apps(cat, env, |_| false, &HashSet::new())
        .into_iter()
        .map(|mut a| {
            a.installed = installed.contains(&a.id.as_str());
            a
        })
        .collect()
}

#[test]
fn builtin_catalog_is_valid() {
    let c = Catalog::builtin().unwrap();
    assert!(c.rules.len() >= 20);
}

/// Each rule is tested alone with its own examples. The app state is the one that makes the
/// rule active: every app installed, except the app of a residual rule.
#[test]
fn every_rule_matches_its_examples() {
    let c = Catalog::builtin().unwrap();
    let env = env();
    let all: Vec<&str> = c.apps.iter().map(|a| a.id.as_str()).collect();
    for r in c.rules.iter().filter(|r| r.os.fits(env.os)) {
        let installed: Vec<&str> = all
            .iter()
            .copied()
            .filter(|a| !(r.when == When::Uninstalled && r.app.as_deref() == Some(a)))
            .collect();
        let st = apps(&c, &env, &installed);
        let m = Matcher::new(&c, &env, &st);
        for ex in &r.examples {
            let got = m.classify(&env.resolve(ex).unwrap()).map(|r| r.id.as_str());
            assert_eq!(got, Some(r.id.as_str()), "example {ex}");
        }
        for ex in &r.counter_examples {
            let got = m.classify(&env.resolve(ex).unwrap()).map(|r| r.id.as_str());
            assert_ne!(got, Some(r.id.as_str()), "counter example {ex}");
        }
    }
}

const BASE: &str = r#"
[[app]]
id = "tool"
name = "Tool"
os = "OS"
paths = ["{home}/tool/tool.bin"]
processes = ["Tool.EXE"]

[[rule]]
id = "tool.cache"
version = 1
provider = "test"
os = "OS"
kind = "cache"
safety = "Safe"
risk = "low"
method = "direct_delete"
confidence = 90
app = "tool"
close_app = true
name = { en = "a", es = "a" }
reason = { en = "a", es = "a" }
locations = ["{home}/tool/*/Cache"]
examples = ["{home}/tool/x/Cache"]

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
"#;

fn base() -> String {
    let os = if cfg!(windows) { "windows" } else { "linux" };
    BASE.replace("\"OS\"", &format!("\"{os}\""))
}

fn parse(text: &str) -> Result<Catalog, String> {
    Catalog::parse(1, &[("test.toml", text)])
}

#[test]
fn validation_rejects_bad_rules() {
    let ok = base();
    parse(&ok).unwrap();
    let cases = [
        // A cleanable rule cannot start outside the user's folders.
        (
            r#"locations = ["{home}/tool/*/Cache"]"#,
            r#"locations = ["{windows}/Temp"]"#,
        ),
        (
            r#"locations = ["{home}/tool/*/Cache"]"#,
            r#"locations = ["/var/cache"]"#,
        ),
        // Only whole-segment wildcards; no parent segments.
        (
            r#"locations = ["{home}/tool/*/Cache"]"#,
            r#"locations = ["{home}/tool/a*/Cache"]"#,
        ),
        (
            r#"locations = ["{home}/tool/*/Cache"]"#,
            r#"locations = ["{home}/../x"]"#,
        ),
        // Residual data always needs a review.
        (
            r#"safety = "Review"
risk = "medium""#,
            r#"safety = "Safe"
risk = "medium""#,
        ),
        (
            r#"app = "tool"
close_app"#,
            r#"app = "nope"
close_app"#,
        ),
        (
            r#"version = 1
provider = "test"
os = "OS"
kind = "cache""#,
            r#"version = 0
provider = "test"
os = "OS"
kind = "cache""#,
        ),
        (r#"method = "direct_delete""#, r#"method = "none""#),
        // A command is a program name found on PATH, never a path.
        (
            r#"confidence = 90"#,
            r#"confidence = 90
command = ["C:/tools/x.exe", "clean"]"#,
        ),
        (
            r#"confidence = 90"#,
            r#"confidence = 90
command = ["tool", ""]"#,
        ),
        // Residual data never runs a command.
        (
            r#"confidence = 60"#,
            r#"confidence = 60
command = ["tool", "clean"]"#,
        ),
    ];
    for (from, to) in cases {
        let from = from.replace(
            "\"OS\"",
            if cfg!(windows) {
                "\"windows\""
            } else {
                "\"linux\""
            },
        );
        let to = to.replace(
            "\"OS\"",
            if cfg!(windows) {
                "\"windows\""
            } else {
                "\"linux\""
            },
        );
        assert!(ok.contains(&from), "{from}");
        let bad = ok.replacen(&from, &to, 1);
        assert!(parse(&bad).is_err(), "accepted: {to}");
    }
    let cmd = ok.replacen(
        "confidence = 90",
        "confidence = 90
command = [\"tool\", \"clean\"]",
        1,
    );
    assert_eq!(parse(&cmd).unwrap().rules[0].command, ["tool", "clean"]);
    // Duplicate id.
    let dup = ok.replace("tool.orphan", "tool.cache");
    assert!(parse(&dup).is_err());
    // Unknown fields are errors, not silently ignored.
    assert!(parse(&ok.replace("confidence = 90", "confidence = 90\nfoo = 1")).is_err());
}

#[test]
fn app_state_changes_the_result() {
    let c = parse(&base()).unwrap();
    let env = env();
    let p = env.resolve("{home}/tool/x/Cache").unwrap();
    let on = Matcher::new(&c, &env, &apps(&c, &env, &["tool"]));
    assert_eq!(on.classify(&p).unwrap().id, "tool.cache");
    // Uninstalled: the outer residual rule matches first and hides the cache rule.
    let off = Matcher::new(&c, &env, &apps(&c, &env, &[]));
    assert_eq!(off.classify(&p).unwrap().id, "tool.orphan");
}

#[test]
fn detection_uses_files_and_processes() {
    let c = parse(&base()).unwrap();
    let env = env();
    let bin = env.resolve("{home}/tool/tool.bin").unwrap();
    let st = detect_apps(&c, &env, |p| p == bin, &HashSet::new());
    assert!(st[0].installed && !st[0].running);
    assert_eq!(st[0].found.as_deref(), Some(bin.as_path()));
    // A running process proves the app too. Names compare without case.
    let st = detect_apps(
        &c,
        &env,
        |_| false,
        &HashSet::from(["tool.exe".to_string()]),
    );
    assert!(st[0].installed && st[0].running);
}

#[test]
fn wildcard_is_one_segment_and_names_match_exactly() {
    let c = parse(&base()).unwrap();
    let env = env();
    let m = Matcher::new(&c, &env, &apps(&c, &env, &["tool"]));
    let hit = |p: &str| m.classify(&env.resolve(p).unwrap()).map(|r| r.id.clone());
    assert_eq!(
        hit("{home}/tool/a/Cache/deep/file"),
        Some("tool.cache".into())
    );
    assert_eq!(hit("{home}/tool/a/b/Cache"), None);
    assert_eq!(hit("{home}/tool/a/Cache2"), None);
    assert_eq!(hit("{home}/tool/a"), None);
    // Windows paths do not care about case; Linux paths do.
    assert_eq!(hit("{home}/TOOL/a/cache").is_some(), cfg!(windows));
}

#[test]
fn cleanable_rule_outside_home_is_dropped() {
    let c = parse(&base().replace("{home}/tool/*/Cache", "{temp}/tool")).unwrap();
    let mut env = env();
    let tmp = if cfg!(windows) {
        r"D:\Temp"
    } else {
        "/var/tmp"
    };
    env.dirs.insert("temp".into(), tmp.into());
    let m = Matcher::new(&c, &env, &apps(&c, &env, &["tool"]));
    assert!(m.classify(&PathBuf::from(tmp).join("tool")).is_none());
}

#[test]
fn protected_rule_wins_and_root_inside_location_matches() {
    let c = Catalog::builtin().unwrap();
    let env = env();
    let m = Matcher::new(&c, &env, &[]);
    let sys = if cfg!(windows) { "{windows}" } else { "/usr" };
    let p = env.resolve(sys).unwrap();
    assert_eq!(m.classify(&p).unwrap().kind, Kind::Protected);
    // A scan root below a protected location is protected as a whole.
    let root = p.join("a").join("b");
    match m.step(&m.start(), &root.to_string_lossy()) {
        Step::Match { rule, .. } => assert_eq!(m.rules[rule].kind, Kind::Protected),
        _ => panic!("no match for a root inside a protected location"),
    }
}

#[cfg(windows)]
#[test]
fn verbatim_prefix_is_the_same_drive() {
    let c = Catalog::builtin().unwrap();
    let env = env();
    let m = Matcher::new(&c, &env, &[]);
    let rule = m.classify(Path::new(r"\\?\C:\Windows\System32")).unwrap();
    assert_eq!(rule.id, "win.system.os");
}
