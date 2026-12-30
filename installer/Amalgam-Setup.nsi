Unicode true
!include "MUI2.nsh"
SetCompressor /SOLID lzma

!ifndef ROOT
  !define ROOT ".."
!endif
!ifndef VERSION
  !define VERSION "0.18.0"
!endif
!ifndef OUTFILE
  !define OUTFILE "${ROOT}\dist\Amalgam-The-Shattered-Realms-Setup-${VERSION}.exe"
!endif

!define PRODUCT_NAME "Amalgam: The Shattered Realms"
!define PRODUCT_SHORT "Amalgam"
!define PRODUCT_PUBLISHER "Amalgam contributors"
!define PRODUCT_EXE "veloren-voxygen.exe"
!define PRODUCT_SERVER "veloren-server-cli.exe"
!define UNINST_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\AmalgamTheShatteredRealms"

Name "${PRODUCT_NAME}"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\Programs\Amalgam"
InstallDirRegKey HKCU "Software\Amalgam" "InstallDir"
RequestExecutionLevel user
BrandingText "${PRODUCT_NAME} ${VERSION}"
ShowInstDetails show
ShowUninstDetails show

VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=1033 "ProductName" "${PRODUCT_NAME}"
VIAddVersionKey /LANG=1033 "FileDescription" "${PRODUCT_NAME} installer"
VIAddVersionKey /LANG=1033 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=1033 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=1033 "CompanyName" "${PRODUCT_PUBLISHER}"
VIAddVersionKey /LANG=1033 "LegalCopyright" "GPL-3.0-or-later; includes Veloren contributors"

!define MUI_ABORTWARNING
!define MUI_ICON "${ROOT}\assets\voxygen\logo.ico"
!define MUI_UNICON "${ROOT}\assets\voxygen\logo.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "${ROOT}\brand\installer\welcome.bmp"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_RIGHT
!define MUI_HEADERIMAGE_BITMAP "${ROOT}\brand\installer\header.bmp"
!define MUI_FINISHPAGE_RUN "$INSTDIR\${PRODUCT_EXE}"
!define MUI_FINISHPAGE_RUN_TEXT "Launch ${PRODUCT_NAME}"

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_LICENSE "${ROOT}\LICENSE"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "English"

Section "${PRODUCT_NAME}" SecMain
  SectionIn RO
  SetOutPath "$INSTDIR"
  SetOverwrite on

  File "${ROOT}\target\release\veloren-voxygen.exe"
  File "${ROOT}\target\release\veloren-server-cli.exe"
  File "${ROOT}\packaging\launchers\amalgam.cmd"
  File "${ROOT}\packaging\launchers\amalgam-server.cmd"
  File "${ROOT}\LICENSE"
  File "${ROOT}\README.md"
  File "${ROOT}\CHANGELOG.md"

  SetOutPath "$INSTDIR\assets"
  File /r "${ROOT}\assets\*.*"

  SetOutPath "$INSTDIR\brand"
  File /r /x "__pycache__" /x "*.pyc" "${ROOT}\brand\*.*"

  SetOutPath "$INSTDIR\docs\amalgam"
  File /r "${ROOT}\docs\amalgam\*.*"

  WriteUninstaller "$INSTDIR\Uninstall.exe"

  CreateDirectory "$SMPROGRAMS\Amalgam"
  CreateShortcut "$SMPROGRAMS\Amalgam\Amalgam.lnk" "$INSTDIR\${PRODUCT_EXE}" "" "$INSTDIR\${PRODUCT_EXE}" 0 SW_SHOWNORMAL "" "${PRODUCT_NAME}"
  CreateShortcut "$SMPROGRAMS\Amalgam\Amalgam Server.lnk" "$INSTDIR\amalgam-server.cmd" "" "$INSTDIR\${PRODUCT_SERVER}" 0 SW_SHOWNORMAL "" "Amalgam server"
  CreateShortcut "$SMPROGRAMS\Amalgam\Uninstall Amalgam.lnk" "$INSTDIR\Uninstall.exe"
  CreateShortcut "$DESKTOP\Amalgam.lnk" "$INSTDIR\${PRODUCT_EXE}" "" "$INSTDIR\${PRODUCT_EXE}" 0 SW_SHOWNORMAL "" "${PRODUCT_NAME}"

  WriteRegStr HKCU "Software\Amalgam" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayName" "${PRODUCT_NAME}"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINST_KEY}" "Publisher" "${PRODUCT_PUBLISHER}"
  WriteRegStr HKCU "${UNINST_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINST_KEY}" "DisplayIcon" "$INSTDIR\${PRODUCT_EXE}"
  WriteRegStr HKCU "${UNINST_KEY}" "UninstallString" "$\"$INSTDIR\Uninstall.exe$\""
  WriteRegStr HKCU "${UNINST_KEY}" "QuietUninstallString" "$\"$INSTDIR\Uninstall.exe$\" /S"
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINST_KEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  Delete "$DESKTOP\Amalgam.lnk"
  RMDir /r "$SMPROGRAMS\Amalgam"
  RMDir /r "$INSTDIR"
  DeleteRegKey HKCU "${UNINST_KEY}"
  DeleteRegKey HKCU "Software\Amalgam"
SectionEnd
