// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Keyboard shortcuts that work on every keyboard layout (plan §5.5, complaint 7; ADR 0004).
//
// Rules:
// - A shortcut is defined on the **character** the key produces (`KeyboardEvent.key`), so
//   Ctrl+Z is the key labelled Z on QWERTY, QWERTZ and AZERTY alike. On German QWERTZ that
//   key sits where Y is on US QWERTY; binding the physical key (`code`) would put undo on
//   the key labelled Y.
// - Layouts that don't produce Latin letters (Cyrillic, Greek, …) fall back to the physical
//   key, as US QWERTY would label it, so Ctrl+Z still works there.
// - **AltGr is never part of a shortcut.** On Windows, AltGr arrives as Ctrl+Alt; on German
//   QWERTZ it types @ € { [ ] } \ ~ |. Any key pressed with Ctrl+Alt is text.
// - Symbols are matched as characters too: "+" is its own key on QWERTZ and Shift+"=" on
//   QWERTY; both give "+".

export type Action =
  | { kind: "digit"; digit: number }
  | { kind: "move"; dx: number; dy: number; bar: boolean; extend: boolean }
  | { kind: "delete" }
  | { kind: "undo" }
  | { kind: "redo" }
  | { kind: "zoom"; factor: number }
  | { kind: "zoomReset" }
  | { kind: "play" }
  | { kind: "loop" }
  | { kind: "toggleView" }
  | { kind: "clearSelection" }
  | { kind: "open" };

/** The character (lower case) or key name a shortcut is matched against. */
export function shortcutKey(event: KeyboardEvent): string {
  const key = event.key;
  if (key.length !== 1) return key; // "ArrowLeft", "Delete", "Enter", …
  const lower = key.toLowerCase();
  if (lower >= " " && lower <= "~") return lower;
  const letter = /^Key([A-Z])$/.exec(event.code);
  if (letter) return letter[1].toLowerCase();
  const digit = /^(?:Digit|Numpad)([0-9])$/.exec(event.code);
  if (digit) return digit[1];
  return lower;
}

export function resolve(event: KeyboardEvent): Action | null {
  if (event.getModifierState("AltGraph") || (event.ctrlKey && event.altKey)) return null;
  const key = shortcutKey(event);
  const command = event.ctrlKey || event.metaKey;
  if (command) {
    switch (key) {
      case "z":
        return event.shiftKey ? { kind: "redo" } : { kind: "undo" };
      case "y":
        return { kind: "redo" };
      case "o":
        return event.shiftKey ? null : { kind: "open" };
      case "+":
      case "=":
        return { kind: "zoom", factor: 1.25 };
      case "-":
        return { kind: "zoom", factor: 0.8 };
      case "0":
        return { kind: "zoomReset" };
      case "ArrowLeft":
        return { kind: "move", dx: -1, dy: 0, bar: true, extend: event.shiftKey };
      case "ArrowRight":
        return { kind: "move", dx: 1, dy: 0, bar: true, extend: event.shiftKey };
      default:
        return null;
    }
  }
  if (event.altKey) return null;
  if (key.length === 1 && key >= "0" && key <= "9") return { kind: "digit", digit: key.charCodeAt(0) - 48 };
  switch (key) {
    case "ArrowLeft":
      return { kind: "move", dx: -1, dy: 0, bar: false, extend: event.shiftKey };
    case "ArrowRight":
      return { kind: "move", dx: 1, dy: 0, bar: false, extend: event.shiftKey };
    case "ArrowUp":
      return event.shiftKey ? null : { kind: "move", dx: 0, dy: -1, bar: false, extend: false };
    case "ArrowDown":
      return event.shiftKey ? null : { kind: "move", dx: 0, dy: 1, bar: false, extend: false };
    case "Delete":
    case "Backspace":
      return { kind: "delete" };
    case " ":
      return { kind: "play" };
    case "l":
      return event.shiftKey ? null : { kind: "loop" };
    case "v":
      return event.shiftKey ? null : { kind: "toggleView" };
    case "Escape":
      return { kind: "clearSelection" };
    default:
      return null;
  }
}
