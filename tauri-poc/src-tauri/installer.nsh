; Until v0.2.2 the widget had this name.
!define OLDNAME "AI Usage Widget"

!macro NSIS_HOOK_PREINSTALL
  ; The old uninstaller closes the old widget and takes it away. The settings stay,
  ; and this version finds them.
  ReadRegStr $R7 HKCU "${WINDOWSUNINSTKEY}\${OLDNAME}" "InstallLocation"
  ${If} $R7 != ""
    StrCpy $R7 $R7 -1 1 ; without the quotes
    ExecWait '"$R7\uninstall.exe" /S _?=$R7'
    Delete "$R7\uninstall.exe"
    RMDir "$R7"
  ${EndIf}
!macroend
