// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The "Paste special" dialog (plan §5.2, M3): what to paste (everything, rhythm, pitches,
// effects, dynamics), the mode, how often or how many bars to fill, which tracks, drum pieces
// (a filter and a remap) and, between tunings, whether pitch or fret shape is kept. The engine
// does the work (crates/engine/src/edit/paste.rs); this builds the options. It is a modal
// <dialog>: Tab moves through the fields, Enter pastes, Esc cancels. The options are
// remembered until the window closes.

import type { PieceJson } from "./bridge/api";
import { m } from "./i18n";
import { idText, type PasteOptions, type PasteWhat } from "./bridge/protocol";
import type { CopyResult, Transport } from "./bridge/transport";
import type { ScoreView } from "./view";

export interface PasteSpecialDeps {
  view: ScoreView;
  transport: Transport;
  /** The clip copied last in this window, if the UI knows it. */
  clip(): CopyResult | null;
  /** Pastes (the mode is 0 overwrite, 1 insert, 2 merge). */
  paste(mode: number, options: PasteOptions): Promise<void>;
}

export interface PasteSpecial {
  open(): Promise<void>;
  readonly isOpen: boolean;
}

/** What the dialog remembers between uses: not the tracks or the pieces, which follow the clip. */
interface Remembered {
  mode: number;
  what: PasteWhat;
  repeat: number;
  fillBars: number;
  keepPitch: boolean;
  octaves: number;
}

const remembered: Remembered = { mode: 0, what: 0, repeat: 1, fillBars: 0, keepPitch: false, octaves: 0 };

const MODES: [number, () => string][] = [
  [0, () => m.pasteSpecialOverwrite()],
  [1, () => m.pasteSpecialInsert()],
  [2, () => m.pasteSpecialMerge()],
];

const WHATS: [PasteWhat, () => string][] = [
  [0, () => m.pasteSpecialWhatAll()],
  [1, () => m.pasteSpecialWhatRhythm()],
  [2, () => m.pasteSpecialWhatPitches()],
  [3, () => m.pasteSpecialWhatEffects()],
  [4, () => m.pasteSpecialWhatDynamics()],
];

function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  props: Partial<HTMLElementTagNameMap[K]> & { className?: string } = {},
  ...children: (Node | string)[]
): HTMLElementTagNameMap[K] {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
}

