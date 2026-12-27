!macro NSIS_HOOK_PREUNINSTALL
  nsExec::Exec 'schtasks /Delete /F /TN "Wheel"'
!macroend
