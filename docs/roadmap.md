# Roadmap

This list holds the improvements for the next version. All of them go on the branch `feat/deeper-clean`. The order is the priority.

Status: **Done** = in the code with tests or a visual check. **Part** = some of it works. **Open** = not started.

## P0
| Improvement | Status | Notes |
|---|---|---|
| Quarantine: atomic, recoverable, with integrity | Done | Rules 16 to 20 of the [security model](security/model.md). |
| Tests of destructive operations | Done | One test stops the process in the middle of a cleanup and checks that no file is lost. |
| Protection against links and changes after the check | Done | A file with a hard link in another place does not count as free space. |
| Fewer privileges | Done | Administrator rights only on request. |
| Audit: who, when, rule, result | Part | The history has them for each operation. The list of files is only in the manifest until the deletion. |
| Design tokens, light and dark themes, badges | Done | Text contrast is 4.5:1 or more. |
| Home view | Done | |
| Review and safe cleanup flow | Done | |

## P1
| Improvement | Status | Notes |
|---|---|---|
| Menu by task | Done | |
| Explore by category, filters, sort, search | Done | Filters: name, extension, type, size and date, in the open folder. There are no bulk actions on files, because Aegis has no generic delete (rule 1 of the [security model](security/model.md)). |
| Loading, error and empty states | Done | A message tells the end of a scan, a cleanup or a deletion when another view is open. |
| Scan phases and progress | Part | Pause and resume work. A cancelled scan shows partial results only at the end. |
| Memory of the scanner | Done | From about 152 to about 70 bytes for each entry. The MFT scan is not measured. |
| Incremental scan | Part | NTFS: Aegis reads the USN journal. It works until Aegis closes: the first scan is always complete. Other systems always do a complete scan. |
| Recoverable space | Done | Aegis checks the hard links of the findings of 50 MiB or more. |
| Typed errors and states | Done | The UI translates the code of each error. |
| Contracts between crates | Done | See [crates.md](architecture/crates.md). |
| Dependency audit in the CI | Part | The workflow `audit.yml` exists. It did not run yet. |

## P2
| Improvement | Status | Notes |
|---|---|---|
| History: filter, search, details | Done | |
| Quarantine: restore and delete many | Done | |
| Accessibility | Part | Keyboard, labels, contrast and reduced motion. The arrow keys move in the treemap, and each box has a spoken label. A check with a real screen reader is open. |
| Installed applications: version, size, data, uninstall | Part | Windows only. The user can start the uninstaller and move the data to quarantine. Linux is open. |
| Data of removed applications | Part | Windows only. The general detection is careful: it misses folders when it is not sure. |
| Search by date and location | Done | See the filters of P1. |
| Duplicates in steps: size, partial hash, full hash | Done | |
| Similar files (not equal) | Open | A future improvement. It needs an image decoder. |
| Growth analysis | Done | Trends shows the folders and the large files that changed in a period. |

## P3
| Improvement | Status | Notes |
|---|---|---|
| Cleanup profiles: careful, balanced, advanced | Done | A profile changes only the selection. |
| Schedule: scans and safe cleanups | Part | On Windows it also runs when Aegis is closed. On Linux it runs only while Aegis is open. |
| Cleanup of one project | Done | One Git repository is one project. |
| Shortcuts and transitions | Done | `F1` shows the shortcuts. |
