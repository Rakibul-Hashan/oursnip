; Additions to Tauri's installer (bundle.windows.nsis.installerHooks).
;
; 1. After "Run anyway" in the SmartScreen warning, Windows does not let the
;    installer come to the front: it opened behind the browser and only its
;    taskbar button blinked. So the first page is kept on top until "Next".
; 2. A clear message on computers that OurSnip cannot run on, instead of an
;    installed app that does not start.

!include "WinVer.nsh"
!include "LogicLib.nsh"
!include "x64.nsh"
!include "nsDialogs.nsh"

!define OS_HWND_TOPMOST -1
!define OS_HWND_NOTOPMOST -2
; SWP_NOSIZE | SWP_NOMOVE | SWP_SHOWWINDOW
!define OS_SWP 0x43

; All of these are used up by the first page that follows: the welcome page.
!define MUI_CUSTOMFUNCTION_GUIINIT OurSnipGuiInit
!define MUI_PAGE_CUSTOMFUNCTION_SHOW OurSnipWelcomeShow
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE OurSnipWelcomeLeave

Function OurSnipGuiInit
  ${IfNot} ${AtLeastWin10}
    MessageBox MB_OK|MB_ICONSTOP|MB_SETFOREGROUND|MB_TOPMOST "OurSnip needs Windows 10 or 11.$\r$\nThis computer has an older version of Windows."
    Quit
  ${EndIf}
  ${IfNot} ${RunningX64}
    MessageBox MB_OK|MB_ICONSTOP|MB_SETFOREGROUND|MB_TOPMOST "OurSnip needs a 64-bit version of Windows.$\r$\nThis computer runs the 32-bit version."
    Quit
  ${EndIf}
  ; Windows 10 on ARM can only run 32-bit programs for Intel processors.
  ${If} ${IsNativeARM64}
  ${AndIfNot} ${AtLeastBuild} 22000
    MessageBox MB_OK|MB_ICONSTOP|MB_SETFOREGROUND|MB_TOPMOST "On computers with an ARM processor, OurSnip needs Windows 11."
    Quit
  ${EndIf}
FunctionEnd

Function OurSnipWelcomeShow
  System::Call 'user32::SetWindowPos(p $HWNDPARENT, p ${OS_HWND_TOPMOST}, i 0, i 0, i 0, i 0, i ${OS_SWP})'
  ; The window is only shown after this function, so finish a moment later.
  ${NSD_CreateTimer} OurSnipToFront 250
FunctionEnd

Function OurSnipToFront
  ${NSD_KillTimer} OurSnipToFront
  Push $0
  Push $1
  Push $2
  System::Call 'user32::IsIconic(p $HWNDPARENT) i .r0'
  ${If} $0 <> 0
    ShowWindow $HWNDPARENT 9 ; SW_RESTORE
  ${EndIf}
  ; Only the app in front may pass the focus on, so join its input for a moment.
  System::Call 'user32::GetForegroundWindow() p .r0'
  System::Call 'user32::GetWindowThreadProcessId(p r0, p 0) i .r1'
  System::Call 'kernel32::GetCurrentThreadId() i .r2'
  ${If} $1 <> 0
  ${AndIf} $1 <> $2
    System::Call 'user32::AttachThreadInput(i r2, i r1, i 1)'
  ${EndIf}
  System::Call 'user32::BringWindowToTop(p $HWNDPARENT)'
  System::Call 'user32::SetForegroundWindow(p $HWNDPARENT)'
  ${If} $1 <> 0
  ${AndIf} $1 <> $2
    System::Call 'user32::AttachThreadInput(i r2, i r1, i 0)'
  ${EndIf}
  System::Call 'user32::SetWindowPos(p $HWNDPARENT, p ${OS_HWND_TOPMOST}, i 0, i 0, i 0, i 0, i ${OS_SWP})'
  Pop $2
  Pop $1
  Pop $0
FunctionEnd

Function OurSnipWelcomeLeave
  System::Call 'user32::SetWindowPos(p $HWNDPARENT, p ${OS_HWND_NOTOPMOST}, i 0, i 0, i 0, i 0, i ${OS_SWP})'
FunctionEnd
