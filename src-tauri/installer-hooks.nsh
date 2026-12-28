!macro NSIS_HOOK_PREUNINSTALL
  ${If} $UpdateMode <> 1
    ReadEnvStr $0 "USERNAME"
    nsExec::ExecToLog 'schtasks.exe /Delete /TN "CampusPilot Reminders $0" /F'
  ${EndIf}
!macroend
