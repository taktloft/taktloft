// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The drum grid: a panel of buttons (rows: drum pieces, columns: steps of the bar) for a drum
// track. It reads the grid from the engine and writes one hit at a time through the same API;
// the score follows through the update that comes back. Being buttons, the cells have keyboard
// focus, screen reader names and hover for free. Not visible by default: it comes up when the
// cursor goes onto a drum staff for the first time (main.ts), from the View menu and with
// Ctrl+Shift+D. Which drum track it shows: the only one, or with several the one chosen in the
// drop-down; the drop-down follows the cursor onto another drum track, and choosing moves the
// cursor (and the score) to that track in the current bar.

import "./drumgrid.css";
import { createEffect, createSignal, For, onCleanup, Show } from "solid-js";
import { type DrumGrid as Grid, DYNAMIC_NAMES, type DynamicName, type Inspection, ProblemError } from "./api";
import type { EditorApi } from "./editor-api";
import { problemText } from "./editor";
import { m } from "./i18n";
import type { PanelDefinition, PanelProps } from "./shell/registry";
import { whenIdle } from "./inspector/edit-sections";
import { wheelDeltaY } from "./wheel";

let api: EditorApi | null = null;

/** Gives the panel the editor to work with (set once by main.ts). */
export function setDrumGridApi(editor: EditorApi): void {
  api = editor;
}

const STEPS: Array<{ id: string; step: [number, number]; label: () => string }> = [
  { id: "16", step: [1, 16], label: () => "1/16" },
  { id: "8", step: [1, 8], label: () => "1/8" },
  { id: "32", step: [1, 32], label: () => "1/32" },
  { id: "12", step: [1, 12], label: () => "1/12" },
  { id: "24", step: [1, 24], label: () => "1/24" },
];

/** The pieces shown even without a hit: the usual kit. */
const COMMON = new Set([35, 36, 37, 38, 40, 41, 42, 43, 44, 45, 46, 47, 48, 49, 50, 51, 53, 55, 57, 59]);

/** How strong a hit's colour is, in percent. */
const STRENGTH: Record<DynamicName, number> = { ppp: 12, pp: 24, p: 36, mp: 48, mf: 60, f: 72, ff: 86, fff: 100 };

const louder = (d: DynamicName, by: number): DynamicName =>
  DYNAMIC_NAMES[Math.max(0, Math.min(DYNAMIC_NAMES.length - 1, DYNAMIC_NAMES.indexOf(d) + by))];

