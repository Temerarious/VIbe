; VIbe per-user Windows installer (NSIS 3.x / MUI2)
; Built by build-release.ps1 with:
;   /DVERSION=x.y.z /DPAYLOAD=<folder of the release> /DOUTFILE=<VIbe-Setup.exe> [/DICON=<icon.ico>]
;
; Installs into %LOCALAPPDATA%\Programs\VIbe (no admin / UAC required) so
; VIbe's built-in self-updater can update its programs in place. The launcher keeps its settings, the title's data and the cache in
; %APPDATA%\app.temerarious.vibe, apart from the programs.
;
; Nothing of a title is in it. The launcher's setup makes the PC program and the
; shaders afterwards, from the player's own copy.

Unicode True

!include "MUI2.nsh"

!ifndef VERSION
  !error "VERSION must be defined (/DVERSION=x.y.z)"
!endif
!ifndef PAYLOAD
  !error "PAYLOAD must be defined (/DPAYLOAD=path)"
!endif
!ifndef OUTFILE
  !error "OUTFILE must be defined (/DOUTFILE=path)"
!endif

!define APP_NAME "VIbe"
!define PUBLISHER "Temerarious"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_NAME}"
!define APP_KEY "Software\${APP_NAME}"

Name "${APP_NAME} ${VERSION}"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\Programs\${APP_NAME}"
InstallDirRegKey HKCU "${APP_KEY}" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ShowInstDetails show
ShowUnInstDetails show

; Modern UI configuration
!define MUI_ABORTWARNING
; The launcher draws its own icon into its program; the installer's is NSIS's
; unless one is given.
!ifdef ICON
  !define MUI_ICON "${ICON}"
  !define MUI_UNICON "${ICON}"
!endif
!define MUI_WELCOMEPAGE_TITLE "Install ${APP_NAME} ${VERSION}"
!define MUI_WELCOMEPAGE_TEXT "This wizard installs ${APP_NAME} and its launcher into your user folder (no administrator rights needed).$\r$\n$\r$\nAfter installation, launch ${APP_NAME} from your Desktop or Start Menu shortcut to set it up from your own copy of the game."
!define MUI_FINISHPAGE_RUN "$INSTDIR\VIbe-launcher.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Launch ${APP_NAME}"
!define MUI_FINISHPAGE_NOAUTOCLOSE

!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_UNPAGE_FINISH

!insertmacro MUI_LANGUAGE "English"

Section "Install" SecInstall
  SetOutPath "$INSTDIR"

  ; Copy only the release payload; never delete user-downloaded runtimes
  ; (dlss, fsr, streamline, D3D12, xess, mfg, mods, bindings.ini) on upgrade.
  File /r "${PAYLOAD}\*.*"

  ; Save install dir for future upgrades
  WriteRegStr HKCU "${APP_KEY}" "InstallDir" "$INSTDIR"

  ; Write uninstaller and HKCU Add/Remove Programs metadata
  WriteUninstaller "$INSTDIR\Uninstall.exe"

  ; Size of the files this installer ships, in KB. Measuring $INSTDIR instead
  ; would walk every runtime, mod and cache the user keeps there, which takes
  ; minutes on an upgrade and delays the shortcuts and registry entries below.
  SectionGetSize ${SecInstall} $0

  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${APP_NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "${PUBLISHER}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\VIbe-launcher.exe,0"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "EstimatedSize" $0

  ; Start Menu and Desktop shortcuts (WorkingDirectory = $INSTDIR)
  CreateDirectory "$SMPROGRAMS\${APP_NAME}"
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\VIbe-launcher.exe" "" "$INSTDIR\VIbe-launcher.exe" 0
  CreateShortCut "$SMPROGRAMS\${APP_NAME}\Uninstall ${APP_NAME}.lnk" "$INSTDIR\Uninstall.exe"
  CreateShortCut "$DESKTOP\${APP_NAME}.lnk" "$INSTDIR\VIbe-launcher.exe" "" "$INSTDIR\VIbe-launcher.exe" 0
SectionEnd

Section "Uninstall"
  ; Remove shortcuts
  Delete "$DESKTOP\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk"
  Delete "$SMPROGRAMS\${APP_NAME}\Uninstall ${APP_NAME}.lnk"
  RMDir "$SMPROGRAMS\${APP_NAME}"

  ; What came with VIbe, and what its setup made. Runtimes, mods, saves and
  ; settings stay.
  !define BASE "$INSTDIR\bases\vibe-2.0"
  Delete "${BASE}\VIbe-maker.exe"
  Delete "${BASE}\shadermaker.exe"
  Delete "${BASE}\VIbe_runtime.dll"
  Delete "${BASE}\VIbe.exe"
  Delete "${BASE}\render.pack"
  Delete "${BASE}\render.pack.txt"
  Delete "${BASE}\render.pack.log"
  Delete "${BASE}\made.json"
  Delete "${BASE}\D3D12\*.dll"
  RMDir "${BASE}\D3D12"
  RMDir "${BASE}"
  !define NATIVE2 "$INSTDIR\bases\native-2.0"
  Delete "${NATIVE2}\render.pack"
  Delete "${NATIVE2}\render.pack.txt"
  Delete "${NATIVE2}\render.pack.log"
  Delete "${NATIVE2}\made.json"
  RMDir "${NATIVE2}"
  !define TRANSLATION "$INSTDIR\bases\translation"
  Delete "${TRANSLATION}\VIbe-translation.exe"
  Delete "${TRANSLATION}\VIbe.exe"
  Delete "${TRANSLATION}\shadermaker.exe"
  Delete "${TRANSLATION}\made.json"
  Delete "${TRANSLATION}\shader-replace\*.made"
  Delete "${TRANSLATION}\shader-replace\made.txt"
  RMDir "${TRANSLATION}\shader-replace"
  Delete "${TRANSLATION}\D3D12\*.dll"
  RMDir "${TRANSLATION}\D3D12"
  RMDir "${TRANSLATION}"
  RMDir "$INSTDIR\bases"
  Delete "$INSTDIR\VIbe-launcher.exe"
  Delete "$INSTDIR\LICENSE"
  Delete "$INSTDIR\LEGAL.md"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\CREDITS.md"
  Delete "$INSTDIR\CHANGELOG.md"
  Delete "$INSTDIR\THIRD-PARTY-LICENSES.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"

  ; Clean registry entries
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
  DeleteRegKey HKCU "${APP_KEY}"
SectionEnd
