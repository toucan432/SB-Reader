; An iPhone being restored must not be cut off: the app, its workers and this
; setup file all go by the same program name. The workers keep this file open.
!macro SBR_STOP_IF_RESTORING
  Push $0
  Push $1
  StrCpy $1 0
  ${DoWhile} $1 < 5
    StrCpy $0 ""
    ${IfNot} ${FileExists} "$LOCALAPPDATA\SB-Reader\restore.lock"
      ${ExitDo}
    ${EndIf}
    ClearErrors
    FileOpen $0 "$LOCALAPPDATA\SB-Reader\restore.lock" a
    ${IfNot} ${Errors}
      FileClose $0
      ${ExitDo}
    ${EndIf}
    Sleep 300
    IntOp $1 $1 + 1
  ${Loop}
  ${If} $1 = 5
    MessageBox MB_OK|MB_ICONEXCLAMATION "SB-Reader is restoring an iPhone. Wait until it is done, then run this again." /SD IDOK
    SetErrorLevel 1
    Quit
  ${EndIf}
  Pop $1
  Pop $0
!macroend

!macro NSIS_HOOK_PREINSTALL
  !insertmacro SBR_STOP_IF_RESTORING
  ; Gracefully stop any running SB-Reader instance and bundled ADB daemon before upgrade
  nsExec::ExecToLog 'taskkill /IM sb-reader.exe /F'
  ${If} ${FileExists} "$INSTDIR\platform-tools\adb.exe"
    nsExec::ExecToLog '"$INSTDIR\platform-tools\adb.exe" kill-server'
  ${EndIf}

  ; Setup now installs per user, so updates need no administrator approval.
  ; Older setups could install for all users; remove that copy so two do not
  ; stay behind. This asks for approval one last time, so a silent install
  ; leaves the old copy alone. (Tauri's reinstall page handles the MSI.)
  ${IfNot} ${Silent}
    Push $0
    Push $1
    ReadRegStr $0 HKLM "${UNINSTKEY}" "UninstallString"
    ${If} $0 != ""
      DetailPrint "Removing the older copy installed for all users..."
      ClearErrors
      ExecShellWait "runas" $0 "/AllUsers /S"
      ${IfNot} ${Errors}
        ; The uninstaller continues from a temp copy; wait until it is done
        StrCpy $1 0
        ${DoWhile} $1 < 60
          ReadRegStr $0 HKLM "${UNINSTKEY}" "UninstallString"
          ${If} $0 == ""
            ${ExitDo}
          ${EndIf}
          Sleep 500
          IntOp $1 $1 + 1
        ${Loop}
      ${EndIf}
    ${EndIf}
    Pop $1
    Pop $0
  ${EndIf}
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  !insertmacro SBR_STOP_IF_RESTORING
  ; Gracefully stop SB-Reader and bundled ADB daemon before uninstall
  nsExec::ExecToLog 'taskkill /IM sb-reader.exe /F'
  ${If} ${FileExists} "$INSTDIR\platform-tools\adb.exe"
    nsExec::ExecToLog '"$INSTDIR\platform-tools\adb.exe" kill-server'
  ${EndIf}
!macroend
