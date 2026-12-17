//! Politica fail-closed (spec 4.3). Denegar siempre gana sobre autorizar.
use aegis_core::FileIdentity;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DenyReason {
    Protected,
    OutOfScope,
    Unknown,
    IdentityChanged,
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

#[cfg(test)]
mod tests {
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
