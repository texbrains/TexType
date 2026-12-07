; The Windows installer (tools/installer.mjs builds it from target/package/TexType): for the current user, without
; administrator rights, into %LOCALAPPDATA%\Programs\TexType. It copies the packaging folder and runs
; `TexType.exe --register` (app/src/install.rs: the add-ins for Office and WPS of both bitnesses, the bundled fonts, the
; login entry); the uninstaller runs `TexType.exe --unregister` (also removes the recognition models) and deletes the
; files. The settings file stays. Defines from the build: VERSION, PACKAGE (the packaging folder), ICON (the program's),
; OUTFILE.

Unicode true
ManifestDPIAware true
RequestExecutionLevel user
SetCompressor /SOLID lzma

!include "MUI2.nsh"
!include "LogicLib.nsh"

!define NAME "TexType"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${NAME}"

Name "${NAME}"
OutFile "${OUTFILE}"
InstallDir "$LOCALAPPDATA\Programs\${NAME}"
VIProductVersion "${VERSION}.0"
VIAddVersionKey /LANG=0 "ProductName" "${NAME}"
VIAddVersionKey /LANG=0 "FileDescription" "${NAME} Setup"
VIAddVersionKey /LANG=0 "FileVersion" "${VERSION}"
VIAddVersionKey /LANG=0 "ProductVersion" "${VERSION}"
VIAddVersionKey /LANG=0 "LegalCopyright" "${NAME} contributors"

!define MUI_ICON "${ICON}"
!define MUI_UNICON "${ICON}"
!define MUI_FINISHPAGE_RUN "$INSTDIR\${NAME}.exe"
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
; the system's language picks the installer's
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "SimpChinese"

LangString RegisterFailed ${LANG_ENGLISH} "TexType could not register its add-ins. Open TexType, then Settings > Add-ins > Repair."
LangString RegisterFailed ${LANG_SIMPCHINESE} "TexType 未能注册插件。请打开 TexType，在“设置 > 插件”中点击“修复”。"
LangString UnregisterFailed ${LANG_ENGLISH} "Some of TexType's registration could not be removed."
LangString UnregisterFailed ${LANG_SIMPCHINESE} "TexType 的部分注册信息未能删除。"

; A running copy holds its files: it is ended first (its tray menu's Quit, from outside).
!macro EndRunning
    nsExec::Exec 'taskkill /IM ${NAME}.exe /F'
    Pop $0
    Sleep 500
!macroend

Section
    !insertmacro EndRunning
    ; an upgrade replaces the whole folder, so no file of the old version stays
    RMDir /r "$INSTDIR"
    SetOutPath "$INSTDIR"
    File /r "${PACKAGE}\*.*"
    WriteUninstaller "$INSTDIR\Uninstall.exe"

    nsExec::ExecToStack '"$INSTDIR\${NAME}.exe" --register'
    Pop $0
    Pop $1
    ${If} $0 != 0
        MessageBox MB_ICONEXCLAMATION|MB_OK "$(RegisterFailed)$\r$\n$\r$\n$1" /SD IDOK
    ${EndIf}

    CreateShortCut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\${NAME}.exe"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${NAME}"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "Publisher" "${NAME}"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\${NAME}.exe"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegStr HKCU "${UNINSTALL_KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
    WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1
SectionEnd

Section "Uninstall"
    !insertmacro EndRunning
    nsExec::ExecToStack '"$INSTDIR\${NAME}.exe" --unregister'
    Pop $0
    Pop $1
    ${If} $0 != 0
        MessageBox MB_ICONEXCLAMATION|MB_OK "$(UnregisterFailed)$\r$\n$\r$\n$1" /SD IDOK
    ${EndIf}
    Delete "$SMPROGRAMS\${NAME}.lnk"
    RMDir /r "$INSTDIR"
    DeleteRegKey HKCU "${UNINSTALL_KEY}"
SectionEnd
