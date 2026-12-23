//! Runs the command of a tool (npm, pip, docker...) that cleans its own data.
//!
//! The program name comes from the built-in catalog, never from the UI. The program is
//! found on PATH, like a terminal finds it.
use serde::Serialize;
use std::{
    io::{self, Read},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

/// Characters of the tool output that the result keeps (the end of the output).
const OUTPUT_TAIL: usize = 2000;

/// File names that run `program` on this OS. On Windows, npm and yarn are `.cmd` files.
fn names(program: &str) -> Vec<String> {
    if cfg!(windows) {
        ["exe", "cmd", "bat", "com"]
            .iter()
            .map(|x| format!("{program}.{x}"))
            .collect()
    } else {
        vec![program.to_string()]
    }
}

#[cfg(unix)]
fn runnable(p: &Path) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(p).is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
}

#[cfg(windows)]
fn runnable(p: &Path) -> bool {
    p.is_file()
}

/// Full path of `program` on PATH. None when the tool is not on this machine.
pub fn find(program: &str) -> Option<PathBuf> {
    if program.is_empty() || program.contains(['/', '\\']) {
        return None;
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .filter(|d| d.is_absolute())
        .flat_map(|d| names(program).into_iter().map(move |n| d.join(n)))
        .find(|p| runnable(p))
}

#[derive(Debug, Clone, Serialize)]
pub struct Run {
    /// The command shown to the user, for example `npm cache clean --force`.
    pub command: String,
    pub success: bool,
    /// Exit code. None when the tool did not stop by itself (time out).
    pub code: Option<i32>,
    /// End of stdout and stderr.
    pub output: String,
}

fn tail(s: &str) -> String {
    let start = s.len().saturating_sub(OUTPUT_TAIL);
    let start = (start..=s.len())
        .find(|&i| s.is_char_boundary(i))
        .unwrap_or(s.len());
    s[start..].trim().to_string()
}

/// Runs `cmd` (program, then arguments) and waits up to `timeout`. A tool that does not stop
/// in time is stopped. Err when the tool is not on PATH or cannot start.
pub fn run(cmd: &[String], timeout: Duration) -> io::Result<Run> {
    let program = cmd
        .first()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "empty command"))?;
    let exe = find(program).ok_or_else(|| {
        io::Error::new(
            io::ErrorKind::NotFound,
            format!("{program} is not on this computer"),
        )
    })?;
    run_exe(&exe, cmd, timeout)
}

/// Like `run`, with the full path of the program. For a tool of Windows, so that PATH cannot
/// select another program.
pub fn run_exe(exe: &Path, cmd: &[String], timeout: Duration) -> io::Result<Run> {
    let mut c = Command::new(exe);
    c.args(cmd.iter().skip(1))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .env("NO_COLOR", "1");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: no console window opens over the app.
        c.creation_flags(0x0800_0000);
    }
    let mut child = c.spawn()?;
    // Read both pipes in threads: a full pipe would stop the tool.
    let mut readers = Vec::new();
    for pipe in [
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn Read + Send>),
    ]
    .into_iter()
    .flatten()
    {
        readers.push(std::thread::spawn(move || {
            let mut buf = Vec::new();
            let mut pipe = pipe;
            let _ = pipe.read_to_end(&mut buf);
            String::from_utf8_lossy(&buf).into_owned()
        }));
    }
    let start = Instant::now();
    let status = loop {
        if let Some(s) = child.try_wait()? {
            break Some(s);
        }
        if start.elapsed() > timeout {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let output: Vec<String> = readers
        .into_iter()
        .map(|r| r.join().unwrap_or_default())
        .collect();
    Ok(Run {
        command: cmd.join(" "),
        success: status.is_some_and(|s| s.success()),
        code: status.and_then(|s| s.code()),
        output: tail(&output.join("\n")),
    })
}
