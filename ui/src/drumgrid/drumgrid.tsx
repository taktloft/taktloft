// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The drum grid (issues #311, #317): a drum track's whole song as a timeline, one lane per
// sound, one cell per step, with a ruler of bar and beat numbers on top. It reads the grid from
// the engine and writes one hit at a time through the same API; the score follows through the
// update that comes back. Lanes: the ones saved with the track in the song (reordered by
// dragging their names, or Alt+Up/Down), else the standard kit in the order of a drum set
// (two crashes, ride and its bell, hi-hat, three toms, snare, kick; each in its plain sound); then every sound with a hit
// that isn't among them. A sound the track's kit lacks is added to the kit with its first hit.
//
// Groups (issue #338, variant A of its mock-ups in docs/design/issues/338): every lane belongs
// to the group of its drum or cymbal (the engine says which), shown under the group's header,
// indented. The header's row is a band across the timeline in the group's colour, with the
// group's name in every bar; a collapsed group shows a read-only mark in its band at every
// step where one of its sounds has a hit. Groups stand in the order of their first saved lane,
// else in the order of a drum set; they move by dragging the header (or Alt+Up/Down on it),
// lanes only within their group. Which groups are collapsed is saved with the lanes.
// The wheel scrolls as in the score: sideways, with Shift up and down; Alt+wheel: velocity.
//
// Triplet beats (issue #338, point 8; the mock-ups' "triplet" pages): a beat (a quarter note)
// is divided in 3 or 6 cells instead of the straight ones, keeping its width, so beats stay
// aligned with the ruler. The engine says what each beat's notes are; a beat switched to a
// triplet that is still empty is kept here, for the session (a dashed bracket). The step size
// 1/12 or 1/24 shows every beat without straight notes as a triplet. Switching a beat moves its
// hits to the nearest new cell (the engine refuses where two would meet). A tile covers a span
// of time: notes finer than the grid stay, and the tile shows how many lie under it; clearing
// it clears them all.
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
import { Portal } from "solid-js/web";
import { type DrumGrid as Grid, type DrumGroupId, DYNAMIC_NAMES, type DynamicName, type Inspection, ProblemError } from "../bridge/api";
import type { EditorApi } from "../editor-api";
import { problemText } from "../editor";
import { m } from "../i18n";
import { Icon } from "../icon";
import type { PanelDefinition, PanelProps } from "../shell/registry";
import { whenIdle } from "../widgets/edit-sections";

let api: EditorApi | null = null;

/** Gives the panel the editor to work with (set once by main.ts). */
export function setDrumGridApi(editor: EditorApi): void {
  api = editor;
}

/** Time in a bar, in ticks of 1/96 of a whole note: every cell of every step size (1/8 … 1/32,
 * 1/12, 1/24) starts on a whole tick. */
const TICKS = 96;
const QUARTER = TICKS / 4;

/** The straight step that goes with a step size (eighths with eighth triplets), and the
 * division of a triplet step's beats (0: a straight step). */
const straightOf = (d: number) => (d === 12 ? 8 : d === 24 ? 16 : d);
const tripletOf = (d: number) => (d === 12 ? 3 : d === 24 ? 6 : 0);

/** A tile of a bar (issue #338): where it starts and how long it is (ticks), where it is drawn
 * (px from the bar's left edge), the step its hit is written with and its index there, the beat
 * it is in and how that beat is divided (3 or 6: a triplet, 0: straight). */
interface Cell {
  start: number;
  length: number;
  x: number;
  w: number;
  step: [number, number];
  index: number;
  beat: number;
  division: number;
}
/** A beat (quarter note) of a bar: how it is divided as shown, what its notes are (the engine's
 * `division`), and whether it is a triplet for this session only (still empty). */
interface BeatView {
  x: number;
  w: number;
  division: number;
  detected: number;
  session: boolean;
}
/** A bar of the grid: its tiles, width, length in ticks and quarter-note beats (none for bars
 * in eighths, 6/8 …). */
interface BarLayout {
  cells: Cell[];
  width: number;
  ticks: number;
  beats: BeatView[];
}

/** Lays out a bar for a step of 1/`d`; `session(q)`: the division beat q got in this session. */
function layoutBar(bar: Grid["bars"][number], d: number, session: (q: number) => number | undefined): BarLayout {
  const ticks = Math.round((TICKS * bar.timeSignature[0]) / bar.timeSignature[1]);
  // Every quarter is as wide as on the step's own grid.
  const quarterW = (d / 4) * STEP_W;
  const px = (t: number) => (t / QUARTER) * quarterW;
  const straight = straightOf(d);
  const cells: Cell[] = [];
  const beats: BeatView[] = [];
  const push = (start: number, length: number, division: number, beat: number) => {
    const sd = division === 3 ? 12 : division === 6 ? 24 : straight;
    cells.push({ start, length, x: px(start), w: px(length), step: [1, sd], index: Math.round(start / (TICKS / sd)), beat, division });
  };
  const divisions = bar.division ?? [];
  if (divisions.length > 0) {
    divisions.forEach((detected, q) => {
      const own = session(q);
      // The song's triplets show as triplets; straight notes as straight cells; an empty beat
      // as switched in this session, else as the step size says.
      let division: number;
      if (detected === 3 || detected === 6) division = own === 6 ? 6 : detected;
      else if (detected === 1) division = 0;
      else division = own ?? tripletOf(d);
      beats.push({ x: px(q * QUARTER), w: quarterW, division, detected, session: division > 0 && detected !== 3 && detected !== 6 });
      const n = division || straight / 4;
      for (let i = 0; i < n; i++) push(q * QUARTER + (i * QUARTER) / n, QUARTER / n, division, q);
    });
  } else {
    const size = TICKS / straight;
    const beatTicks = TICKS / bar.timeSignature[1];
    for (let t = 0; t + size <= ticks; t += size) push(t, size, 0, Math.floor(t / beatTicks));
  }
  return { cells, width: px(ticks), ticks, beats };
}

/** The cell of a layout that time `t` (ticks) falls in, or -1. */
function cellAt(layout: BarLayout, t: number): number {
  const cells = layout.cells;
  let lo = 0;
  let hi = cells.length - 1;
  while (lo < hi) {
    const mid = (lo + hi + 1) >> 1;
    if (cells[mid].start <= t + 1e-9) lo = mid;
    else hi = mid - 1;
  }
  const c = cells[lo];
  return c && t >= c.start - 1e-9 && t < c.start + c.length - 1e-9 ? lo : -1;
}

/** Where a hit is in its bar, in ticks. */
const tickOf = (h: { at: [number, number] }) => (h.at[0] * TICKS) / h.at[1];

const STEPS: Array<{ id: string; step: [number, number]; label: () => string }> = [
  { id: "16", step: [1, 16], label: () => "1/16" },
  { id: "8", step: [1, 8], label: () => "1/8" },
  { id: "32", step: [1, 32], label: () => "1/32" },
  { id: "12", step: [1, 12], label: () => "1/12" },
  { id: "24", step: [1, 24], label: () => "1/24" },
];

/** The standard kit, top to bottom as a drummer sees the kit: cymbals, hi-hat, toms, snare,
 * kick. Each lane plays the plain piece of its General MIDI notes the song plays most, else the
 * first one the track's kit has, else the first note (added to the kit with the first hit). */
const STANDARD: Array<{ id: string; midi: number[]; label: () => string }> = [
  { id: "crash1", midi: [49], label: () => m.drumGridLaneCrash1() },
  { id: "crash2", midi: [57], label: () => m.drumGridLaneCrash2() },
  { id: "ride", midi: [51], label: () => m.drumGridLaneRide() },
  { id: "bell", midi: [53], label: () => m.drumGridLaneBell() },
  { id: "hiHat", midi: [42], label: () => m.drumGridLaneHiHat() },
  { id: "highTom", midi: [48, 50], label: () => m.drumGridLaneHighTom() },
  { id: "midTom", midi: [47, 45], label: () => m.drumGridLaneMidTom() },
  { id: "floorTom", midi: [41, 43], label: () => m.drumGridLaneFloorTom() },
  { id: "snare", midi: [38, 40], label: () => m.drumGridLaneSnare() },
  { id: "kick", midi: [36, 35], label: () => m.drumGridLaneKick() },
];

/** Sizes in CSS px: a step, the gap before a bar, a lane, a group's header, the ruler, the
 * lane names (wider than before the groups, for the chevron and the numbers). */
const STEP_W = 22;
const BAR_GAP = 8;
const ROW = 21;
const GROUP_ROW = 24;
const RULER = 30;
const HEAD = 172;
/** How far into the grid the line that shows where a dragged lane goes reaches. */
const LANE_DROP_W = 300;

/** The groups, in the order of a drum set top to bottom (#311): the default order. */
const GROUPS: Array<{ id: DrumGroupId; label: () => string }> = [
  { id: "crash", label: () => m.drumGridGroupCrash() },
  { id: "china", label: () => m.drumGridGroupChina() },
  { id: "splash", label: () => m.drumGridGroupSplash() },
  { id: "ride", label: () => m.drumGridGroupRide() },
  { id: "hiHat", label: () => m.drumGridGroupHiHat() },
  { id: "toms", label: () => m.drumGridGroupToms() },
  { id: "snare", label: () => m.drumGridGroupSnare() },
  { id: "kick", label: () => m.drumGridGroupKick() },
  { id: "percussion", label: () => m.drumGridGroupPercussion() },
];
const groupRank = (id: DrumGroupId) => GROUPS.findIndex((g) => g.id === id);
const groupLabel = (id: DrumGroupId) => GROUPS[groupRank(id)]?.label() ?? id;
/** The class that gives an element its group's colours (`--gc`, `--gt`). */
const groupClass = (id: DrumGroupId) => `drumgrid-g g-${id.replace(/[A-Z]/g, (x) => `-${x.toLowerCase()}`)}`;

/** A group as shown: its lanes in order, whether collapsed, its rows' top (px under the ruler). */
interface Group {
  id: DrumGroupId;
  lanes: Lane[];
  collapsed: boolean;
  top: number;
  height: number;
}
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
  /** Its General MIDI note, shown after its name (issue #338, point 6). */
  midi: number;
  /** The group of its drum or cymbal (issue #338). */
  group: DrumGroupId;
  add: number | null;
  /** Without hits: it can be hidden. */
  removable: boolean;
}

/** What Ctrl+C / Ctrl+X in the grid copied: the sounds of the selected lanes (top to bottom),
 * the width in ticks, and the hits by row and offset in ticks (so a paste works on any step
 * size and over triplet beats). Kept for the session, across tracks and songs. */
interface Clip {
  track: string;
  rows: Array<{ key: string; name: string; midi: number }>;
  width: number;
  hits: Array<{ row: number; offset: number; dynamic: DynamicName; accent: boolean }>;
}
let clip: Clip | null = null;

/** A cell of the grid by lane row and step counted through the whole song. */
interface Spot {
  row: number;
  at: number;
}

/** The "Add lane" menu's entry that takes the lanes back to the standard kit. */
const RESET = "reset";

/** Whether a piece is a sound in its plain form: a "(hit)", the ride's "(middle)", the closed
 * hi-hat, or a name without a manner of playing. */
