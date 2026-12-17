//! Politica fail-closed (spec 4.3). Denegar siempre gana sobre autorizar.
use aegis_core::FileIdentity;
use serde::Serialize;
use std::path::{Component, Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DenyReason {
    Protected,
    OutOfScope,
    Unknown,
    IdentityChanged,
    /// The path is a link, goes through a link, or is not in its canonical form.
    LinkInPath,
    /// The location now matches another rule or another rule version.
    RuleChanged,
    /// The rule does not allow a cleanup (review, protected or forbidden).
    NotCleanable,
    /// The rule does not allow this cleanup method.
    MethodNotAllowed,
    /// The rule needs the application to be closed.
    AppRunning,
    /// Quarantine needs the same volume: a move between volumes is not atomic.
    CrossVolume,
    /// The location does not exist now.
    Missing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Decision {
    Allow,
    Deny(DenyReason),
}

pub struct Candidate<'a> {
    pub path: &'a Path,
    pub identity_at_scan: FileIdentity,
    pub identity_now: FileIdentity,
}

/// `scope`: raices elegidas por el usuario. `protected`: ubicaciones inmutables.
/// `authorized`: raices que una regla de limpieza autoriza explicitamente.
pub struct Policy {
    pub scope: Vec<PathBuf>,
    pub protected: Vec<PathBuf>,
    pub authorized: Vec<PathBuf>,
}

impl Policy {
    // shortcut: comparacion por componentes, sensible a mayusculas y sin resolver symlinks;
    // la capa de runtime (handles/openat) debe canonicalizar antes de llamar (Etapa 1).
    pub fn evaluate(&self, c: &Candidate) -> Decision {
        let under = |roots: &[PathBuf]| roots.iter().any(|r| c.path.starts_with(r));
        if under(&self.protected) {
            return Decision::Deny(DenyReason::Protected);
        }
        if !under(&self.scope) {
            return Decision::Deny(DenyReason::OutOfScope);
        }
        if !under(&self.authorized) {
            return Decision::Deny(DenyReason::Unknown);
        }
        if c.identity_at_scan != c.identity_now {
            return Decision::Deny(DenyReason::IdentityChanged);
        }
        Decision::Allow
    }
}

/// Fixed guard that no rule can change. The target must be strictly below `home`, must not
/// hold one of the `keep` folders (the data of Aegis, its quarantine) and must not have `.`
/// or `..` segments. A Windows path with the `\\?\` prefix compares as the same path without
/// it, because canonical paths have the prefix and scanned paths can be without it.
pub fn hard_guard(target: &Path, home: &Path, keep: &[PathBuf]) -> Option<DenyReason> {
    if target
        .components()
        .any(|c| matches!(c, Component::CurDir | Component::ParentDir))
    {
        return Some(DenyReason::LinkInPath);
    }
    let (target, home) = (plain(target), plain(home));
    if !target.starts_with(&home) || target == home {
        return Some(DenyReason::OutOfScope);
    }
    if keep
        .iter()
        .map(|k| plain(k))
        .any(|k| k.starts_with(&target) || target.starts_with(&k))
    {
        return Some(DenyReason::Protected);
    }
    None
}

/// The path without the Windows verbatim prefix: `\\?\C:\x` becomes `C:\x`.
pub fn plain(p: &Path) -> PathBuf {
    let mut c = p.components();
    if let Some(Component::Prefix(px)) = c.next() {
        if let std::path::Prefix::VerbatimDisk(d) = px.kind() {
            let mut out = PathBuf::from(format!("{}:", d as char));
            out.extend(c);
            return out;
        }
    }
    p.to_path_buf()
}

#[cfg(test)]
mod tests {
    #[cfg(windows)]
    #[test]
    fn hard_guard_ignores_the_verbatim_prefix() {
        use super::*;
        let home = Path::new(r"\\?\C:\Users\u");
        let keep = [PathBuf::from(r"\\?\C:\Users\u\AppData\Local\Aegis")];
        let guard = |t: &str| hard_guard(Path::new(t), home, &keep);
        assert_eq!(guard(r"C:\Users\u\cache"), None);
        assert_eq!(
            guard(r"C:\Users\u\AppData\Local\Aegis\Quarantine"),
            Some(DenyReason::Protected)
        );
        assert_eq!(guard(r"C:\Users\v\cache"), Some(DenyReason::OutOfScope));
        assert_eq!(guard(r"C:\Users\u"), Some(DenyReason::OutOfScope));
    }

    use super::*;

    const ID: FileIdentity = FileIdentity {
        volume: 1,
        file_id: 1,
    };

    fn policy() -> Policy {
        Policy {
            scope: vec!["/home/u".into()],
            protected: vec!["/home/u/.ssh".into()],
            authorized: vec!["/home/u/.cache".into()],
        }
    }

    fn eval(path: &str, now: FileIdentity) -> Decision {
        policy().evaluate(&Candidate {
            path: Path::new(path),
            identity_at_scan: ID,
            identity_now: now,
        })
    }

    #[test]
    fn authorized_candidate_allowed() {
        assert_eq!(eval("/home/u/.cache/app/x", ID), Decision::Allow);
    }
    #[test]
    fn outside_scope_denied() {
        assert_eq!(
            eval("/etc/passwd", ID),
            Decision::Deny(DenyReason::OutOfScope)
        );
    }
    #[test]
    fn protected_denied() {
        assert_eq!(
            eval("/home/u/.ssh/id_rsa", ID),
            Decision::Deny(DenyReason::Protected)
        );
    }
    #[test]
    fn unknown_file_denied() {
        assert_eq!(
            eval("/home/u/docs/tesis.docx", ID),
            Decision::Deny(DenyReason::Unknown)
        );
    }
    #[test]
    fn changed_identity_denied() {
        let other = FileIdentity {
            volume: 1,
            file_id: 2,
        };
        assert_eq!(
            eval("/home/u/.cache/app/x", other),
            Decision::Deny(DenyReason::IdentityChanged)
        );
    }
    #[test]
    fn hard_guard_rejects_outside_home_and_aegis_data() {
        let home = Path::new("/home/u");
        let keep = vec![PathBuf::from("/home/u/.local/share/Aegis")];
        let g = |p: &str| hard_guard(Path::new(p), home, &keep);
        assert_eq!(g("/home/u/.cache/x"), None);
        assert_eq!(g("/home/u"), Some(DenyReason::OutOfScope));
        assert_eq!(g("/etc"), Some(DenyReason::OutOfScope));
        assert_eq!(g("/home/u2/.cache"), Some(DenyReason::OutOfScope));
        assert_eq!(g("/home/u/.local"), Some(DenyReason::Protected));
        assert_eq!(
            g("/home/u/.local/share/Aegis/q"),
            Some(DenyReason::Protected)
        );
        assert_eq!(g("/home/u/.cache/../.ssh"), Some(DenyReason::LinkInPath));
    }

    #[test]
    fn protected_beats_authorized() {
        let mut p = policy();
        p.authorized.push("/home/u/.ssh".into());
        let c = Candidate {
            path: Path::new("/home/u/.ssh/k"),
            identity_at_scan: ID,
            identity_now: ID,
        };
        assert_eq!(p.evaluate(&c), Decision::Deny(DenyReason::Protected));
    }
}
