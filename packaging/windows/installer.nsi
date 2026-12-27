; The Windows installer. packaging/windows/build.sh calls makensis with:
;   VERSION, FILES (what to install), OUTPUT and ROOT (of the repository)
;
; It installs for one person and never asks for administrator rights, which students often lack.

Unicode true
SetCompressor /SOLID lzma
SetCompressorDictSize 32
RequestExecutionLevel user
ManifestDPIAware true

!include MUI2.nsh
!include LogicLib.nsh
!include WinVer.nsh
!include x64.nsh

!define APP "RustBlock"
!define UNINSTALL "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APP}"
!define CLASSES "Software\Classes"

Name "${APP}"
OutFile "${OUTPUT}"
BrandingText "${APP} ${VERSION}"
VIProductVersion "${VERSION}.0"
VIAddVersionKey ProductName "${APP}"
VIAddVersionKey FileDescription "${APP}"
VIAddVersionKey FileVersion "${VERSION}"
VIAddVersionKey ProductVersion "${VERSION}"
VIAddVersionKey LegalCopyright "GPL 3"
VIAddVersionKey CompanyName "Minhfxb CP"

!define MUI_ICON "${ROOT}/assets/app-icon/rustblock.ico"
!define MUI_UNICON "${ROOT}/assets/app-icon/rustblock.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "${ROOT}/assets/app-icon/installer.bmp"
!define MUI_ABORTWARNING
!define MUI_FINISHPAGE_RUN "$INSTDIR\RustBlock.exe"
!define MUI_COMPONENTSPAGE_SMALLDESC

!insertmacro MUI_PAGE_COMPONENTS
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE CheckFolder
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

; The first is for computers in any other language.
!insertmacro MUI_LANGUAGE "Vietnamese"
!insertmacro MUI_LANGUAGE "English"

!macro Text name vi en
    LangString ${name} ${LANG_VIETNAMESE} "${vi}"
    LangString ${name} ${LANG_ENGLISH} "${en}"
!macroend
!insertmacro Text COMPILER "Trình biên dịch C++" "C++ compiler"
!insertmacro Text DESKTOP "Biểu tượng trên màn hình nền" "Desktop shortcut"
!insertmacro Text OPEN_WITH "Có trong mục Mở bằng" "Listed in Open with"
!insertmacro Text ABOUT_APP "Trình soạn thảo. Python không kèm theo" "The editor. Python is not included"
!insertmacro Text ABOUT_COMPILER "GCC và GDB. Chỉ bỏ chọn khi máy đã có trình biên dịch C++" "GCC and GDB. Only leave this out if the computer already has a C++ compiler"
!insertmacro Text ABOUT_OPEN_WITH "Mở tệp .cpp và .py bằng RustBlock từ File Explorer. Chương trình mặc định bạn đã chọn vẫn giữ nguyên" "Open .cpp and .py files with RustBlock from File Explorer. A default program that you chose stays"
!insertmacro Text BAD_WINDOWS "RustBlock cần Windows 10 64-bit trở lên" "RustBlock needs 64-bit Windows 10 or later"
!insertmacro Text BAD_FOLDER "Hãy chọn thư mục có tên không dấu. Trình biên dịch C++ không chạy được trong thư mục có chữ tiếng Việt" "Choose a folder with plain English letters. The C++ compiler does not work in a folder with other letters"
!insertmacro Text CLOSE_APP "Hãy đóng RustBlock rồi bấm Thử lại" "Close RustBlock, then choose Retry"

; ---------------------------------------------------------------------------------------------

