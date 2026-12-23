# Aegis user guide

Aegis finds the files that use your disk space. It cleans only locations that its rules know are safe.

## Install
On Windows, Aegis runs as a normal user. Two functions need administrator rights: the fast scan of a whole NTFS volume (it reads the MFT) and the deep clean of the Windows system folders. **Storage** and **Tools** have a button that starts Aegis again as administrator.

- **Windows:** run `Aegis_<version>_x64-setup.exe`. The installer works for the current user. It does not need administrator rights.
- **Windows portable:** unzip `Aegis_<version>_portable_x64.zip`. Run `aegis-desktop.exe`.
- **Linux:** use the AppImage, the `.deb` package or the `.rpm` package.

## Uninstall
Remove Aegis with the system tool. The uninstaller does not delete your data. To delete the data, remove the data folder (see "Your data").

## The views
The menu follows the order of the work. Press `Ctrl+1` to `Ctrl+9` to open a view. Press `F1` to see all the shortcuts.

| View | Use |
|------|-----|
| Home | See the free space, what fills the disk and the best opportunities. |
| Storage | Scan a volume or a folder and explore it. |
| Applications | See the installed programs, uninstall them and remove their data (Windows). |
| Cleanup | Select items, review the plan and clean. |
| Quarantine | Restore files, or delete them for good. |
| History | See each operation, also the rejected ones. |
| Trends | Compare scans, set alerts and the schedule. |
| Tools | Recycle bin, Docker, duplicates and the deep clean. |
| Settings | Language, theme, updates and retention time. |

## Storage
1. Open **Home** and select **Scan**. Or open **Storage** and select **Select folder**.
2. Wait for the scan to end. With administrator rights, a scan of a whole NTFS volume reads the master file table and takes seconds. Without them, Aegis walks the folders. A scan of a folder walks the folders. You can pause it or cancel it. A cancelled scan shows partial results.
   - On NTFS, a second scan of the same location reads only the folders that changed. Select **Complete scan** to read everything again. The first scan after Aegis starts is always complete.
3. Use the folder tree, the **Treemap**, **Files** and **Types** tabs to see what uses the space. The bar under the map shows the selected item.
4. Select **Review the cleanup** to go to the cleanup list.

With the keyboard, press `Tab` to go to the map. The arrow keys move between the boxes. `Enter` opens a folder and `Backspace` goes back.

## Applications (Windows)
**Applications** lists the installed programs with their version, publisher and size. After a scan of your user folder or of the whole drive, it also shows the folders in `AppData` that hold the data of each program. Aegis finds these folders by their name, thus the list can miss some of them.

### Uninstall a program
**CAUTION: Aegis cannot undo this. Other programs can need a runtime or a driver.**

1. Open the program in the list and select **Uninstall**. Then confirm.
2. Continue in the window of the uninstaller. For a program of the Microsoft Store, there is no window: Windows removes the program and its data at once.
3. Go back to Aegis. If the program left data, it is first in the list with its folders.

Some programs do not have the button, because Aegis did not find a safe uninstaller. Select **Open the list of Windows** for them.

### Remove the data of a program
**CAUTION: the folder can hold your settings, your accounts and your files.**

1. Close the program.
2. Select one or many folders.
3. If you are not sure, select **Move to quarantine**. You can restore the folder until its retention time ends.
4. If you are sure, select **Delete**. Read the confirmation and accept it. You cannot restore the folder after this.

A folder without the button holds a program, or many programs use it. For a program of the Microsoft Store, uninstall it to remove its data.

### Data of removed programs
**CAUTION: a folder in this list can still have settings that you want. Open it before you clean it.**

Some programs leave their data when you uninstall them. Aegis lists a folder when no program on the computer has its name and nobody changed it for 90 days. The folders are in **Cleanup**, with the class Review. Aegis never selects them for you.

You can also clean them in **Applications**, one or many at the same time. Select **Delete** to delete a folder for good after one confirmation. Select **Move to quarantine** if you are not sure.

## Cleanup
Aegis builds the cleanup list from the last scan. Select an item to read the reason and the evidence. Select **Show in map** to see it in the map. Select **Show in folder** to open it in the file manager.

Each item has a safety class:

| Class | Meaning |
|-------|---------|
| Safe | The application creates the data again. |
| Conditional | Safe only when a condition is true, for example the application is closed. |
| Review | Aegis does not select it. Open the folder and check it yourself. Then select its box to clean it. |
| Protected | Part of the system or of a program. Aegis never cleans it. |

### Profiles
A profile changes what Aegis selects for you. You can change the selection after that. No profile selects an item of the class Review.

| Profile | Aegis selects |
|---------|---------------|
| Careful | Safe items of 50 MB or more. |
| Balanced | Safe and Conditional items of 50 MB or more. This is the default. |
| Advanced | All the Safe and Conditional items. |

### Clean one project
1. Select **By project** in the list of groups. Each Git repository is one project. Without Git, the folder with the project file is the project.
2. Open a project to see its build folders and dependencies.
3. Select **Select only this project**. Then review the plan.

Your code stays. Build or install the project again before you use it.

