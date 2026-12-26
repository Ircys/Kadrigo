; Kadrigo installer, built by scripts/build-windows.sh.
Unicode true
!include "MUI2.nsh"
!include "FileFunc.nsh"

!define NAME "Kadrigo"
!define UNINSTALL_KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${NAME}"
!define WEBVIEW_KEY "Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"

; "1" when the app updates itself: started with /UPDATE, no questions, and the app opens again at the end.
Var Updating

Name "${NAME}"
OutFile "${OUT}"
; For the current user only, so Windows does not ask for administrator rights.
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\${NAME}"
SetCompressor /SOLID lzma

!define MUI_ICON "..\src-tauri\icons\icon.ico"
!define MUI_UNICON "..\src-tauri\icons\icon.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\kadrigo.exe"
!define MUI_FINISHPAGE_SHOWREADME ""
!define MUI_FINISHPAGE_SHOWREADME_TEXT "$(TextShortcut)"
!define MUI_FINISHPAGE_SHOWREADME_FUNCTION DesktopShortcut
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipInUpdate
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE CheckFolder
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!define MUI_PAGE_CUSTOMFUNCTION_PRE SkipInUpdate
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"
!insertmacro MUI_LANGUAGE "Polish"

; Windows decides which one is shown.
LangString TextShortcut ${LANG_ENGLISH} "Create a desktop shortcut"
LangString TextShortcut ${LANG_POLISH} "Utwórz skrót na pulpicie"
LangString TextOpen ${LANG_ENGLISH} "Kadrigo is open. Close it, then click Retry."
LangString TextOpen ${LANG_POLISH} "Kadrigo jest otwarte. Zamknij program i kliknij Ponów próbę."
LangString TextStillOpen ${LANG_ENGLISH} "Kadrigo is open, so nothing was changed."
LangString TextStillOpen ${LANG_POLISH} "Kadrigo jest otwarte, więc nic nie zostało zmienione."
LangString TextNoAccess ${LANG_ENGLISH} "Windows does not allow saving in this folder:$\r$\n$INSTDIR$\r$\n$\r$\nChoose another one."
LangString TextNoAccess ${LANG_POLISH} "Windows nie pozwala zapisywać w tym folderze:$\r$\n$INSTDIR$\r$\n$\r$\nWybierz inny."
LangString TextBadName ${LANG_ENGLISH} "This folder name has letters that Kadrigo cannot use here:$\r$\n$INSTDIR$\r$\n$\r$\nChoose a folder with a simpler name."
LangString TextBadName ${LANG_POLISH} "Nazwa folderu zawiera znaki, których Kadrigo nie może tu użyć:$\r$\n$INSTDIR$\r$\n$\r$\nWybierz folder o prostszej nazwie."
LangString TextWebView ${LANG_ENGLISH} "Kadrigo also needs the free Microsoft Edge WebView2 component.$\r$\nOpen the Microsoft download page?"
LangString TextWebView ${LANG_POLISH} "Kadrigo potrzebuje jeszcze darmowego składnika Microsoft Edge WebView2.$\r$\nOtworzyć stronę Microsoftu z plikiem do pobrania?"
LangString TextHistory ${LANG_ENGLISH} "Delete your description history too?"
LangString TextHistory ${LANG_POLISH} "Usunąć także historię opisów?"

; Program files only, without settings and the API key.
!macro RemoveProgram DIR EXE
  Delete "${DIR}\${EXE}"
  Delete "${DIR}\WebView2Loader.dll"
  Delete "${DIR}\LICENSE"
  Delete "${DIR}\THIRD-PARTY-LICENSES.txt"
  Delete "${DIR}\uninstall.exe"
  RMDir /r "${DIR}\ffmpeg"
  RMDir /r "${DIR}\exiftool"
  RMDir "${DIR}"
!macroend

; Windows does not replace the file of a program that is open. Expects its folder in $0.
!macro WaitUntilClosed UN
Function ${UN}WaitUntilClosed
  StrCpy $2 0
  check:
  IfFileExists "$0\kadrigo.exe" 0 done
  ClearErrors
  FileOpen $1 "$0\kadrigo.exe" a
  IfErrors 0 closed
    ; The app that started the update is just closing.
    StrCmp $Updating 1 0 ask
    IntCmp $2 60 ask
    IntOp $2 $2 + 1
    Sleep 500
    Goto check
    ask:
    MessageBox MB_RETRYCANCEL|MB_ICONEXCLAMATION "$(TextOpen)" /SD IDCANCEL IDRETRY check
    SetErrorLevel 2
    Abort "$(TextStillOpen)"
  closed:
  FileClose $1
  done:
FunctionEnd
!macroend
!insertmacro WaitUntilClosed ""
!insertmacro WaitUntilClosed "un."

Function SkipInUpdate
  StrCmp $Updating 1 0 +2
    Abort
FunctionEnd

Function .onInstSuccess
  StrCmp $Updating 1 0 +2
    Exec '"$INSTDIR\kadrigo.exe"'
FunctionEnd

Function DesktopShortcut
  CreateShortcut "$DESKTOP\${NAME}.lnk" "$INSTDIR\kadrigo.exe"
FunctionEnd

; An update suggests the place where the app already is.
Function .onInit
  ${GetParameters} $0
  ClearErrors
  ${GetOptions} $0 "/UPDATE" $1
  IfErrors +2
    StrCpy $Updating 1
  StrCmp $INSTDIR "$LOCALAPPDATA\Programs\${NAME}" 0 done
  ReadRegStr $0 HKCU "${UNINSTALL_KEY}" "InstallLocation"
  IfFileExists "$0\kadrigo.exe" 0 done
  StrCpy $INSTDIR $0
  done:
