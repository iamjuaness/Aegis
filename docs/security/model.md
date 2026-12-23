# Security model

## Principle
Aegis fails closed. If a check cannot prove that an operation is safe, Aegis does not run it.

## Rules
1. Aegis cleans only locations that a catalog rule or a deep rule (rule 11) matches, or a data folder of a program that the user selects (rule 24). There is no generic delete.
2. A rule has a safety class. Safe and Conditional rules can run. A Review rule runs only when the user selects the item. Aegis never recommends or schedules it. Data of a removed application can go only to quarantine. Protected rules never run.
3. A scan never follows symbolic links, junctions or reparse points.
4. Every operation is validated twice: when the plan is made and again just before it runs. The second check compares the identity of the folder (volume and file id) with the plan.
5. A hard guard denies a location that is not strictly below the home folder, that holds the data of Aegis, or that has `.` or `..` segments. No rule can override it.
6. The default method is quarantine, and every quarantine operation can be restored. A direct deletion or a tool command needs an explicit confirmation. When a rule does not allow a deletion, a deletion plan moves that location to quarantine.
7. Every operation is written to the database before any file changes. Aegis recovers or completes an interrupted operation at the next start. The record holds who started the operation: the user, the schedule or the retention time.
8. A database row is never an authorization. Aegis validates again.
9. Scheduled cleanup uses only rules that the user enabled. The rules must be Safe and low risk. The method is always quarantine. Without an enabled rule, a run only scans.
10. The deep clean uses a fixed list of 12 Windows system folders and one dump file in the code. No path comes from the user, the catalog or a scan. Each one must be real, with no link in its path, below `C:\Windows` or `C:\ProgramData`. Aegis never deletes files in WinSxS. Only DISM, the tool of Windows, cleans it, and Aegis never uses `/ResetBase`. A clean needs administrator rights.
11. Deep findings (project folders, old downloads, large old files) are not in the catalog. Aegis checks the facts again on disk before each operation: the folder name, the project file next to it, the parent folder and the time of the last change. A path that does not fit now is denied. The path must be below the home folder and outside hidden folders and `AppData`. Rules 13 and 21 are the exceptions for `AppData`. A delete for good needs an explicit confirmation, like every delete.
12. Duplicate files are read-only. Aegis never deletes them.
13. An application cache in `AppData` needs a known folder name and a marker, for example `Cache` with `Cache_Data` in it. Aegis checks both again on disk. Aegis denies the operation when an application holds the cache open.
14. Aegis never cleans `Package Cache` or `C:\Windows\Installer`. Windows needs these files to repair and uninstall programs.
15. Aegis runs with the rights of the user. It asks for administrator rights only when the user selects **Restart as administrator**.
16. Aegis holds each folder open while it works in it, and compares the identity of the folder before it starts. On Windows, no program can move or replace a folder that is open in this way. On Linux, Aegis works through the open handle. This closes the time between the check and the change (TOCTOU).
17. A move never replaces a file that exists. Aegis compares the identity of the file before and after the move.
18. The list of files of a quarantine (the manifest) is written to a temporary file, saved to the disk and then renamed. A deletion removes the manifest last. Thus an interruption always leaves a quarantine that Aegis can read.
19. A quarantine has a fingerprint of its paths and sizes. If the fingerprint is different, a restore needs the consent of the user. The fingerprint finds changes by other programs. It does not compare the contents of the files.
20. Only one Aegis process recovers interrupted operations. A file lock selects it.
21. A folder in `AppData` is possible data of a removed program only when all these facts are true (Windows only):
    - It is directly in `AppData\Local` or `AppData\Roaming`.
    - No installed program, Store package, program folder, Start menu entry, `PATH` folder or running process has a name that fits. When Aegis is not sure, it keeps the folder out of the list.
    - Nobody changed a file in it for 90 days.
    - It has no program files and no signs of personal data, for example saved games, wallets, keys or documents.

    The class is Review, and the only method is quarantine. Aegis checks the facts again on disk before the operation. In **Applications**, the user can confirm a deletion: Aegis moves the folder to quarantine after the checks, and then deletes that quarantine. A name is not proof, thus the user must look at the folder first. If Aegis cannot read the list of programs, it finds nothing.
22. A cleanup profile changes only which items Aegis selects. It does not change the safety class, the checks or the method. No profile selects a Review item. If Aegis does not know the saved profile, it uses the careful one.
23. Runs without a window are off by default. When the user turns them on, Aegis adds the task `Aegis scheduled cleanup` to the Task Scheduler of Windows. The task runs as the user, without administrator rights. Such a run takes the lock of rule 20. If Aegis is open, the run stops at once. Aegis removes the task when the user turns the option off, and the uninstaller removes it too.
24. The user can clean the data folders of a program from **Applications**. They are never a recommendation. The plan always moves them to quarantine. If the user confirms a deletion, Aegis then deletes only the quarantines of that plan. All these facts must be true, and Aegis checks them again on disk before the operation:
    - The folder is directly in a folder of `AppData`, or in the folder of a publisher there.
    - Its name belongs to one program. A folder of a publisher, of Windows, of Aegis or of a Store package does not pass.
    - No program and no uninstaller is in it.
    - The program is closed.
25. Aegis uninstalls a program only with the command that the program registered in Windows, and only after the user confirms it. The interface sends the id of the program, never a command. The uninstaller must be a file with a full path. Aegis does not use the silent mode.
26. Any program can write the entries of the current user in the registry. Thus Aegis starts these uninstallers with the rights of the desktop, also when Aegis has administrator rights.

## Updates
Update packages are signed. The public key is in `tauri.conf.json`. The private key is not in the repository. Aegis installs an update only when the signature is valid. While it installs, no scan and no cleanup can start.

## Report a problem
Open an issue. Do not include private paths. Attach the log file from **Settings**.
