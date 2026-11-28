// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The drum grid (issue #311): a drum track's whole song as a timeline, one lane per sound, one
// cell per step, with a ruler of bar and beat numbers on top. It reads the grid from the engine
// and writes one hit at a time through the same API; the score follows through the update that
// comes back. Lanes: the standard kit (kick, snare, three toms, two crashes, hi-hat, ride and
// its bell, each in its plain sound), every sound that has a hit in the song, and the sounds
// added with "Add lane"; a sound the track's kit lacks is added to the kit with its first hit.
//
// The grid and the score share the cursor: a line in the grid shows where the score's cursor
// is (and the grid scrolls to it), a click on a cell or the ruler puts the score's cursor on
// the beat there. During playback the grid shows the playhead and keeps it in view.
//
// Only the bars in view (and one either side) are made, so long songs stay light. The cells
// are buttons with one tab stop (the arrows move between them): keyboard focus, screen reader
// names and hover come free. Not visible by default: it comes up when the cursor goes onto a
// drum staff for the first time (main.ts), from the View menu and with Ctrl+Shift+D. Which
// drum track it shows: the only one, or with several the one chosen in the drop-down; the
// drop-down follows the cursor onto another drum track, and choosing moves the cursor (and the
// score) to that track in the current bar.

import "./drumgrid.css";
import { createEffect, createMemo, createSignal, For, on, onCleanup, onMount, Show } from "solid-js";
import { type DrumGrid as Grid, DYNAMIC_NAMES, type DynamicName, type Inspection, ProblemError } from "./api";
import type { EditorApi } from "./editor-api";
import { problemText } from "./editor";
import { m } from "./i18n";
import { Icon } from "./icon";
import type { PanelDefinition, PanelProps } from "./shell/registry";
import { whenIdle } from "./inspector/edit-sections";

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

/** The standard kit, in this order: each lane plays the first of its General MIDI notes the
 * track's kit has, else the first one (added to the kit with the first hit). */
const STANDARD: Array<{ id: string; midi: number[]; label: () => string }> = [
  { id: "kick", midi: [36, 35], label: () => m.drumGridLaneKick() },
  { id: "snare", midi: [38, 40], label: () => m.drumGridLaneSnare() },
  { id: "highTom", midi: [48, 50], label: () => m.drumGridLaneHighTom() },
  { id: "midTom", midi: [47, 45], label: () => m.drumGridLaneMidTom() },
  { id: "floorTom", midi: [41, 43], label: () => m.drumGridLaneFloorTom() },
  { id: "crash1", midi: [49], label: () => m.drumGridLaneCrash1() },
  { id: "crash2", midi: [57], label: () => m.drumGridLaneCrash2() },
  { id: "hiHat", midi: [42], label: () => m.drumGridLaneHiHat() },
  { id: "ride", midi: [51], label: () => m.drumGridLaneRide() },
  { id: "bell", midi: [53], label: () => m.drumGridLaneBell() },
];

/** Sizes in CSS px: a step, the gap before a bar, a lane, the ruler, the lane names. */
const STEP_W = 22;
const BAR_GAP = 8;
const ROW = 21;
const RULER = 30;
const HEAD = 148;
/** Bars made beyond the edges of the view, so scrolling and the arrows find cells there. */
const BUFFER_PX = 400;

/** How strong a hit's colour is, in percent. */
const STRENGTH: Record<DynamicName, number> = { ppp: 28, pp: 38, p: 48, mp: 58, mf: 70, f: 82, ff: 92, fff: 100 };

const louder = (d: DynamicName, by: number): DynamicName =>
  DYNAMIC_NAMES[Math.max(0, Math.min(DYNAMIC_NAMES.length - 1, DYNAMIC_NAMES.indexOf(d) + by))];

/** A lane: a piece of the track's kit, or a sound of the General MIDI kit it lacks (`add`). */
interface Lane {
  key: string;
  label: string;
  title: string;
  piece: number | null;
  add: number | null;
  /** Added with "Add lane" and without hits: it can be hidden again. */
  removable: boolean;
}

