//! Docker provider: the build cache of Docker, cleaned only by the Docker CLI. Aegis never
//! touches the data folders or the virtual disk of Docker.
use crate::tool::{self, Run};
use std::time::Duration;

pub const DF: &[&str] = &["docker", "system", "df", "--format", "{{json .}}"];
pub const PRUNE: &[&str] = &["docker", "builder", "prune", "--force"];

fn cmd(c: &[&str]) -> Vec<String> {
    c.iter().map(|s| s.to_string()).collect()
}

/// Bytes of a Docker size text: `1.5GB`, `734.2MB (100%)`, `0B`. Docker uses units of 1000.
pub fn parse_size(text: &str) -> Option<u64> {
    let t = text.split_whitespace().next()?;
    let at = t.find(|c: char| c.is_ascii_alphabetic())?;
    let (num, unit) = t.split_at(at);
    let n: f64 = num.parse().ok()?;
    let mult = match unit.to_ascii_lowercase().as_str() {
        "b" => 1e0,
        "kb" => 1e3,
        "mb" => 1e6,
        "gb" => 1e9,
        "tb" => 1e12,
        _ => return None,
    };
    Some((n * mult).round() as u64)
}

/// Reclaimable bytes of the build cache in the output of `docker system df`.
pub fn parse_df(output: &str) -> Option<u64> {
    output
        .lines()
        .filter_map(|l| serde_json::from_str::<serde_json::Value>(l.trim()).ok())
        .find(|v| v["Type"] == "Build Cache")
        .and_then(|v| parse_size(v["Reclaimable"].as_str()?))
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct DockerStatus {
    /// The Docker CLI is on PATH.
    pub installed: bool,
    /// Reclaimable bytes of the build cache. None when Docker does not answer (stopped).
    pub build_cache: Option<u64>,
    /// Message of Docker when it does not answer.
    pub error: Option<String>,
}

pub fn status() -> DockerStatus {
    if tool::find("docker").is_none() {
        return DockerStatus {
            installed: false,
            build_cache: None,
            error: None,
        };
    }
    match tool::run(&cmd(DF), Duration::from_secs(30)) {
        Ok(r) if r.success => DockerStatus {
            installed: true,
            build_cache: Some(parse_df(&r.output).unwrap_or(0)),
            error: None,
        },
        Ok(r) => DockerStatus {
            installed: true,
            build_cache: None,
            error: Some(r.output),
        },
        Err(e) => DockerStatus {
            installed: true,
            build_cache: None,
            error: Some(e.to_string()),
        },
    }
}

/// Removes the build cache with `docker builder prune --force`. Images, containers and
/// volumes stay.
pub fn prune() -> std::io::Result<Run> {
    tool::run(&cmd(PRUNE), Duration::from_secs(600))
}