### Clean
1. Select the items. Select **Review the cleanup plan**.
2. Read the plan. It shows the space, what goes to quarantine, what Aegis deletes for good, and why it denies an operation. The space does not include files that also have a name (a hard link) in another folder, because they stay on the disk.
3. Confirm. The default method is **quarantine**: Aegis moves the files to a folder and you can restore them.
4. To free the space at once, select **Delete for good** on the result. Or use **Quarantine**. Files in quarantine still use the space of the disk.

If you select **Delete for good**, some items can still go only to quarantine. Aegis moves them there and deletes the rest. The plan shows what happens to each item.

A direct deletion or a tool command cannot be undone. Aegis asks for an explicit confirmation first.

## Quarantine
**Quarantine** lists the files that Aegis can give back. Select **Restore** to put them back. Select **Delete** to remove them for good. Select several rows to do this for all of them.

- Aegis shows the progress of a deletion. If Aegis closes before the end, it continues the deletion at the next start.
- Windows can block a file, for example a connection file of Docker. The quarantine then stays with **Deletion pending** and shows only what is left. Restart Windows and open Aegis again.
- If another program changed the files in quarantine, Aegis asks you before it restores them.
- A restore never replaces a file that exists. That file stays in quarantine.
- Aegis deletes quarantined files after the retention time (7, 30 or 90 days, set in **Settings**).

## History
**History** lists each cleanup operation, also the rejected ones. Filter by status, or search by path or rule. Open an operation to see who started it, its rule, its method and its errors.

## Tools
**Tools** shows the recycle bin, the Docker build cache and duplicate files. Aegis never deletes duplicates. You keep one copy and remove the others yourself.

## Projects, downloads and old files
The cleanup list also shows items in your own folders. Aegis finds them in the scan. It shows how long nobody changed each item.

- **Build and dependency folders** of projects, for example `target`, `node_modules`, `.venv`, `dist`. Aegis lists a folder only when the project file is next to it, for example `Cargo.toml` or `package.json`. The project tools create these folders again.
- **Old downloads.** Items in your Downloads folder that nobody changed for 60 days.
- **Large old files.** Files of 100 MB or more that nobody changed for 180 days. Aegis never selects them for you. Review each one.

Hidden folders and cloud folders (OneDrive, Dropbox, Google Drive) stay out. In `AppData`, Aegis lists only application caches. Select the items, then review the plan. Quarantine moves the whole item and you can restore it. Delete for good needs an explicit confirmation.

## Application caches (Windows)
Many applications use Chromium, Electron or WebView2 and keep the same types of cache in `AppData`. Aegis finds the caches of 10 MB or more, for each application:

- web, script and graphics caches;
- crash reports and logs;
- update installers that the application already downloaded.

Close the application first. Aegis denies the operation when the application holds its cache open. Settings, accounts and documents are not in these folders. Offline data of web pages needs a review, because a page can keep its own data there.

## Deep clean (Windows)
**CAUTION: after a clean of the replaced Windows components, you cannot uninstall the updates that a newer one replaced. Do not turn off the computer during this clean.**

**Tools** has a deep clean for Windows data: temporary files, the Windows Update download cache, the Delivery Optimization cache, error reports, logs and crash dumps. Windows creates this data again when it needs it. Memory dumps are only for the analysis of a past failure.

**Replaced Windows components** starts DISM, the tool of Windows. It can take many minutes. Aegis shows the free space that it gained.

1. On Linux, run Aegis with `sudo`. On Windows, select **Restart as administrator**.
2. Select **Clean** for a folder. Aegis deletes the contents of the folder.

A deep clean cannot be undone. Files in use stay and Aegis reports them. History shows every deep clean.

## Trends
Each complete scan saves a snapshot. **Trends** shows:
- the size of the scan over time;
- what grew and what got smaller in a period, or between two snapshots, with the large files;
- the history of one folder;
- alerts for folder growth, low free space and a volume that fills up.

### Schedule
A scheduled run scans the last scanned location. Then it moves the files of the rules that you enabled to quarantine. It never deletes. It never enables a rule by itself. You can enable only rules that are safe and low risk. If you enable no rule, Aegis only scans.

1. Select **Scan and clean by schedule**. Set the number of days.
2. Select the rules.
3. On Windows, select **Also when Aegis is closed** if you want runs without a window.
4. Select **Save schedule**.

For runs without a window, Aegis adds a task to the Task Scheduler of Windows. The task looks each hour if a run is due. It works only while your session is open and the computer does not use the battery. **History** shows what a run cleaned.

## Updates
When Aegis starts, it looks for an update. If there is one, Aegis downloads it, installs it and opens again by itself. A window shows the progress. If the update fails, Aegis opens as usual and shows a message. Then you can try again in **Settings**.

Aegis also looks for updates every 4 hours. It does not install these at once, because a restart loses the scan. A dot next to **Settings** shows that there is an update. Aegis installs it at the next start.

Select the channel (Stable, Beta or Alpha) in **Settings**. Select the theme (System, Light or Dark) there too.

## Your data
| Item | Location |
|------|----------|
| Database (`aegis.db`) | The user data folder of Aegis |
| Log file (`logs/aegis.log`) | The user data folder of Aegis |
| Quarantine | `Aegis\Quarantine` in the local application data folder |

Select **Open the log file** in **Settings** to see the log. Attach it to a bug report.
