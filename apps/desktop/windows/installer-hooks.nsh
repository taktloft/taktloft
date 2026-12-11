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
;
; ASCII only: makensis reads an include without a byte-order mark in the system code page.

!include LogicLib.nsh
!include nsDialogs.nsh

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
