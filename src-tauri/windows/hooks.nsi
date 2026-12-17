!macro NSIS_HOOK_PREINSTALL
  ; Gracefully stop any running SB-Reader instance and bundled ADB daemon before upgrade
  nsExec::ExecToLog 'taskkill /IM sb-reader.exe /F'
  IfFileExists "$INSTDIR\platform-tools\adb.exe" 0 +2
    nsExec::ExecToLog '"$INSTDIR\platform-tools\adb.exe" kill-server'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  ; Gracefully stop SB-Reader and bundled ADB daemon before uninstall
  nsExec::ExecToLog 'taskkill /IM sb-reader.exe /F'
  IfFileExists "$INSTDIR\platform-tools\adb.exe" 0 +2
    nsExec::ExecToLog '"$INSTDIR\platform-tools\adb.exe" kill-server'
!macroend
