// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The audio export dialog (issue #157, Guitar Pro's "Export → Audio"): the format and its
// quality, what to export (the whole song, the selected bars or the loop), the mix or one
// file per track, with or without the metronome and the count-in. Export asks where to save
// (the desktop app; a browser downloads the files), then the dialog shows the progress with a
// Cancel button until the files are written. The engine renders (player::export); this only
// builds the request. A modal <dialog>: Enter exports, Esc cancels (also a running export).
// The choices are remembered until the window closes.

import { m } from "./i18n";
import type { AudioExportRequest, AudioExportStatus, AudioFormat, Transport } from "./bridge/transport";

export interface AudioExportDeps {
  transport: Transport;
  /** The bars selected (0-based, first and last), if any. */
  selectedBars(): [number, number] | null;
  /** The bars looped, if looping is on. */
  loopBars(): [number, number] | null;
  /** The song's name, for the file name. */
  songName(): string;
  /** Stops the music in the UI (the export stops it in the engine). */
  stopMusic(): Promise<void>;
  /** Gives the focus back to the score. */
  done(): void;
}

type Range = "song" | "selection" | "loop";

interface Remembered {
  format: AudioFormat;
  bits: Record<"wav" | "flac", number>;
  kbps: number;
  quality: number;
  perTrack: boolean;
  metronome: boolean;
  countIn: boolean;
}

const remembered: Remembered = {
  format: "wav",
  bits: { wav: 24, flac: 24 },
  kbps: 320,
  quality: 6,
  perTrack: false,
  metronome: false,
  countIn: false,
};

const FORMATS: [AudioFormat, string][] = [
  ["wav", "WAV"],
  ["flac", "FLAC"],
  ["mp3", "MP3"],
  ["ogg", "Ogg Vorbis"],
];

/** Vorbis quality levels offered, with their nominal stereo bit rate. */
const OGG_QUALITIES: [number, number][] = [
  [4, 128],
  [6, 192],
  [8, 256],
  [10, 500],
];
const MP3_RATES = [128, 192, 256, 320];

/** How often the progress is asked for while the export runs. */
const POLL_MS = 150;

function el<K extends keyof HTMLElementTagNameMap>(
  tag: K,
  props: Partial<HTMLElementTagNameMap[K]> & { className?: string } = {},
  ...children: (Node | string)[]
): HTMLElementTagNameMap[K] {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
}

/** The qualities of a format: value and label. */
function qualities(format: AudioFormat): [number, string][] {
  switch (format) {
    case "wav":
      return [
        [16, m.exportAudioBits16()],
        [24, m.exportAudioBits24()],
        [32, m.exportAudioBitsFloat()],
      ];
    case "flac":
      return [
        [16, m.exportAudioBits16()],
        [24, m.exportAudioBits24()],
      ];
    case "mp3":
      return MP3_RATES.map((kbps) => [kbps, m.exportAudioKbps({ kbps })]);
    case "ogg":
      return OGG_QUALITIES.map(([quality, kbps]) => [quality, m.exportAudioOggQuality({ quality, kbps })]);
  }
}

function currentQuality(format: AudioFormat): number {
  if (format === "wav" || format === "flac") return remembered.bits[format];
  return format === "mp3" ? remembered.kbps : remembered.quality;
}

export interface AudioExport {
  open(): Promise<void>;
  readonly isOpen: boolean;
}

