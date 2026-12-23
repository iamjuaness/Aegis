; The uninstaller removes the task of the scheduled runs. An update keeps it.
; The name is the same as `NAME` in crates/aegis-providers/src/task.rs.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    nsExec::Exec '"$SYSDIR\schtasks.exe" /Delete /F /TN "Aegis scheduled cleanup"'
    Pop $0
  ${EndIf}
!macroend
