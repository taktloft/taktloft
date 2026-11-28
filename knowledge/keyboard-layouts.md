---
updated: 2026-11-28
area: platforms, users
---

# Keyboard layouts and shortcuts in a webview

**Summary:** In the browser, `KeyboardEvent.key` is the character the layout produces and
`KeyboardEvent.code` the physical key, named after its US QWERTY position. On German QWERTZ
the key labelled Z has `code` "KeyY" and `key` "z"; shortcuts defined on `key` therefore
follow the labels, which is what users expect for Ctrl+Z. AltGr types characters on many
layouts; on Linux and in WebView2 on Windows it arrives as its own key (`key` "AltGraph")
without Ctrl or Alt (on Windows after a synthetic ControlLeft keydown), so neither AltGraph
nor Ctrl+Alt must be a shortcut. WebKitGTK reports Shift+Tab with `key` "Unidentified"
(repaired in `ui/src/keyfix.ts`).

**Used by:** [ADR 0004](../docs/adr/0004-layout-and-rendering.md), `ui/src/input.ts`,
`ui/scripts/keyboard.mjs`, `ui/src/keyfix.ts`, `docs/PLAN.md` §5.5 (complaint 7)

**Related:** [tauri-webview](tauri-webview.md) (the webviews the events come from),
[guitar-pro-user-complaints](guitar-pro-user-complaints.md) (shortcuts breaking on
non-English layouts), [guitar-pro-tab-entry](guitar-pro-tab-entry.md) (GP8's own shortcuts)

## Findings

- `code` "represents a physical key on the keyboard (as opposed to the character generated
  by pressing the key)" and "isn't altered by keyboard layout or the state of the modifier
  keys"; to know the character, use `key`. **verified**:
  [MDN KeyboardEvent.code](https://developer.mozilla.org/en-US/docs/Web/API/KeyboardEvent/code),
  checked 2026-11-11
- `key` is "the value of the key pressed by the user, taking into consideration the state of
  modifier keys such as Shift as well as the keyboard locale and layout". **verified**:
  [MDN KeyboardEvent.key](https://developer.mozilla.org/en-US/docs/Web/API/KeyboardEvent/key),
  checked 2026-11-11
- Code names follow the US layout: KeyZ is "Labelled w on an AZERTY (e.g., French) keyboard,
  and y on a QWERTZ (e.g., German) keyboard"; KeyY is "Labelled z on a QWERTZ" keyboard.
  AltRight "is the only functional key that does not generate the same key value for every
  locale": "Alt" in some, "AltGraph" in others. **verified**:
  [UI Events code values](https://www.w3.org/TR/uievents-code/) (Recommendation 2025-04-22),
  checked 2026-11-11
- AltGraph is "used to enable the ISO Level 3 shift modifier"; AltGr is a glyph modifier like
  Shift. **verified**: [UI Events key values](https://www.w3.org/TR/uievents-key/), checked
  2026-11-11
- WebView2 157 on Windows 11, German layout, real key presses: AltGr gives a `ControlLeft`
  keydown (`ctrlKey` true) and then an "AltGraph" keydown (`code` "AltRight", `altGraph` true,
  `ctrlKey` and `altKey` false); AltGr+Q then gives "@" / "KeyQ" and AltGr+7 "{" / "Digit7",
  both with `ctrlKey` and `altKey` false and `altGraph` true. Ctrl+Z gives "z" / "KeyY", Ctrl+Y
  "y" / "KeyZ", Ctrl++ "+" / "BracketRight", Ctrl+- "-" / "Slash", Ctrl+Shift+Z "Z" / "KeyY".
  So the widely repeated "Windows reports AltGr as Ctrl+Alt" doesn't hold for the characters'
  key events in WebView2; only the extra ControlLeft keydown remains of it. **verified**: own
  test, `taktloft-desktop --keyboard-test`, 2026-11-13
- WebKitGTK with the X11 layout "de" (real key presses through XTEST): Ctrl+Z gives `key`
  "z", `code` "KeyY"; Ctrl+Y gives "y" / "KeyZ"; Ctrl++ gives "+" / "BracketRight"; Ctrl+-
  gives "-" / "Slash"; AltGr+Q gives a separate "AltGraph" keydown (code "Unidentified")
  followed by "@" / "KeyQ" with `ctrlKey` and `altKey` false; AltGr+7 gives "{", AltGr+Z
  "←", Shift+7 "/". **verified**: own test, `taktloft-desktop --keyboard-test` with
  `setxkbmap de` and `xdotool key`, 2026-11-11
- WebKitGTK 2.52.6 (US layout, XTEST key presses): Shift+Tab and Ctrl+Shift+Tab arrive with
  `key` "Unidentified" and `code` "Tab" (GTK maps Shift+Tab to the keysym ISO_Left_Tab, which
  WebKitGTK doesn't name); Ctrl+Tab, Ctrl+N, Ctrl+W, Ctrl+PageUp/PageDown arrive normally and
  aren't taken by the webview. Chromium gives `key` "Tab". **verified**: own test (capture
  listener read through tauri-driver), 2026-11-20
- On French AZERTY the top row types `& é " ' ( - è _ ç à` unshifted; digits need Shift
  (`key` "1" with Shift on `code` "Digit1"). **reported**: common knowledge of the layout;
  our handling tested only with synthetic events (Chromium), 2026-11-11

## Dead ends

- `xdotool key --window ID …` sends synthetic X events, which GTK/WebKitGTK ignore; use
  XTEST (`xdotool key` without `--window`) after activating the window. (2026-11-11)

## Open questions

- A real AZERTY keyboard on Windows (QWERTZ done, 2026-11-13).
- Shortcuts shown in menus need the label of the user's layout (plan §5.5); the Keyboard
  Map API (`navigator.keyboard.getLayoutMap()`) exists in Chromium but not in WebKit
  (unverified; to check in M1).

## Changelog

- 2026-11-11: created in spike S2 (shortcut rules, QWERTZ test on Linux)
- 2026-11-13: QWERTZ and AltGr on Windows (WebView2) verified; the Ctrl+Alt claim corrected
- 2026-11-20: Shift+Tab is "Unidentified" in WebKitGTK; the open question on
  `getLayoutMap()` left as is (unchecked since 2026-11-11)
- 2026-11-28: linked guitar-pro-tab-entry; reviewed, nothing outdated