export function installAudioExport(deps: AudioExportDeps): AudioExport {
  const { transport } = deps;
  let dialog: HTMLDialogElement | null = null;

  async function open(): Promise<void> {
    if (dialog) return;
    const selection = deps.selectedBars();
    const loop = deps.loopBars();

    // ---- Build -------------------------------------------------------------------------
    const form = el("form", { method: "dialog", className: "audio-export-form" });
    const title = el("h2", { id: "audio-export-title", textContent: m.exportAudioTitle() });

    const formatSelect = el("select", { id: "audio-export-format" });
    for (const [value, label] of FORMATS) formatSelect.add(new Option(label, value, false, remembered.format === value));
    const qualitySelect = el("select", { id: "audio-export-quality" });
    const formatRow = el(
      "div",
      { className: "audio-export-row" },
      el("label", {}, m.exportAudioFormat(), formatSelect),
      el("label", {}, m.exportAudioQuality(), qualitySelect),
    );

    const rangeBox = el("fieldset", { className: "audio-export-range" }, el("legend", { textContent: m.exportAudioRange() }));
    const bars = (b: [number, number]) => ({ first: b[0] + 1, last: b[1] + 1 });
    const ranges: [Range, string, boolean][] = [
      ["song", m.exportAudioWhole(), true],
      ["selection", selection ? m.exportAudioSelection(bars(selection)) : m.exportAudioNoSelection(), selection !== null],
      ["loop", loop ? m.exportAudioLoop(bars(loop)) : m.exportAudioNoLoop(), loop !== null],
    ];
    const rangeRadios = ranges.map(([value, label, enabled]) => {
      const input = el("input", { type: "radio", name: "audio-export-range", value, disabled: !enabled });
      rangeBox.append(el("label", {}, input, label));
      return input;
    });
    // A loop is what plays, so it is what's exported by default; else the whole song.
    rangeRadios[loop ? 2 : 0].checked = true;

    const filesBox = el("fieldset", { className: "audio-export-files" }, el("legend", { textContent: m.exportAudioFiles() }));
    const mix = el("input", { type: "radio", name: "audio-export-files", id: "audio-export-mix", checked: !remembered.perTrack });
    const perTrack = el("input", { type: "radio", name: "audio-export-files", id: "audio-export-per-track", checked: remembered.perTrack });
    filesBox.append(el("label", {}, mix, m.exportAudioMix()), el("label", {}, perTrack, m.exportAudioPerTrack()));

    const metronome = el("input", { type: "checkbox", id: "audio-export-metronome", checked: remembered.metronome });
    const countIn = el("input", { type: "checkbox", id: "audio-export-count-in", checked: remembered.countIn });
    const clicks = el(
      "div",
      { className: "audio-export-clicks" },
      el("label", {}, metronome, m.exportAudioMetronome()),
      el("label", {}, countIn, m.exportAudioCountIn()),
    );
    const note = el("p", { className: "audio-export-note", textContent: m.exportAudioNote() });

    const options = el("div", { className: "audio-export-options" }, formatRow, rangeBox, filesBox, clicks, note);

    // Shown while it runs, and after.
    const progress = el("progress", { id: "audio-export-progress", max: 1, value: 0 });
    const state = el("p", { id: "audio-export-state", className: "audio-export-state" });
    const fileList = el("ul", { className: "audio-export-list" });
    const running = el("div", { className: "audio-export-running" }, state, progress, fileList);
    running.hidden = true;

    const cancel = el("button", { type: "button", id: "audio-export-cancel", textContent: m.exportAudioCancel() });
    const ok = el("button", { type: "submit", id: "audio-export-start", className: "primary", textContent: m.exportAudioStart() });
    const buttons = el("div", { className: "audio-export-buttons" }, cancel, ok);

    form.append(title, options, running, buttons);
    const box = el("dialog", { className: "audio-export" }, form);
    box.setAttribute("aria-labelledby", "audio-export-title");
    dialog = box;

    // ---- Behaviour ---------------------------------------------------------------------
    const fillQualities = (): void => {
      const format = formatSelect.value as AudioFormat;
      qualitySelect.length = 0;
      const current = currentQuality(format);
      for (const [value, label] of qualities(format)) qualitySelect.add(new Option(label, String(value), false, value === current));
    };
    formatSelect.addEventListener("change", () => {
      remembered.format = formatSelect.value as AudioFormat;
      fillQualities();
    });
    qualitySelect.addEventListener("change", () => {
      const format = formatSelect.value as AudioFormat;
      const value = Number(qualitySelect.value);
      if (format === "wav" || format === "flac") remembered.bits[format] = value;
      else if (format === "mp3") remembered.kbps = value;
      else remembered.quality = value;
    });
    fillQualities();

    const request = (): AudioExportRequest => {
      const format = formatSelect.value as AudioFormat;
      const range = (rangeRadios.find((r) => r.checked)?.value ?? "song") as Range;
      const bars = range === "selection" ? selection : range === "loop" ? loop : null;
      Object.assign(remembered, { format, perTrack: perTrack.checked, metronome: metronome.checked, countIn: countIn.checked });
      return {
        format,
        bits: format === "wav" || format === "flac" ? remembered.bits[format] : 24,
        kbps: remembered.kbps,
        quality: remembered.quality,
        from: bars ? bars[0] : 0,
        until: bars ? bars[1] + 1 : null,
        metronome: metronome.checked,
        countIn: countIn.checked,
        perTrack: perTrack.checked,
        metronomeName: m.exportAudioMetronomeFile(),
        name: deps.songName().trim() || m.exportAudioDefaultName(),
      };
    };

    /** Whether an export runs (Cancel and Esc stop it then). */
    let exporting = false;
    let closed = false;

    const finish = (status: AudioExportStatus): void => {
      exporting = false;
      options.hidden = true;
      running.hidden = false;
      ok.hidden = true;
      cancel.textContent = m.exportAudioClose();
      progress.hidden = status.state !== "done";
      fileList.replaceChildren();
      if (status.state === "done") {
        progress.value = 1;
        state.textContent = m.exportAudioDone({ count: status.files.length });
        for (const file of status.files) fileList.append(el("li", { textContent: file.split(/[\\/]/).pop() ?? file, title: file }));
        void transport.deliverExport(status.files);
      } else if (status.state === "failed") {
        state.textContent = m.exportAudioFailed({ message: status.error });
      } else {
        box.close();
      }
      cancel.focus();
    };

    const poll = async (): Promise<void> => {
      while (!closed) {
        let status: AudioExportStatus;
        try {
          status = await transport.exportStatus();
        } catch (error) {
          finish({ state: "failed", error: String(error) });
          return;
        }
        if (status.state === "running") {
          progress.value = status.progress;
          state.textContent = m.exportAudioRunning({ percent: Math.floor(status.progress * 100) });
          await new Promise((resolve) => setTimeout(resolve, POLL_MS));
          continue;
        }
        finish(status);
        return;
      }
    };

    const start = async (): Promise<void> => {
      const chosen = request();
      await deps.stopMusic();
      let answer: "started" | "cancelled";
      try {
        answer = await transport.exportAudio(chosen);
      } catch (error) {
        finish({ state: "failed", error: String(error) });
        return;
      }
      if (answer === "cancelled") return;
      exporting = true;
      options.hidden = true;
      running.hidden = false;
      ok.hidden = true;
      progress.value = 0;
      state.textContent = m.exportAudioRunning({ percent: 0 });
      cancel.focus();
      void poll();
    };

    const stopOrClose = (): void => {
      if (exporting) void transport.exportCancel();
      else box.close();
    };
    cancel.addEventListener("click", stopOrClose);
    box.addEventListener("cancel", (event) => {
      // Esc while it runs cancels the export; the dialog closes once it has stopped.
      if (exporting) {
        event.preventDefault();
        void transport.exportCancel();
      }
    });
    box.addEventListener("close", () => {
      closed = true;
      box.remove();
      dialog = null;
      deps.done();
    });
    form.addEventListener("submit", (event) => {
      event.preventDefault();
      if (!exporting && !options.hidden) void start();
    });
    // Enter exports from any field (a button keeps its own meaning).
    box.addEventListener("keydown", (event) => {
      const tag = (event.target as Element).tagName;
      if (event.key === "Enter" && tag !== "BUTTON") {
        event.preventDefault();
        form.requestSubmit();
      }
    });

    document.body.append(box);
    box.showModal();
    formatSelect.focus();
  }

  return {
    open,
    get isOpen() {
      return dialog !== null;
    },
  };
}
