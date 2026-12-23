<div align="center">

# Aegis

**Find what fills your disk. Clean it safely.**

A fast, local-first storage analyzer and cleaner for Windows and Linux.<br>
It scans a whole disk in seconds, explains every recommendation, and moves files to quarantine so you can always undo.

[![CI](https://github.com/iamjuaness/aegis/actions/workflows/ci.yml/badge.svg)](https://github.com/iamjuaness/aegis/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/iamjuaness/aegis?include_prereleases)](https://github.com/iamjuaness/aegis/releases)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
![Platforms](https://img.shields.io/badge/platform-Windows%20%7C%20Linux-informational)
![Rust](https://img.shields.io/badge/Rust-Tauri%202-orange)

<img src="docs/images/demo.gif" alt="Aegis demo: scan a disk, read the recommendations, review the plan, clean to quarantine" width="900">

<sub>The recording uses simulated data. The screens and the flow are the real application.</sub>

</div>

## Why Aegis

Most cleaners guess. Aegis does not delete anything that a rule does not explain.

- **Fast.** A scan of a whole NTFS volume reads the master file table (MFT). `C:\` with 3.5 million entries takes **8 seconds**. A folder-by-folder walk of the same disk takes 38 seconds.
- **Explained.** Each recommendation shows the reason, the evidence (the rule, the installed application, the idle time) and the exact path.
- **Reversible.** The default method is **quarantine**. Aegis moves the item to its own folder. You restore it from **Quarantine**, or delete it later.
- **Local.** No account, no cloud, no telemetry. Your data stays on your computer in a SQLite database.
- **Deep.** Aegis also finds what a catalog cannot list: a 25 GB `target` folder, forgotten `node_modules`, old installers in Downloads, large files that nobody opened for a year.

## What it does

| | |
|---|---|
| **Scan** | Treemap, folder tree, file list and file types. Search, filters and sorting. A scan never follows links or junctions. |
| **Cleanup** | 81 rules for browsers, chat and music apps, editors, package managers, Steam, Docker, and Windows and Linux system caches. Each item has a safety class: Safe, Conditional, Review or Protected. |
| **Project cleanup** | Build and dependency folders next to a project file (`target`, `node_modules`, `.venv`, `dist`, `bin/obj`, `.gradle` and more), with the days since the last change. Group the list by project to clean one project. |
| **Downloads and old files** | Items in Downloads that nobody changed for 60 days. Large files (100 MB or more) idle for 180 days. The old files are never selected for you. |
| **Application caches (Windows)** | Web caches, crash reports and update installers of any Chromium, Electron or WebView2 application in `AppData`. Aegis checks the contents of the folder, not only its name. |
| **Applications (Windows)** | The installed programs with their version, size and data folders. Start the uninstaller of a program, or remove its data. Aegis also finds possible data of removed programs. |
| **Deep clean (Windows)** | Windows Update cache, Delivery Optimization cache, system temp, error reports, logs and crash dumps. A fixed list of 13 locations. DISM, the tool of Windows, removes the replaced components of WinSxS. |
| **Quarantine and history** | Restore or delete each quarantine. The history shows who started each operation, the rule, the result and the errors. |
| **Tools** | Empty the Recycle Bin. Prune the Docker build cache. Find duplicate files (read-only). |
| **Cleanup profiles** | Careful, Balanced or Advanced. A profile changes only what Aegis selects for you, never the checks. |
| **Trends** | Every full scan saves a snapshot. See which folders and large files grew in a period, follow a folder over time, get alerts for growth, low space and a volume that fills up. |
| **Schedule** | Optional. Scans, and runs only the Safe, low-risk rules that you enabled, always to quarantine. On Windows it can also run when Aegis is closed. |
| **Updates** | Automatic, with stable, beta and alpha channels. Updates are signed. |
| **Interface** | Dark and light themes. English and Spanish. |

<table>
<tr>
<td width="50%"><img src="docs/images/scan.png" alt="Treemap of a scanned disk"><br><sub>Where the space goes</sub></td>
<td width="50%"><img src="docs/images/recommendations.png" alt="Recommendations with the safety class and the size of each item"><br><sub>Recommendations with a reason for each item</sub></td>
</tr>
<tr>
<td><img src="docs/images/plan.png" alt="Cleanup plan"><br><sub>A plan that you read before anything changes</sub></td>
<td><img src="docs/images/insights.png" alt="Storage insights"><br><sub>Growth alerts and snapshots</sub></td>
</tr>
</table>

## Safety model

Aegis is built so that a mistake cannot become data loss.

1. **No generic delete.** A location is cleaned only when a catalog rule or a deep rule matches it. Anything else is denied.
2. **Two checks.** Aegis validates each operation when it makes the plan and again just before it runs. The second check compares the identity of the folder with the plan.
3. **A hard guard** that no rule can override. The target must be strictly below your home folder, outside the data of Aegis, and without `.` or `..` segments. Protected system locations are never cleaned.
4. **No links.** A path with a symbolic link, a junction or a reparse point is denied.
5. **Log first.** Aegis writes each operation to the database before it changes a file. It recovers or completes an interrupted operation at the next start.
6. **Folders stay open.** Aegis holds each folder open while it works in it. Another program cannot replace the folder with a link.
7. **Integrity.** A quarantine has a fingerprint. If its files changed, Aegis asks you before it restores them.
8. **Explicit confirmation** for anything that cannot be undone.

Read the full list in the [security model](docs/security/model.md).

## Install

Download the latest build from the [Releases](https://github.com/iamjuaness/aegis/releases) page.

| System | File |
|---|---|
| Windows | `Aegis_<version>_x64-setup.exe` (installer) or `Aegis_<version>_portable_x64.zip` |
| Linux | `.AppImage`, `.deb` or `.rpm` |

On Windows, Aegis runs as a normal user. Two functions need administrator rights: the fast scan of a whole NTFS volume (it reads the MFT) and the deep clean of the Windows system folders. **Storage** and **Tools** have a button that starts Aegis again as administrator.

## Speed

Measured on Windows 11, 8 cores, `C:\` with 3.0 million files and 0.55 million folders.

| Method | Time |
|---|---|
| Folder walk (8 workers) | 38 s |
| **MFT scan** | **8 s** |

The MFT scan needs administrator rights and an NTFS volume. When it cannot run, Aegis walks the folders and writes the reason in its log. The details are in the [development guide](docs/development/guide.md#scan-speed).

## Build from source

You need Rust (stable), Node.js 20 or later and pnpm. On Linux, you also need the [Tauri system packages](https://tauri.app/start/prerequisites/).

```
git clone https://github.com/iamjuaness/aegis.git
cd aegis/apps/desktop
pnpm install
pnpm tauri dev
```

Check the whole project:

```
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cd apps/desktop && pnpm exec tsc --noEmit
```

## Architecture

A Cargo workspace of small crates. The user interface is React and TypeScript in a Tauri 2 shell.

| Crate | Role |
|---|---|
| `aegis-scanner` | Read-only scan: folder walk and MFT reader |
| `aegis-analyzer` | In-memory tree, treemap, queries |
| `aegis-rules` | TOML rule catalog and matcher |
| `aegis-application` | Use cases: recommendations, deep findings, cleanup plans, insights, schedule |
| `aegis-cleaner` | Delete, quarantine and restore |
| `aegis-security` | Hard guard and the policy check |
| `aegis-providers` | Recycle Bin, Docker, duplicates, Windows system folders |
| `aegis-storage` | SQLite database and migrations |
| `aegis-platform`, `aegis-core` | System access and shared types |

To add a rule, add a block to a file in [`rules/`](rules). Every rule needs examples and counter-examples, and the tests check them.

## Documentation

- [User guide](docs/user/guide.md)
- [Development guide](docs/development/guide.md)
- [Security model](docs/security/model.md)
- [Releases](docs/development/releases.md)

## License

[MIT](LICENSE)
