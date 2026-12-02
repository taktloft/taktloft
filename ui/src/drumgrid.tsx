// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The drum grid (issues #311, #317): a drum track's whole song as a timeline, one lane per
// sound, one cell per step, with a ruler of bar and beat numbers on top. It reads the grid from
// the engine and writes one hit at a time through the same API; the score follows through the
// update that comes back. Lanes: the ones saved with the track in the song (reordered by
// dragging their names, or Alt+Up/Down), else the standard kit in the order of a drum set
// (two crashes, ride and its bell, hi-hat, three toms, snare, kick; each in its plain sound); then every sound with a hit
// that isn't among them. A sound the track's kit lacks is added to the kit with its first hit.
// The wheel scrolls as in the score: sideways, with Shift up and down; Alt+wheel: velocity.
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

/** A lane: one sound (issue #338, point 3): the pieces of the track's kit that sound the same
 * (`pieces`; a new hit goes to `piece`, the one the song plays most), or a sound of the General
 * MIDI kit the kit lacks (`add`). */
interface Lane {
  key: string;
  label: string;
  title: string;
  piece: number | null;
  pieces: number[];
  /** The General MIDI notes of the sound, shown after its name (point 6). */
  numbers: number[];
  add: number | null;
  /** Without hits: it can be hidden. */
  removable: boolean;
}

/** What Ctrl+C / Ctrl+X in the grid copied: the sounds of the selected lanes (top to bottom),
 * the width in steps of size `step`, and the hits by row and step offset. Kept for the session,
 * across tracks and songs. */
