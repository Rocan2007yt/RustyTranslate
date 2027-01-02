; Native setup/uninstall for RustyTranslate; licensed NSIS 3.13 (zlib/libpng).
; The default target is isolated validation, not the public official install.
Unicode true
RequestExecutionLevel user
SetCompressor /SOLID zlib
!ifndef VERSION
    !error "VERSION is required"
!endif
!ifndef OUTFILE
    !error "OUTFILE is required"
!endif
!ifndef APP_NAME
    !define APP_NAME "RustyTranslate Validation NSIS"
!endif
!ifndef APP_ID
    !define APP_ID "com.rustytranslate.validation.nsis"
!endif
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP_ID}"

Name "${APP_NAME}"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\Programs\${APP_NAME}"
InstallDirRegKey HKCU "Software\${APP_ID}" "InstallDir"
Icon "assets\icons\rustytranslate.ico"
UninstallIcon "assets\icons\rustytranslate.ico"
ShowInstDetails show
ShowUninstDetails show
Page directory
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles

Section "RustyTranslate"
    SetShellVarContext current
    SetOutPath "$INSTDIR"
    File /r "windows-payload\*.*"
    WriteUninstaller "$INSTDIR\Uninstall.exe"
    CreateDirectory "$SMPROGRAMS\${APP_NAME}"
    CreateShortcut "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk" "$INSTDIR\rustytranslate.exe"
    CreateShortcut "$SMPROGRAMS\${APP_NAME}\Desinstalar.lnk" "$INSTDIR\Uninstall.exe"
    WriteRegStr HKCU "Software\${APP_ID}" "InstallDir" "$INSTDIR"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${APP_NAME}"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "ROCANSTUDIO"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\rustytranslate.exe"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
    SetShellVarContext current
    ; Only remove files installed by RustyTranslate. Preserve user data/models,
    ; config, history, and any unrelated files in the chosen install directory.
    Delete "$SMPROGRAMS\${APP_NAME}\${APP_NAME}.lnk"
    Delete "$SMPROGRAMS\${APP_NAME}\Desinstalar.lnk"
    RMDir "$SMPROGRAMS\${APP_NAME}"
    Delete "$INSTDIR\rustytranslate.exe"
    Delete "$INSTDIR\onnxruntime.dll"
    Delete "$INSTDIR\onnxruntime_providers_shared.dll"
    Delete "$INSTDIR\README.md"
    Delete "$INSTDIR\VALIDATION.txt"
    Delete "$INSTDIR\LICENSE"
    Delete "$INSTDIR\LICENSE-MIT"
    Delete "$INSTDIR\LICENSE-APACHE"
    Delete "$INSTDIR\ONNX-Runtime-LICENSE.txt"
    Delete "$INSTDIR\ThirdPartyNotices.txt"
    Delete "$INSTDIR\licenses\APACHE-2.0.txt"
    Delete "$INSTDIR\licenses\MODELS.md"
    Delete "$INSTDIR\licenses\ONNX-Runtime-LICENSE.txt"
    Delete "$INSTDIR\licenses\ONNX-Runtime-ThirdPartyNotices.txt"
    Delete "$INSTDIR\licenses\NSIS-COPYING.txt"
    RMDir "$INSTDIR\licenses"
    Delete "$INSTDIR\Uninstall.exe"
    DeleteRegKey HKCU "${UNINSTALL_KEY}"
    DeleteRegKey HKCU "Software\${APP_ID}"
    RMDir "$INSTDIR"
SectionEnd