/** Lanes added with "Add lane", per track ID ("p<index>": a kit piece, "m<midi>": a new sound).
 * Kept while the app runs; a lane with hits stays anyway. */
const added = new Map<string, string[]>();

/** The plain sound among several pieces of one MIDI note: a "(hit)", else the first. */
function plainPiece(pieces: Grid["pieces"], midi: number, taken: Set<number>): number | null {
  const candidates = pieces.filter((p) => p.midi === midi && !taken.has(p.index));
  const plain = candidates.find((p) => /\(hit\)|^[^(]*$/.test(p.name)) ?? candidates[0];
  return plain?.index ?? null;
}

function DrumGridPanel(props: PanelProps) {
  const [inspection, setInspection] = createSignal<Inspection | null>(null);
  const [stepId, setStepId] = createSignal("16");
  const [grid, setGrid] = createSignal<Grid | null>(null);
  const [extra, setExtra] = createSignal<string[]>([]);
  const [scrollX, setScrollX] = createSignal(0);
  const [viewWidth, setViewWidth] = createSignal(800);
  const [cursor, setCursor] = createSignal<{ x: number; own: boolean } | null>(null);
  /** The cell with the tab stop: lane key, bar (of the grid), step. */
  const [active, setActive] = createSignal<{ lane: string; bar: number; step: number } | null>(null);
  let root!: HTMLDivElement;
  let scroller!: HTMLDivElement;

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
  const track = () => {
    const t = inspection()?.track;
    return t?.instrument.kind === "drums" ? t : null;
  };
  const step = () => STEPS.find((s) => s.id === stepId())!.step;
  const stepLength = () => step()[0] / step()[1];

  // Asked again when edits pause, not after every keystroke (see INSPECT_DELAY_MS).
  let cancel: (() => void) | undefined;
  const later = () => {
    cancel?.();
    cancel = whenIdle(() => void reload());
  };
  onCleanup(() => cancel?.());
  let generation = 0;
  async function reload(): Promise<void> {
    if (!api) return;
    const mine = ++generation;
    try {
      const index = shown();
      const found = index === null ? null : await api.inspectTrackBar(index, 0);
      const drums = found?.track?.instrument.kind === "drums" ? found.track : null;
      const next = drums
        ? await api.drumGrid({ track: drums.id, voice: 0, firstBar: 0, bars: 1_000_000, step: step() })
        : null;
      if (mine !== generation) return;
      setInspection(found);
      setGrid(next);
      if (drums) setExtra(added.get(drums.id) ?? []);
    } catch {
      if (mine === generation) setGrid(null);
    }
    placeCursor(false);
  }

  createEffect(
    on([stepId, shown], () => {
      void reload();
    }),
  );
  if (api) {
    const offTarget = api.onTargetChange(() => {
      followCursor();
      placeCursor(true);
      later();
    });
    const offChange = api.onChange(later);
    onCleanup(() => {
      offTarget();
      offChange();
    });
  }

  // ---- Geometry ----------------------------------------------------------------------------

  /** Left edge of each bar of the grid (from the first bar's), and the whole width. */
  const geometry = createMemo(() => {
    const bars = grid()?.bars ?? [];
    const left: number[] = [];
    let x = 0;
    for (const bar of bars) {
      left.push(x);
      x += bar.steps * STEP_W + BAR_GAP;
    }
    return { left, width: x };
  });
  /** The bars that overlap the view (and the buffer either side), in order. */
  const visibleBars = createMemo(() => {
    const { left } = geometry();
    const bars = grid()?.bars ?? [];
    const from = scrollX() - BUFFER_PX;
    const to = scrollX() + viewWidth() - HEAD + BUFFER_PX;
    const out: number[] = [];
    for (let k = 0; k < bars.length; k++) {
      const right = left[k] + bars[k].steps * STEP_W;
      if (right >= from && left[k] <= to) out.push(k);
      else if (left[k] > to) break;
    }
    return out;
  });

  const hitIndex = createMemo(() => {
    const map = new Map<string, Grid["hits"][number]>();
    for (const h of grid()?.hits ?? []) map.set(`${h.bar}:${h.step}:${h.piece}`, h);
    return map;
  });
  const hitAt = (lane: Lane, bar: number, stepIndex: number) =>
    lane.piece === null ? undefined : hitIndex().get(`${bar}:${stepIndex}:${lane.piece}`);

  // ---- Lanes -------------------------------------------------------------------------------

  const lanes = createMemo((): Lane[] => {
    const g = grid();
    if (!g) return [];
    const taken = new Set<number>();
    const out: Lane[] = [];
    for (const s of STANDARD) {
      const midi = s.midi.find((n) => g.pieces.some((p) => p.midi === n && !taken.has(p.index)));
      const piece = midi === undefined ? null : plainPiece(g.pieces, midi, taken);
      if (piece !== null) {
        taken.add(piece);
        out.push({ key: `p${piece}`, label: s.label(), title: g.pieces[piece].name, piece, add: null, removable: false });
        continue;
      }
      const gm = g.more.find((p) => p.midi === s.midi[0]);
      if (gm) out.push({ key: `m${gm.midi}`, label: s.label(), title: m.drumGridNewSound({ name: gm.name }), piece: null, add: gm.midi, removable: false });
    }
    const used = new Set(g.hits.map((h) => h.piece));
    const extras = new Set(extra());
    for (const p of g.pieces) {
      if (taken.has(p.index)) continue;
      const key = `p${p.index}`;
      // A sound added from the General MIDI kit is a kit piece once it has a hit.
      const asAdded = extras.has(key) || [...extras].some((e) => e === `m${p.midi}`);
      if (used.has(p.index) || asAdded) {
        taken.add(p.index);
        out.push({ key, label: p.name, title: p.name, piece: p.index, add: null, removable: !used.has(p.index) });
      }
    }
    for (const e of extras) {
      if (!e.startsWith("m")) continue;
      const gm = g.more.find((p) => `m${p.midi}` === e);
      if (gm && !out.some((l) => l.key === e)) {
        out.push({ key: e, label: gm.name, title: m.drumGridNewSound({ name: gm.name }), piece: null, add: gm.midi, removable: true });
      }
    }
    return out;
  });
  /** What "Add lane" offers: the kit's other pieces, and the General MIDI sounds it lacks. */
  const offers = createMemo(() => {
    const g = grid();
    if (!g) return { kit: [], more: [] };
    const shownKeys = new Set(lanes().map((l) => l.key));
    return {
      kit: g.pieces.filter((p) => !shownKeys.has(`p${p.index}`)).map((p) => ({ key: `p${p.index}`, name: p.name })),
      more: g.more.filter((p) => !shownKeys.has(`m${p.midi}`)).map((p) => ({ key: `m${p.midi}`, name: p.name })),
    };
  });
  function addLane(key: string): void {
    const id = track()?.id;
    if (!id || !key) return;
    const next = [...extra().filter((k) => k !== key), key];
    added.set(id, next);
    setExtra(next);
  }
  function removeLane(key: string): void {
    const id = track()?.id;
    if (!id) return;
    // A kit piece that came from the General MIDI kit was added as "m<midi>".
    const piece = key.startsWith("p") ? grid()?.pieces[Number(key.slice(1))] : undefined;
    const next = extra().filter((k) => k !== key && k !== `m${piece?.midi}`);
    added.set(id, next);
    setExtra(next);
  }

  // ---- Cursor and playhead -----------------------------------------------------------------

  /** Where a beat position (in steps of grid bar `k`) is, from the first bar's left edge. */
  const xOf = (k: number, steps: number) => (geometry().left[k] ?? 0) + steps * STEP_W;

  /** Puts the grid's cursor line where the score's cursor is; `scroll`: and into view. */
  function placeCursor(scroll: boolean): void {
    const g = grid();
    const at = api?.cursorBeat();
    if (!g || !at) {
      setCursor(null);
      return;
    }
    const own = at.track === shown();
    let k = own ? g.bars.findIndex((b) => b.id === at.bar) : -1;
    if (k < 0) k = g.bars.findIndex((b) => b.index === at.column);
    if (k < 0) {
      setCursor(null);
      return;
    }
    let steps = 0;
    if (own && at.voice === 0) {
      const beats = g.beats.filter((b) => b.bar === k);
      steps = at.beat === null ? (beats.at(-1)?.end ?? 0) : (beats.find((b) => b.id === at.beat)?.start ?? 0);
    }
    const x = xOf(k, steps);
    setCursor({ x, own });
    if (scroll) reveal(x);
  }

  /** Scrolls so `x` is in view, with some room before it. */
  function reveal(x: number, margin = 48): void {
    if (!scroller) return;
    const width = scroller.clientWidth - HEAD;
    if (x < scroller.scrollLeft + margin / 2 || x > scroller.scrollLeft + width - margin) {
      scroller.scrollLeft = Math.max(0, x - Math.min(width * 0.25, 160));
    }
  }

  /** The playhead's x, or null when stopped. */
  const playhead = createMemo(() => {
    const status = props.app.state.playback.status;
    const g = grid();
    if (status.state !== "playing" || !g) return null;
    // A master bar has one bar of the grid, or several in a meter region: walk through them.
    let offset = status.offset;
    for (let k = 0; k < g.bars.length; k++) {
      const bar = g.bars[k];
      if (bar.index !== status.bar) continue;
      const length = bar.timeSignature[0] / bar.timeSignature[1];
      if (offset < length || g.bars[k + 1]?.index !== status.bar) return xOf(k, Math.min(offset, length) / stepLength());
      offset -= length;
    }
    return null;
  });
  createEffect(() => {
    const x = playhead();
    if (x !== null && scroller) {
      const width = scroller.clientWidth - HEAD;
      if (x > scroller.scrollLeft + width * 0.85 || x < scroller.scrollLeft) scroller.scrollLeft = Math.max(0, x - width * 0.2);
    }
  });

  // ---- Moving the score's cursor -----------------------------------------------------------

  /** Puts the score's cursor on the beat at `steps` of grid bar `k` (the end slot past the
   * voice's last beat). */
  function cursorTo(k: number, steps: number): void {
    const g = grid();
    const index = shown();
    if (!api || !g || index === null || !g.bars[k]) return;
    const beats = g.beats.filter((b) => b.bar === k);
    const beat = beats.find((b) => b.start <= steps + 1e-9 && steps < b.end - 1e-9) ?? null;
    api.goToBeat(index, g.bars[k].index, g.bars[k].id, beat?.id ?? null);
  }

  // ---- Writing -----------------------------------------------------------------------------

  async function write(lane: Lane, bar: number, stepIndex: number, hit: { dynamic: DynamicName; accent: boolean } | null) {
    const g = grid();
    const t = track();
    if (!api || !g || !t) return;
    if (lane.piece === null && hit === null) return;
    try {
      await api.setDrumHit({
        track: t.id,
        voice: 0,
        bar: g.bars[bar].id,
        step: step(),
        index: stepIndex,
        piece: lane.piece ?? 0,
        hit,
        ...(lane.add !== null ? { addPiece: lane.add } : {}),
      });
      // The grid's own click shows at once; edits elsewhere wait for typing to pause.
      cancel?.();
      await reload();
      cursorTo(bar, stepIndex);
    } catch (error) {
      if (error instanceof ProblemError) props.app.actions.showMessage(problemText(error.problem, error.detail));
    }
  }

  function press(event: MouseEvent, lane: Lane, bar: number, stepIndex: number): void {
    setActive({ lane: lane.key, bar, step: stepIndex });
    const existing = hitAt(lane, bar, stepIndex);
    if (event.shiftKey) void write(lane, bar, stepIndex, { dynamic: "f", accent: true });
    else if (existing) void write(lane, bar, stepIndex, null);
    else void write(lane, bar, stepIndex, { dynamic: "mf", accent: false });
  }

  function louderBy(lane: Lane, bar: number, stepIndex: number, by: number): boolean {
    const existing = hitAt(lane, bar, stepIndex);
    if (!existing) return false;
    void write(lane, bar, stepIndex, { dynamic: louder(existing.dynamic, by), accent: existing.accent });
    return true;
  }

  // ---- Keyboard ----------------------------------------------------------------------------

  /** The cell with the tab stop: the active one if it still exists, else the first in view. */
  const tabStop = createMemo(() => {
    const a = active();
    const g = grid();
    const list = lanes();
    if (!g || list.length === 0) return null;
    if (a && list.some((l) => l.key === a.lane) && g.bars[a.bar] && a.step < g.bars[a.bar].steps) return a;
    return { lane: list[0].key, bar: visibleBars()[0] ?? 0, step: 0 };
  });
  const isTabStop = (lane: string, bar: number, stepIndex: number) => {
    const t = tabStop();
    return t !== null && t.lane === lane && t.bar === bar && t.step === stepIndex;
  };

  /** Focuses a cell, scrolling it into view first (only the bars in view are made). */
  function focusCell(lane: string, bar: number, stepIndex: number): void {
    setActive({ lane, bar, step: stepIndex });
    reveal(xOf(bar, stepIndex), STEP_W * 2);
    requestAnimationFrame(() => {
      root.querySelector<HTMLElement>(`.drumgrid-cell[data-lane="${lane}"][data-bar="${bar}"][data-step="${stepIndex}"]`)?.focus();
    });
  }

  function onKeyDown(event: KeyboardEvent): void {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      props.app.actions.focusScore();
      return;
    }
    const cell = (event.target as Element | null)?.closest?.<HTMLElement>(".drumgrid-cell");
    const g = grid();
    if (!cell || !g) return;
    const laneKey = cell.dataset.lane!;
    const bar = Number(cell.dataset.bar);
    const stepIndex = Number(cell.dataset.step);
    const lane = lanes().find((l) => l.key === laneKey);
    if (!lane) return;
    if (event.key === "PageUp" || event.key === "PageDown") {
      event.preventDefault();
      event.stopPropagation();
      louderBy(lane, bar, stepIndex, event.key === "PageUp" ? 1 : -1);
      return;
    }
    const list = lanes();
    const row = list.indexOf(lane);
    let next: { lane: string; bar: number; step: number } | null = null;
    if (event.key === "ArrowUp" && row > 0) next = { lane: list[row - 1].key, bar, step: stepIndex };
    else if (event.key === "ArrowDown" && row < list.length - 1) next = { lane: list[row + 1].key, bar, step: stepIndex };
    else if (event.key === "ArrowLeft") {
      if (stepIndex > 0) next = { lane: laneKey, bar, step: stepIndex - 1 };
      else if (bar > 0) next = { lane: laneKey, bar: bar - 1, step: g.bars[bar - 1].steps - 1 };
    } else if (event.key === "ArrowRight") {
      if (stepIndex < g.bars[bar].steps - 1) next = { lane: laneKey, bar, step: stepIndex + 1 };
      else if (bar < g.bars.length - 1) next = { lane: laneKey, bar: bar + 1, step: 0 };
    } else return;
    // The arrows move in the grid, not the score's cursor.
    event.preventDefault();
    event.stopPropagation();
    if (next) focusCell(next.lane, next.bar, next.step);
  }

  // ---- Scrolling ---------------------------------------------------------------------------

  onMount(() => {
    let frame = 0;
    const measure = () => {
      frame = 0;
      setScrollX(scroller.scrollLeft);
      setViewWidth(scroller.clientWidth);
    };
    const onScroll = () => {
      if (!frame) frame = requestAnimationFrame(measure);
    };
    scroller.addEventListener("scroll", onScroll, { passive: true });
    const resize = new ResizeObserver(onScroll);
    resize.observe(scroller);
    measure();
    onCleanup(() => {
      scroller.removeEventListener("scroll", onScroll);
      resize.disconnect();
      if (frame) cancelAnimationFrame(frame);
    });
  });
  // A new track or step size: the cursor's place again, and into view.
  createEffect(on(grid, (g, before) => {
    if (g && (!before || before.bars.length !== g.bars.length)) queueMicrotask(() => placeCursor(true));
  }));

  /** Steps per beat of a bar (its time signature's beat), at least 1. */
  const perBeat = (timeSignature: [number, number]) => Math.max(1, Math.round(step()[1] / step()[0] / timeSignature[1]));

  const color = () => track()?.color ?? "var(--primary)";

  return (
    <div class="drumgrid" ref={root} onKeyDown={onKeyDown} style={{ "--lane-color": color() }}>
      <div class="drumgrid-toolbar">
        <Show when={drumTracks().length > 1}>
          <select
            class="drumgrid-track"
            aria-label={m.drumGridTrack()}
            value={String(shown())}
            onChange={(event) => choose(Number(event.currentTarget.value))}
          >
            <For each={drumTracks()}>{(t) => <option value={String(t.index)}>{t.name}</option>}</For>
          </select>
        </Show>
        <Show when={drumTracks().length === 1}>
          <span class="drumgrid-track-name">
            <Icon name="drum" />
            {drumTracks()[0].name}
          </span>
        </Show>
        <label class="drumgrid-field">
          {m.drumGridStep()}
          <select value={stepId()} onChange={(event) => setStepId(event.currentTarget.value)}>
            <For each={STEPS}>{(s) => <option value={s.id}>{s.label()}</option>}</For>
          </select>
        </label>
        <Show when={grid() && (offers().kit.length > 0 || offers().more.length > 0)}>
          <select
            class="drumgrid-add"
            title={m.drumGridAddLaneTooltip()}
            aria-label={m.drumGridAddLaneTooltip()}
            value=""
            onChange={(event) => {
              addLane(event.currentTarget.value);
              event.currentTarget.value = "";
            }}
          >
            <option value="">{m.drumGridAddLane()}</option>
            <Show when={offers().kit.length > 0}>
              <optgroup label={m.drumGridKitSounds()}>
                <For each={offers().kit}>{(o) => <option value={o.key}>{o.name}</option>}</For>
              </optgroup>
            </Show>
            <Show when={offers().more.length > 0}>
              <optgroup label={m.drumGridMoreSounds()}>
                <For each={offers().more}>{(o) => <option value={o.key}>{o.name}</option>}</For>
              </optgroup>
            </Show>
          </select>
        </Show>
        <span class="drumgrid-hint">{m.drumGridVelocity()}</span>
        <Show when={(grid()?.offGrid ?? 0) > 0}>
          <span class="drumgrid-warning">{m.drumGridOffGrid({ n: grid()!.offGrid })}</span>
        </Show>
      </div>
      <Show when={drumTracks().length === 0}>
        <p class="drumgrid-empty">{m.drumGridEmpty()}</p>
      </Show>
      <div class="drumgrid-scroll" ref={scroller} hidden={!(track() && grid())}>
        <Show when={track() && grid()}>
          {(_) => (
            <div
              class="drumgrid-canvas"
              role="group"
              aria-label={m.drumGridTitle()}
              style={{
                "--head": `${HEAD}px`,
                "--row": `${ROW}px`,
                "--ruler": `${RULER}px`,
                "--step": `${STEP_W}px`,
                width: `${HEAD + geometry().width + 16}px`,
                height: `${RULER + lanes().length * ROW + 2}px`,
              }}
            >
              <div class="drumgrid-heads">
                <div class="drumgrid-corner" />
                <For each={lanes()}>
                  {(lane) => (
                    <div class="drumgrid-head" classList={{ "drumgrid-new": lane.piece === null }} title={lane.title}>
                      <span class="drumgrid-lane-name">{lane.label}</span>
                      <Show when={lane.removable}>
                        <button
                          type="button"
                          class="drumgrid-hide"
                          tabIndex={-1}
                          aria-label={m.drumGridHideLane({ name: lane.label })}
                          title={m.drumGridHideLane({ name: lane.label })}
                          onClick={() => removeLane(lane.key)}
                        >
                          <Icon name="x" />
                        </button>
                      </Show>
                    </div>
                  )}
                </For>
              </div>
              <For each={visibleBars()}>
                {(k) => {
                  const bar = () => grid()!.bars[k];
                  const beat = () => perBeat(bar().timeSignature);
                  return (
                    <div class="drumgrid-bar" style={{ left: `${HEAD + geometry().left[k]}px`, width: `${bar().steps * STEP_W}px` }}>
                      <div
                        class="drumgrid-ruler"
                        title={m.drumGridRuler({ bar: bar().index + 1 })}
                        onClick={(event) => {
                          const rect = event.currentTarget.getBoundingClientRect();
                          // Screen pixels and grid pixels differ by the interface zoom.
                          const steps = ((event.clientX - rect.left) / rect.width) * bar().steps;
                          cursorTo(k, Math.floor(steps));
                        }}
                      >
                        <span class="drumgrid-bar-number">{bar().index + 1}</span>
                        <For each={Array.from({ length: Math.ceil(bar().steps / beat()) }, (_, b) => b)}>
                          {(b) => (
                            <span class="drumgrid-beat-number" style={{ left: `${b * beat() * STEP_W}px`, width: `${beat() * STEP_W}px` }}>
                              {b + 1}
                            </span>
                          )}
                        </For>
                      </div>
                      <div class="drumgrid-cells" style={{ "grid-template-columns": `repeat(${bar().steps}, var(--step))` }}>
                        <For each={lanes()}>
                          {(lane) => (
                            <For each={Array.from({ length: bar().steps }, (_, s) => s)}>
                              {(stepIndex) => {
                                const hit = () => hitAt(lane, k, stepIndex);
                                return (
                                  <button
                                    type="button"
                                    class="drumgrid-cell"
                                    data-lane={lane.key}
                                    data-bar={k}
                                    data-step={stepIndex}
                                    data-beat={stepIndex % beat() === 0}
                                    data-offbeat={Math.floor(stepIndex / beat()) % 2 === 1}
                                    data-accent={hit()?.accent ?? false}
                                    tabIndex={isTabStop(lane.key, k, stepIndex) ? 0 : -1}
                                    style={hit() ? { "--velocity": String(STRENGTH[hit()!.dynamic]) } : undefined}
                                    aria-pressed={hit() !== undefined}
                                    aria-label={`${lane.label}, ${bar().index + 1}.${stepIndex + 1}${hit() ? `, ${hit()!.dynamic}` : ""}`}
                                    title={hit() ? `${lane.label}: ${hit()!.dynamic}${hit()!.accent ? " >" : ""}` : undefined}
                                    onFocus={() => setActive({ lane: lane.key, bar: k, step: stepIndex })}
                                    onClick={(event) => press(event, lane, k, stepIndex)}
                                    onWheel={(event) => {
                                      if (louderBy(lane, k, stepIndex, event.deltaY < 0 ? 1 : -1)) event.preventDefault();
                                    }}
                                  />
                                );
                              }}
                            </For>
                          )}
                        </For>
                      </div>
                    </div>
                  );
                }}
              </For>
              <Show when={cursor()}>
                {(c) => <div class="drumgrid-cursor" classList={{ elsewhere: !c().own }} style={{ left: `${HEAD + c().x}px` }} />}
              </Show>
              <Show when={playhead() !== null}>
                <div class="drumgrid-playhead" style={{ left: `${HEAD + (playhead() ?? 0)}px` }} />
              </Show>
            </div>
          )}
        </Show>
      </div>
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
