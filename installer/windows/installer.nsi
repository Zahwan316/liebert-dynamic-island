; NSIS installer for Liebert Dynamic Island.
; Relative paths in NSIS are resolved from this script file, not the shell cwd.
; Build from the repository root (or pass absolute STAGING_DIR/OUT_FILE):
;   makensis /DAPP_VERSION=0.6.4 installer\windows\installer.nsi
; The staging directory must contain liebert-dynamic-island.exe, liebert-dynamic-island.ico,
; LICENSE.md and README.md.

!include MUI2.nsh

!define APP_NAME "Liebert Dynamic Island"
!ifndef APP_VERSION
!define APP_VERSION "0.6.4"
!endif
!define APP_PUBLISHER "Zahwan316"
!define APP_EXE "liebert-dynamic-island.exe"
!define APP_ICO "liebert-dynamic-island.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\${APP_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Launch LIDI"
!define MUI_FINISHPAGE_RUN_NOTCHECKED
!define APP_KEY "Software\Liebert Dynamic Island"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Liebert Dynamic Island"

!ifndef STAGING_DIR
!define STAGING_DIR "..\..\dist\staging"
!endif
!ifndef OUT_FILE
!define OUT_FILE "..\..\dist\liebert-dynamic-island-windows-x86_64-setup.exe"
!endif

Name "${APP_NAME} ${APP_VERSION}"
OutFile "${OUT_FILE}"
Icon "${STAGING_DIR}\${APP_ICO}"
UninstallIcon "${STAGING_DIR}\${APP_ICO}"
InstallDir "$LOCALAPPDATA\Programs\${APP_NAME}"
InstallDirRegKey HKCU "${APP_KEY}" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma

!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_LANGUAGE "English"

UninstPage UninstConfirm
UninstPage InstFiles

Section "Install"
  SetOutPath "$INSTDIR"
  File "${STAGING_DIR}\${APP_EXE}"
  File "${STAGING_DIR}\${APP_ICO}"
  File "${STAGING_DIR}\LICENSE.md"
  File "${STAGING_DIR}\README.md"

  ; Install bundled Poppins fonts for the current user
  SetOutPath "$LOCALAPPDATA\Microsoft\Windows\Fonts"
  File "..\..\assets\fonts\Poppins-Regular.ttf"
  File "..\..\assets\fonts\Poppins-SemiBold.ttf"
  File "..\..\assets\fonts\Poppins-Bold.ttf"
  WriteRegStr HKCU "Software\Microsoft\Windows NT\CurrentVersion\Fonts" "Poppins (TrueType)" "$LOCALAPPDATA\Microsoft\Windows\Fonts\Poppins-Regular.ttf"
  WriteRegStr HKCU "Software\Microsoft\Windows NT\CurrentVersion\Fonts" "Poppins SemiBold (TrueType)" "$LOCALAPPDATA\Microsoft\Windows\Fonts\Poppins-SemiBold.ttf"
  WriteRegStr HKCU "Software\Microsoft\Windows NT\CurrentVersion\Fonts" "Poppins Bold (TrueType)" "$LOCALAPPDATA\Microsoft\Windows\Fonts\Poppins-Bold.ttf"
  SetOutPath "$INSTDIR"

  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortcut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\${APP_EXE}" "" "$INSTDIR\${APP_ICO}"
  CreateShortcut "$SMPROGRAMS\${APP_NAME}\Uninstall.lnk" "$INSTDIR\uninstall.exe"

  WriteRegStr HKCU "${APP_KEY}" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${APP_NAME} ${APP_VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "${APP_PUBLISHER}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\${APP_EXE}"
  Delete "$INSTDIR\${APP_ICO}"
  Delete "$INSTDIR\LICENSE.md"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\uninstall.exe"
  RMDir "$INSTDIR"

  Delete "$LOCALAPPDATA\Microsoft\Windows\Fonts\Poppins-Regular.ttf"
  Delete "$LOCALAPPDATA\Microsoft\Windows\Fonts\Poppins-SemiBold.ttf"
  Delete "$LOCALAPPDATA\Microsoft\Windows\Fonts\Poppins-Bold.ttf"
  DeleteRegValue HKCU "Software\Microsoft\Windows NT\CurrentVersion\Fonts" "Poppins (TrueType)"
  DeleteRegValue HKCU "Software\Microsoft\Windows NT\CurrentVersion\Fonts" "Poppins SemiBold (TrueType)"
  DeleteRegValue HKCU "Software\Microsoft\Windows NT\CurrentVersion\Fonts" "Poppins Bold (TrueType)"

  Delete "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\Uninstall.lnk"
  RMDir "$SMPROGRAMS\${APP_NAME}"

  DeleteRegKey HKCU "${APP_KEY}"
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  ; The app writes this value only when "Start with OS" is enabled at runtime.
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "LiebertDynamicIsland"
SectionEnd