interface Clip {
  track: string;
  step: [number, number];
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

/** The families of sounds, by General MIDI note: sounds of one family stand together. */
const FAMILY: Record<number, string> = {
  35: "kick", 36: "kick",
  37: "snare", 38: "snare", 39: "snare", 40: "snare",
  41: "tom", 43: "tom", 45: "tom", 47: "tom", 48: "tom", 50: "tom",
  42: "hiHat", 44: "hiHat", 46: "hiHat",
  49: "crash", 52: "crash", 55: "crash", 57: "crash",
  51: "ride", 53: "ride", 59: "ride",
};

/** Which sound a General MIDI note plays (issue #338, point 3). Pieces of a kit with the same
 * note sound the same: they differ only in name or notation. The two kicks (35, 36) and the two
 * snares (38, 40) count as one drum each; toms of different pitch stay apart. */
const soundOf = (midi: number): string => {
  if (midi === 35 || midi === 36) return "kick";
  if (midi === 38 || midi === 40) return "snare";
  return `n:${midi}`;
};

/** "35 · 36": the General MIDI notes of a sound. */
const numbersText = (numbers: number[]) => numbers.join(" · ");

/** A sound "Add lane" offers: its lane key, its kit name and, for a standard lane, that name. */
interface Offer {
  key: string;
  name: string;
  label?: string;
  numbers?: number[];
}

/** Whether every word of `query` is in the sound's names or numbers (case does not matter). */
function matches(offer: Offer, query: string): boolean {
  const text = `${offer.name} ${offer.label ?? ""} ${offer.numbers?.join(" ") ?? ""}`.toLowerCase();
  return query
    .toLowerCase()
    .split(/\s+/)
    .filter(Boolean)
    .every((word) => text.includes(word));
}

/** "Add lane": a search field over the sounds that have no lane yet (the track's kit, then the
 * General MIDI sounds it lacks). A click or Enter adds the sound's lane and keeps the list open,
 * so several can be added in a row; the arrows choose, Escape or a click elsewhere closes it.
 * Placed in the document of the window the panel is in, so it works in a pop-out window too. */
function LanePicker(props: {
  anchor: HTMLElement;
  kit: Offer[];
  more: Offer[];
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
  const kit = () => props.kit.filter((o) => matches(o, query()));
  const more = () => props.more.filter((o) => matches(o, query()));
  const reset = () => props.canReset && matches({ key: RESET, name: m.drumGridResetLanes() }, query());
  /** Everything listed, in order, for the arrows and Enter. */
  const all = () => [...kit(), ...more(), ...(reset() ? [{ key: RESET, name: m.drumGridResetLanes() }] : [])];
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
        {o.label ? `${o.label} – ${shortName(o.name)}` : shortName(o.name)}
        <Show when={o.numbers && o.numbers.length > 0}>
          <span class="drumgrid-lane-midi">{numbersText(o.numbers!)}</span>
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
          <Show when={kit().length > 0}>
            <p class="drumgrid-picks-title">{m.drumGridKitSounds()}</p>
            <ul>
              <For each={kit()}>{item}</For>
            </ul>
          </Show>
          <Show when={more().length > 0}>
            <p class="drumgrid-picks-title">{m.drumGridMoreSounds()}</p>
            <ul>
              <For each={more()}>{item}</For>
            </ul>
          </Show>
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

function DrumGridPanel(props: PanelProps) {
  const [inspection, setInspection] = createSignal<Inspection | null>(null);
  const [stepId, setStepId] = createSignal("16");
  const [grid, setGrid] = createSignal<Grid | null>(null);
  const [scrollX, setScrollX] = createSignal(0);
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
  /** The hits of a lane's pieces at a step (two pieces of one sound can both have one). */
  const hitsAt = (lane: Lane, bar: number, stepIndex: number) =>
    lane.pieces.flatMap((piece) => hitIndex().get(`${bar}:${stepIndex}:${piece}`) ?? []);
  const hitAt = (lane: Lane, bar: number, stepIndex: number) => hitsAt(lane, bar, stepIndex)[0];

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

  const midiOf = (key: string) => (key.startsWith("p") ? grid()?.pieces[Number(key.slice(1))]?.midi : Number(key.slice(1))) ?? -1;

  /** A lane by its key ("p<index>": a kit piece, "m<midi>": a sound the kit lacks), or null. */
  function laneOf(key: string, used: Set<number>): Lane | null {
    const g = grid()!;
    const midi = midiOf(key);
    const slot = STANDARD.find((s) => s.midi.includes(midi));
    const label = standard().labels.get(key) ?? slot?.label();
    // Every piece of the kit that plays this sound; a new hit goes to the one played most.
    const members = g.pieces.filter((p) => soundOf(p.midi) === soundOf(midi));
    if (members.length > 0) {
      const own = key.startsWith("p") ? g.pieces[Number(key.slice(1))] : undefined;
      const count = hitCount();
      const target = [...members].sort((a, b) => (count.get(b.index) ?? 0) - (count.get(a.index) ?? 0))[0];
      const piece = (count.get(target.index) ?? 0) > 0 ? target : (own ?? members[0]);
      return {
        key,
        label: label ?? shortName(piece.name),
        title: [...new Set(members.map((p) => p.name))].join(", "),
        piece: piece.index,
        pieces: members.map((p) => p.index),
        numbers: [...new Set(members.map((p) => p.midi))].sort((a, b) => a - b),
        add: null,
        removable: !members.some((p) => used.has(p.index)),
      };
    }
    const gm = g.more.find((p) => `m${p.midi}` === key);
    if (!gm) return null;
    return {
      key,
      label: label ?? shortName(gm.name),
      title: m.drumGridNewSound({ name: gm.name }),
      piece: null,
      pieces: [],
      numbers: [gm.midi],
      add: gm.midi,
      removable: true,
    };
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
    const family = (k: string) => FAMILY[midiOf(k)];
    const keys: string[] = [];
    for (const [i, key] of std.entries()) {
      const f = family(key);
      if (f === "tom") {
        if (keys.some((k) => family(k) === "tom")) continue;
        const toms = [...std, ...extras].filter((k) => family(k) === "tom");
        keys.push(...toms.sort((a, b) => midiOf(b) - midiOf(a)));
        continue;
      }
      keys.push(key);
      // After the family's last standard lane, its other sounds.
      if (f && !std.slice(i + 1).some((k) => family(k) === f)) keys.push(...extras.filter((k) => family(k) === f));
    }
    return [...keys, ...extras.filter((k) => !keys.includes(k))];
  });
  const lanes = createMemo((): Lane[] => {
    if (!grid()) return [];
    const used = new Set(grid()!.hits.map((h) => h.piece));
    // One lane per sound: the first key of a sound stands for all of its pieces.
    const seen = new Set<string>();
    return laneKeys().flatMap((key) => {
      const sound = soundOf(midiOf(key));
      if (seen.has(sound)) return [];
      seen.add(sound);
      return laneOf(key, used) ?? [];
    });
  });
  /** What "Add lane" offers: the kit's other pieces, and the General MIDI sounds it lacks. */
  const offers = createMemo(() => {
    const g = grid();
    if (!g) return { kit: [], more: [] };
    // Never a sound that is shown already, and each sound once (issue #338, point 2).
    const taken = new Set(lanes().map((l) => soundOf(midiOf(l.key))));
    const once = (midi: number) => {
      const sound = soundOf(midi);
      if (taken.has(sound)) return false;
      taken.add(sound);
      return true;
    };
    const numbers = (midi: number) =>
      [...new Set([midi, ...g.pieces.filter((p) => soundOf(p.midi) === soundOf(midi)).map((p) => p.midi)])].sort((a, b) => a - b);
    const label = (key: string, midi: number) => standard().labels.get(key) ?? STANDARD.find((s) => s.midi.includes(midi))?.label();
    const kit = g.pieces.filter((p) => once(p.midi)).map((p) => ({ key: `p${p.index}`, name: p.name, label: label(`p${p.index}`, p.midi), numbers: numbers(p.midi) }));
    const more = g.more.filter((p) => once(p.midi)).map((p) => ({ key: `m${p.midi}`, name: p.name, label: label(`m${p.midi}`, p.midi), numbers: [p.midi] }));
    return { kit, more };
  });

  /** Saves the lanes with the track, in the song (one undo step); null: back to the standard. */
  async function saveLanes(keys: string[] | null): Promise<void> {
    const id = track()?.id;
    if (!api || !id) return;
    const drumLanes = keys?.map((k) => (k.startsWith("p") ? { piece: Number(k.slice(1)) } : { midi: Number(k.slice(1)) }));
    try {
      await api.set({ track: { track: id, drumLanes: drumLanes ?? null } });
      cancel?.();
      await reload();
    } catch (error) {
      if (error instanceof ProblemError) props.app.actions.showMessage(problemText(error.problem, error.detail));
    }
  }
  const currentKeys = () => lanes().map((l) => l.key);
  function addLane(key: string): void {
    if (key === RESET) void saveLanes(null);
    else if (key) void saveLanes([...currentKeys().filter((k) => k !== key), key]);
  }
  function removeLane(key: string): void {
    void saveLanes(currentKeys().filter((k) => k !== key));
  }
  /** Moves lane `key` to position `to` (in the order before the move). */
  function moveLane(key: string, to: number): void {
    const keys = currentKeys();
    const from = keys.indexOf(key);
    if (from < 0 || to < 0 || to > keys.length || to === from || to === from + 1) return;
    keys.splice(from, 1);
    keys.splice(to > from ? to - 1 : to, 0, key);
    void saveLanes(keys);
  }

  // ---- Reordering lanes by dragging their names ----------------------------------------------

  /** While a lane is dragged: its key and where it would go (an index between lanes). */
  const [drag, setDrag] = createSignal<{ key: string; to: number } | null>(null);
  function dropIndex(y: number): number {
    const heads = [...root.querySelectorAll<HTMLElement>(".drumgrid-head")];
    const found = heads.findIndex((h) => {
      const r = h.getBoundingClientRect();
      return y < r.top + r.height / 2;
    });
    return found < 0 ? heads.length : found;
  }
  function startDrag(event: PointerEvent, key: string): void {
    if (event.button !== 0) return;
    const startY = event.clientY;
    let moved = false;
    const move = (e: PointerEvent) => {
      if (!moved && Math.abs(e.clientY - startY) < 4) return;
      moved = true;
      setDrag({ key, to: dropIndex(e.clientY) });
    };
    const end = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", end);
      window.removeEventListener("pointercancel", end);
      const d = drag();
      setDrag(null);
      if (moved && d) moveLane(d.key, d.to);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", end);
    window.addEventListener("pointercancel", end);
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
    if (own) {
      // The cursor's own voice (#312): a cursor in voice 2 stands on its beat too.
      const beats = g.beats.filter((b) => b.bar === k && b.voice === at.voice);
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
    // The score's cursor goes into voice 1 (goToBeat).
    const beats = g.beats.filter((b) => b.bar === k && b.voice === 0);
    const beat = beats.find((b) => b.start <= steps + 1e-9 && steps < b.end - 1e-9) ?? null;
    api.goToBeat(index, g.bars[k].index, g.bars[k].id, beat?.id ?? null);
  }

  // ---- Writing -----------------------------------------------------------------------------

  async function write(lane: Lane, bar: number, stepIndex: number, hit: { dynamic: DynamicName; accent: boolean } | null) {
    const g = grid();
    const t = track();
    if (!api || !g || !t) return;
    if (lane.piece === null && hit === null) return;
    // A hit the sound has already is changed on its own piece; clearing clears every piece's.
    const existing = hitsAt(lane, bar, stepIndex);
    try {
      if (hit === null && existing.length > 1) {
        await api.writeDrumHits({
          track: t.id,
          step: step(),
          hits: existing.map((h) => ({ bar: g.bars[bar].id, index: stepIndex, piece: h.piece, hit: null })),
        });
      } else
        await api.setDrumHit({
          track: t.id,
          bar: g.bars[bar].id,
          step: step(),
          index: stepIndex,
          piece: existing[0]?.piece ?? lane.piece ?? 0,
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

  /** What the press that starts a click found: whether its tile had the focus already, and
   * the tile focused before (where a Shift+click selects from). Set in startSelect(). */
  let pressed: { cell: HTMLElement; focused: boolean; before: { lane: string; bar: number; step: number } | null } | null = null;
  /** The tile ("lane:bar:step") whose hit the first click of a double-click set or cleared. */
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
      cursorTo(bar, stepIndex);
      return;
    }
    const existing = hitAt(lane, bar, stepIndex);
    if (event.detail === 1) toggledBy = spot;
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

  /** Where each bar of the grid starts, in steps through the whole song, and the song's steps. */
  const stepStarts = createMemo(() => {
    const starts: number[] = [];
    let n = 0;
    for (const bar of grid()?.bars ?? []) {
      starts.push(n);
      n += bar.steps;
    }
    return { starts, total: n };
  });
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
    const left = HEAD + xOf(first.bar, first.step);
    return {
      left,
      width: HEAD + xOf(last.bar, last.step) + STEP_W - left,
      top: RULER + box.r0 * ROW,
      height: (box.r1 - box.r0 + 1) * ROW,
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

  /** The hits in the selection (or the focused cell): their lane row and step. */
  function hitsIn(box: { r0: number; r1: number; a0: number; a1: number }) {
    const rowOf = new Map(lanes().flatMap((l, row) => l.pieces.map((piece) => [piece, row] as const)));
    return (grid()?.hits ?? []).flatMap((h) => {
      const row = rowOf.get(h.piece);
      const at = toAt(h.bar, h.step);
      return row !== undefined && row >= box.r0 && row <= box.r1 && at >= box.a0 && at <= box.a1 ? [{ ...h, row, at }] : [];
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
    clip = {
      track: t.id,
      step: step(),
      width: box.a1 - box.a0 + 1,
      rows: list.map((l) => ({ key: l.key, name: l.title.replace(/^.*: /, ""), midi: midiOf(l.key) })),
      hits: hits.map((h) => ({ row: h.row - box.r0, offset: h.at - box.a0, dynamic: h.dynamic, accent: h.accent })),
    };
    // The kit's own name for the sound (a new sound's title is a sentence).
    clip.rows = clip.rows.map((r, k) => ({ ...r, name: list[k].piece !== null ? g.pieces[list[k].piece!].name : r.name }));
    props.app.actions.showMessage(m.drumGridCopied({ n: hits.length }));
    return hits.length;
  }

  /** Sends hits as one undo step, then shows the grid again. */
  async function writeAll(hits: Array<{ at: number; lane: Lane; piece?: number; hit: { dynamic: DynamicName; accent: boolean } | null }>): Promise<void> {
    const g = grid();
    const t = track();
    if (!api || !g || !t || hits.length === 0) return;
    try {
      await api.writeDrumHits({
        track: t.id,
        step: step(),
        hits: hits.map(({ at, lane, piece, hit }) => {
          const where = fromAt(at);
          return {
            bar: g.bars[where.bar].id,
            index: where.step,
            piece: piece ?? hitAt(lane, where.bar, where.step)?.piece ?? lane.piece ?? 0,
            hit,
            ...(lane.add !== null ? { addPiece: lane.add } : {}),
          };
        }),
      });
      cancel?.();
      await reload();
    } catch (error) {
      if (error instanceof ProblemError) props.app.actions.showMessage(problemText(error.problem, error.detail));
    }
  }

  /** Clears the hits of the selection (or the focused cell). */
  function clearSelected(): void {
    const box = currentBox();
    if (!box) return;
    const list = lanes();
    void writeAll(hitsIn(box).map((h) => ({ at: h.at, lane: list[h.row], piece: h.piece, hit: null })));
  }

  /** Pastes what was copied at the selection's top left (or the focused cell): over the same
   * sounds, or, when one lane was copied, over the lane pasted on. The area pasted over is
   * replaced. A step size other than the copy's turns the steps over (hits between them are
   * left out). */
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
    // The copy's steps in this grid's steps.
    const ratio = (c.step[0] / c.step[1]) / stepLength();
    const width = Math.round(c.width * ratio);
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
      if (piece) return list.find((l) => l.pieces.includes(piece.index)) ?? { key: `p${piece.index}`, label: piece.name, title: piece.name, piece: piece.index, pieces: [piece.index], numbers: [piece.midi], add: null, removable: false };
      return list.find((l) => l.add === r.midi) ?? (g.more.some((p) => p.midi === r.midi) ? { key: `m${r.midi}`, label: "", title: "", piece: null, pieces: [], numbers: [r.midi], add: r.midi, removable: false } : null);
    };
    const writes: Array<{ at: number; lane: Lane; piece?: number; hit: { dynamic: DynamicName; accent: boolean } | null }> = [];
    const rowsHit: number[] = [];
    for (let row = 0; row < c.rows.length; row++) {
      const lane = target(row);
      if (!lane) continue;
      const laneRow = list.findIndex((l) => l.key === lane.key);
      if (laneRow >= 0) rowsHit.push(laneRow);
      const wanted = new Map<number, { dynamic: DynamicName; accent: boolean }>();
      for (const h of c.hits.filter((h) => h.row === row)) {
        const offset = h.offset * ratio;
        if (Math.abs(offset - Math.round(offset)) < 1e-6) wanted.set(Math.round(offset), { dynamic: h.dynamic, accent: h.accent });
      }
      for (let offset = 0; offset < width; offset++) {
        const at = box.a0 + offset;
        if (at >= stepStarts().total) break;
        const where = fromAt(at);
        const want = wanted.get(offset) ?? null;
        const has = hitsAt(lane, where.bar, where.step);
        if (want) writes.push({ at, lane, hit: want });
        else for (const h of has) writes.push({ at, lane, piece: h.piece, hit: null });
      }
    }
    await writeAll(writes);
    // The pasted area is selected.
    if (rowsHit.length > 0) {
      const at1 = Math.min(box.a0 + width - 1, stepStarts().total - 1);
      setSelection({ anchor: { row: Math.min(...rowsHit), at: box.a0 }, head: { row: Math.max(...rowsHit), at: at1 } });
    }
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
      else if (bar > 0) next = { lane: laneKey, bar: bar - 1, step: g.bars[bar - 1].steps - 1 };
    } else if (event.key === "ArrowRight") {
      if (stepIndex < g.bars[bar].steps - 1) next = { lane: laneKey, bar, step: stepIndex + 1 };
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

  /** Steps per beat of a bar (its time signature's beat), at least 1. */
  const perBeat = (timeSignature: [number, number]) => Math.max(1, Math.round(step()[1] / step()[0] / timeSignature[1]));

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
              canReset={!!grid()?.lanes}
              onPick={addLane}
              onClose={() => {
                setPicking(false);
                addButton.focus();
              }}
            />
          </Show>
        </Show>
        <span class="drumgrid-hint" title={m.drumGridVelocity()}>{m.drumGridVelocity()}</span>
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
                  {(lane, row) => (
                    <div
                      class="drumgrid-head"
                      data-lane={lane.key}
                      classList={{
                        "drumgrid-new": lane.piece === null,
                        dragging: drag()?.key === lane.key,
                        "drop-before": drag() !== null && drag()!.to === row(),
                        "drop-after": drag() !== null && drag()!.to === lanes().length && row() === lanes().length - 1,
                      }}
                      title={`${lane.title}\n${m.drumGridMoveLane()}`}
                      onPointerDown={(event) => {
                        if (!(event.target as Element).closest(".drumgrid-hide")) startDrag(event, lane.key);
                      }}
                    >
                      <button
                        type="button"
                        class="drumgrid-lane-name"
                        aria-label={`${lane.label}. ${m.drumGridMoveLane()}`}
                        onKeyDown={(event) => {
                          if (!event.altKey || (event.key !== "ArrowUp" && event.key !== "ArrowDown")) return;
                          event.preventDefault();
                          event.stopPropagation();
                          const up = event.key === "ArrowUp";
                          if (up && row() === 0) return;
                          moveLane(lane.key, up ? row() - 1 : row() + 2);
                          // The name keeps the focus once the grid has the new order.
                          const key = lane.key;
                          setTimeout(() => root.querySelector<HTMLElement>(`.drumgrid-head[data-lane="${key}"] .drumgrid-lane-name`)?.focus(), 150);
                        }}
                      >
                        {lane.label}
                      </button>
                      <span class="drumgrid-lane-midi" title={m.drumGridMidiNumbers()}>
                        {numbersText(lane.numbers)}
                      </span>
                      <Show when={lane.removable}>
                        <button
                          type="button"
                          class="drumgrid-hide"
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
