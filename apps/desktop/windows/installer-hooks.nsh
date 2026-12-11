; SPDX-FileCopyrightText: 2026 Andreas Strasser
; SPDX-License-Identifier: GPL-3.0-or-later
;
; Hooks into the Windows installer that Tauri makes (tauri.bundle.json: bundle > windows >
; nsis > installerHooks), issue #383: the opt-out download of Surge XT.
;
; Tauri's installer.nsi (tauri-bundler 2.10.4, the bundler of @tauri-apps/cli 2.12.4)
; includes this file near its top, after MUI2.nsh and before its pages, and inserts the
; macro NSIS_HOOK_POSTINSTALL at the end of its Install section.
;
; 1. A checkbox on the welcome page, checked: "Download Surge XT (synthesizer, about
;    300 MB)". MUI_PAGE_CUSTOMFUNCTION_SHOW and _LEAVE defined here are taken by the first
;    page macro after them, which is Tauri's MUI_PAGE_WELCOME (Tauri sets only _PRE there).
;    If a later Tauri sets _SHOW or _LEAVE for that page too, makensis stops with "already
;    defined": then this has to move.
; 2. After the files are copied: checked, the app installs Surge XT into the user's standard
;    plugin folder (`%LOCALAPPDATA%\Programs\Common\CLAP`, #510), where other music programs
;    find it too: it downloads it, or moves an install over from Taktloft's old own folder
;    (`--fetch-instrument surge-xt`; its progress lines go into the installer's details).
;    Exit status 2 means: installed, but another Surge XT is on the computer, which was left
;    as it is; a note says the versions may differ (the paths are in the details). Unchecked,
;    the app is told not to offer it at its first start (`--decline-instrument surge-xt`). A
;    failed download doesn't fail the installation: the app offers it again at its first
;    start.
; Passive and silent installs (updates) skip both; the app then asks at its first start,
; unless Surge XT is installed or was declined.
; 3. The uninstaller (#518): the plugins now live in the shared plugin folder, so the
;    uninstaller doesn't remove them with the application data. A page before Tauri's
;    confirmation page lists what Taktloft installed (`--list-instruments FILE`: it is the
;    plugin folders' marker files that say so; a Surge XT the user installed has none and is
;    never listed) with an option "Also remove the plugins Taktloft downloaded", off by
;    default, which selects all of them, and a list where each one can be selected or cleared.
;    The page leaves the chosen ids in a file; `NSIS_HOOK_PREUNINSTALL` runs
;    `--remove-instrument ID` for each (before the program is deleted), so cancelling at the
;    confirmation page removes nothing. No page for silent, passive (`/P`) and update
;    (`/UPDATE`) uninstalls, and none when nothing was installed by Taktloft.
;
; ASCII only: makensis reads an include without a byte-order mark in the system code page.

!include LogicLib.nsh
!include nsDialogs.nsh
!include WinMessages.nsh

Var TaktloftSurgeBox
; "1" once the box was unchecked on the welcome page.
Var TaktloftSurgeDeclined

!define MUI_PAGE_CUSTOMFUNCTION_SHOW TaktloftWelcomeShow
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE TaktloftWelcomeLeave

Function TaktloftWelcomeShow
  ${If} $LANGUAGE = 1031
    StrCpy $1 "Surge XT herunterladen (Synthesizer, etwa 300 MB)"
  ${Else}
    StrCpy $1 "Download Surge XT (synthesizer, about 300 MB)"
  ${EndIf}
  ; Below the welcome text, in its column (MUI2's welcome page is nsDialogs, 120u from the
  ; left).
  ${NSD_CreateCheckbox} 120u 172u 195u 12u $1
  Pop $TaktloftSurgeBox
  SetCtlColors $TaktloftSurgeBox "" "FFFFFF"
  ${If} $TaktloftSurgeDeclined != 1
    ${NSD_Check} $TaktloftSurgeBox
  ${EndIf}
FunctionEnd

Function TaktloftWelcomeLeave
  ${NSD_GetState} $TaktloftSurgeBox $1
  ${If} $1 = ${BST_CHECKED}
    StrCpy $TaktloftSurgeDeclined 0
  ${Else}
    StrCpy $TaktloftSurgeDeclined 1
  ${EndIf}
FunctionEnd

; ---- The uninstaller's page: remove the plugins Taktloft downloaded? (#518) ------------------

Var TaktloftPlugBox
Var TaktloftPlugList
Var TaktloftPlugCount

; The app writes what it installed here (two lines per plugin: its id, then a description,
; UTF-16); the page writes the ids to remove into the second file, one per line.
!define TAKTLOFT_PLUGIN_LIST "$TEMP\taktloft-plugins.txt"
!define TAKTLOFT_PLUGIN_REMOVE "$TEMP\taktloft-plugins-remove.txt"
; A multi-selection list box: child, visible, tab stop, vertical scroll, border, notify,
; multiple selection, strings, no integral height.
!define TAKTLOFT_LISTBOX_STYLE 0x50A10149
!define TAKTLOFT_WS_EX_CLIENTEDGE 0x200
!define TAKTLOFT_LB_SETSEL 0x0185
!define TAKTLOFT_LB_GETSEL 0x0187

UninstPage custom un.TaktloftPluginsShow un.TaktloftPluginsLeave

; Takes a line from the stack and gives it back without its line break.
Function un.TaktloftTrim
  Exch $0
  Push $1
  ${Do}
    StrCpy $1 $0 1 -1
    ${If} $1 == "$\r"
    ${OrIf} $1 == "$\n"
      StrCpy $0 $0 -1
    ${Else}
      ${ExitDo}
    ${EndIf}
  ${Loop}
  Pop $1
  Exch $0
FunctionEnd

; Takes a switch (`/P`) from the stack, gives back 1 if the uninstaller was started with it
; as a word of its own, else 0.
Function un.TaktloftHasSwitch
  Exch $0
  Push $1
  Push $2
  Push $3
  Push $4
  StrLen $1 $0
  StrCpy $2 0
  ${Do}
    StrCpy $3 $CMDLINE $1 $2
    ${If} $3 == ""
      StrCpy $0 0
      ${ExitDo}
    ${EndIf}
    ${If} $3 == $0
      IntOp $4 $2 + $1
      StrCpy $4 $CMDLINE 1 $4
      ${If} $4 == ""
      ${OrIf} $4 == " "
        StrCpy $0 1
        ${ExitDo}
      ${EndIf}
    ${EndIf}
    IntOp $2 $2 + 1
  ${Loop}
  Pop $4
  Pop $3
  Pop $2
  Pop $1
  Exch $0
FunctionEnd

Function un.TaktloftPluginsShow
  ; Updates and unattended uninstalls ask nothing and remove nothing.
  ${If} ${Silent}
    Abort
  ${EndIf}
  Push "/P"
  Call un.TaktloftHasSwitch
  Pop $0
  ${If} $0 = 1
    Abort
  ${EndIf}
  Push "/UPDATE"
  Call un.TaktloftHasSwitch
  Pop $0
  ${If} $0 = 1
    Abort
  ${EndIf}
  Delete "${TAKTLOFT_PLUGIN_REMOVE}"
  Delete "${TAKTLOFT_PLUGIN_LIST}"
  nsExec::ExecToLog '"$INSTDIR\${MAINBINARYNAME}.exe" --list-instruments "${TAKTLOFT_PLUGIN_LIST}"'
  Pop $0
  ; How many did Taktloft install? None: no page.
  StrCpy $TaktloftPlugCount 0
  ClearErrors
  FileOpen $1 "${TAKTLOFT_PLUGIN_LIST}" r
  ${If} ${Errors}
    Abort
  ${EndIf}
  FileSeek $1 2 SET
  ${Do}
    FileReadUTF16LE $1 $2
    ${If} ${Errors}
      ${ExitDo}
    ${EndIf}
    FileReadUTF16LE $1 $3
    IntOp $TaktloftPlugCount $TaktloftPlugCount + 1
  ${Loop}
  FileClose $1
  ${If} $TaktloftPlugCount = 0
    Abort
  ${EndIf}

  ${If} $LANGUAGE = 1031
    !insertmacro MUI_HEADER_TEXT "Von Taktloft geladene Plugins" "Behalten oder entfernen."
    StrCpy $5 "Taktloft hat diese Plugins in deinen Plugin-Ordner geladen. Andere Musikprogramme nutzen sie vielleicht, darum bleiben sie, wenn du sie nicht entfernen willst."
    StrCpy $6 "Auch die von Taktloft geladenen Plugins entfernen"
    StrCpy $7 "Zu entfernen (jedes Plugin einzeln waehlbar):"
  ${Else}
    !insertmacro MUI_HEADER_TEXT "Plugins downloaded by Taktloft" "Keep or remove them."
    StrCpy $5 "Taktloft downloaded these plugins into your plugin folder. Other music programs may use them, so they stay unless you choose to remove them."
    StrCpy $6 "Also remove the plugins Taktloft downloaded"
    StrCpy $7 "To be removed (select or clear each plugin):"
  ${EndIf}
  nsDialogs::Create 1018
  Pop $0
  ${If} $0 == error
    Abort
  ${EndIf}
  ${NSD_CreateLabel} 0 0 100% 26u $5
  Pop $0
  ${NSD_CreateCheckbox} 0 30u 100% 12u $6
  Pop $TaktloftPlugBox
  ${NSD_OnClick} $TaktloftPlugBox un.TaktloftPluginsAll
  ${NSD_CreateLabel} 0 48u 100% 10u $7
  Pop $0
  nsDialogs::CreateControl LISTBOX ${TAKTLOFT_LISTBOX_STYLE} ${TAKTLOFT_WS_EX_CLIENTEDGE} 0 60u 100% 56u ""
  Pop $TaktloftPlugList
  ; Nothing is selected: removing is the user's choice.
  FileOpen $1 "${TAKTLOFT_PLUGIN_LIST}" r
  FileSeek $1 2 SET
  ${Do}
    FileReadUTF16LE $1 $2
    ${If} ${Errors}
      ${ExitDo}
    ${EndIf}
    FileReadUTF16LE $1 $3
    Push $3
    Call un.TaktloftTrim
    Pop $3
    ${NSD_LB_AddString} $TaktloftPlugList $3
  ${Loop}
  FileClose $1
  nsDialogs::Show
FunctionEnd

; The option selects all plugins, or clears the selection; each can then be changed.
Function un.TaktloftPluginsAll
  ${NSD_GetState} $TaktloftPlugBox $0
  ${If} $0 = ${BST_CHECKED}
    StrCpy $0 1
  ${Else}
    StrCpy $0 0
  ${EndIf}
  StrCpy $1 0
  ${While} $1 < $TaktloftPlugCount
    SendMessage $TaktloftPlugList ${TAKTLOFT_LB_SETSEL} $0 $1
    IntOp $1 $1 + 1
  ${EndWhile}
FunctionEnd

; Leaving the page: the ids of the selected plugins go into the removal file. Nothing is
; removed yet.
Function un.TaktloftPluginsLeave
  Delete "${TAKTLOFT_PLUGIN_REMOVE}"
  FileOpen $4 "${TAKTLOFT_PLUGIN_REMOVE}" w
  FileOpen $1 "${TAKTLOFT_PLUGIN_LIST}" r
  FileSeek $1 2 SET
  StrCpy $5 0
  ${Do}
    FileReadUTF16LE $1 $2
    ${If} ${Errors}
      ${ExitDo}
    ${EndIf}
    FileReadUTF16LE $1 $3
    SendMessage $TaktloftPlugList ${TAKTLOFT_LB_GETSEL} $5 0 $6
    ${If} $6 > 0
      Push $2
      Call un.TaktloftTrim
      Pop $2
      FileWrite $4 "$2$\r$\n"
    ${EndIf}
    IntOp $5 $5 + 1
  ${Loop}
  FileClose $1
  FileClose $4
FunctionEnd

; At the start of the uninstall proper (the program is still there): removes what was chosen.
; Taktloft takes away only what it installed itself.
!macro NSIS_HOOK_PREUNINSTALL
  ${If} ${FileExists} "${TAKTLOFT_PLUGIN_REMOVE}"
    FileOpen $0 "${TAKTLOFT_PLUGIN_REMOVE}" r
    ${Do}
      FileRead $0 $1
      ${If} ${Errors}
        ${ExitDo}
      ${EndIf}
      Push $1
      Call un.TaktloftTrim
      Pop $1
      ${If} $1 != ""
        ${If} $LANGUAGE = 1031
          DetailPrint "$1 wird entfernt ..."
        ${Else}
          DetailPrint "Removing $1 ..."
        ${EndIf}
        nsExec::ExecToLog '"$INSTDIR\${MAINBINARYNAME}.exe" --remove-instrument "$1"'
        Pop $2
      ${EndIf}
    ${Loop}
    FileClose $0
  ${EndIf}
  Delete "${TAKTLOFT_PLUGIN_REMOVE}"
  Delete "${TAKTLOFT_PLUGIN_LIST}"
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ${If} $PassiveMode <> 1
  ${AndIfNot} ${Silent}
    ${If} $TaktloftSurgeDeclined = 1
      nsExec::ExecToLog '"$INSTDIR\${MAINBINARYNAME}.exe" --decline-instrument surge-xt'
      Pop $1
    ${Else}
      ${If} $LANGUAGE = 1031
        DetailPrint "Surge XT wird heruntergeladen (etwa 300 MB) ..."
      ${Else}
        DetailPrint "Downloading Surge XT (about 300 MB) ..."
      ${EndIf}
      nsExec::ExecToLog '"$INSTDIR\${MAINBINARYNAME}.exe" --fetch-instrument surge-xt'
      Pop $1
      ${If} $1 = 2
        ${If} $LANGUAGE = 1031
          MessageBox MB_OK|MB_ICONINFORMATION "Auf diesem Computer ist schon ein anderes Surge XT installiert. Taktloft hat sein eigenes daneben installiert und das andere nicht veraendert. Sind die Versionen verschieden, koennen Songs anders klingen und gespeicherte Presets sich nicht in beiden laden lassen. Wo das andere liegt, steht in den Details der Installation." /SD IDOK
        ${Else}
          MessageBox MB_OK|MB_ICONINFORMATION "Another Surge XT is already installed on this computer. Taktloft installed its own next to it and left the other one as it is. If the versions differ, songs can sound different, and presets saved with one may not load in the other. The installation details say where the other one is." /SD IDOK
        ${EndIf}
      ${ElseIf} $1 != 0
        ${If} $LANGUAGE = 1031
          DetailPrint "Surge XT wurde nicht installiert. Taktloft bietet es beim ersten Start noch einmal an."
        ${Else}
          DetailPrint "Surge XT was not installed. Taktloft offers it again when it starts."
        ${EndIf}
      ${EndIf}
    ${EndIf}
  ${EndIf}
!macroend