export function installPasteSpecial(deps: PasteSpecialDeps): PasteSpecial {
  const { view, transport } = deps;
  let dialog: HTMLDialogElement | null = null;

  /** The drum pieces of the first drum staff among `staves` (for the remap's choices). */
  async function kitPieces(clip: CopyResult | null): Promise<PieceJson[]> {
    const system = view.system;
    const cursor = view.cursorRef();
    const fallback = (clip?.pieces ?? []).map((p) => ({ index: p.piece, name: p.name, midi: 0, line: 0 }));
    const drums = system?.modelStaves.find((s) => s.instrument === 1);
    if (!drums || !cursor) return fallback;
    try {
      const inspection = await transport.inspect({
        cursor: { staff: idText(drums.id), bar: idText(cursor.bar), voice: 0, beat: null, string: 255 },
      });
      return inspection.track?.drumPieces ?? fallback;
    } catch {
      return fallback;
    }
  }

  async function open(): Promise<void> {
    const system = view.system;
    const cursor = view.cursor;
    if (!system || !cursor || dialog) return;
    const clip = deps.clip();
    const kit = await kitPieces(clip);
    const hasDrums = (clip?.pieces.length ?? 0) > 0;
    const hasStrings = !clip || clip.kinds.some((k) => k !== 1);

    // ---- Build -------------------------------------------------------------------------
    const form = el("form", { method: "dialog", className: "paste-special-form" });
    const title = el("h2", { id: "paste-special-title", textContent: m.pasteSpecialTitle() });

    const modeBox = el("fieldset", { className: "paste-special-modes" }, el("legend", { textContent: m.pasteSpecialMode() }));
    const modeRadios = MODES.map(([value, label]) => {
      const input = el("input", { type: "radio", name: "paste-mode", value: String(value), checked: remembered.mode === value });
      modeBox.append(el("label", {}, input, label()));
      return input;
    });

    const whatSelect = el("select", { id: "paste-special-what" });
    for (const [value, label] of WHATS) whatSelect.add(new Option(label(), String(value), false, remembered.what === value));
    const whatNote = el("p", { className: "paste-special-note", textContent: m.pasteSpecialWhatNote() });
    const whatRow = el("label", { className: "paste-special-row" }, m.pasteSpecialWhat(), whatSelect);

    const repeat = el("input", { type: "number", id: "paste-special-repeat", min: "1", max: "999", value: String(remembered.repeat) });
    const fill = el("input", { type: "number", id: "paste-special-fill", min: "0", max: "999", value: String(remembered.fillBars) });
    const repeatRow = el("label", { className: "paste-special-row" }, m.pasteSpecialRepeat(), repeat);
    const fillRow = el("label", { className: "paste-special-row" }, m.pasteSpecialFill(), fill);

    // Tracks: the cursor's staff and as many after it as the clip has staves.
    const staffCount = Math.max(clip?.staves ?? 1, 1);
    const tracksBox = el(
      "fieldset",
      { className: "paste-special-tracks" },
      el("legend", { textContent: m.pasteSpecialTracks() }),
    );
    const perTrack = new Map<number, number>();
    for (const s of system.modelStaves) perTrack.set(s.track, (perTrack.get(s.track) ?? 0) + 1);
    const seen = new Map<number, number>();
    const trackBoxes = system.modelStaves.map((staff, index) => {
      const nth = (seen.get(staff.track) ?? 0) + 1;
      seen.set(staff.track, nth);
      const name = system.tracks[staff.track]?.name ?? String(staff.track + 1);
      const label = (perTrack.get(staff.track) ?? 1) > 1 ? `${name} (${nth})` : name;
      const input = el("input", {
        type: "checkbox",
        checked: index >= cursor.staff && index < cursor.staff + staffCount,
      });
      tracksBox.append(el("label", {}, input, label));
      return input;
    });
    tracksBox.append(el("p", { className: "paste-special-note", textContent: m.pasteSpecialTracksNote() }));

    // Drums: a checkbox per piece of the clip and where it goes.
    const drumBox = el("fieldset", { className: "paste-special-drums" }, el("legend", { textContent: m.pasteSpecialDrums() }));
    drumBox.hidden = !hasDrums;
    const pieceRows = (clip?.pieces ?? []).map((piece) => {
      const keep = el("input", { type: "checkbox", checked: true });
      const target = el("select", { className: "paste-special-remap" });
      target.setAttribute("aria-label", m.pasteSpecialBecomes({ piece: piece.name }));
      target.add(new Option(m.pasteSpecialSamePiece(), "-1"));
      for (const k of kit) if (k.index !== piece.piece) target.add(new Option(k.name, String(k.index)));
      drumBox.append(el("div", { className: "paste-special-piece" }, el("label", {}, keep, piece.name), el("span", { textContent: "→" }), target));
      return { piece: piece.piece, keep, target };
    });
    drumBox.append(el("p", { className: "paste-special-note", textContent: m.pasteSpecialDrumsNote() }));

    // Strings: keep the fret shape or the pitch.
    const stringBox = el("fieldset", { className: "paste-special-strings" }, el("legend", { textContent: m.pasteSpecialStrings() }));
    stringBox.hidden = !hasStrings;
    const shape = el("input", { type: "radio", name: "paste-strings", checked: !remembered.keepPitch });
    const pitch = el("input", { type: "radio", name: "paste-strings", checked: remembered.keepPitch });
    const octaves = el("select", { id: "paste-special-octaves" });
    for (const n of [-2, -1, 0, 1, 2]) octaves.add(new Option(n > 0 ? `+${n}` : String(n), String(n), false, remembered.octaves === n));
    const octaveRow = el("label", { className: "paste-special-row" }, m.pasteSpecialOctaves(), octaves);
    stringBox.append(
      el("label", {}, shape, m.pasteSpecialKeepFrets()),
      el("label", {}, pitch, m.pasteSpecialKeepPitch()),
      octaveRow,
    );

    const cancel = el("button", { type: "button", id: "paste-special-cancel", textContent: m.pasteSpecialCancel() });
    const ok = el("button", { type: "submit", id: "paste-special-paste", className: "primary", textContent: m.pasteSpecialPaste() });
    const buttons = el("div", { className: "paste-special-buttons" }, cancel, ok);

    form.append(title, modeBox, whatRow, whatNote, repeatRow, fillRow, tracksBox, drumBox, stringBox, buttons);
    const box = el("dialog", { className: "paste-special" }, form);
    box.setAttribute("aria-labelledby", "paste-special-title");
    dialog = box;

    // ---- Behaviour ---------------------------------------------------------------------
    const options = (): { mode: number; options: PasteOptions } => {
      const what = Number(whatSelect.value) as PasteWhat;
      const mode = Number(modeRadios.find((r) => r.checked)?.value ?? 0);
      const keepPitch = pitch.checked;
      const octave = Number(octaves.value);
      const repeatCount = Math.max(1, Math.min(999, Math.floor(Number(repeat.value)) || 1));
      const fillBars = Math.max(0, Math.min(999, Math.floor(Number(fill.value)) || 0));
      Object.assign(remembered, { mode, what, repeat: repeatCount, fillBars, keepPitch, octaves: octave });
      const kept = pieceRows.filter((r) => r.keep.checked).map((r) => r.piece);
      const filtered = pieceRows.length > 0 && kept.length < pieceRows.length;
      const staves = system.modelStaves.filter((_, i) => trackBoxes[i].checked).map((s) => s.id);
      return {
        mode,
        options: {
          what,
          repeat: repeatCount,
          fillBars,
          keepPitch,
          octaves: octave,
          pieces: filtered ? kept : [],
          remap: pieceRows.filter((r) => r.keep.checked && Number(r.target.value) >= 0).map((r): [number, number] => [r.piece, Number(r.target.value)]),
          staves,
        },
      };
    };

    const refresh = (): void => {
      const special = Number(whatSelect.value) !== 0;
      for (const r of modeRadios) r.disabled = special;
      whatNote.hidden = !special;
      octaves.disabled = !pitch.checked;
    };
    whatSelect.addEventListener("change", refresh);
    shape.addEventListener("change", refresh);
    pitch.addEventListener("change", refresh);
    refresh();

    const close = (): void => {
      box.close();
    };
    cancel.addEventListener("click", close);
    box.addEventListener("close", () => {
      box.remove();
      dialog = null;
      view.canvas.focus();
    });
    form.addEventListener("submit", (event) => {
      const { mode, options: chosen } = options();
      // Nowhere to paste: stay in the dialog.
      if (chosen.staves.length === 0) {
        event.preventDefault();
        return;
      }
      void deps.paste(mode, chosen);
    });
    // Enter pastes from any field (a button keeps its own meaning).
    box.addEventListener("keydown", (event) => {
      const tag = (event.target as Element).tagName;
      if (event.key === "Enter" && tag !== "BUTTON") {
        event.preventDefault();
        form.requestSubmit();
      }
    });

    document.body.append(box);
    box.showModal();
    whatSelect.focus();
  }

  return {
    open,
    get isOpen() {
      return dialog !== null;
    },
  };
}
