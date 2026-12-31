// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The panel's basic state: what is shown (track, step size, the grid from the engine), the
// scroll position, the track choice and the session's triplet beats.

import { createMemo, createSignal } from "solid-js";
import type { DrumGrid as Grid, DynamicName, Inspection } from "../bridge/api";
import type { ShowMessage } from "../messagestackview";
import type { PanelProps } from "../shell/registry";
import { api } from "./api";
import type { Mode } from "./hits";
import { type BarLayout, STEPS, STEP_W, TICKS, layoutBar } from "./model";

const VELOCITY_LANE = "drumGridVelocityLane";
function loadVelocityLane(): boolean {
  try {
    return localStorage.getItem(VELOCITY_LANE) === "true";
  } catch {
    return false;
  }
}
function saveVelocityLane(on: boolean): void {
  try {
    localStorage.setItem(VELOCITY_LANE, String(on));
  } catch {
    // Only a preference: it still applies until the window closes.
  }
}

export function createState(props: PanelProps) {
  /** The DOM elements the panel's JSX hands back (set by `ref`), for the code that works on them. */
  const dom = { tripletButton: undefined } as {
    root: HTMLDivElement;
    scroller: HTMLDivElement;
    addButton: HTMLButtonElement;
    tripletButton: HTMLButtonElement | undefined;
  };

  const [inspection, setInspection] = createSignal<Inspection | null>(null);
  const [resolution, setStepId] = createSignal("auto");
  const [snap, setSnap] = createSignal(true);
  const [zoom, setZoom] = createSignal(1);
  const quarterW = () => STEP_W * 4 * zoom();
  const automatic = () =>
    quarterW() < 30 ? "4" : quarterW() < 62 ? "8" : quarterW() < 145 ? "16" : quarterW() < 300 ? "32" : "64";
  const nominal = () => (resolution() === "auto" ? automatic() : resolution());
  const stepId = createMemo(() => (snap() ? nominal() : Number(nominal()) % 3 === 0 ? "96" : "64"));
  const [grid, setGrid] = createSignal<Grid | null>(null);
  const [scrollX, setScrollX] = createSignal(0);
  const [scrollY, setScrollY] = createSignal(0);
  const [viewWidth, setViewWidth] = createSignal(800);
  /** The height of the grid's view and of the whole panel. */
  const [viewHeight, setViewHeight] = createSignal(300);
  const [panelHeight, setPanelHeight] = createSignal(300);
  const [cursor, setCursor] = createSignal<{ x: number; own: boolean } | null>(null);
  /** The cell with the tab stop: lane key, bar (of the grid), step. */
  const [active, setActive] = createSignal<{ lane: string; bar: number; step: number } | null>(null);

  /** What the mouse does on the tiles, and the velocity of new hits. */
  const [mode, setMode] = createSignal<Mode>("single");
  const [level, setLevel] = createSignal<DynamicName>("mf");

  /** Whether the velocity lane is shown (kept). */
  const [velocityLane, setLaneShown] = createSignal(loadVelocityLane());
  const toggleVelocityLane = () => saveVelocityLane(setLaneShown((on) => !on));

  const [picking, setPicking] = createSignal(false);

  /** The song's drum tracks, with their index as the cursor and the mixer count them. */
  const drumTracks = () =>
    props.app.state.song.tracks.flatMap((t, index) => (t.instrument === 1 ? [{ index, name: t.name }] : []));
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
  const bars = createMemo(() => grid()?.bars ?? []);
  /** Each bar's tiles and beats (as they were while only hits change). */
  const layouts = createMemo((): BarLayout[] => {
    const map = sessionBeats();
    return bars().map((bar) => layoutBar(bar, step()[1], (q) => map.get(beatKey(bar.id, q)), quarterW()));
  });

  /** What switching a beat did, or why it didn't, said in the message pop-ups (#715). */
  const say: ShowMessage = (text, options) => props.app.actions.showMessage(text, options);

  return {
    dom,
    props,
    setInspection,
    snap,
    setSnap,
    zoom,
    setZoom,
    resolution,
    automatic,
    nominal,
    stepId,
    setStepId,
    setGrid,
    grid,
    scrollX,
    setScrollX,
    scrollY,
    setScrollY,
    viewWidth,
    setViewWidth,
    viewHeight,
    setViewHeight,
    panelHeight,
    setPanelHeight,
    setCursor,
    cursor,
    active,
    setActive,
    mode,
    setMode,
    level,
    setLevel,
    velocityLane,
    toggleVelocityLane,
    picking,
    setPicking,
    drumTracks,
    shown,
    followCursor,
    choose,
    track,
    step,
    toTicks,
    beatKey,
    setSession,
    layouts,
    quarterW,
    say,
  };
}

export type StatePart = ReturnType<typeof createState>;
