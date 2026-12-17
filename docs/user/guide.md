# Aegis user guide

Aegis finds the files that use your disk space. It cleans only locations that its rules know are safe.

## Install
On Windows, Aegis always runs as administrator. Windows asks you to confirm each time Aegis starts. Aegis needs this right to clean the system folders.

- **Windows:** run `Aegis_<version>_x64-setup.exe`. The installer works for the current user. It does not need administrator rights.
- **Windows portable:** unzip `Aegis_<version>_portable_x64.zip`. Run `aegis-desktop.exe`.
- **Linux:** use the AppImage, the `.deb` package or the `.rpm` package.

## Uninstall
Remove Aegis with the system tool. The uninstaller does not delete your data. To delete the data, remove the data folder (see "Your data").

## Scan
1. Open **Dashboard**. Select **Scan** on a volume, or open **Scan** and select **Choose folder**.
2. Wait for the scan to end. A scan of a whole NTFS volume reads the master file table and takes seconds. A scan of a folder walks the folders. You can cancel it. A cancelled scan shows partial results.
3. Use the **Map**, **Files** and **Types** tabs to see what uses the space.

## Recommendations
**Recommendations** lists the locations that rules identified, with the reason and the evidence. Each item has a safety class:

| Class | Meaning |
|-------|---------|
| Safe | The application creates the data again. |
| Conditional | Safe only when a condition is true, for example the application is closed. |
| Review | Aegis shows it. Aegis does not clean it. |
| Protected | Part of the system or of a program. Aegis never cleans it. |

## Clean
1. Select items in **Recommendations**. Select **Preview**.
2. Read the plan. Aegis shows what each operation removes and why it denies an operation.
3. Confirm. The default method is **quarantine**: Aegis moves the files to a folder and you can restore them.

A direct deletion or a tool command cannot be undone. Aegis asks for an explicit confirmation first.

## History and quarantine
**History** lists every cleanup operation, also the denied ones. Select **Restore** to put the files back. Select **Delete** to remove them for good. Aegis deletes quarantined files after the retention time (7, 30 or 90 days, set in **Settings**).

## Tools
**Tools** shows the recycle bin, the Docker build cache and duplicate files. Aegis never deletes duplicates. You keep one copy and remove the others yourself.

## Projects, downloads and old files
**Recommendations** also lists items in your own folders. Aegis finds them in the scan. It shows how long nobody changed each item.

- **Build and dependency folders** of projects, for example `target`, `node_modules`, `.venv`, `dist`. Aegis lists a folder only when the project file is next to it, for example `Cargo.toml` or `package.json`. The project tools create these folders again.
- **Old downloads.** Items in your Downloads folder that nobody changed for 60 days.
- **Large old files.** Files of 100 MB or more that nobody changed for 180 days. Aegis never selects them for you. Review each one.

Hidden folders, `AppData` and cloud folders (OneDrive, Dropbox, Google Drive) stay out. Select the items, then review the plan. Quarantine moves the whole item and you can restore it. Delete for good works only for build and dependency folders.

## Deep clean (Windows)
**Tools** has a deep clean for six Windows system folders: system temporary files, the Windows Update download cache, the Delivery Optimization cache, error reports, component logs and crash dumps. Windows creates this data again when it needs it.

1. On Linux, run Aegis with `sudo`. On Windows, Aegis already runs as administrator.
2. Select **Clean** for a folder. Aegis deletes the contents of the folder.

A deep clean cannot be undone. Files in use stay and Aegis reports them. History shows every deep clean.

## Insights
Each complete scan saves a snapshot. **Insights** shows:
- the size of the scan over time;
- a comparison of two snapshots;
- the history of one folder;
- alerts for folder growth, low free space and a volume that fills up.

### Scheduled cleanup
Scheduled cleanup runs only while Aegis is open. It scans the last scanned location and moves the files of the rules that you enabled to quarantine. It never deletes. It never enables a rule by itself. You can enable only rules that are safe and low risk.

## Updates
Aegis checks for updates when it starts and every 4 hours. It downloads and installs an update by itself, and then restarts. It does not update while a scan or a cleanup runs. Select the channel (Stable, Beta or Alpha) in **Settings**. Select the theme (System, Light or Dark) there too.

## Your data
| Item | Location |
|------|----------|
| Database (`aegis.db`) | The user data folder of Aegis |
| Log file (`logs/aegis.log`) | The user data folder of Aegis |
| Quarantine | `Aegis\Quarantine` in the local application data folder |

Select **Open the log file** in **Settings** to see the log. Attach it to a bug report.