; Leaves 1 on the stack when the text on it has only plain letters, else 0.
Function IsPlain
    Exch $0
    Push $1
    Push $2
    Push $3
    Push $4
    StrCpy $1 0
    StrCpy $4 1
    ${Do}
        StrCpy $2 $0 1 $1
        ${If} $2 == ""
            ${Break}
        ${EndIf}
        System::Call '*(&w2 r2) p .r3'
        System::Call '*$3(&i2 .r2)'
        System::Free $3
        ${If} $2 > 126
        ${OrIf} $2 < 32
            StrCpy $4 0
            ${Break}
        ${EndIf}
        IntOp $1 $1 + 1
    ${Loop}
    StrCpy $0 $4
    Pop $4
    Pop $3
    Pop $2
    Pop $1
    Exch $0
FunctionEnd

Function .onInit
    ${IfNot} ${AtLeastWin10}
    ${OrIfNot} ${RunningX64}
        MessageBox MB_ICONSTOP "$(BAD_WINDOWS)" /SD IDOK
        Abort
    ${EndIf}
    SetRegView 64
    ; With /D= the folder is chosen already.
    ${If} $INSTDIR == ""
        ReadRegStr $INSTDIR HKCU "${UNINSTALL}" "InstallLocation"
    ${EndIf}
    ${If} $INSTDIR == ""
        StrCpy $INSTDIR "$LOCALAPPDATA\Programs\RustBlock"
        Push $INSTDIR
        Call IsPlain
        Pop $0
        ${If} $0 == 0
            ; The compiler does not work below a user name such as "Lê An". Everybody may make a
            ; folder here.
            StrCpy $INSTDIR "$WINDIR" 3
            StrCpy $INSTDIR "$INSTDIRRustBlock"
        ${EndIf}
    ${EndIf}
FunctionEnd

Function CheckFolder
    Push $INSTDIR
    Call IsPlain
    Pop $0
    ${If} $0 == 0
        MessageBox MB_ICONEXCLAMATION "$(BAD_FOLDER)"
        Abort
    ${EndIf}
FunctionEnd

; Virus scanners hold new files for a few seconds, and a file in use can't be deleted.
!macro DeleteFile path
    ${For} $1 1 40
        ClearErrors
        Delete "${path}"
        ${IfNot} ${FileExists} "${path}"
            ${Break}
        ${EndIf}
        Sleep 500
    ${Next}
!macroend

; A program that runs can't be replaced.
!macro WaitForExit
    ${Do}
        ${IfNot} ${FileExists} "$INSTDIR\RustBlock.exe"
            ${Break}
        ${EndIf}
        ClearErrors
        FileOpen $0 "$INSTDIR\RustBlock.exe" a
        ${IfNot} ${Errors}
            FileClose $0
            ${Break}
        ${EndIf}
        MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(CLOSE_APP)" /SD IDCANCEL IDRETRY +2
        Abort
    ${Loop}
!macroend

Section "RustBlock" SecApp
    SectionIn RO
    !insertmacro WaitForExit
    SetOutPath "$INSTDIR"
    File "${FILES}/RustBlock.exe"
    File "${FILES}/LICENSE.txt"
    File "${FILES}/LICENSES.txt"
    CreateShortcut "$SMPROGRAMS\RustBlock.lnk" "$INSTDIR\RustBlock.exe"

    WriteUninstaller "$INSTDIR\Uninstall.exe"
    WriteRegStr HKCU "${UNINSTALL}" "DisplayName" "${APP}"
    WriteRegStr HKCU "${UNINSTALL}" "DisplayVersion" "${VERSION}"
    WriteRegStr HKCU "${UNINSTALL}" "Publisher" "Minhfxb CP"
    WriteRegStr HKCU "${UNINSTALL}" "DisplayIcon" "$INSTDIR\RustBlock.exe"
    WriteRegStr HKCU "${UNINSTALL}" "InstallLocation" "$INSTDIR"
    WriteRegStr HKCU "${UNINSTALL}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
    WriteRegStr HKCU "${UNINSTALL}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
    WriteRegDWORD HKCU "${UNINSTALL}" "NoModify" 1
    WriteRegDWORD HKCU "${UNINSTALL}" "NoRepair" 1
SectionEnd

