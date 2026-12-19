# Security model

## Principle
Aegis fails closed. If a check cannot prove that an operation is safe, Aegis does not run it.

## Rules
1. Aegis cleans only locations that a catalog rule or a deep rule (rule 11) matches. There is no generic delete.
2. A rule has a safety class. Only Safe and Conditional rules can run.
3. A scan never follows symbolic links, junctions or reparse points.
4. Every operation is validated twice: when the plan is made and again just before it runs. The second check compares the identity of the folder (volume and file id) with the plan.
5. A hard guard denies a location that is not strictly below the home folder, that holds the data of Aegis, or that has `.` or `..` segments. No rule can override it.
6. The default method is quarantine, and every quarantine operation can be restored. A direct deletion or a tool command needs an explicit confirmation.
7. Every operation is written to the database before any file changes. Aegis recovers an interrupted operation at the next start.
8. A database row is never an authorization. Aegis validates again.
9. Scheduled cleanup uses only rules that the user enabled. The rules must be Safe and low risk. The method is always quarantine.
10. The deep clean uses a fixed list of six Windows system folders in the code. No path comes from the user, the catalog or a scan. Each folder must be a real folder, with no link in its path, below `C:\Windows` or `C:\ProgramData`. A clean needs administrator rights. On Windows, Aegis always runs as administrator.
11. Deep findings (project folders, old downloads, large old files) are not in the catalog. Aegis checks the facts again on disk before each operation: the folder name, the project file next to it, the parent folder and the time of the last change. A path that does not fit now is denied. The path must be below the home folder and outside hidden folders and `AppData`. A delete for good needs an explicit confirmation, like every delete.
12. Duplicate files are read-only. Aegis never deletes them.

## Updates
Update packages are signed. The public key is in `tauri.conf.json`. The private key is not in the repository. Aegis installs an update only when the signature is valid.

## Report a problem
Open an issue. Do not include private paths. Attach the log file from **Settings**.