FunctionEnd

; In a folder with other files, or on a bare drive, the app gets a subfolder, because
; updating and uninstalling remove its ffmpeg and exiftool folders.
Function OwnFolder
  StrCpy $1 $INSTDIR 1 -1
  StrCmp $1 "\" 0 +2
    StrCpy $INSTDIR $INSTDIR -1
  IfFileExists "$INSTDIR\kadrigo.exe" done
  StrLen $1 $INSTDIR
  IntCmp $1 3 append append
  FindFirst $0 $1 "$INSTDIR\*.*"
  next:
    StrCmp $1 "" empty
    StrCmp $1 "." skip
    StrCmp $1 ".." skip
    FindClose $0
    Goto append
  skip:
    FindNext $0 $1
    Goto next
  empty:
    FindClose $0
    Goto done
  append:
    StrCpy $INSTDIR "$INSTDIR\${NAME}"
  done:
FunctionEnd

Function CheckFolder
  Call OwnFolder
  ClearErrors
  CreateDirectory "$INSTDIR"
  FileOpen $0 "$INSTDIR\.write-test" w
  IfErrors 0 writable
    MessageBox MB_OK|MB_ICONEXCLAMATION "$(TextNoAccess)"
    Abort
  writable:
  FileClose $0
  Delete "$INSTDIR\.write-test"

  ; ExifTool needs a path that fits the system code page, at least in its short form.
  GetFullPathName /SHORT $1 "$INSTDIR"
  StrCpy $2 0
  System::Call 'kernel32::WideCharToMultiByte(i 0, i 0x400, w r1, i -1, p 0, i 0, p 0, *i .r2)'
  RMDir "$INSTDIR"
  StrCmp $2 0 done
    MessageBox MB_OK|MB_ICONEXCLAMATION "$(TextBadName)"
    Abort
  done:
FunctionEnd

Section "Install"
  StrCmp $Updating 1 0 +2
    SetAutoClose true
  ; The folder page undoes the change made in CheckFolder.
  Call OwnFolder

  StrCpy $0 $INSTDIR
  Call WaitUntilClosed
  ReadRegStr $0 HKCU "${UNINSTALL_KEY}" "InstallLocation"
  Call WaitUntilClosed

  ; After moving to another folder the old copy of the program goes away.
  ReadRegStr $0 HKCU "${UNINSTALL_KEY}" "InstallLocation"
  StrCmp $0 "" same_place
  StrCmp $0 "$INSTDIR" same_place
  IfFileExists "$0\kadrigo.exe" 0 same_place
    !insertmacro RemoveProgram $0 kadrigo.exe
    Delete "$DESKTOP\${NAME}.lnk"
  same_place:

  SetOutPath "$INSTDIR"
  File "${STAGE}\kadrigo.exe"
  File "${STAGE}\WebView2Loader.dll"
  File "${STAGE}\LICENSE"
  File "${STAGE}\THIRD-PARTY-LICENSES.txt"
  RMDir /r "$INSTDIR\ffmpeg"
  RMDir /r "$INSTDIR\exiftool"
  File /r "${STAGE}\ffmpeg"
  File /r "${STAGE}\exiftool"
  WriteUninstaller "$INSTDIR\uninstall.exe"
  CreateShortcut "$SMPROGRAMS\${NAME}.lnk" "$INSTDIR\kadrigo.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayName" "${NAME}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "DisplayIcon" "$INSTDIR\kadrigo.exe"
  WriteRegStr HKCU "${UNINSTALL_KEY}" "UninstallString" '"$INSTDIR\uninstall.exe"'
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTALL_KEY}" "NoRepair" 1

  ; WebView2 draws the app window: it is part of Windows 11 and usually of Windows 10.
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\${WEBVIEW_KEY}" "pv"
  StrCmp $0 "" 0 webview_ok
  ReadRegStr $0 HKCU "Software\${WEBVIEW_KEY}" "pv"
  StrCmp $0 "" 0 webview_ok
  MessageBox MB_YESNO|MB_ICONINFORMATION "$(TextWebView)" /SD IDNO IDNO webview_ok
  ExecShell "open" "https://developer.microsoft.com/microsoft-edge/webview2/"
  webview_ok:
SectionEnd

Section "Uninstall"
  StrCpy $0 $INSTDIR
  Call un.WaitUntilClosed
  !insertmacro RemoveProgram $INSTDIR kadrigo.exe
  Delete "$SMPROGRAMS\${NAME}.lnk"
  Delete "$DESKTOP\${NAME}.lnk"
  ; Previews, window settings and the stored API keys.
  RMDir /r "$LOCALAPPDATA\io.github.ircys.kadrigo"
  nsExec::Exec 'cmdkey /delete:claude-api-key.Kadrigo'
  nsExec::Exec 'cmdkey /delete:gemini-api-key.Kadrigo'
  nsExec::Exec 'cmdkey /delete:openai-api-key.Kadrigo'
  IfFileExists "$APPDATA\io.github.ircys.kadrigo\history.db" 0 no_history
  MessageBox MB_YESNO|MB_ICONQUESTION|MB_DEFBUTTON2 "$(TextHistory)" /SD IDNO IDNO no_history
    RMDir /r "$APPDATA\io.github.ircys.kadrigo"
  no_history:
  DeleteRegKey HKCU "${UNINSTALL_KEY}"
SectionEnd
