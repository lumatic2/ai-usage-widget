!macro NSIS_HOOK_PREINSTALL
  ; Up to v0.2.1 the program was called tauri-poc.exe. Left running, it would keep the
  ; new version from starting.
  !insertmacro CheckIfAppIsRunning "$INSTDIR\tauri-poc.exe" "${PRODUCTNAME}"
!macroend