const isPlain = (name: string) => /\((hit|middle|closed)\)|^[^(]*$/.test(name);

/** A sound's name without "(hit)", the plain way to play it (the full name is the tooltip). */
const shortName = (name: string) => name.replace(/\s*\(hit\)$/, "");

/** A sound "Add lane" offers: its lane key, its kit name, for a standard lane that name, and
 * its General MIDI note. */
interface Offer {
  key: string;
  name: string;
  label?: string;
  midi?: number;
  group?: DrumGroupId;
}

/** Whether every word of `query` is in the sound's names or its number (case does not matter). */
function matches(offer: Offer, query: string): boolean {
  const text = `${offer.name} ${offer.label ?? ""} ${offer.midi ?? ""}`.toLowerCase();
  return query
    .toLowerCase()
    .split(/\s+/)
    .filter(Boolean)
    .every((word) => text.includes(word));
}

/** "Add lane": a search field over the sounds that have no lane yet, under their groups' names
 * (issue #338), each group's kit sounds before the General MIDI sounds the kit lacks, with the
 * sound's number and a dot in its group's colour. A click or Enter adds the sound's lane and keeps the list open,
 * so several can be added in a row; the arrows choose, Escape or a click elsewhere closes it.
 * Placed in the document of the window the panel is in, so it works in a pop-out window too. */
function LanePicker(props: {
  anchor: HTMLElement;
  kit: Offer[];
  more: Offer[];
  /** The groups in the grid's order (the others follow in a drum set's order). */
  order: DrumGroupId[];
  canReset: boolean;
  onPick: (key: string) => void;
  onClose: () => void;
}) {
  const doc = props.anchor.ownerDocument;
  const view = doc.defaultView ?? window;
  const zoom = Number(getComputedStyle(doc.documentElement).getPropertyValue("--ui-zoom")) || 1;
  const rect = props.anchor.getBoundingClientRect();
  const width = 300 * zoom;
  const left = Math.max(4, Math.min(rect.left, view.innerWidth - width - 4)) / zoom;
  // Above the button when it sits in the lower half of the window (the grid is at the bottom).
  const above = rect.bottom > view.innerHeight / 2;
  const room = (above ? rect.top : view.innerHeight - rect.bottom) - 12;
  const style = {
    left: `${left}px`,
    "max-height": `${Math.min(420 * zoom, room) / zoom}px`,
    ...(above ? { bottom: `${(view.innerHeight - rect.top + 2) / zoom}px` } : { top: `${(rect.bottom + 2) / zoom}px` }),
  };
  const [query, setQuery] = createSignal("");
  const [chosen, setChosen] = createSignal(0);
  /** The matching sounds by group, in the grid's order of the groups. */
  const sections = () => {
    const found = [...props.kit, ...props.more].filter((o) => matches({ ...o, name: `${o.name} ${groupLabel(o.group ?? "percussion")}` }, query()));
    const order = [...props.order, ...GROUPS.map((g) => g.id).filter((g) => !props.order.includes(g))];
    return order.flatMap((id) => {
      const offers = found.filter((o) => (o.group ?? "percussion") === id);
      return offers.length > 0 ? [{ id, offers }] : [];
    });
  };
  const reset = () => props.canReset && matches({ key: RESET, name: m.drumGridResetLanes() }, query());
  /** Everything listed, in order, for the arrows and Enter. */
  const all = () => [...sections().flatMap((s) => s.offers), ...(reset() ? [{ key: RESET, name: m.drumGridResetLanes() }] : [])];
  createEffect(on(query, () => setChosen(0)));
  createEffect(() => {
    if (chosen() >= all().length) setChosen(Math.max(0, all().length - 1));
  });
  let element!: HTMLDivElement;
  let input!: HTMLInputElement;
  const outside = (event: MouseEvent) => {
    const target = event.target as Node;
    if (!element.contains(target) && !props.anchor.contains(target)) props.onClose();
  };
  onMount(() => {
    doc.addEventListener("mousedown", outside);
    input.focus();
  });
  onCleanup(() => doc.removeEventListener("mousedown", outside));
  function pick(key: string): void {
    props.onPick(key);
    if (key === RESET) props.onClose();
    else input.focus();
  }
  function onKeyDown(event: KeyboardEvent): void {
    const list = all();
    if (event.key === "Escape") props.onClose();
    else if (event.key === "ArrowDown") setChosen(Math.min(list.length - 1, chosen() + 1));
    else if (event.key === "ArrowUp") setChosen(Math.max(0, chosen() - 1));
    else if (event.key === "Enter") {
      if (list[chosen()]) pick(list[chosen()].key);
    } else return;
    event.preventDefault();
    event.stopPropagation();
    element.querySelector(".drumgrid-pick.chosen")?.scrollIntoView({ block: "nearest" });
  }
  const item = (o: Offer) => (
    <li>
      <button
        type="button"
        class="drumgrid-pick"
        classList={{ chosen: all()[chosen()]?.key === o.key }}
        tabIndex={-1}
        title={o.name}
        onMouseEnter={() => setChosen(all().findIndex((a) => a.key === o.key))}
        onClick={() => pick(o.key)}
      >
        <Show when={o.group}>
          <span class={`drumgrid-pick-dot ${groupClass(o.group!)}`} />
        </Show>
        <span class="drumgrid-pick-name">{o.label ? `${o.label} – ${shortName(o.name)}` : shortName(o.name)}</span>
        <Show when={o.midi !== undefined}>
          <span class="drumgrid-lane-midi">{o.midi}</span>
        </Show>
      </button>
    </li>
  );
  return (
    <Portal mount={doc.body}>
      <div ref={element} class="drumgrid-picker" role="dialog" aria-label={m.drumGridAddLaneTooltip()} style={style} onKeyDown={onKeyDown}>
        <input
          ref={input}
          type="search"
          class="drumgrid-search"
          placeholder={m.drumGridSearchSounds()}
          aria-label={m.drumGridSearchSounds()}
          value={query()}
          onInput={(event) => setQuery(event.currentTarget.value)}
        />
        <div class="drumgrid-picks">
          <For each={sections()}>
            {(section) => (
              <>
                <p class="drumgrid-picks-title">{groupLabel(section.id)}</p>
                <ul>
                  <For each={section.offers}>{item}</For>
                </ul>
              </>
            )}
          </For>
          <Show when={reset()}>
            <ul class="drumgrid-picks-reset">{item({ key: RESET, name: m.drumGridResetLanes() })}</ul>
          </Show>
          <Show when={all().length === 0}>
            <p class="drumgrid-picks-none">{m.drumGridNoSounds()}</p>
          </Show>
        </div>
      </div>
    </Portal>
  );
}

/** The choices for the beats the triplet command acts on (issue #338, point 8): eighth
 * triplets (3, also `T`), 16th triplets (6), or straight; the current one checked (none when
 * the beats differ). Opened by the toolbar's "Triplet" and as the grid's context menu, at
 * `at` (px in the window). The arrows choose, Enter picks, Escape or a click elsewhere closes. */
function TripletMenu(props: {
  doc: Document;
  at: { x: number; y: number };
  /** The button that opened it: a press on it closes the menu by its own click. */
  anchor?: HTMLElement;
  current: number | null;
  straight: number;
  onPick: (division: number) => void;
  onClose: () => void;
}) {
  const zoom = Number(getComputedStyle(props.doc.documentElement).getPropertyValue("--ui-zoom")) || 1;
  const view = props.doc.defaultView ?? window;
  const width = 232 * zoom;
  const style = {
    left: `${Math.max(4, Math.min(props.at.x, view.innerWidth - width - 4)) / zoom}px`,
    top: `${Math.min(props.at.y, view.innerHeight - 120 * zoom) / zoom}px`,
  };
  const items = [
    { division: 3, label: () => m.drumGridEighthTriplets(), key: "T" },
    { division: 6, label: () => m.drumGridSixteenthTriplets(), key: "" },
    { division: 0, label: () => m.drumGridStraightBeat({ n: props.straight / 4 }), key: "" },
  ];
  let element!: HTMLDivElement;
  const outside = (event: MouseEvent) => {
    const target = event.target as Node;
    if (!element.contains(target) && !props.anchor?.contains(target)) props.onClose();
  };
  onMount(() => {
    props.doc.addEventListener("mousedown", outside);
    (element.querySelector<HTMLElement>("[aria-checked=true]") ?? element.querySelector<HTMLElement>("button"))?.focus();
  });
  onCleanup(() => props.doc.removeEventListener("mousedown", outside));
  function onKeyDown(event: KeyboardEvent): void {
    const buttons = [...element.querySelectorAll<HTMLElement>("button")];
    const at = buttons.indexOf(props.doc.activeElement as HTMLElement);
    if (event.key === "Escape") props.onClose();
    else if (event.key === "ArrowDown") buttons[Math.min(buttons.length - 1, at + 1)]?.focus();
    else if (event.key === "ArrowUp") buttons[Math.max(0, at - 1)]?.focus();
    else if (event.key.toLowerCase() === "t" && !event.ctrlKey && !event.metaKey && !event.altKey) props.onPick(props.current === 3 || props.current === 6 ? 0 : 3);
    else return;
    event.preventDefault();
    event.stopPropagation();
  }
  return (
    <Portal mount={props.doc.body}>
      <div ref={element} class="drumgrid-menu" role="menu" aria-label={m.drumGridTriplet()} style={style} onKeyDown={onKeyDown}>
        <For each={items}>
          {(item) => (
            <>
              <Show when={item.division === 0}>
                <div class="drumgrid-menu-sep" role="separator" />
              </Show>
              <button
                type="button"
                class="drumgrid-menu-item"
                role="menuitemradio"
                aria-checked={props.current === item.division}
                data-division={item.division}
                onClick={() => props.onPick(item.division)}
              >
                <span class="drumgrid-menu-check">
                  <Show when={props.current === item.division}>
                    <Icon name="check" />
                  </Show>
                </span>
                {item.label()}
                <Show when={item.key}>
                  <kbd>{item.key}</kbd>
                </Show>
              </button>
            </>
          )}
        </For>
      </div>
    </Portal>
  );
}

function DrumGridPanel(props: PanelProps) {
  const [inspection, setInspection] = createSignal<Inspection | null>(null);
  const [stepId, setStepId] = createSignal("16");
  const [grid, setGrid] = createSignal<Grid | null>(null);
  const [scrollX, setScrollX] = createSignal(0);
  const [scrollY, setScrollY] = createSignal(0);
  const [viewWidth, setViewWidth] = createSignal(800);
  const [cursor, setCursor] = createSignal<{ x: number; own: boolean } | null>(null);
  /** The cell with the tab stop: lane key, bar (of the grid), step. */
  const [active, setActive] = createSignal<{ lane: string; bar: number; step: number } | null>(null);
  let root!: HTMLDivElement;
  let scroller!: HTMLDivElement;
  let addButton!: HTMLButtonElement;
  const [picking, setPicking] = createSignal(false);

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
  /** A position in steps of the grid's step (the engine's `beats`) in ticks. */
  const toTicks = (steps: number) => (steps * TICKS * step()[0]) / step()[1];

  /** Beats switched in this session (issue #338, point 8): `track|bar|beat` → 0, 3 or 6. An
   * empty beat switched to a triplet stays one only here, until its first hit writes it. */
  const [sessionBeats, setSessionBeats] = createSignal(new Map<string, number>());
  const beatKey = (barId: string, beat: number) => `${track()?.id ?? ""}|${barId}|${beat}`;
  function setSession(entries: Array<[string, number]>): void {
    const next = new Map(sessionBeats());
    for (const [key, division] of entries) next.set(key, division);
    setSessionBeats(next);
  }
  /** Each bar's tiles and beats. */
  const layouts = createMemo((): BarLayout[] => {
    const g = grid();
    if (!g) return [];
    const map = sessionBeats();
    return g.bars.map((bar) => layoutBar(bar, step()[1], (q) => map.get(beatKey(bar.id, q))));
  });
  /** How wide a quarter note is, in px. */
  const quarterW = () => (step()[1] / 4) * STEP_W;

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
        ? await api.drumGrid({ track: drums.id, firstBar: 0, bars: 1_000_000, step: step() })
        : null;
      if (mine !== generation) return;
      // The cells are made anew: a cell that had the focus gives it to its successor.
      const focused = root.ownerDocument.activeElement as HTMLElement | null;
      const cell = focused?.classList.contains("drumgrid-cell") && root.contains(focused) ? { ...focused.dataset } : null;
      setInspection(found);
      setGrid(next);
      if (cell && !root.contains(root.ownerDocument.activeElement)) {
        root.querySelector<HTMLElement>(`.drumgrid-cell[data-lane="${cell.lane}"][data-bar="${cell.bar}"][data-step="${cell.step}"]`)?.focus({ preventScroll: true });
      }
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
    const left: number[] = [];
    let x = 0;
    for (const layout of layouts()) {
      left.push(x);
      x += layout.width + BAR_GAP;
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
      const right = left[k] + (layouts()[k]?.width ?? 0);
      if (right >= from && left[k] <= to) out.push(k);
      else if (left[k] > to) break;
    }
    return out;
  });

  /** The hits under each tile (`bar:cell:piece`), in time order: a tile shows how many notes
   * lie under it when they are more than one, or one off its start (issue #338). */
  const tiles = createMemo(() => {
    const map = new Map<string, Grid["hits"]>();
    const list = layouts();
    for (const h of grid()?.hits ?? []) {
      const layout = list[h.bar];
      const cell = layout ? cellAt(layout, tickOf(h)) : -1;
      if (cell < 0) continue;
      const key = `${h.bar}:${cell}:${h.piece}`;
      const found = map.get(key);
      if (found) found.push(h);
      else map.set(key, [h]);
    }
    for (const hits of map.values()) hits.sort((a, b) => tickOf(a) - tickOf(b));
    return map;
  });
  const tileAt = (lane: Lane, bar: number, cell: number) => (lane.piece === null ? undefined : tiles().get(`${bar}:${cell}:${lane.piece}`));
  /** The hit right on a tile's start: the one the velocity keys change. */
  const hitAt = (lane: Lane, bar: number, cell: number) => {
    const c = layouts()[bar]?.cells[cell];
    return c ? tileAt(lane, bar, cell)?.find((h) => Math.abs(tickOf(h) - c.start) < 1e-9) : undefined;
  };
  /** How many notes a tile shows it covers (0: none, or one on its start). */
  const countAt = (lane: Lane, bar: number, cell: number) => {
    const list = tileAt(lane, bar, cell);
    if (!list) return 0;
    return list.length > 1 || !hitAt(lane, bar, cell) ? list.length : 0;
  };

  // ---- Lanes -------------------------------------------------------------------------------

  /** The standard kit's lanes for this kit: each slot's piece (or new sound) and its name. */
  /** Hits per kit piece in the song. */
  const hitCount = createMemo(() => {
    const count = new Map<number, number>();
    for (const h of grid()?.hits ?? []) count.set(h.piece, (count.get(h.piece) ?? 0) + 1);
    return count;
  });

  /** The standard kit's lanes for this kit: each slot's piece (or new sound) and its name. A
   * Guitar Pro kit has several pieces per note (two kicks, a ride's edge and middle …): a slot
   * takes the plain one the song plays most, else the first plain one in its notes' order. */
  const standard = createMemo(() => {
    const g = grid();
    const out = new Map<string, string>();
    if (!g) return { keys: [] as string[], labels: out };
    const count = hitCount();
    const taken = new Set<number>();
    const keys: string[] = [];
    for (const s of STANDARD) {
      const free = g.pieces.filter((p) => s.midi.includes(p.midi) && !taken.has(p.index));
      const plain = free.filter((p) => isPlain(p.name));
      const candidates = plain.length > 0 ? plain : free;
      const played = candidates.filter((p) => count.has(p.index)).sort((a, b) => count.get(b.index)! - count.get(a.index)!);
      const byOrder = [...candidates].sort((a, b) => s.midi.indexOf(a.midi) - s.midi.indexOf(b.midi));
      const piece = played[0] ?? byOrder[0];
      let key: string | null = null;
      if (piece) {
        taken.add(piece.index);
        key = `p${piece.index}`;
      } else if (g.more.some((p) => p.midi === s.midi[0])) {
        key = `m${s.midi[0]}`;
      }
      if (key) {
        keys.push(key);
        out.set(key, s.label());
      }
    }
    return { keys, labels: out };
  });

  /** The group of a lane key's sound. */
  const groupOf = (key: string): DrumGroupId =>
    (key.startsWith("p") ? grid()?.pieces[Number(key.slice(1))]?.group : grid()?.more.find((p) => `m${p.midi}` === key)?.group) ?? "percussion";
  const midiOf = (key: string) => (key.startsWith("p") ? grid()?.pieces[Number(key.slice(1))]?.midi : Number(key.slice(1))) ?? -1;

  /** A lane by its key ("p<index>": a kit piece, "m<midi>": a sound the kit lacks), or null. */
  function laneOf(key: string, used: Set<number>): Lane | null {
    const g = grid()!;
    const label = standard().labels.get(key);
    if (key.startsWith("p")) {
      const piece = g.pieces[Number(key.slice(1))];
      if (!piece) return null;
      return { key, label: label ?? shortName(piece.name), title: piece.name, piece: piece.index, midi: piece.midi, group: piece.group ?? "percussion", add: null, removable: !used.has(piece.index) };
    }
    const gm = g.more.find((p) => `m${p.midi}` === key);
    if (!gm) return null;
    return { key, label: label ?? shortName(gm.name), title: m.drumGridNewSound({ name: gm.name }), piece: null, midi: gm.midi, group: gm.group ?? "percussion", add: gm.midi, removable: true };
  }

  /** The lane keys in order: the ones saved with the track, else the standard kit; then every
   * sound with a hit that isn't among them, so nothing is hidden. */
  const laneKeys = createMemo((): string[] => {
    const g = grid();
    if (!g) return [];
    // The sounds with hits, most played first.
    const count = hitCount();
    const playedKeys = [...count.keys()].sort((a, b) => count.get(b)! - count.get(a)!).map((i) => `p${i}`);
    if (g.lanes) {
      // The saved lanes, then the sounds with hits they lack.
      const keys = g.lanes.map((l) => ("piece" in l ? `p${l.piece}` : `m${l.midi}`));
      const seen = new Set(keys);
      return [...keys, ...playedKeys.filter((k) => !seen.has(k))];
    }
    // The standard kit, each other sound with hits next to its family (the toms by pitch, high
    // to low), the rest after them.
    const std = standard().keys;
    const extras = playedKeys.filter((k) => !std.includes(k));
    const family = groupOf;
    const keys: string[] = [];
    for (const [i, key] of std.entries()) {
      const f = family(key);
      if (f === "toms") {
        if (keys.some((k) => family(k) === "toms")) continue;
        const toms = [...std, ...extras].filter((k) => family(k) === "toms");
        keys.push(...toms.sort((a, b) => midiOf(b) - midiOf(a)));
        continue;
      }
      keys.push(key);
      // After the family's last standard lane, its other sounds.
      if (f && !std.slice(i + 1).some((k) => family(k) === f)) keys.push(...extras.filter((k) => family(k) === f));
    }
    return [...keys, ...extras.filter((k) => !keys.includes(k))];
  });
  /** Every lane, in the order of the saved setup (or the standard), before grouping. */
  const laneList = createMemo((): Lane[] => {
    if (!grid()) return [];
    const used = new Set(grid()!.hits.map((h) => h.piece));
    const list = laneKeys().flatMap((key) => laneOf(key, used) ?? []);
    // No two lanes show the same name and number (issue #338, point 2): a kit can have two
    // pieces with one note, both with hits. The later one shows its full name, else a count.
    const shown = new Set<string>();
    return list.map((lane) => {
      let label = lane.label;
      if (shown.has(`${label}|${lane.midi}`) && lane.piece !== null) label = grid()!.pieces[lane.piece].name;
      for (let n = 2; shown.has(`${label}|${lane.midi}`); n++) label = `${lane.label} (${n})`;
      shown.add(`${label}|${lane.midi}`);
      return label === lane.label ? lane : { ...lane, label };
    });
  });

  /** The groups shown collapsed: the saved ones, and the change being saved until the grid
   * answers (so a click folds at once). */
  const [pendingCollapsed, setPendingCollapsed] = createSignal<DrumGroupId[] | null>(null);
  const collapsedIds = () => new Set(pendingCollapsed() ?? grid()?.collapsed ?? []);
  /** The groups with their lanes: in the order of their first saved lane, else of a drum set. */
  const groups = createMemo((): Group[] => {
    const byGroup = new Map<DrumGroupId, Lane[]>();
    for (const lane of laneList()) {
      const list = byGroup.get(lane.group);
      if (list) list.push(lane);
      else byGroup.set(lane.group, [lane]);
    }
    const order = grid()?.lanes ? [...byGroup.keys()] : GROUPS.map((g) => g.id).filter((id) => byGroup.has(id));
    const collapsed = collapsedIds();
    let top = 0;
    return order.map((id) => {
      const list = byGroup.get(id)!;
      const isCollapsed = collapsed.has(id);
      const height = GROUP_ROW + (isCollapsed ? 0 : list.length * ROW);
      const group = { id, lanes: list, collapsed: isCollapsed, top, height };
      top += height;
      return group;
    });
  });
  /** Every lane, grouped. */
  const allLanes = createMemo(() => groups().flatMap((g) => g.lanes));
  /** The lanes shown (those of expanded groups), top to bottom: the rows of the cells. */
  const lanes = createMemo(() => groups().flatMap((g) => (g.collapsed ? [] : g.lanes)));
  /** Where each shown lane's row starts, in px under the ruler. */
  const laneTops = createMemo(() => groups().flatMap((g) => (g.collapsed ? [] : g.lanes.map((_, k) => g.top + GROUP_ROW + k * ROW))));
  const rowsHeight = () => groups().reduce((sum, g) => sum + g.height, 0);
  /** The rows of a bar's cells: a group's band row, then its lanes. */
  const rows = createMemo(() => groups().flatMap((g) => [{ group: g, lane: null as Lane | null }, ...(g.collapsed ? [] : g.lanes.map((lane) => ({ group: g, lane })))]));
  /** What "Add lane" offers: the kit's other pieces, and the General MIDI sounds it lacks; never
   * a note that has a lane already, and each note once, since the player plays a note the same
   * whichever piece it is written with (issue #338, point 2). */
  const offers = createMemo(() => {
    const g = grid();
    if (!g) return { kit: [], more: [] };
    const taken = new Set(allLanes().map((l) => l.midi));
    const once = (midi: number) => {
      if (taken.has(midi)) return false;
      taken.add(midi);
      return true;
    };
    // Of a note's pieces, the plain one (without a manner of playing in its name) is offered.
    const plainFirst = [...g.pieces].sort((a, b) => Number(isPlain(b.name)) - Number(isPlain(a.name)));
    const offered = new Set(plainFirst.filter((p) => once(p.midi)).map((p) => p.index));
    return {
      kit: g.pieces
        .filter((p) => offered.has(p.index))
        .map((p) => ({ key: `p${p.index}`, name: p.name, label: standard().labels.get(`p${p.index}`), midi: p.midi, group: p.group })),
      more: g.more.filter((p) => once(p.midi)).map((p) => ({ key: `m${p.midi}`, name: p.name, label: standard().labels.get(`m${p.midi}`), midi: p.midi, group: p.group })),
    };
  });

  /** Saves the lanes with the track, in the song (one undo step), with the groups collapsed
   * (unchanged if not given); null: back to the standard. */
  async function saveLanes(keys: string[] | null, collapsed?: DrumGroupId[]): Promise<void> {
    const id = track()?.id;
    if (!api || !id) return;
    const drumLanes = keys?.map((k) => (k.startsWith("p") ? { piece: Number(k.slice(1)) } : { midi: Number(k.slice(1)) }));
    if (collapsed) setPendingCollapsed(collapsed);
    pendingSaves++;
    // One save after the other, so quick folds land in the song in their order.
    const run = saving.then(async () => {
      try {
        await api!.set({ track: { track: id, drumLanes: drumLanes ?? null, ...(keys && collapsed ? { drumCollapsed: collapsed } : {}) } });
        cancel?.();
        if (pendingSaves === 1) await reload();
      } catch (error) {
        if (error instanceof ProblemError) props.app.actions.showMessage(problemText(error.problem, error.detail));
      } finally {
        if (--pendingSaves === 0) setPendingCollapsed(null);
      }
    });
    saving = run;
    await run;
  }
  let saving: Promise<void> = Promise.resolve();
  let pendingSaves = 0;
  const currentKeys = () => allLanes().map((l) => l.key);
  const keysOf = (list: Group[]) => list.flatMap((g) => g.lanes.map((l) => l.key));
  /** Adds a lane at the end of its group, and shows the group: where a drum set has it, if it
   * isn't shown; unfolded, if it is collapsed. */
  function addLane(key: string): void {
    if (key === RESET) {
      void saveLanes(null);
      return;
    }
    if (!key) return;
    const group = groupOf(key);
    const keys = currentKeys().filter((k) => k !== key);
    const inGroup = keys.map((k, i) => [k, i] as const).filter(([k]) => groupOf(k) === group);
    let at: number;
    if (inGroup.length > 0) at = inGroup[inGroup.length - 1][1] + 1;
    else {
      const later = keys.findIndex((k) => groupRank(groupOf(k)) > groupRank(group));
      at = later < 0 ? keys.length : later;
    }
    keys.splice(at, 0, key);
    void saveLanes(keys, [...collapsedIds()].filter((g) => g !== group));
  }
  function removeLane(key: string): void {
    void saveLanes(currentKeys().filter((k) => k !== key));
  }
  /** Moves lane `key` to position `to` of its group's lanes (in the order before the move). */
  function moveLane(key: string, to: number): void {
    const list = groups().map((g) => ({ ...g, lanes: [...g.lanes] }));
    const group = list.find((g) => g.lanes.some((l) => l.key === key));
    if (!group) return;
    const from = group.lanes.findIndex((l) => l.key === key);
    if (to < 0 || to > group.lanes.length || to === from || to === from + 1) return;
    const [lane] = group.lanes.splice(from, 1);
    group.lanes.splice(to > from ? to - 1 : to, 0, lane);
    void saveLanes(keysOf(list));
  }
  /** Moves group `id` (with its lanes) to position `to` of the groups (in the order before). */
  function moveGroup(id: DrumGroupId, to: number): void {
    const list = [...groups()];
    const from = list.findIndex((g) => g.id === id);
    if (from < 0 || to < 0 || to > list.length || to === from || to === from + 1) return;
    const [group] = list.splice(from, 1);
    list.splice(to > from ? to - 1 : to, 0, group);
    void saveLanes(keysOf(list));
  }
  /** Folds or unfolds groups; saved with the lanes (one undo step). */
  function setCollapsed(ids: DrumGroupId[]): void {
    void saveLanes(currentKeys(), ids);
  }
  function toggleGroup(id: DrumGroupId, collapse = !collapsedIds().has(id)): void {
    if (collapse === collapsedIds().has(id)) return;
    const ids = [...collapsedIds()].filter((g) => g !== id);
    setCollapsed(collapse ? [...ids, id] : ids);
  }

  // ---- Reordering groups and lanes by dragging their names -----------------------------------

  /** While a group or lane is dragged: what, where it would go (an index between the groups, or
   * between its group's lanes), and the lane row a lane is over outside its group (it can't go
   * there: a note says so). */
  const [drag, setDrag] = createSignal<{ key: string; group: DrumGroupId; lane: boolean; to: number | null; blocked: number | null } | null>(null);
  /** Set when a drag ended: the click that follows doesn't fold the header. */
  let draggedHeader = false;
  /** The y (px from the canvas's top) of a point on screen. */
  function canvasY(clientY: number): number {
    const canvas = root.querySelector<HTMLElement>(".drumgrid-canvas");
    if (!canvas) return 0;
    const box = canvas.getBoundingClientRect();
    const zoom = box.height / canvas.offsetHeight || 1;
    return (clientY - box.top) / zoom;
  }
  function dropGroup(y: number): number {
    const list = groups();
    const found = list.findIndex((g) => y - RULER < g.top + g.height / 2);
    return found < 0 ? list.length : found;
  }
  function startDrag(event: PointerEvent, key: string, group: DrumGroupId, lane: boolean): void {
    if (event.button !== 0) return;
    const startY = event.clientY;
    let moved = false;
    const move = (e: PointerEvent) => {
      if (!moved && Math.abs(e.clientY - startY) < 4) return;
      moved = true;
      const y = canvasY(e.clientY);
      if (!lane) {
        setDrag({ key, group, lane, to: dropGroup(y), blocked: null });
        return;
      }
      const g = groups().find((x) => x.id === group)!;
      const first = RULER + g.top + GROUP_ROW;
      const end = first + g.lanes.length * ROW;
      if (y >= first - ROW / 2 && y <= end + ROW / 2) {
        setDrag({ key, group, lane, to: Math.max(0, Math.min(g.lanes.length, Math.round((y - first) / ROW))), blocked: null });
      } else {
        // Over another group: the row under the pointer says it can't go there.
        const rows = laneTops();
        let row = rows.findIndex((top) => y - RULER >= top && y - RULER < top + ROW);
        if (row < 0) row = rows.findIndex((top) => top > y - RULER);
        setDrag({ key, group, lane, to: null, blocked: row < 0 ? null : row });
      }
    };
    const end = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", end);
      window.removeEventListener("pointercancel", end);
      const d = drag();
      setDrag(null);
      if (moved) {
        draggedHeader = true;
        setTimeout(() => (draggedHeader = false), 0);
      }
      if (moved && d && d.to !== null) {
        if (d.lane) moveLane(d.key, d.to);
        else moveGroup(d.group, d.to);
      }
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", end);
    window.addEventListener("pointercancel", end);
  }
  /** Where the line that shows a drop goes: its top (px from the canvas) and width. */
  const dropLine = () => {
    const d = drag();
    if (!d || d.to === null) return null;
    if (!d.lane) {
      const list = groups();
      const top = d.to < list.length ? list[d.to].top : rowsHeight();
      return { top: RULER + top, width: viewWidth(), lane: false };
    }
    const g = groups().find((x) => x.id === d.group);
    if (!g) return null;
    return { top: RULER + g.top + GROUP_ROW + d.to * ROW, width: LANE_DROP_W, lane: true };
  };

  /** Moves the focus in the name column: to the header of a group or the name of a lane. */
  function focusName(selector: string): void {
    // At once if it is there, else once the grid has the new order.
    const find = () => root.querySelector<HTMLElement>(selector);
    const now = find();
    if (now) now.focus();
    const later = () => {
      const el = find();
      if (el && el !== root.ownerDocument.activeElement) el.focus();
    };
    setTimeout(later, 150);
    setTimeout(later, 400);
  }
  /** The headers and lane names of the name column, top to bottom. */
  const nameStops = () => [...root.querySelectorAll<HTMLElement>(".drumgrid-group-toggle, .drumgrid-lane-name")];
  /** Up and Down in the name column: the previous or next header or lane name. */
  function stepName(from: HTMLElement, by: number): void {
    const stops = nameStops();
    stops[stops.indexOf(from) + by]?.focus();
  }
  function onGroupKey(event: KeyboardEvent, g: Group): void {
    const selector = `.drumgrid-group[data-group="${g.id}"] .drumgrid-group-toggle`;
    if (event.altKey && (event.key === "ArrowUp" || event.key === "ArrowDown")) {
      const index = groups().findIndex((x) => x.id === g.id);
      const up = event.key === "ArrowUp";
      if (!(up && index === 0) && !(!up && index === groups().length - 1)) {
        moveGroup(g.id, up ? index - 1 : index + 2);
        focusName(selector);
      }
    } else if (event.altKey || event.ctrlKey || event.metaKey) return;
    // Enter here, not as the button's click (Space plays and stops everywhere, #112).
    else if (event.key === "Enter") toggleGroup(g.id);
    else if (event.key === "ArrowLeft") {
      if (!g.collapsed) toggleGroup(g.id, true);
    } else if (event.key === "ArrowRight") {
      if (g.collapsed) toggleGroup(g.id, false);
      else root.querySelector<HTMLElement>(`.drumgrid-head[data-lane="${g.lanes[0]?.key}"] .drumgrid-lane-name`)?.focus();
    } else if (event.key === "ArrowUp" || event.key === "ArrowDown") stepName(event.currentTarget as HTMLElement, event.key === "ArrowUp" ? -1 : 1);
    else return;
    event.preventDefault();
    event.stopPropagation();
  }
  function onLaneNameKey(event: KeyboardEvent, lane: Lane): void {
    const g = groups().find((x) => x.id === lane.group);
    if (!g) return;
    const row = g.lanes.findIndex((l) => l.key === lane.key);
    if (event.altKey && (event.key === "ArrowUp" || event.key === "ArrowDown")) {
      // Within its group: Alt+Up/Down stops at the group's edge.
      const up = event.key === "ArrowUp";
      if (!(up && row === 0) && !(!up && row === g.lanes.length - 1)) {
        moveLane(lane.key, up ? row - 1 : row + 2);
        focusName(`.drumgrid-head[data-lane="${lane.key}"] .drumgrid-lane-name`);
      }
    } else if (event.altKey || event.ctrlKey || event.metaKey) return;
    else if (event.key === "ArrowLeft") root.querySelector<HTMLElement>(`.drumgrid-group[data-group="${g.id}"] .drumgrid-group-toggle`)?.focus();
    else if (event.key === "ArrowUp" || event.key === "ArrowDown") stepName(event.currentTarget as HTMLElement, event.key === "ArrowUp" ? -1 : 1);
    else return;
    event.preventDefault();
    event.stopPropagation();
  }

  /** The marks of a collapsed group's band: per bar, the steps where one of its sounds has a
   * hit, with the strongest velocity there. */
  const marks = createMemo(() => {
    const out = new Map<DrumGroupId, Map<number, Map<number, number>>>();
    const groupOfPiece = new Map<number, DrumGroupId>();
    for (const g of groups()) if (g.collapsed) for (const l of g.lanes) if (l.piece !== null) groupOfPiece.set(l.piece, g.id);
    for (const h of grid()?.hits ?? []) {
      const id = groupOfPiece.get(h.piece);
      const layout = layouts()[h.bar];
      if (!id || !layout) continue;
      const cell = cellAt(layout, tickOf(h));
      if (cell < 0) continue;
      let bars = out.get(id);
      if (!bars) out.set(id, (bars = new Map()));
      let steps = bars.get(h.bar);
      if (!steps) bars.set(h.bar, (steps = new Map()));
      steps.set(cell, Math.max(steps.get(cell) ?? 0, STRENGTH[h.dynamic]));
    }
    return out;
  });

  /** The group whose header is pinned at the top while its lanes scroll under it. */
  const pinned = createMemo(() => {
    const y = scrollY();
    return groups().find((g) => !g.collapsed && g.top < y && g.top + g.height > y + GROUP_ROW)?.id ?? null;
  });
  /** The group whose header has the pointer or the keyboard focus (its band shows it too). */
  const [hoverGroup, setHoverGroup] = createSignal<DrumGroupId | null>(null);
  const [focusGroup, setFocusGroup] = createSignal<DrumGroupId | null>(null);

  // ---- Cursor and playhead -----------------------------------------------------------------

  /** Where a time (ticks into grid bar `k`) is, from the first bar's left edge: every quarter
   * note has the same width, straight or triplet. */
  const xAt = (k: number, ticks: number) => (geometry().left[k] ?? 0) + (ticks / QUARTER) * quarterW();
  /** Where a tile of bar `k` starts, from the first bar's left edge. */
  const cellX = (k: number, cell: number) => (geometry().left[k] ?? 0) + (layouts()[k]?.cells[cell]?.x ?? 0);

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
    if (own) {
      // The cursor's own voice (#312): a cursor in voice 2 stands on its beat too.
      const beats = g.beats.filter((b) => b.bar === k && b.voice === at.voice);
      steps = at.beat === null ? (beats.at(-1)?.end ?? 0) : (beats.find((b) => b.id === at.beat)?.start ?? 0);
    }
    const x = xAt(k, toTicks(steps));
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
      if (offset < length || g.bars[k + 1]?.index !== status.bar) return xAt(k, Math.min(offset, length) * TICKS);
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

  /** Puts the score's cursor on the beat at `ticks` into grid bar `k` (the end slot past the
   * voice's last beat). */
  function cursorTo(k: number, ticks: number): void {
    const g = grid();
    const index = shown();
    if (!api || !g || index === null || !g.bars[k]) return;
    // The score's cursor goes into voice 1 (goToBeat).
    const beats = g.beats.filter((b) => b.bar === k && b.voice === 0);
    const beat = beats.find((b) => toTicks(b.start) <= ticks + 1e-9 && ticks < toTicks(b.end) - 1e-9) ?? null;
    api.goToBeat(index, g.bars[k].index, g.bars[k].id, beat?.id ?? null);
  }

  // ---- Writing -----------------------------------------------------------------------------

  /** Sets a hit on a tile (on its start, in its beat's division), or clears every note under
   * it. A hit in a triplet beat keeps the beat a triplet for the session, also once it is
   * cleared again. */
  async function write(lane: Lane, bar: number, stepIndex: number, hit: { dynamic: DynamicName; accent: boolean } | null) {
    const g = grid();
    const t = track();
    const cell = layouts()[bar]?.cells[stepIndex];
    if (!api || !g || !t || !cell) return;
    if (lane.piece === null && hit === null) return;
    setNote(null);
    try {
      await api.setDrumHit({
        track: t.id,
        bar: g.bars[bar].id,
        step: cell.step,
        index: cell.index,
        piece: lane.piece ?? 0,
        hit,
        ...(hit === null ? { span: [cell.length, TICKS] as [number, number] } : {}),
        ...(lane.add !== null ? { addPiece: lane.add } : {}),
      });
      if (cell.division > 0) setSession([[beatKey(g.bars[bar].id, cell.beat), cell.division]]);
      // The grid's own click shows at once; edits elsewhere wait for typing to pause.
      cancel?.();
      await reload();
      cursorTo(bar, cell.start);
    } catch (error) {
      if (error instanceof ProblemError) props.app.actions.showMessage(problemText(error.problem, error.detail));
    }
  }

  /** What the press that starts a click found: whether its tile had the focus already, and
   * the tile focused before (where a Shift+click selects from). Set in startSelect(). */
  let pressed: { cell: HTMLElement; focused: boolean; before: { lane: string; bar: number; step: number } | null } | null = null;
  /** The tile ("lane:bar:step") whose hit the last click set or cleared: the further clicks of
   * a quick series on it leave it as it is. */
  let toggledBy: string | null = null;

  /** A click on a tile. The first click focuses it (and puts the score's cursor there); a click
   * on the focused tile sets or clears its hit (with Shift: a loud hit with an accent). Shift+click
   * on another tile selects from the focused tile (or where the selection started) to it.
   * Enter on the focused tile is a click on it. */
  function press(event: MouseEvent, lane: Lane, bar: number, stepIndex: number): void {
    // The click that ends a drag selects, it doesn't set a hit.
    if (dragged) {
      dragged = false;
      return;
    }
    const cell = event.currentTarget as HTMLElement;
    // A click from the keyboard (Enter, Space) comes without a press: its tile has the focus.
    const fromKeys = event.detail === 0;
    const info = !fromKeys && pressed?.cell === cell ? pressed : null;
    pressed = null;
    // A quick double-click sets or clears the hit once (issue #338, point 5): its second click
    // counts as a click on the focused tile, unless its first click already did that.
    const spot = `${lane.key}:${bar}:${stepIndex}`;
    const second = event.detail >= 2 && !event.shiftKey;
    if (second && toggledBy === spot) return;
    toggledBy = null;
    const focused = fromKeys || second || (info?.focused ?? false);
    if (!focused && event.shiftKey) {
      const list = lanes();
      const from = info?.before ?? active();
      const row = list.findIndex((l) => l.key === from?.lane);
      if (from && row >= 0) {
        const sel = selection();
        const anchor = sel?.anchor ?? { row, at: toAt(from.bar, from.step) };
        setSelection({ anchor, head: { row: list.indexOf(lane), at: toAt(bar, stepIndex) } });
        setActive({ lane: lane.key, bar, step: stepIndex });
        return;
      }
    }
    setSelection(null);
    setActive({ lane: lane.key, bar, step: stepIndex });
    if (!focused) {
      cursorTo(bar, layouts()[bar]?.cells[stepIndex]?.start ?? 0);
      return;
    }
    // A tile with notes under it is cleared, all of them (issue #338).
    const existing = tileAt(lane, bar, stepIndex);
    // Further clicks of the same quick series leave it as it is now.
    if (!fromKeys) toggledBy = spot;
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

  // ---- Selection and clipboard ------------------------------------------------------------

  /** Where each bar of the grid starts, in tiles through the whole song and in ticks, and the
   * song's tiles. */
  const stepStarts = createMemo(() => {
    const starts: number[] = [];
    const ticks: number[] = [];
    let n = 0;
    let t = 0;
    for (const layout of layouts()) {
      starts.push(n);
      ticks.push(t);
      n += layout.cells.length;
      t += layout.ticks;
    }
    return { starts, ticks, total: n };
  });
  /** Where a tile through the song starts and ends, in ticks through the song. */
  const tileTicks = (at: number) => {
    const where = fromAt(at);
    const cell = layouts()[where.bar]?.cells[where.step];
    const start = (stepStarts().ticks[where.bar] ?? 0) + (cell?.start ?? 0);
    return { start, end: start + (cell?.length ?? 0) };
  };
  const toAt = (bar: number, stepIndex: number) => (stepStarts().starts[bar] ?? 0) + stepIndex;
  /** The bar and step of a step through the song. */
  function fromAt(at: number): { bar: number; step: number } {
    const starts = stepStarts().starts;
    let lo = 0;
    let hi = starts.length - 1;
    while (lo < hi) {
      const mid = (lo + hi + 1) >> 1;
      if (starts[mid] <= at) lo = mid;
      else hi = mid - 1;
    }
    return { bar: lo, step: at - (starts[lo] ?? 0) };
  }

  /** The selection: from where it started (anchor) to where it ends (head), both included. */
  const [selection, setSelection] = createSignal<{ anchor: Spot; head: Spot } | null>(null);
  const selected = () => {
    const sel = selection();
    if (!sel) return null;
    const rows = Math.max(0, lanes().length - 1);
    return {
      r0: Math.min(Math.min(sel.anchor.row, sel.head.row), rows),
      r1: Math.min(Math.max(sel.anchor.row, sel.head.row), rows),
      a0: Math.min(sel.anchor.at, sel.head.at),
      a1: Math.max(sel.anchor.at, sel.head.at),
    };
  };
  // Another track or step size: the selection doesn't carry over.
  createEffect(on([shown, stepId], () => setSelection(null), { defer: true }));
  /** The selection's rectangle over the grid, in px from the canvas. */
  const selectionBox = () => {
    const box = selected();
    if (!box) return null;
    const first = fromAt(box.a0);
    const last = fromAt(box.a1);
    const end = layouts()[last.bar]?.cells[last.step];
    const left = HEAD + cellX(first.bar, first.step);
    return {
      left,
      width: HEAD + cellX(last.bar, last.step) + (end?.w ?? STEP_W) - left,
      top: RULER + (laneTops()[box.r0] ?? 0),
      height: (laneTops()[box.r1] ?? 0) + ROW - (laneTops()[box.r0] ?? 0),
    };
  };
  const spotOf = (cell: HTMLElement): Spot | null => {
    const row = lanes().findIndex((l) => l.key === cell.dataset.lane);
    return row < 0 ? null : { row, at: toAt(Number(cell.dataset.bar), Number(cell.dataset.step)) };
  };

  /** Set while a drag selected: the click at its end then does nothing. */
  let dragged = false;
  /** A press on a cell: a drag from there to another cell selects them (the view scrolls along
   * at the edges); a press without a drag is a click (press()). */
  function startSelect(event: PointerEvent): void {
    const cell = (event.target as Element | null)?.closest?.<HTMLElement>(".drumgrid-cell");
    if (event.button !== 0 || !cell) return;
    const from = spotOf(cell);
    if (!from) return;
    // Before the press moves the focus: had this tile the focus, and which tile had it.
    const doc0 = root.ownerDocument;
    pressed = { cell, focused: doc0.activeElement === cell, before: active() };
    // Shift+press is a Shift+click (select from the focused tile), not the start of a drag.
    if (event.shiftKey) return;
    dragged = false;
    const doc = root.ownerDocument;
    let last = from;
    const move = (e: PointerEvent) => {
      const box = scroller.getBoundingClientRect();
      const zoom = box.width / scroller.offsetWidth || 1;
      // Past the grid's edges (or over the lane names or the ruler) the view scrolls along.
      if (e.clientX > box.right) scroller.scrollLeft += 18;
      else if (e.clientX < box.left + HEAD * zoom) scroller.scrollLeft -= 18;
      if (e.clientY > box.bottom) scroller.scrollTop += 10;
      else if (e.clientY < box.top + RULER * zoom) scroller.scrollTop -= 10;
      const under = doc.elementFromPoint(e.clientX, e.clientY)?.closest?.<HTMLElement>(".drumgrid-cell");
      const at = under ? spotOf(under) : null;
      if (at) last = at;
      if (last.row !== from.row || last.at !== from.at) {
        dragged = true;
        setSelection({ anchor: from, head: last });
      }
    };
    const end = () => {
      doc.removeEventListener("pointermove", move);
      doc.removeEventListener("pointerup", end);
      doc.removeEventListener("pointercancel", end);
      // A click only comes when the press and the release are on one element.
      if (dragged) setTimeout(() => (dragged = false), 0);
    };
    doc.addEventListener("pointermove", move);
    doc.addEventListener("pointerup", end);
    doc.addEventListener("pointercancel", end);
  }

  /** The hits in the selection (or the focused cell): their lane row, tile through the song
   * and time through the song (ticks). */
  function hitsIn(box: { r0: number; r1: number; a0: number; a1: number }) {
    const rowOf = new Map(lanes().map((l, row) => [l.piece, row] as const));
    return (grid()?.hits ?? []).flatMap((h) => {
      const row = rowOf.get(h.piece);
      const layout = layouts()[h.bar];
      const cell = layout ? cellAt(layout, tickOf(h)) : -1;
      if (row === undefined || cell < 0) return [];
      const at = toAt(h.bar, cell);
      const ticks = (stepStarts().ticks[h.bar] ?? 0) + tickOf(h);
      return row >= box.r0 && row <= box.r1 && at >= box.a0 && at <= box.a1 ? [{ ...h, row, at, ticks }] : [];
    });
  }
  /** The selection, else the focused cell, as a box. */
  function currentBox() {
    const box = selected();
    if (box) return box;
    const a = tabStop();
    if (!a) return null;
    const row = lanes().findIndex((l) => l.key === a.lane);
    const at = toAt(a.bar, a.step);
    return row < 0 ? null : { r0: row, r1: row, a0: at, a1: at };
  }

  function copy(): number {
    const box = currentBox();
    const t = track();
    const g = grid();
    if (!box || !t || !g) return 0;
    const list = lanes().slice(box.r0, box.r1 + 1);
    const hits = hitsIn(box);
    const base = tileTicks(box.a0).start;
    clip = {
      track: t.id,
      width: tileTicks(box.a1).end - base,
      rows: list.map((l) => ({ key: l.key, name: l.title.replace(/^.*: /, ""), midi: midiOf(l.key) })),
      hits: hits.map((h) => ({ row: h.row - box.r0, offset: h.ticks - base, dynamic: h.dynamic, accent: h.accent })),
    };
    // The kit's own name for the sound (a new sound's title is a sentence).
    clip.rows = clip.rows.map((r, k) => ({ ...r, name: list[k].piece !== null ? g.pieces[list[k].piece!].name : r.name }));
    props.app.actions.showMessage(m.drumGridCopied({ n: hits.length }));
    return hits.length;
  }

  /** Sends hits as one undo step, then shows the grid again. */
  async function writeAll(hits: Array<{ at: number; lane: Lane; hit: { dynamic: DynamicName; accent: boolean } | null }>): Promise<void> {
    const g = grid();
    const t = track();
    if (!api || !g || !t || hits.length === 0) return;
    setNote(null);
    const triplets: Array<[string, number]> = [];
    try {
      await api.writeDrumHits({
        track: t.id,
        step: step(),
        hits: hits.flatMap(({ at, lane, hit }) => {
          const where = fromAt(at);
          const cell = layouts()[where.bar]?.cells[where.step];
          if (!cell) return [];
          if (hit && cell.division > 0) triplets.push([beatKey(g.bars[where.bar].id, cell.beat), cell.division]);
          return [
            {
              bar: g.bars[where.bar].id,
              index: cell.index,
              step: cell.step,
              piece: lane.piece ?? 0,
              hit,
              ...(hit === null ? { span: [cell.length, TICKS] as [number, number] } : {}),
              ...(lane.add !== null ? { addPiece: lane.add } : {}),
            },
          ];
        }),
      });
      if (triplets.length > 0) setSession(triplets);
      cancel?.();
      await reload();
    } catch (error) {
      if (error instanceof ProblemError) props.app.actions.showMessage(problemText(error.problem, error.detail));
    }
  }

  /** Clears the hits of the selection (or the focused cell): every note under its tiles. */
  function clearSelected(): void {
    const box = currentBox();
    if (!box) return;
    const list = lanes();
    const seen = new Set<string>();
    void writeAll(
      hitsIn(box).flatMap((h) => {
        const key = `${h.row}:${h.at}`;
        if (seen.has(key)) return [];
        seen.add(key);
        return [{ at: h.at, lane: list[h.row], hit: null }];
      }),
    );
  }

  /** Pastes what was copied at the selection's top left (or the focused cell): over the same
   * sounds, or, when one lane was copied, over the lane pasted on. The area pasted over is
   * replaced. Each hit goes onto the tile its time falls in (on the tile's start), so another
   * step size or a triplet beat takes it as its grid has it. */
  async function paste(): Promise<void> {
    const box = currentBox();
    const g = grid();
    const t = track();
    if (!box || !g || !t) return;
    if (!clip) {
      props.app.actions.showMessage(m.drumGridNothingCopied());
      return;
    }
    const c = clip;
    const list = lanes();
    const base = tileTicks(box.a0).start;
    /** The lane each copied row goes to. */
    const target = (row: number): Lane | null => {
      if (c.rows.length === 1) return list[box.r0] ?? null;
      const r = c.rows[row];
      if (c.track === t.id) {
        const same = list.find((l) => l.key === r.key);
        if (same) return same;
      }
      const byName = list.find((l) => l.piece !== null && g.pieces[l.piece].name === r.name && g.pieces[l.piece].midi === r.midi);
      if (byName) return byName;
      const piece = g.pieces.find((p) => p.name === r.name && p.midi === r.midi) ?? g.pieces.find((p) => p.midi === r.midi && isPlain(p.name));
      if (piece) return { key: `p${piece.index}`, label: piece.name, title: piece.name, piece: piece.index, midi: piece.midi, group: piece.group, add: null, removable: false };
      const sound = g.more.find((p) => p.midi === r.midi);
      return list.find((l) => l.add === r.midi) ?? (sound ? { key: `m${r.midi}`, label: "", title: "", piece: null, midi: r.midi, group: sound.group, add: r.midi, removable: false } : null);
    };
    const writes: Array<{ at: number; lane: Lane; hit: { dynamic: DynamicName; accent: boolean } | null }> = [];
    const rowsHit: number[] = [];
    let last = box.a0;
    for (let row = 0; row < c.rows.length; row++) {
      const lane = target(row);
      if (!lane) continue;
      const laneRow = list.findIndex((l) => l.key === lane.key);
      if (laneRow >= 0) rowsHit.push(laneRow);
      const hits = c.hits.filter((h) => h.row === row);
      for (let at = box.a0; at < stepStarts().total; at++) {
        const tile = tileTicks(at);
        if (tile.start - base >= c.width - 1e-9) break;
        last = Math.max(last, at);
        const want = hits.find((h) => h.offset >= tile.start - base - 1e-9 && h.offset < tile.end - base - 1e-9) ?? null;
        const where = fromAt(at);
        if (tileAt(lane, where.bar, where.step)) writes.push({ at, lane, hit: null });
        if (want) writes.push({ at, lane, hit: { dynamic: want.dynamic, accent: want.accent } });
      }
    }
    await writeAll(writes);
    // The pasted area is selected.
    if (rowsHit.length > 0) setSelection({ anchor: { row: Math.min(...rowsHit), at: box.a0 }, head: { row: Math.max(...rowsHit), at: last } });
  }

  // ---- Keyboard ----------------------------------------------------------------------------

  /** The cell with the tab stop: the active one if it still exists, else the first in view. */
  const tabStop = createMemo(() => {
    const a = active();
    const g = grid();
    const list = lanes();
    if (!g || list.length === 0) return null;
    if (a && list.some((l) => l.key === a.lane) && g.bars[a.bar] && a.step < (layouts()[a.bar]?.cells.length ?? 0)) return a;
    return { lane: list[0].key, bar: visibleBars()[0] ?? 0, step: 0 };
  });
  const isTabStop = (lane: string, bar: number, stepIndex: number) => {
    const t = tabStop();
    return t !== null && t.lane === lane && t.bar === bar && t.step === stepIndex;
  };

  /** Focuses a cell, scrolling it into view first (only the bars in view are made). */
  function focusCell(lane: string, bar: number, stepIndex: number): void {
    setActive({ lane, bar, step: stepIndex });
    reveal(cellX(bar, stepIndex), STEP_W * 2);
    const find = () => root.querySelector<HTMLElement>(`.drumgrid-cell[data-lane="${lane}"][data-bar="${bar}"][data-step="${stepIndex}"]`);
    // At once when the cell is made (fast keys then start from it), else once it is.
    const cell = find();
    if (cell) cell.focus();
    else requestAnimationFrame(() => find()?.focus());
  }

  /** Bound on the panel's root itself (not delegated), so it runs before the dock's Escape
   * (which goes back to the score unless the event was used). */
  function onKeyDown(event: KeyboardEvent): void {
    if (event.key === "Escape") {
      event.preventDefault();
      event.stopPropagation();
      // The first Escape drops the selection, the next one goes back to the score.
      if (selection()) setSelection(null);
      else props.app.actions.focusScore();
      return;
    }
    // T: triplet beats (issue #338); not while typing in a field.
    const typing = (event.target as Element | null)?.closest?.("input, select, textarea");
    if (event.key.toLowerCase() === "t" && !event.ctrlKey && !event.metaKey && !event.altKey && !event.shiftKey && !typing && grid()) {
      event.preventDefault();
      event.stopPropagation();
      toggleTriplet();
      return;
    }
    const cell = (event.target as Element | null)?.closest?.<HTMLElement>(".drumgrid-cell");
    const g = grid();
    if (!cell || !g) return;
    const command = event.ctrlKey || event.metaKey;
    const letter = event.key.toLowerCase();
    if ((command && !event.altKey && ["c", "x", "v", "a"].includes(letter)) || (!command && (event.key === "Delete" || event.key === "Backspace"))) {
      event.preventDefault();
      event.stopPropagation();
      if (letter === "c") copy();
      else if (letter === "x") {
        copy();
        clearSelected();
      } else if (letter === "v") void paste();
      else if (letter === "a") {
        const rows = lanes().length - 1;
        if (rows >= 0) setSelection({ anchor: { row: 0, at: 0 }, head: { row: rows, at: stepStarts().total - 1 } });
      } else clearSelected();
      return;
    }
    const laneKey = cell.dataset.lane!;
    const bar = Number(cell.dataset.bar);
    const stepIndex = Number(cell.dataset.step);
    const lane = lanes().find((l) => l.key === laneKey);
    if (!lane) return;
    // Shift+Enter: a loud hit with an accent on the focused tile.
    if (event.key === "Enter" && event.shiftKey && !event.ctrlKey && !event.altKey) {
      event.preventDefault();
      event.stopPropagation();
      setSelection(null);
      void write(lane, bar, stepIndex, { dynamic: "f", accent: true });
      return;
    }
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
      else if (bar > 0) next = { lane: laneKey, bar: bar - 1, step: (layouts()[bar - 1]?.cells.length ?? 1) - 1 };
    } else if (event.key === "ArrowRight") {
      if (stepIndex < (layouts()[bar]?.cells.length ?? 0) - 1) next = { lane: laneKey, bar, step: stepIndex + 1 };
      else if (bar < g.bars.length - 1) next = { lane: laneKey, bar: bar + 1, step: 0 };
    } else return;
    // The arrows move in the grid, not the score's cursor.
    event.preventDefault();
    event.stopPropagation();
    if (!next) return;
    // Shift+arrows select from where the selection started (or this cell) to the next cell.
    if (event.shiftKey) {
      const head = { row: list.findIndex((l) => l.key === next.lane), at: toAt(next.bar, next.step) };
      // A selection goes on from its end; from anywhere else a new one starts here.
      const sel = selection();
      const here = { row, at: toAt(bar, stepIndex) };
      const goesOn = sel && sel.head.row === here.row && sel.head.at === here.at;
      setSelection({ anchor: goesOn ? sel.anchor : here, head });
    } else setSelection(null);
    focusCell(next.lane, next.bar, next.step);
  }

  // ---- Triplet beats (issue #338, point 8) -------------------------------------------------

  /** The beats the triplet command acts on: the selection's, else the focused tile's (bars in
   * eighths, 6/8 …, have none). */
  const targetBeats = createMemo((): Array<{ bar: number; beat: number }> => {
    const box = currentBox();
    if (!box) return [];
    const out: Array<{ bar: number; beat: number }> = [];
    const seen = new Set<string>();
    for (let at = box.a0; at <= box.a1; at++) {
      const where = fromAt(at);
      const layout = layouts()[where.bar];
      const cell = layout?.cells[where.step];
      if (!cell || layout.beats.length === 0) continue;
      const key = `${where.bar}:${cell.beat}`;
      if (seen.has(key)) continue;
      seen.add(key);
      out.push({ bar: where.bar, beat: cell.beat });
    }
    return out;
  });
  const beatView = (b: { bar: number; beat: number }) => layouts()[b.bar]?.beats[b.beat];
  /** How the target beats are divided, if alike (3, 6 or 0), else null. */
  const targetDivision = () => {
    const kinds = new Set(targetBeats().map((b) => beatView(b)?.division ?? 0));
    return kinds.size === 1 ? [...kinds][0] : null;
  };
  const tripletPressed = () => targetBeats().some((b) => (beatView(b)?.division ?? 0) > 0);
  /** The target beats are triplets for this session only (still empty). */
  const sessionOnly = () => targetBeats().length > 0 && targetBeats().every((b) => beatView(b)?.session);
  /** The beats selected in the ruler's numbers. */
  const selectedBeats = createMemo(() => new Set(selection() ? targetBeats().map((b) => `${b.bar}:${b.beat}`) : []));

  /** A short note in the toolbar: what switching a beat did, or why it didn't. */
  const [note, setNote] = createSignal<string | null>(null);
  let noteTimer: ReturnType<typeof setTimeout> | undefined;
  createEffect(
    on(note, (text) => {
      clearTimeout(noteTimer);
      if (text) noteTimer = setTimeout(() => setNote(null), 12_000);
    }),
  );
  onCleanup(() => clearTimeout(noteTimer));

  /** Divides the target beats anew (3, 6, or straight: 0), as one undo step. Beats with notes
   * are rewritten by the engine, their hits moved to the nearest new cell (refused where two
   * would land on one); an empty beat is only switched here. */
  async function switchBeats(division: number): Promise<void> {
    const g = grid();
    const t = track();
    if (!api || !g || !t) return;
    const all = targetBeats();
    const list = all.filter((b) => beatView(b)?.division !== division);
    if (list.length === 0) return;
    const sel = selected();
    const focused = active();
    const focusedBeat = focused ? layouts()[focused.bar]?.cells[focused.step]?.beat : undefined;
    const straight = straightOf(step()[1]);
    const written = list.filter((b) => beatView(b)?.detected !== 0);
    // The hits that move to another cell (the engine moves them the same way).
    const unit = division ? QUARTER / division : TICKS / straight;
    let moved = 0;
    for (const b of written) {
      const from = b.beat * QUARTER;
      for (const h of g.hits) {
        const offset = tickOf(h) - from;
        if (h.bar !== b.bar || offset < -1e-9 || offset >= QUARTER - 1e-9) continue;
        const k = Math.min(Math.max(Math.round(offset / unit), 0), QUARTER / unit - 1);
        if (Math.abs(k * unit - offset) > 1e-9) moved++;
      }
    }
    setNote(null);
    try {
      if (written.length > 0) {
        await api.writeDrumHits({
          track: t.id,
          step: step(),
          hits: [],
          beats: written.map((b) => ({ bar: g.bars[b.bar].id, beat: b.beat, division, straight: [1, straight] as [number, number] })),
        });
      }
      setSession(list.map((b) => [beatKey(g.bars[b.bar].id, b.beat), division]));
      // The beats have other tiles now: the selection and the focus stay on the same beats.
      const first = all[0];
      const last = all[all.length - 1];
      if (sel) setSelection({ anchor: { row: sel.r0, at: toAt(first.bar, beatCells(first.bar, first.beat)[0]) }, head: { row: sel.r1, at: toAt(last.bar, beatCells(last.bar, last.beat)[1]) } });
      if (moved > 0) setNote(division ? m.drumGridMovedToTriplet({ n: moved }) : m.drumGridMovedToStraight({ n: moved }));
      cancel?.();
      await reload();
      if (focused && focusedBeat !== undefined && list.some((b) => b.bar === focused.bar && b.beat === focusedBeat)) {
        focusCell(focused.lane, focused.bar, beatCells(focused.bar, focusedBeat)[0]);
      }
    } catch (error) {
      if (error instanceof ProblemError) setNote(problemText(error.problem, error.detail));
    }
  }
  /** The first and last tile of a beat of a bar. */
  function beatCells(bar: number, beat: number): [number, number] {
    const cells = layouts()[bar]?.cells ?? [];
    const first = Math.max(0, cells.findIndex((c) => c.beat === beat));
    let last = first;
    while (cells[last + 1]?.beat === beat) last++;
    return [first, last];
  }
  /** `T`: the target beats to eighth triplets, or back to straight when one is a triplet. */
  function toggleTriplet(): void {
    void switchBeats(tripletPressed() ? 0 : 3);
  }

  /** Where the triplet menu is open (px in the window), or null. */
  const [menuAt, setMenuAt] = createSignal<{ x: number; y: number } | null>(null);
  let tripletButton: HTMLButtonElement | undefined;

  /** A click on the ruler: selects the beat there in every lane (Shift: from the selection's
   * start to it), focuses its first tile and puts the score's cursor there. */
  function selectBeat(k: number, ticks: number, extend: boolean): void {
    const layout = layouts()[k];
    const rows = lanes().length - 1;
    if (!layout) return;
    const cell = cellAt(layout, Math.min(ticks, layout.ticks - 1e-6));
    if (cell < 0) return;
    const [first, last] = beatCells(k, layout.cells[cell].beat);
    cursorTo(k, layout.cells[first].start);
    if (rows < 0) return;
    const a0 = toAt(k, first);
    const a1 = toAt(k, last);
    const sel = selection();
    if (extend && sel) {
      const anchor = sel.anchor.at;
      setSelection({ anchor: { row: 0, at: Math.min(anchor, a0) }, head: { row: rows, at: anchor <= a0 ? a1 : a0 } });
    } else setSelection({ anchor: { row: 0, at: a0 }, head: { row: rows, at: a1 } });
    const lane = lanes().find((l) => l.key === active()?.lane) ?? lanes()[0];
    focusCell(lane.key, k, first);
  }

  /** The context menu over the tiles and the ruler: the triplet choices for the beat there (or
   * the selection, if the pointer is in it). */
  function onContextMenu(event: MouseEvent): void {
    const target = event.target as Element | null;
    const cell = target?.closest?.<HTMLElement>(".drumgrid-cell");
    const ruler = target?.closest?.<HTMLElement>(".drumgrid-ruler");
    if (cell) {
      const spot = spotOf(cell);
      const box = selected();
      const inside = spot && box && spot.row >= box.r0 && spot.row <= box.r1 && spot.at >= box.a0 && spot.at <= box.a1;
      if (!inside) {
        setSelection(null);
        focusCell(cell.dataset.lane!, Number(cell.dataset.bar), Number(cell.dataset.step));
      }
    } else if (ruler) {
      const k = Number(ruler.dataset.bar);
      const rect = ruler.getBoundingClientRect();
      selectBeat(k, ((event.clientX - rect.left) / rect.width) * (layouts()[k]?.ticks ?? 0), false);
    } else return;
    if (targetBeats().length === 0) return;
    event.preventDefault();
    setMenuAt({ x: event.clientX, y: event.clientY });
  }

  // ---- Scrolling ---------------------------------------------------------------------------

  /** The wheel as in the score: sideways through the song, with Shift up and down. Alt+wheel
   * over a hit makes it louder or softer; Ctrl+wheel is left to the app (zoom). */
  function onWheel(event: WheelEvent): void {
    if (event.ctrlKey) return;
    event.preventDefault();
    const pixels = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? scroller.clientWidth : 1;
    // Some systems turn Shift+wheel into a sideways delta.
    const delta = (event.deltaY || event.deltaX) * pixels;
    if (event.altKey) {
      const cell = (event.target as Element | null)?.closest?.<HTMLElement>(".drumgrid-cell");
      const lane = cell && lanes().find((l) => l.key === cell.dataset.lane);
      if (cell && lane) louderBy(lane, Number(cell.dataset.bar), Number(cell.dataset.step), delta < 0 ? 1 : -1);
    } else if (event.shiftKey) {
      scroller.scrollTop += delta;
    } else {
      scroller.scrollLeft += (event.deltaX + event.deltaY) * pixels;
    }
  }

  onMount(() => {
    let frame = 0;
    const measure = () => {
      frame = 0;
      setScrollX(scroller.scrollLeft);
      setScrollY(scroller.scrollTop);
      setViewWidth(scroller.clientWidth);
    };
    const onScroll = () => {
      if (!frame) frame = requestAnimationFrame(measure);
    };
    scroller.addEventListener("scroll", onScroll, { passive: true });
    scroller.addEventListener("wheel", onWheel, { passive: false });
    const resize = new ResizeObserver(onScroll);
    resize.observe(scroller);
    measure();
    onCleanup(() => {
      scroller.removeEventListener("scroll", onScroll);
      scroller.removeEventListener("wheel", onWheel);
      resize.disconnect();
      if (frame) cancelAnimationFrame(frame);
    });
  });
  // A new track or step size: the cursor's place again, and into view.
  createEffect(on(grid, (g, before) => {
    if (g && (!before || before.bars.length !== g.bars.length)) queueMicrotask(() => placeCursor(true));
  }));

  /** The numbers of a bar's ruler: its quarter-note beats (with their division and whether
   * they are selected) in x/4, else the beats of its time signature. */
  const rulerBeats = (k: number) => {
    const bar = grid()!.bars[k];
    const layout = layouts()[k];
    if (bar.timeSignature[1] === 4 && layout) {
      return layout.beats.map((b, i) => ({ x: b.x, w: b.w, label: i + 1, beat: i, division: b.division, session: b.session, sel: selectedBeats().has(`${k}:${i}`) }));
    }
    const ticks = TICKS / bar.timeSignature[1];
    const w = (ticks / QUARTER) * quarterW();
    return Array.from({ length: bar.timeSignature[0] }, (_, i) => ({ x: i * w, w, label: i + 1, beat: -1, division: 0, session: false, sel: false }));
  };

  const color = () => track()?.color ?? "var(--primary)";

  return (
    <div class="drumgrid" ref={root} on:keydown={onKeyDown} style={{ "--lane-color": color() }}>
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
        <Show when={grid() && (offers().kit.length > 0 || offers().more.length > 0 || grid()!.lanes)}>
          <button
            type="button"
            ref={addButton}
            class="drumgrid-add"
            title={m.drumGridAddLaneTooltip()}
            aria-haspopup="dialog"
            aria-expanded={picking()}
            onClick={() => setPicking(!picking())}
          >
            <Icon name="plus" />
            {m.drumGridAddLane()}
          </button>
          <Show when={picking()}>
            <LanePicker
              anchor={addButton}
              kit={offers().kit}
              more={offers().more}
              order={groups().map((g) => g.id)}
              canReset={!!grid()?.lanes}
              onPick={addLane}
              onClose={() => {
                setPicking(false);
                addButton.focus();
              }}
            />
          </Show>
        </Show>
        <Show when={groups().length > 0}>
          <button
            type="button"
            class="drumgrid-tool"
            title={m.drumGridCollapseAll()}
            aria-label={m.drumGridCollapseAll()}
            disabled={groups().every((g) => g.collapsed)}
            onClick={() => setCollapsed(groups().map((g) => g.id))}
          >
            <Icon name="chevrons-down-up" />
          </button>
          <button
            type="button"
            class="drumgrid-tool"
            title={m.drumGridExpandAll()}
            aria-label={m.drumGridExpandAll()}
            disabled={groups().every((g) => !g.collapsed)}
            onClick={() => setCollapsed([])}
          >
            <Icon name="chevrons-up-down" />
          </button>
        </Show>
        <Show when={layouts().some((l) => l.beats.length > 0)}>
          <button
            type="button"
            ref={tripletButton}
            class="drumgrid-triplet"
            title={m.drumGridTripletTooltip()}
            aria-pressed={tripletPressed()}
            aria-haspopup="menu"
            aria-expanded={menuAt() !== null}
            onClick={() => {
              if (menuAt()) {
                setMenuAt(null);
                return;
              }
              const rect = tripletButton!.getBoundingClientRect();
              setMenuAt({ x: rect.left, y: rect.bottom + 2 });
            }}
          >
            <span class="drumgrid-tri-badge" aria-hidden="true">
              3
            </span>
            {m.drumGridTriplet()}
            <kbd>T</kbd>
          </button>
        </Show>
        <Show when={menuAt()}>
          {(at) => (
            <TripletMenu
              doc={root.ownerDocument}
              at={at()}
              anchor={tripletButton}
              current={targetDivision()}
              straight={straightOf(step()[1])}
              onPick={(division) => {
                setMenuAt(null);
                const t = tabStop();
                if (t) focusCell(t.lane, t.bar, t.step);
                void switchBeats(division);
              }}
              onClose={() => {
                setMenuAt(null);
                const t = tabStop();
                if (t) focusCell(t.lane, t.bar, t.step);
              }}
            />
          )}
        </Show>
        <span class="drumgrid-hint" title={sessionOnly() ? m.drumGridSessionTriplet() : m.drumGridVelocity()}>
          {sessionOnly() ? m.drumGridSessionTriplet() : m.drumGridVelocity()}
        </span>
        <Show when={note()}>
          <span class="drumgrid-warning drumgrid-note" role="status">
            <Icon name="triangle-alert" />
            {note()}
          </span>
        </Show>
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
              onPointerDown={startSelect}
              onContextMenu={onContextMenu}
              role="group"
              aria-label={m.drumGridTitle()}
              style={{
                "--head": `${HEAD}px`,
                "--row": `${ROW}px`,
                "--ruler": `${RULER}px`,
                "--step": `${STEP_W}px`,
                width: `${HEAD + geometry().width + 16}px`,
                height: `${RULER + rowsHeight() + 2}px`,
              }}
            >
              <div class="drumgrid-heads">
                <div class="drumgrid-corner" />
                <For each={groups().map((x) => x.id)}>
                  {(id) => {
                    // Keyed by the group (and below by the lane), so the header and the names
                    // keep the focus while the grid answers.
                    const g = () => groups().find((x) => x.id === id) ?? { id, lanes: [], collapsed: false, top: 0, height: 0 };
                    return (
                    <div class={`drumgrid-group ${groupClass(g().id)}`} data-group={g().id} style={{ height: `${g().height}px` }}>
                      <div
                        class="drumgrid-group-head"
                        classList={{
                          collapsed: g().collapsed,
                          hover: hoverGroup() === g().id,
                          pinned: pinned() === g().id,
                          dragging: drag()?.lane === false && drag()!.group === g().id,
                        }}
                        title={`${m.drumGridGroupLanes({ name: groupLabel(g().id), n: g().lanes.length })}\n${m.drumGridGroupHint()}`}
                        onPointerEnter={() => setHoverGroup(g().id)}
                        onPointerLeave={() => setHoverGroup(null)}
                        onPointerDown={(event) => startDrag(event, g().id, g().id, false)}
                      >
                        <button
                          type="button"
                          class="drumgrid-group-toggle"
                          aria-expanded={!g().collapsed}
                          aria-label={`${m.drumGridGroupLanes({ name: groupLabel(g().id), n: g().lanes.length })}. ${m.drumGridGroupHint()}`}
                          onClick={() => {
                            if (!draggedHeader) toggleGroup(g().id);
                          }}
                          onKeyDown={(event) => onGroupKey(event, g())}
                          onFocus={() => setFocusGroup(g().id)}
                          onBlur={() => setFocusGroup(null)}
                        >
                          <Icon name={g().collapsed ? "chevron-right" : "chevron-down"} />
                          <span class="drumgrid-group-name">{groupLabel(g().id)}</span>
                          <Show when={g().collapsed}>
                            <span class="drumgrid-group-count">{g().lanes.length}</span>
                          </Show>
                        </button>
                      </div>
                      <Show when={!g().collapsed}>
                        <For each={g().lanes.map((l) => l.key)}>
                          {(key) => {
                            const lane = () => allLanes().find((l) => l.key === key) ?? g().lanes[0];
                            return (
                            <div
                              class="drumgrid-head"
                              data-lane={lane().key}
                              classList={{
                                "drumgrid-new": lane().piece === null,
                                dragging: drag()?.lane === true && drag()!.key === lane().key,
                              }}
                              title={`${lane().title}\n${m.drumGridMoveLaneInGroup()}`}
                              onPointerDown={(event) => {
                                if (!(event.target as Element).closest(".drumgrid-hide")) startDrag(event, lane().key, g().id, true);
                              }}
                            >
                              <button
                                type="button"
                                class="drumgrid-lane-name"
                                aria-label={`${lane().label} ${lane().midi}. ${m.drumGridMoveLaneInGroup()}`}
                                onKeyDown={(event) => onLaneNameKey(event, lane())}
                              >
                                {lane().label}
                              </button>
                              <span class="drumgrid-lane-midi" title={m.drumGridMidiNumbers()}>
                                {lane().midi}
                              </span>
                              <Show when={lane().removable}>
                                <button
                                  type="button"
                                  class="drumgrid-hide"
                                  aria-label={m.drumGridHideLane({ name: lane().label })}
                                  title={m.drumGridHideLane({ name: lane().label })}
                                  onClick={() => removeLane(lane().key)}
                                >
                                  <Icon name="x" />
                                </button>
                              </Show>
                            </div>
                            );
                          }}
                        </For>
                      </Show>
                    </div>
                    );
                  }}
                </For>
              </div>
              <For each={visibleBars()}>
                {(k) => {
                  const bar = () => grid()!.bars[k];
                  const layout = () => layouts()[k];
                  const cellCount = () => layout()?.cells.length ?? 0;
                  return (
                    <div class="drumgrid-bar" style={{ left: `${HEAD + geometry().left[k]}px`, width: `${layout()?.width ?? 0}px` }}>
                      <div
                        class="drumgrid-ruler"
                        data-bar={k}
                        title={m.drumGridRuler({ bar: bar().index + 1 })}
                        onClick={(event) => {
                          const rect = event.currentTarget.getBoundingClientRect();
                          // Screen pixels and grid pixels differ by the interface zoom.
                          const ticks = ((event.clientX - rect.left) / rect.width) * (layout()?.ticks ?? 0);
                          selectBeat(k, ticks, event.shiftKey);
                        }}
                      >
                        <span class="drumgrid-bar-number">{bar().index + 1}</span>
                        <For each={rulerBeats(k)}>
                          {(b) => (
                            <>
                              <span
                                class="drumgrid-beat-number"
                                classList={{ tri: b.division > 0, sel: b.sel }}
                                data-beat={b.beat}
                                style={{ left: `${b.x}px`, width: `${b.w}px` }}
                              >
                                {b.label}
                              </span>
                              <Show when={b.division > 0}>
                                <span
                                  class="drumgrid-tri-bracket"
                                  classList={{ session: b.session }}
                                  data-beat={b.beat}
                                  title={b.session ? m.drumGridSessionTriplet() : undefined}
                                  style={{ left: `${b.x + 4}px`, width: `${b.w - 8}px` }}
                                >
                                  <span>{b.division}</span>
                                </span>
                              </Show>
                            </>
                          )}
                        </For>
                      </div>
                      <div
                        class="drumgrid-cells"
                        style={{
                          "grid-template-columns": (layout()?.cells ?? []).map((c) => `${c.w}px`).join(" "),
                          "grid-template-rows": rows().map((r) => `${r.lane ? ROW : GROUP_ROW}px`).join(" "),
                        }}
                      >
                        <For each={rows()}>
                          {({ lane, group }) =>
                            lane === null ? (
                              // The group's band row: drawn by the band over the timeline.
                              <div class="drumgrid-band-row" />
                            ) : (
                            <For each={Array.from({ length: cellCount() }, (_, s) => s)}>
                              {(stepIndex) => {
                                const cell = () => layout()!.cells[stepIndex];
                                // The hit on the tile's start, else the first note under it.
                                const hit = () => hitAt(lane, k, stepIndex) ?? tileAt(lane, k, stepIndex)?.[0];
                                const count = () => countAt(lane, k, stepIndex);
                                const under = () => (count() > 0 ? `, ${m.drumGridNotesUnder({ n: count() })}` : "");
                                return (
                                  <button
                                    type="button"
                                    class={`drumgrid-cell ${groupClass(group.id)}`}
                                    data-lane={lane.key}
                                    data-bar={k}
                                    data-step={stepIndex}
                                    data-beat={cell().start % (TICKS / bar().timeSignature[1]) === 0}
                                    data-offbeat={cell().beat % 2 === 1}
                                    data-triplet={cell().division > 0}
                                    data-count={count()}
                                    data-accent={hit()?.accent ?? false}
                                    tabIndex={isTabStop(lane.key, k, stepIndex) ? 0 : -1}
                                    style={hit() ? { "--velocity": String(STRENGTH[hit()!.dynamic]) } : undefined}
                                    aria-pressed={hit() !== undefined}
                                    aria-label={`${lane.label}, ${bar().index + 1}.${stepIndex + 1}${hit() ? `, ${hit()!.dynamic}` : ""}${under()}`}
                                    title={hit() ? `${lane.label}: ${hit()!.dynamic}${hit()!.accent ? " >" : ""}${under()}` : undefined}
                                    onFocus={() => setActive({ lane: lane.key, bar: k, step: stepIndex })}
                                    onClick={(event) => press(event, lane, k, stepIndex)}
                                  >
                                    <Show when={count() > 0}>
                                      <span class="drumgrid-count" aria-hidden="true">
                                        {count()}
                                      </span>
                                    </Show>
                                  </button>
                                );
                              }}
                            </For>
                            )
                          }
                        </For>
                      </div>
                    </div>
                  );
                }}
              </For>
              <div class="drumgrid-bands" style={{ left: `${HEAD}px`, top: `${RULER}px`, width: `${geometry().width + 16}px` }}>
                <For each={groups()}>
                  {(g) => (
                    <div class="drumgrid-band-group" style={{ height: `${g.height}px` }}>
                      <div
                        class={`drumgrid-band ${groupClass(g.id)}`}
                        data-group={g.id}
                        classList={{
                          collapsed: g.collapsed,
                          hover: hoverGroup() === g.id,
                          focused: focusGroup() === g.id,
                          pinned: pinned() === g.id,
                          dragging: drag()?.lane === false && drag()!.group === g.id,
                        }}
                      >
                        <For each={visibleBars()}>
                          {(k) => (
                            <>
                              <span class="drumgrid-band-line" style={{ left: `${(geometry().left[k] ?? 0) - 5}px` }} />
                              <Show
                                when={g.collapsed}
                                fallback={
                                  <span class="drumgrid-band-name" style={{ left: `${(geometry().left[k] ?? 0) + 6}px` }}>
                                    {groupLabel(g.id)}
                                  </span>
                                }
                              >
                                <For each={[...(marks().get(g.id)?.get(k) ?? new Map<number, number>())]}>
                                  {([stepIndex, strength]) => (
                                    <span
                                      class="drumgrid-mark"
                                      data-bar={k}
                                      data-step={stepIndex}
                                      title={m.drumGridCollapsedHits({ name: groupLabel(g.id) })}
                                      style={{
                                        left: `${cellX(k, stepIndex) + 3}px`,
                                        width: `${(layouts()[k]?.cells[stepIndex]?.w ?? STEP_W) - 6}px`,
                                        "--velocity": String(strength),
                                      }}
                                    />
                                  )}
                                </For>
                              </Show>
                            </>
                          )}
                        </For>
                      </div>
                    </div>
                  )}
                </For>
              </div>
              <Show when={dropLine()}>
                {(line) => (
                  <div class="drumgrid-drop-line" style={{ left: `${scrollX()}px`, top: `${line().top - 1}px`, width: `${line().width}px` }} />
                )}
              </Show>
              <Show when={drag()?.blocked != null}>
                <div class="drumgrid-blocked" style={{ left: `${scrollX() + HEAD + 12}px`, top: `${RULER + (laneTops()[drag()!.blocked!] ?? 0) + 2}px` }}>
                  <Icon name="ban" />
                  {m.drumGridLaneStaysInGroup()}
                </div>
              </Show>
              <Show when={selectionBox()}>
                {(box) => (
                  <div
                    class="drumgrid-selection"
                    style={{ left: `${box().left}px`, top: `${box().top}px`, width: `${box().width}px`, height: `${box().height}px` }}
                  />
                )}
              </Show>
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