Section "$(COMPILER)" SecCompiler
    ; Files of an older compiler would mix with the new ones.
    RMDir /r "$INSTDIR\compiler\ucrt64"
    SetOutPath "$INSTDIR"
    File /r "${FILES}/compiler"
SectionEnd

Section "$(DESKTOP)" SecDesktop
    SetOutPath "$INSTDIR"
    CreateShortcut "$DESKTOP\RustBlock.lnk" "$INSTDIR\RustBlock.exe"
SectionEnd

Section "$(OPEN_WITH)" SecOpenWith
    WriteRegStr HKCU "${CLASSES}\RustBlock.Code" "" "RustBlock"
    WriteRegStr HKCU "${CLASSES}\RustBlock.Code\DefaultIcon" "" "$INSTDIR\RustBlock.exe,0"
    WriteRegStr HKCU "${CLASSES}\RustBlock.Code\shell\open\command" "" '"$INSTDIR\RustBlock.exe" "%1"'
    WriteRegStr HKCU "${CLASSES}\.cpp\OpenWithProgids" "RustBlock.Code" ""
    WriteRegStr HKCU "${CLASSES}\.py\OpenWithProgids" "RustBlock.Code" ""
    System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd

Section -Size
    SectionGetSize ${SecApp} $0
    ${If} ${SectionIsSelected} ${SecCompiler}
        SectionGetSize ${SecCompiler} $1
        IntOp $0 $0 + $1
    ${EndIf}
    WriteRegDWORD HKCU "${UNINSTALL}" "EstimatedSize" $0
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
    !insertmacro MUI_DESCRIPTION_TEXT ${SecApp} "$(ABOUT_APP)"
    !insertmacro MUI_DESCRIPTION_TEXT ${SecCompiler} "$(ABOUT_COMPILER)"
    !insertmacro MUI_DESCRIPTION_TEXT ${SecOpenWith} "$(ABOUT_OPEN_WITH)"
!insertmacro MUI_FUNCTION_DESCRIPTION_END

; ---------------------------------------------------------------------------------------------

Function un.onInit
    SetRegView 64
FunctionEnd

Section "Uninstall"
    !insertmacro WaitForExit
    ; Only what the installer made. Someone may have put their own files into the folder.
    ReadRegStr $2 HKCU "${UNINSTALL}" "InstallLocation"
    ${For} $1 1 40
        RMDir /r "$INSTDIR\compiler\ucrt64"
        ${IfNot} ${FileExists} "$INSTDIR\compiler\ucrt64"
            ${Break}
        ${EndIf}
        Sleep 500
    ${Next}
    RMDir "$INSTDIR\compiler"
    !insertmacro DeleteFile "$INSTDIR\RustBlock.exe"
    !insertmacro DeleteFile "$INSTDIR\LICENSE.txt"
    !insertmacro DeleteFile "$INSTDIR\LICENSES.txt"
    !insertmacro DeleteFile "$INSTDIR\Uninstall.exe"
    SetOutPath "$TEMP"
    RMDir "$INSTDIR"
    ; The rest belongs to the copy that was installed last, which may be in another folder.
    ${If} $2 != ""
    ${AndIf} $2 != $INSTDIR
        Return
    ${EndIf}
    !insertmacro DeleteFile "$SMPROGRAMS\RustBlock.lnk"
    !insertmacro DeleteFile "$DESKTOP\RustBlock.lnk"
    ; Programs that were built. The settings and unsaved work in AppData\Roaming stay.
    RMDir /r "$LOCALAPPDATA\RustBlock"
    DeleteRegKey HKCU "${CLASSES}\RustBlock.Code"
    DeleteRegValue HKCU "${CLASSES}\.cpp\OpenWithProgids" "RustBlock.Code"
    DeleteRegValue HKCU "${CLASSES}\.py\OpenWithProgids" "RustBlock.Code"
    DeleteRegKey HKCU "${UNINSTALL}"
    System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
SectionEnd