function DrumGridPanel(props: PanelProps) {
  const [inspection, setInspection] = createSignal<Inspection | null>(null);
  const [stepId, setStepId] = createSignal("16");
  const [barCount, setBarCount] = createSignal(1);
  const [grid, setGrid] = createSignal<Grid | null>(null);
  let root!: HTMLDivElement;

  /** The song's drum tracks, with their index as the cursor and the mixer count them. */
  const drumTracks = () => props.app.state.song.tracks.flatMap((t, index) => (t.instrument === 1 ? [{ index, name: t.name }] : []));
  const [chosen, setChosen] = createSignal<number | null>(null);
  /** The track shown: the chosen one while it is still a drum track, else the first. */
  const shown = (): number | null => {
    const list = drumTracks();
    return list.find((t) => t.index === chosen())?.index ?? list[0]?.index ?? null;
  };
  const followCursor = () => {
    const at = api?.cursorAt();
    if (at && drumTracks().some((t) => t.index === at.track)) setChosen(at.track);
  };
  followCursor();
  function choose(track: number): void {
    setChosen(track);
    // The cursor goes along, in the bar it is in (or the first).
    api?.goTo(track, api.cursorAt()?.bar ?? 0);
  }
  const isDrums = () => inspection()?.track?.instrument.kind === "drums";
  const step = () => STEPS.find((s) => s.id === stepId())!.step;

  // Asked again when edits pause, not after every keystroke (see INSPECT_DELAY_MS).
  let cancel: (() => void) | undefined;
  const later = () => {
    cancel?.();
    cancel = whenIdle(() => void reload());
  };
  onCleanup(() => cancel?.());
  async function reload(): Promise<void> {
    if (!api) return;
    try {
      const track = shown();
      const found = track === null ? null : await api.inspectTrackBar(track, api.cursorAt()?.bar ?? 0);
      setInspection(found);
      const track2 = found?.track;
      if (!found || track2?.instrument.kind !== "drums" || !found.bar) {
        setGrid(null);
        return;
      }
      const first = Math.floor(found.bar.index / barCount()) * barCount();
      setGrid(await api.drumGrid({ track: track2.id, voice: 0, firstBar: first, bars: barCount(), step: step() }));
    } catch {
      setGrid(null);
    }
  }

  createEffect(() => {
    stepId();
    barCount();
    shown();
    void reload();
  });
  if (api) {
    const offTarget = api.onTargetChange(() => {
      followCursor();
      later();
    });
    const offChange = api.onChange(later);
    onCleanup(() => {
      offTarget();
      offChange();
    });
  }

  /** The pieces to show: the common ones, and any with a hit. */
  const rows = () => {
    const g = grid();
    if (!g) return [];
    const used = new Set(g.hits.map((h) => h.piece));
    return g.pieces.filter((p) => COMMON.has(p.midi) || used.has(p.index));
  };
  const hitAt = (bar: number, stepIndex: number, piece: number) =>
    grid()?.hits.find((h) => h.bar === bar && h.step === stepIndex && h.piece === piece);
  const totalSteps = () => grid()?.bars.reduce((n, b) => n + b.steps, 0) ?? 0;
  /** Steps per quarter note: where the beats are drawn. */
  const perBeat = () => Math.max(1, Math.round(step()[1] / 4));

  async function write(bar: number, stepIndex: number, piece: number, hit: { dynamic: DynamicName; accent: boolean } | null) {
    const g = grid();
    const track = inspection()?.track;
    if (!api || !g || !track) return;
    try {
      await api.setDrumHit({
        track: track.id,
        voice: 0,
        bar: g.bars[bar].id,
        step: step(),
        index: stepIndex,
        piece,
        hit,
      });
      // The grid's own click shows at once; edits elsewhere wait for typing to pause.
      cancel?.();
      await reload();
    } catch (error) {
      if (error instanceof ProblemError) props.app.actions.showMessage(problemText(error.problem, error.detail));
    }
  }

  function press(event: MouseEvent | KeyboardEvent, bar: number, stepIndex: number, piece: number): void {
    const existing = hitAt(bar, stepIndex, piece);
    if (event.shiftKey) {
      void write(bar, stepIndex, piece, { dynamic: "f", accent: true });
    } else if (existing) {
      void write(bar, stepIndex, piece, null);
    } else {
      void write(bar, stepIndex, piece, { dynamic: "mf", accent: false });
    }
  }

  function louderBy(bar: number, stepIndex: number, piece: number, by: number): boolean {
    const existing = hitAt(bar, stepIndex, piece);
    if (!existing) return false;
    void write(bar, stepIndex, piece, { dynamic: louder(existing.dynamic, by), accent: existing.accent });
    return true;
  }

  function cellOf(target: EventTarget | null): HTMLElement | null {
    return (target as Element | null)?.closest?.<HTMLElement>(".drumgrid-cell") ?? null;
  }
  const coordinates = (cell: HTMLElement) => ({
    piece: Number(cell.dataset.piece),
    bar: Number(cell.dataset.bar),
    step: Number(cell.dataset.step),
  });

  function onKeyDown(event: KeyboardEvent): void {
    const cell = cellOf(event.target);
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      props.app.actions.focusScore();
      return;
    }
    if (!cell) return;
    const { piece, bar, step: stepIndex } = coordinates(cell);
    if (event.key === "PageUp" || event.key === "PageDown") {
      event.preventDefault();
      event.stopPropagation();
      louderBy(bar, stepIndex, piece, event.key === "PageUp" ? 1 : -1);
      return;
    }
    const cells = [...root.querySelectorAll<HTMLElement>(".drumgrid-cell")];
    const perRow = totalSteps();
    const at = cells.indexOf(cell);
    const move: Record<string, number> = { ArrowLeft: -1, ArrowRight: 1, ArrowUp: -perRow, ArrowDown: perRow };
    if (event.key in move) {
      event.preventDefault();
      // The arrows move in the grid, not the score's cursor.
      event.stopPropagation();
      const next = at + move[event.key];
      if (next >= 0 && next < cells.length && (Math.abs(move[event.key]) !== 1 || Math.floor(next / perRow) === Math.floor(at / perRow))) {
        cells[next].focus();
      }
    }
  }

  return (
    <div class="drumgrid" ref={root} onKeyDown={onKeyDown}>
      <div class="drumgrid-bar">
        <label>
          {m.drumGridStep()}
          <select value={stepId()} onChange={(event) => setStepId(event.currentTarget.value)}>
            <For each={STEPS}>{(s) => <option value={s.id}>{s.label()}</option>}</For>
          </select>
        </label>
        <label>
          {m.drumGridBars()}
          <select value={String(barCount())} onChange={(event) => setBarCount(Number(event.currentTarget.value))}>
            <For each={[1, 2, 4]}>{(n) => <option value={String(n)}>{n}</option>}</For>
          </select>
        </label>
        <Show when={drumTracks().length > 1}>
          <label>
            {m.drumGridTrack()}
            <select class="drumgrid-track" value={String(shown())} onChange={(event) => choose(Number(event.currentTarget.value))}>
              <For each={drumTracks()}>{(t) => <option value={String(t.index)}>{t.name}</option>}</For>
            </select>
          </label>
        </Show>
        <Show when={drumTracks().length === 1}>
          <span class="drumgrid-track-name">{drumTracks()[0].name}</span>
        </Show>
        <span class="drumgrid-empty">{m.drumGridVelocity()}</span>
      </div>
      <Show when={isDrums() && grid()} fallback={<Show when={drumTracks().length === 0}><p class="drumgrid-empty">{m.drumGridEmpty()}</p></Show>}>
        {(g) => (
          <>
            <Show when={g().offGrid > 0}>
              <p class="drumgrid-warning">{m.drumGridOffGrid({ n: g().offGrid })}</p>
            </Show>
            <div class="drumgrid-scroll">
              <div
                class="drumgrid-table"
                role="grid"
                aria-label={m.drumGridTitle()}
                style={{ "grid-template-columns": `max-content repeat(${totalSteps()}, 22px)` }}
              >
                <For each={rows()}>
                  {(piece) => (
                    <div class="drumgrid-row" role="row">
                      <span class="drumgrid-label" role="rowheader">
                        {piece.name}
                      </span>
                      <For each={g().bars}>
                        {(bar, barIndex) => (
                          <For each={Array.from({ length: bar.steps }, (_, k) => k)}>
                            {(stepIndex) => {
                              const hit = () => hitAt(barIndex(), stepIndex, piece.index);
                              return (
                                <button
                                  type="button"
                                  class="drumgrid-cell"
                                  role="gridcell"
                                  data-piece={piece.index}
                                  data-bar={barIndex()}
                                  data-step={stepIndex}
                                  data-beat={stepIndex % perBeat() === 0}
                                  data-barstart={stepIndex === 0 && barIndex() > 0}
                                  data-accent={hit()?.accent ?? false}
                                  style={hit() ? { "--velocity": String(STRENGTH[hit()!.dynamic]) } : undefined}
                                  aria-pressed={hit() !== undefined}
                                  aria-label={`${piece.name}, ${barIndex() + 1}.${stepIndex + 1}${hit() ? `, ${hit()!.dynamic}` : ""}`}
                                  title={hit() ? hit()!.dynamic : undefined}
                                  onClick={(event) => press(event, barIndex(), stepIndex, piece.index)}
                                  onWheel={(event) => {
                                    const step = wheelDeltaY(event);
                                    if (step !== 0 && louderBy(barIndex(), stepIndex, piece.index, step < 0 ? 1 : -1)) event.preventDefault();
                                  }}
                                />
                              );
                            }}
                          </For>
                        )}
                      </For>
                    </div>
                  )}
                </For>
              </div>
            </div>
          </>
        )}
      </Show>
    </div>
  );
}

export const drumGridPanel: PanelDefinition = {
  id: "drumgrid",
  title: () => m.panelDrumGrid(),
  // Tabbed with the mixer along the bottom. Hidden until a drum staff is chosen (or the View
  // menu, or Ctrl+Shift+D, asks for it).
  defaultEdge: "bottom",
  order: 20,
  defaultSize: 300,
  minimumSize: 160,
  defaultVisible: false,
  component: DrumGridPanel,
};
