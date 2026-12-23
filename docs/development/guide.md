# Development guide

## Prepare
- Install Rust (the version in `rust-toolchain.toml`), Node.js 22 and pnpm 10.
- Linux: install `libwebkit2gtk-4.1-dev`, `libappindicator3-dev`, `librsvg2-dev` and `patchelf`.

```
cd apps/desktop && pnpm install --frozen-lockfile
pnpm tauri dev
```
On Windows, Aegis runs as a normal user. To test the MFT scan or the deep clean, start `pnpm tauri dev` from a terminal that runs as administrator.

## Structure
The contracts between the crates are in [crates.md](../architecture/crates.md).

| Crate | Task |
|-------|------|
| `aegis-core` | Shared types: safety classes, identities, errors. |
| `aegis-security` | The deny rules. No other crate decides if a path is safe to remove. |
| `aegis-platform` | Windows and Linux calls behind the `Platform` trait. |
| `aegis-scanner` | Parallel scan. It does not follow links. |
| `aegis-analyzer` | The tree of a scan, queries and treemap data. |
| `aegis-rules` | The versioned rule catalog (TOML in `rules/`). |
| `aegis-cleaner` | Quarantine, restore and deletion. |
| `aegis-providers` | Trash, Docker, duplicates, installed programs and the task of Windows. |
| `aegis-storage` | SQLite and migrations. |
| `aegis-application` | The use cases that join the crates. |
| `apps/desktop` | Tauri 2 shell and React UI. |

## Rules
The catalog is data, not code. Add a rule in `rules/`, with `examples` and `counter_examples`. The tests check that the rule matches the examples and does not match the counter examples. Increase the `version` of a rule when you change what it matches.

## Database
Add a migration as a new file in `crates/aegis-storage/migrations/`. Add it to `MIGRATIONS`. Never edit a migration that was released. Aegis applies the missing migrations when it opens the database.

## Test
```
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cd apps/desktop && pnpm build
```
CI runs the same commands on Windows and Linux. Security tests are in `aegis-security` and `aegis-application` (`cleanup`). A change to a deny rule needs a test.

## Scan speed
Measure with the release build:
```
cargo run --release -p aegis-scanner --example bench -- C:\Windows 8
cargo run --release -p aegis-application --example bench_tree -- C:\Windows
```
Findings on Windows 11, 8 cores, `C:\Windows` (797k entries):
- A scan takes 11 to 15 seconds. One worker takes 43 seconds. Four workers take 16 seconds. More than eight workers do not help.
- 87% of the CPU time is kernel time (directory opens and file system filters). Code in Aegis is not the limit.
- Filling the analyzer tree adds less than 1 second.
- One message and one lock for each directory, instead of for each entry, gave no measurable gain. It was not kept.
- The walk is not fast enough for a whole disk: 38 seconds for `C:\` (3.5 million entries).

### MFT scan (Windows)
A scan of a whole NTFS volume reads the master file table (MFT) in blocks of 8 MB. It does not open the folders. `C:\` takes 8 seconds on the same computer. It needs administrator rights. When it cannot run, the scan walks the folders. `ScanSummary.note` tells why, and the log shows it.
- On this computer a read of the volume `\\.\C:` fails with error 50 (not supported). The scan then reads the disk (`\\.\PhysicalDriveN`) at the offset of the volume. This works only for a volume on one disk.
- The call `FSCTL_GET_NTFS_FILE_RECORD` works, but it takes 95 seconds for `C:\`. Do not use it.
- The result has the same files, folders and sizes as the walk for a folder that nobody changes (checked for the development and Downloads folders). It also lists the system files of NTFS (`$MFT` and others), so the total is a little larger.
- Run `cargo run --release -p aegis-scanner --example bench -- C:\ 8 walk` to force the walk. Without `walk` the example uses the MFT when the terminal runs as administrator.
- A scan of a folder (not a whole volume) still walks the folders.

### Memory and second scan
Measured on Windows 11 without administrator rights, with the release build:
```
cargo run --release -p aegis-application --example scan_bench -- C:\Users
cargo run --release -p aegis-analyzer --example refresh_bench -- C:\Users
```
- The tree needs about 70 bytes for each entry (2.2 million entries, peak 149 MB). Before, it needed about 152 bytes (3.2 million entries of `C:\`, peak 486 MB).
- The first scan of `C:\Users` took 32 seconds. 4 seconds of them are the check of the hard links.
- The second scan took 0.14 seconds. Six folders had changed.
- The check found that 1.2 GB of 34.7 GB would stay on the disk after a cleanup.

A second scan reads the NTFS change journal (USN). It is complete when the journal is new or does not hold all the changes, or when more than 50,000 folders changed. The log then tells why.

## Installed programs
This command lists the programs of the computer, their data and the possible data of removed programs. It only reads.
```
cargo run --release -p aegis-application --example apps_list -- C:\Users\<name>\AppData
```
Run it after each change to the match of names in `aegis-providers/src/apps.rs`. A folder of an installed program in the last list is an error. Add a test for it.

## Runs without a window
`aegis-desktop --scheduled` does one scheduled run and closes. It does nothing when no run is due or when Aegis is open. It uses the real data of the user, so do not start it only to test. The test `a_run_without_rules_only_scans` covers the run.

`apps/desktop/src-tauri/installer.nsh` removes the task of Windows when the user uninstalls Aegis. Use the same task name in it and in `aegis-providers/src/task.rs`.

## Dependency audit
The workflow `audit.yml` runs `cargo audit` and `pnpm audit` each Monday, and for a pull request that changes a lock file.

## README demo
`apps/desktop/demo.html` runs the real interface with a fake backend (`apps/desktop/demo/mock.ts`). The data is an example. It does not ship in the application.
1. Run `pnpm dev` in `apps/desktop`.
2. Open `http://localhost:1420/demo.html?step=recs`. The steps are `dashboard`, `scanning`, `scanned`, `recs`, `plan`, `done`, `tools`, `insights` and `apps`. Add `&theme=light` for the light theme.
3. Save a 1280x800 screenshot of each step, for example with `chrome --headless=new --window-size=1280,800 --virtual-time-budget=9000 --screenshot=recs.png <url>`.
4. Run `python scripts/make-demo-gif.py <folder with the screenshots>`. It writes `docs/images`.

## Language
Write code comments, commit messages and documents in ASD-STE100 English. The UI has English as the base language. Add every new text to both languages in `apps/desktop/src/i18n.ts`.

## Release
See [releases.md](releases.md).
