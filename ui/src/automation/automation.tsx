// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The automation panel (ADR 0008, plan §5.3): lanes for the tempo, the master volume and
// every track's volume and pan on a timeline of the song's bars of its own (not aligned with
// the score's columns). Click empty space to add a point, drag to move it in time and value,
// Delete removes, the shape of the curve to the next point is chosen per point. Every edit is
// one write to the engine (while dragging only the preview moves), so one undo step each.
// The tempo lane edits the tempo changes through the inspector's tempo operations.

import "./automation.css";
import { createEffect, createMemo, createRoot, createSignal, For, Index, on, onCleanup, onMount, Show } from "solid-js";
import type { Changes } from "../bridge/api";
import type { AppStore } from "../app/store";
import { editorApi } from "../editor-api";
import { m } from "../i18n";
import { whenIdle } from "../widgets/edit-sections";
import type { PanelDefinition, PanelProps } from "../shell/registry";
import { VOLUME_MIN, VOLUME_MAX } from "../levels";
import { dbText, panText } from "../tracks";
import type { AutomationPointSet, Overview } from "../bridge/transport";
import { curvePath, type Grid, GRIDS, SHAPES, snap, Timeline, toPlace, valueAt } from "../widgets/curve";
import type { AutomationData, LaneTarget, Shape } from "../bridge/automation";
import { wheelScrollPanel } from "../wheel";
import { asError } from "../messagestack";
import { barIndex, barNumber, firstBarNumber } from "../barnumbers";
import { gridName, laneKey, rgb, shapeName, type Preview, type Row, type UiPoint } from "./rows";

const ROW_H = 76;
const PAD = 9;
const HEAD = 196;

function AutomationPanel(props: PanelProps) {
  const app: AppStore = props.app;
  const [data, setData] = createSignal<AutomationData | null>(null);
  const [overview, setOverview] = createSignal<Overview | null>(null);
  const [drumNames,setDrumNames]=createSignal<Record<string,string>>({});
  const [pending, setPending] = createSignal<string[]>([]);
  const [selection, setSelection] = createSignal<{ row: string; ids: string[] }>({ row: "", ids: [] });
  const [preview, setPreview] = createSignal<Preview | null>(null);
  const [barWidth, setBarWidth] = createSignal(40);
  const [grid, setGrid] = createSignal<Grid>("beat");
  const [cursor, setCursor] = createSignal<number | null>(null);
  const [menu, setMenu] = createSignal<{ x: number; y: number; row: string } | null>(null);
  /** The tempo lane's range of values, kept while its points fit (see the rows). */
  let tempoRange: { song: string; lo: number; hi: number } | null = null;
  const [refocus, setRefocus] = createSignal<string | null>(null);
  let scroller: HTMLDivElement | undefined;
  let cancel: (() => void) | undefined;
  let generation = 0;

  async function reload(): Promise<void> {
    const mine = ++generation;
    try {
      const [next, ov] = await Promise.all([app.transport.automation(), app.transport.overview()]);
      if (mine !== generation) return;
      setData(next);
      setOverview(ov);
    } catch {
      // The lanes stay as they were.
    }
  }
  const later = () => {
    cancel?.();
    cancel = whenIdle(() => void reload());
  };

  onMount(() => {
    void reload();
    const api = editorApi();
    setCursor(api.cursorAt()?.bar ?? null);
    const offChange = api.onChange(later);
    const offTarget = api.onTargetChange(() => setCursor(api.cursorAt()?.bar ?? null));
    onCleanup(() => {
      cancel?.();
      offChange();
      offTarget();
    });
  });
  createEffect(on(() => [app.state.song.title, app.state.song.fileName, app.state.song.tracks.length], later, { defer: true }));

  createEffect(()=>{
 const request=app.state.requestedDrum;if(!request)return;
 const key=laneKey(`drumVolume${request.key}`,request.track);
 setDrumNames(n=>({...n,[key]:request.label}));
 setPending(p=>p.includes(key)?p:[...p,key]);
 app.set("requestedDrum",undefined);
 requestAnimationFrame(()=>scroller?.querySelector(`[data-lane="${key}"]`)?.scrollIntoView({block:"nearest"}));
 });
  const timeline = createMemo(() => {
    const d = data();
    return d ? new Timeline(d.bars, d.signatures) : null;
  });

  // ---- The rows ---------------------------------------------------------------------------

  const rows = createMemo<Row[]>(() => {
    const d = data();
    const tl = timeline();
    if (!d || !tl) return [];
    const ov = overview();
    const trackName = (i: number) => ov?.tracks[i]?.name || m.trackUnnamed({ number: i + 1 });
    const out: Row[] = [];
    const wantTempo = d.tempo.length > 0 || pending().includes("tempo");
    if (wantTempo) {
      const points: UiPoint[] = d.tempo.map((t) => ({
        id: t.id,
        time: tl.time(t.bar, t.offset),
        value: t.quartersPerMinute,
        shape: t.ramp ? "linear" : "step",
        unit: t.beatUnit,
      }));
      // The lane's range stays while its points fit into it: a point added by a click stays
      // where it was clicked, instead of the lane rescaling under it. It grows when a point
      // leaves it, and starts anew in another song.
      const values = points.map((p) => p.value);
      const song = d.barIds[0] ?? "";
      const kept = tempoRange;
      const fits = kept !== null && kept.song === song && Math.min(...values) >= kept.lo && Math.max(...values) <= kept.hi;
      const lo = fits ? kept.lo : Math.max(20, Math.floor((Math.min(...values, 120) * 0.8) / 10) * 10);
      const hi = fits ? kept.hi : Math.min(400, Math.ceil((Math.max(...values, 120) * 1.2) / 10) * 10);
      tempoRange = { song, lo, hi: Math.max(hi, lo + 40) };
      out.push({
        key: "tempo",
        kind: "tempo",
        trackId: null,
        laneId: null,
        label: m.automationTempo(),
        color: "var(--primary)",
        min: tempoRange.lo,
        max: tempoRange.hi,
        step: 1,
        fine: 0.1,
        neutral: null,
        points,
        shapes: ["step", "linear"],
        format: (v) => m.automationTempoValue({ bpm: v.toFixed(v % 1 === 0 ? 0 : 1) }),
      });
    }
    const lanes = new Map(d.lanes.map((l) => [laneKey(l.target, l.trackIndex), l]));
    const make = (target: LaneTarget, index: number | null): Row | null => {
      const key = laneKey(target, index);
      const lane = lanes.get(key);
      if (!lane && !pending().includes(key)) return null;
      const volume = target !== "trackPan";
      const label =
        target === "masterVolume"
          ? m.automationMasterVolume()
          : m.automationTrackLane({ track: trackName(index ?? 0), lane:target.startsWith("drumVolume")?(drumNames()[key]??m.mixDrumLane()+" "+target.slice(10))+" · dB":volume ? m.automationVolume() : m.automationPan() });
      return {
        key,
        kind: "lane",
        target,
        trackId: index !== null ? (d.tracks[index] ?? null) : null,
        laneId: lane?.id ?? null,
        label,
        color: index === null ? "var(--text)" : rgb(ov?.tracks[index]?.color),
        min: volume ? VOLUME_MIN : -1,
        max: volume ? VOLUME_MAX : 1,
        step: volume ? 0.5 : 0.05,
        fine: volume ? 0.1 : 0.01,
        neutral: 0,
        points: (lane?.points ?? []).map((p) => ({ id: p.id, time: tl.time(p.bar, p.offset), value: p.value, shape: p.shape })),
        shapes: SHAPES,
        format: volume ? dbText : panText,
      };
    };
    const master = make("masterVolume", null);
    if (master) out.push(master);
    for (let i = 0; i < (ov?.tracks.length ?? 0); i++) {
      const targets=new Set<LaneTarget>(["trackVolume","trackPan"]);
 for(const key of [...lanes.keys(),...pending()]){
 if(key.startsWith("drumVolume")&&key.endsWith(":"+i))targets.add(key.split(":")[0] as LaneTarget);
 }
      for (const target of targets) {
        const row = make(target, i);
        if (row) out.push(row);
      }
    }
    return out;
  });

  const addable = createMemo(() => {
    const shown = new Set(rows().map((r) => r.key));
    const out: { key: string; label: string; group: string }[] = [];
    if (!shown.has("tempo")) out.push({ key: "tempo", label: m.automationTempo(), group: "" });
    if (!shown.has("masterVolume")) out.push({ key: "masterVolume", label: m.automationMasterVolume(), group: "" });
    (overview()?.tracks ?? []).forEach((t, i) => {
      const name = t.name || m.trackUnnamed({ number: i + 1 });
      if (!shown.has(laneKey("trackVolume", i))) out.push({ key: laneKey("trackVolume", i), label: m.automationVolume(), group: name });
      if (!shown.has(laneKey("trackPan", i))) out.push({ key: laneKey("trackPan", i), label: m.automationPan(), group: name });
    });
    return out;
  });

  // ---- Writing ----------------------------------------------------------------------------

  async function guarded(work: () => Promise<void>): Promise<void> {
    try {
      await work();
    } catch (error) {
      app.actions.showMessage(error instanceof Error ? error.message : String(error), asError);
    }
    await reload();
  }

  function pointsOut(points: UiPoint[]): AutomationPointSet[] {
    const tl = timeline();
    if (!tl) return [];
    return [...points]
      .sort((a, b) => a.time - b.time)
      .map((p) => {
        const { bar, offset } = toPlace(tl, p.time);
        return { id: p.id || undefined, bar, offset, value: Math.round(p.value * 1000) / 1000, shape: p.shape };
      });
  }

  async function saveLane(row: Row, points: UiPoint[]): Promise<void> {
    if (row.laneId && points.length === 0) {
      await editorApi().setAutomation({ op: "remove", lane: row.laneId });
      setPending((p) => [...p, row.key]);
      return;
    }
    const track = row.target === "masterVolume" ? undefined : (data()?.tracks[Number(row.key.split(":")[1])] ?? undefined);
    await editorApi().setAutomation({ op: "put", target: row.target as LaneTarget, track, points: pointsOut(points) });
    setPending((p) => p.filter((k) => k !== row.key));
  }

  /** Writes tempo points (a set of them) and removes others, as one command and so one undo step. */
  async function saveTempo(points: UiPoint[], removeIds: string[] = []): Promise<void> {
    const tl = timeline();
    const d = data();
    if (!tl || !d || (points.length === 0 && removeIds.length === 0)) return;
    const edits: NonNullable<Changes["tempoEdits"]> = [
      ...removeIds.map((change) => ({ change, bar: d.barIds[0], tempo: null })),
      ...points.map((point) => {
        const { bar, offset } = toPlace(tl, point.time);
        const unit = point.unit ?? [1, 4];
        const beats = Math.round((point.value / ((unit[0] / unit[1]) * 4)) * 100) / 100;
        return {
          change: point.id,
          bar: d.barIds[bar],
          offset: offset as [number, number],
          tempo: { beatsPerMinute: beats, beatUnit: unit, ramp: point.shape === "linear" },
        };
      }),
    ];
    // A new point (no ID yet) is an addition at its place, which the single form does.
    const added = edits.filter((e) => !e.change);
    const known = edits.filter((e) => e.change);
    if (added.length > 0 && known.length === 0 && added.length === 1) {
      const [one] = added;
      await editorApi().setAtBar(one.bar, { tempo: one.tempo, tempoOffset: one.offset });
      return;
    }
    await editorApi().setAtBar(d.barIds[0], { tempoEdits: known });
  }

  /** Writes a changed set of points of a row (a tempo row: the changed ones). */
  async function commit(row: Row, points: UiPoint[], changed?: UiPoint[]): Promise<void> {
    await guarded(async () => {
      if (row.kind === "tempo") await saveTempo(changed ?? []);
      else await saveLane(row, points);
    });
  }

  const roundTo = (value: number, step: number) => Math.round(value / step) * step;
  const clamp = (row: Row, value: number) => Math.min(Math.max(value, row.min), row.max);

  function select(rowKey: string, ids: string[]): void {
    setSelection({ row: rowKey, ids });
  }

  /** After a write, selects the point that now sits at `time`. */
  function selectAfter(rowKey: string, time: number): void {
    createRoot((stop) => {
      createEffect(
        on(rows, (list) => {
          const row = list.find((r) => r.key === rowKey);
          const hit = row?.points.find((p) => Math.abs(p.time - time) < 1e-6);
          if (hit) {
            select(rowKey, [hit.id]);
            setRefocus(hit.id);
            stop();
          }
        }),
      );
    });
  }

  async function addPoint(row: Row, time: number, value: number): Promise<void> {
    const point: UiPoint = {
      id: "",
      time,
      value: clamp(row, value),
      shape: row.kind === "tempo" ? "step" : "linear",
      unit: row.kind === "tempo" ? (row.points.filter((p) => p.time <= time).pop()?.unit ?? [1, 4]) : undefined,
    };
    selectAfter(row.key, time);
    await commit(row, [...row.points, point], [point]);
  }

  async function removeSelected(): Promise<void> {
    const sel = selection();
    const row = rows().find((r) => r.key === sel.row);
    if (!row || sel.ids.length === 0) return;
    select("", []);
    if (row.kind === "tempo") {
      // The song keeps at least one tempo.
      const ids = sel.ids.slice(0, Math.max(row.points.length - 1, 0));
      if (ids.length === 0) return;
      await guarded(() => saveTempo([], ids));
      return;
    }
    await commit(row, row.points.filter((p) => !sel.ids.includes(p.id)));
  }

  async function setShape(shape: Shape): Promise<void> {
    const sel = selection();
    const row = rows().find((r) => r.key === sel.row);
    if (!row || !row.shapes.includes(shape)) return;
    const points = row.points.map((p) => (sel.ids.includes(p.id) ? { ...p, shape } : p));
    await commit(row, points, points.filter((p) => sel.ids.includes(p.id)));
  }

  /** The tempo's first point stays at the start of the song when a selection moves. */
  const movedTime = (row: Row, point: UiPoint, dTime: number) => (row.kind === "tempo" && point.time === 0 ? 0 : point.time + dTime);

  /** Moves the selected points of a row by a time and a value, as one write. */
  async function moveBy(row: Row, ids: string[], dTime: number, dValue: number): Promise<void> {
    const tl = timeline();
    if (!tl) return;
    const moved = row.points.map((p) => (ids.includes(p.id) ? { ...p, time: movedTime(row, p, dTime), value: clamp(row, p.value + dValue) } : p));
    await commit(row, moved, moved.filter((p) => ids.includes(p.id)));
    setRefocus(ids[0]);
  }

  // ---- Geometry ---------------------------------------------------------------------------

  const xOf = (time: number) => (timeline()?.pos(time) ?? 0) * barWidth();
  const yOf = (row: Row, value: number) => PAD + (1 - (value - row.min) / (row.max - row.min)) * (ROW_H - 2 * PAD);
  const valueOfY = (row: Row, y: number) => row.max - ((y - PAD) / (ROW_H - 2 * PAD)) * (row.max - row.min);

  const gridPath = createMemo(() => {
    const tl = timeline();
    if (!tl) return { bars: "", beats: "" };
    const bw = barWidth();
    const bars: string[] = [];
    const beats: string[] = [];
    for (let i = 0; i <= tl.bars; i++) bars.push(`M${i * bw},0V${ROW_H}`);
    if (bw >= 70) {
      for (let i = 0; i < tl.bars; i++) {
        const per = Math.round(tl.lengths[i] / tl.beats[i]);
        for (let k = 1; k < per; k++) beats.push(`M${(i + (k * tl.beats[i]) / tl.lengths[i]) * bw},0V${ROW_H}`);
      }
    }
    return { bars: bars.join(""), beats: beats.join("") };
  });

  const shown = (row: Row): UiPoint[] => {
    const p = preview();
    const tl = timeline();
    if (!p || p.row !== row.key || !tl) return row.points;
    return row.points.map((pt) => (p.ids.has(pt.id) ? { ...pt, time: movedTime(row, pt, p.dTime), value: clamp(row, pt.value + p.dValue) } : pt));
  };
  const ordered = (row: Row) => [...shown(row)].sort((a, b) => a.time - b.time);

  // ---- Pointer ----------------------------------------------------------------------------

  interface DragState {
    row: Row;
    ids: string[];
    anchor: UiPoint;
    x0: number;
    y0: number;
    grab: number;
    moved: boolean;
    left: number;
    top: number;
    locked: boolean;
    scale: number;
  }
  let drag: DragState | null = null;

  /** Window pixels per pixel of the lane: the panel is zoomed with the interface size, while
   *  the pointer's coordinates are the window's. */
  const scaleOf = (svg: Element) => {
    const width = Number(svg.getAttribute("width")) || 0;
    const shown = svg.getBoundingClientRect().width;
    return width > 0 && shown > 0 ? shown / width : 1;
  };
  /** The interface size's zoom, for what is placed at window coordinates (the menu). */
  const uiZoom = () => Number(getComputedStyle(document.documentElement).getPropertyValue("--ui-zoom")) || 1;

  function pointerDown(event: PointerEvent, row: Row): void {
    if (event.button !== 0) return;
    const svg = event.currentTarget as SVGSVGElement;
    const box = svg.getBoundingClientRect();
    const scale = scaleOf(svg);
    // Where the pointer is in the lane, in its own pixels: the point goes exactly there.
    const x = (event.clientX - box.left) / scale;
    const y = (event.clientY - box.top) / scale;
    const hit = (event.target as Element).closest("[data-point]") as SVGElement | null;
    const tl = timeline();
    if (!tl) return;
    if (!hit) {
      const free = event.shiftKey || grid() === "off";
      const time = free ? tl.timeAt(x / barWidth()) : snap(tl, tl.timeAt(x / barWidth()), grid());
      const raw = valueOfY(row, y);
      void addPoint(row, Math.min(Math.max(time, 0), tl.end), event.shiftKey ? raw : roundTo(raw, row.step));
      return;
    }
    const id = hit.dataset.id ?? "";
    const point = row.points.find((p) => p.id === id);
    if (!point) return;
    const sel = selection();
    let ids = sel.row === row.key ? sel.ids : [];
    if (event.ctrlKey || event.metaKey || event.shiftKey) {
      ids = ids.includes(id) ? ids.filter((i) => i !== id) : [...ids, id];
    } else if (!ids.includes(id)) ids = [id];
    select(row.key, ids);
    if (!ids.includes(id)) return;
    svg.setPointerCapture(event.pointerId);
    drag = {
      row,
      ids,
      anchor: point,
      x0: event.clientX,
      y0: event.clientY,
      grab: x / barWidth() - tl.pos(point.time),
      moved: false,
      left: box.left,
      top: box.top,
      locked: row.kind === "tempo" && point.time === 0,
      scale,
    };
  }

  function pointerMove(event: PointerEvent): void {
    const d = drag;
    const tl = timeline();
    if (!d || !tl) return;
    if (!d.moved && Math.hypot(event.clientX - d.x0, event.clientY - d.y0) < 3) return;
    d.moved = true;
    const row = d.row;
    const pos = (event.clientX - d.left) / d.scale / barWidth() - d.grab;
    const raw = tl.timeAt(Math.max(pos, 0));
    const target = event.shiftKey || grid() === "off" ? raw : snap(tl, raw, grid());
    let dTime = d.locked ? 0 : target - d.anchor.time;
    // The tempo's first point stays put, so it doesn't limit the others.
    const times = row.points.filter((p) => d.ids.includes(p.id) && movedTime(row, p, 1) !== 0).map((p) => p.time);
    if (times.length > 0) {
      dTime = Math.max(dTime, -Math.min(...times));
      dTime = Math.min(dTime, tl.end - Math.max(...times));
    } else dTime = 0;
    const fine = event.ctrlKey || event.altKey;
    const per = (ROW_H - 2 * PAD) / (row.max - row.min);
    const delta = (-(event.clientY - d.y0) / d.scale / per) * (fine ? 0.2 : 1);
    let value = d.anchor.value + delta;
    value = event.shiftKey ? Math.round(value * 100) / 100 : roundTo(value, fine ? row.fine : row.step);
    let dValue = value - d.anchor.value;
    const values = row.points.filter((p) => d.ids.includes(p.id)).map((p) => p.value);
    dValue = Math.min(Math.max(dValue, row.min - Math.min(...values)), row.max - Math.max(...values));
    setPreview({ row: row.key, ids: new Set(d.ids), dTime, dValue, anchor: d.anchor.id });
  }

  function pointerUp(): void {
    const d = drag;
    const p = preview();
    drag = null;
    setPreview(null);
    if (!d || !d.moved || !p || (p.dTime === 0 && p.dValue === 0)) return;
    void moveBy(d.row, d.ids, p.dTime, p.dValue);
  }

  // ---- Keyboard ---------------------------------------------------------------------------

  function pointKey(event: KeyboardEvent, row: Row, id: string): void {
    const tl = timeline();
    if (!tl) return;
    const horizontal = event.key === "ArrowLeft" || event.key === "ArrowRight";
    const vertical = event.key === "ArrowUp" || event.key === "ArrowDown";
    if (!horizontal && !vertical) return;
    event.preventDefault();
    event.stopPropagation();
    const sel = selection();
    const ids = sel.row === row.key && sel.ids.includes(id) ? sel.ids : [id];
    const point = row.points.find((p) => p.id === id);
    if (!point) return;
    select(row.key, ids);
    const sign = event.key === "ArrowLeft" || event.key === "ArrowDown" ? -1 : 1;
    if (horizontal) {
      if (row.kind === "tempo" && point.time === 0) return;
      const { bar } = tl.place(point.time);
      const g = grid();
      const step = g === "bar" ? tl.lengths[bar] : g === "beat" ? tl.beats[bar] : g === "eighth" ? 1 / 8 : 1 / 16;
      void moveBy(row, ids, sign * (event.ctrlKey || event.altKey ? 1 / 64 : step), 0);
    } else {
      void moveBy(row, ids, 0, sign * (event.ctrlKey || event.altKey ? row.fine : row.step));
    }
  }

  function laneKeyDown(event: KeyboardEvent, row: Row): void {
    if ((event.key !== "Enter" && event.key !== "Insert") || event.target !== event.currentTarget) return;
    const tl = timeline();
    if (!tl) return;
    event.preventDefault();
    const bar = Math.min(cursor() ?? 0, tl.bars - 1);
    const time = tl.starts[bar];
    const sorted = [...row.points].sort((a, b) => a.time - b.time);
    const here = valueAt(sorted, time) ?? row.neutral ?? 120;
    void addPoint(row, time, here);
  }

  function rootKeyDown(event: KeyboardEvent): void {
    const target = event.target as Element;
    const inField = ["INPUT", "SELECT", "TEXTAREA"].includes(target.tagName);
    if (event.key === "Escape") {
      event.preventDefault();
      if (menu()) setMenu(null);
      else if (!inField || target.tagName !== "INPUT") app.actions.focusScore();
      return;
    }
    if (inField) return;
    const mod = event.ctrlKey || event.metaKey;
    // These keys are the panel's: the score's own don't run as well (its Delete removes notes).
    if (mod && event.key.toLowerCase() === "z" && !event.shiftKey) {
      event.preventDefault();
      event.stopPropagation();
      editorApi().run("undo");
    } else if (mod && (event.key.toLowerCase() === "y" || (event.key.toLowerCase() === "z" && event.shiftKey))) {
      event.preventDefault();
      event.stopPropagation();
      editorApi().run("redo");
    } else if (event.key === "Delete" || event.key === "Backspace") {
      event.preventDefault();
      event.stopPropagation();
      void removeSelected();
    }
  }

  // After a write the points are new elements: give the focus back to the one that was in use.
  createEffect(
    on(rows, () => {
      const id = refocus();
      if (!id) return;
      queueMicrotask(() => {
        const element = scroller?.querySelector<SVGElement>(`[data-point][data-id="${CSS.escape(id)}"]`);
        if (element) {
          element.focus();
          setRefocus(null);
        }
      });
    }),
  );

  // Follow the cursor: keep its bar inside the panel.
  createEffect(
    on(cursor, (bar) => {
      if (bar === null || !scroller) return;
      const left = bar * barWidth();
      const width = scroller.clientWidth - HEAD;
      if (left < scroller.scrollLeft || left + barWidth() > scroller.scrollLeft + width) {
        scroller.scrollLeft = Math.max(left - width / 3, 0);
      }
    }),
  );

  function zoom(factor: number, anchorX?: number): void {
    const before = barWidth();
    const next = Math.min(Math.max(before * factor, 6), 320);
    if (!scroller || next === before) return;
    const x = anchorX ?? (scroller.clientWidth - HEAD) / 2;
    const bars = (scroller.scrollLeft + x) / before;
    setBarWidth(next);
    scroller.scrollLeft = bars * next - x;
  }

  /** Ctrl+wheel zooms; otherwise over the bars sideways, over the lane names up and down, and
   * Shift inverts it (#604). */
  function wheel(event: WheelEvent): void {
    if (!scroller) return;
    if (!event.ctrlKey) return wheelScrollPanel(event, scroller, ".au-head");
    event.preventDefault();
    const box = scroller.getBoundingClientRect();
    const lane = scroller.querySelector(".au-svg");
    const scale = lane ? scaleOf(lane) : 1;
    zoom(event.deltaY < 0 ? 1.15 : 1 / 1.15, (event.clientX - box.left) / scale - HEAD);
  }

  const playingBar = () => {
    const status = app.state.playback.status;
    return status.state === "playing" ? status.bar : null;
  };

  // ---- The selected point's fields -------------------------------------------------------

  const selected = createMemo(() => {
    const sel = selection();
    const row = rows().find((r) => r.key === sel.row);
    const tl = timeline();
    if (!row || !tl || sel.ids.length === 0) return null;
    const points = row.points.filter((p) => sel.ids.includes(p.id));
    return points.length ? { row, points, first: points[0], tl } : null;
  });

  function fieldValue(row: Row, v: number): number {
    if (row.kind === "tempo") return Math.round(v * 100) / 100;
    return row.target === "trackPan" ? Math.round(v * 100) : Math.round(v * 100) / 100;
  }

  function editField(kind: "value" | "bar" | "beat", text: string): void {
    const s = selected();
    if (!s || s.points.length !== 1) return;
    const number = Number(text);
    if (!Number.isFinite(number)) return;
    const { row, first, tl } = s;
    const place = tl.place(first.time);
    let time = first.time;
    let value = first.value;
    if (kind === "value") {
      if (row.kind === "tempo") value = number * ((first.unit?.[0] ?? 1) / (first.unit?.[1] ?? 4)) * 4;
      else value = row.target === "trackPan" ? number / 100 : number;
    } else if (kind === "bar") {
      const bar = Math.min(Math.max(barIndex(Math.round(number)), 0), tl.bars - 1);
      time = tl.starts[bar] + Math.min(place.offset, tl.lengths[bar]);
    } else {
      time = tl.starts[place.bar] + Math.min(Math.max((number - 1) * tl.beats[place.bar], 0), tl.lengths[place.bar]);
    }
    const next = { ...first, time, value: clamp(row, value) };
    void commit(row, row.points.map((p) => (p.id === first.id ? next : p)), [next]);
    setRefocus(first.id);
  }

  const tempoBpm = (p: UiPoint) => (p.unit ? p.value / ((p.unit[0] / p.unit[1]) * 4) : p.value);

  return (
    <div class="auto" onKeyDown={rootKeyDown} onPointerDown={() => menu() && setMenu(null)}>
      <div class="au-tools" role="toolbar" aria-label={m.panelAutomation()}>
        <label class="au-field">
          <span>{m.automationGrid()}</span>
          <select value={grid()} onChange={(e) => setGrid(e.currentTarget.value as Grid)}>
            <For each={GRIDS}>{(g) => <option value={g}>{gridName(g)}</option>}</For>
          </select>
        </label>
        <span class="au-group">
          <button type="button" title={m.automationZoomOut()} aria-label={m.automationZoomOut()} onClick={() => zoom(1 / 1.25)}>
            −
          </button>
          <button type="button" title={m.automationZoomIn()} aria-label={m.automationZoomIn()} onClick={() => zoom(1.25)}>
            +
          </button>
        </span>
        <label class="au-field">
          <span>{m.automationAddLane()}</span>
          <select
            value=""
            onChange={(e) => {
              const key = e.currentTarget.value;
              e.currentTarget.value = "";
              if (key) setPending((p) => [...p, key]);
            }}
          >
            <option value="">{m.automationAddLanePlaceholder()}</option>
            <For each={addable().filter((a) => a.group === "")}>{(a) => <option value={a.key}>{a.label}</option>}</For>
            <For each={[...new Set(addable().filter((a) => a.group !== "").map((a) => a.group))]}>
              {(group) => (
                <optgroup label={group}>
                  <For each={addable().filter((a) => a.group === group)}>{(a) => <option value={a.key}>{a.label}</option>}</For>
                </optgroup>
              )}
            </For>
          </select>
        </label>
        <Show when={selected()}>
          {(s) => (
            <>
              <span class="au-group" role="group" aria-label={m.automationShape()}>
                <For each={s().row.shapes}>
                  {(shape) => (
                    <button
                      type="button"
                      aria-pressed={s().points.every((p) => p.shape === shape)}
                      onClick={() => void setShape(shape)}
                    >
                      {shapeName(shape)}
                    </button>
                  )}
                </For>
              </span>
              <button type="button" onClick={() => void removeSelected()}>
                {m.automationDelete()}
              </button>
              <Show when={s().points.length === 1}>
                <label class="au-field">
                  <span>{s().row.kind === "tempo" ? m.automationBpm() : s().row.target === "trackPan" ? m.automationPanField() : m.automationDb()}</span>
                  <input
                    class="au-value"
                    type="number"
                    step={s().row.target === "trackPan" ? 1 : s().row.kind === "tempo" ? 1 : 0.1}
                    min={s().row.target === "trackPan" ? -100 : undefined}
                    max={s().row.target === "trackPan" ? 100 : undefined}
                    value={fieldValue(s().row, s().row.kind === "tempo" ? tempoBpm(s().first) : s().first.value)}
                    onChange={(e) => editField("value", e.currentTarget.value)}
                  />
                </label>
                <label class="au-field">
                  <span>{m.automationBar()}</span>
                  <input
                    class="au-bar-field"
                    type="number"
                    min={firstBarNumber()}
                    step="1"
                    value={barNumber(s().tl.place(s().first.time).bar)}
                    onChange={(e) => editField("bar", e.currentTarget.value)}
                  />
                </label>
                <label class="au-field">
                  <span>{m.automationBeat()}</span>
                  <input
                    class="au-beat-field"
                    type="number"
                    min="1"
                    step="0.25"
                    value={
                      Math.round((1 + s().tl.place(s().first.time).offset / s().tl.beats[s().tl.place(s().first.time).bar]) * 1000) / 1000
                    }
                    onChange={(e) => editField("beat", e.currentTarget.value)}
                  />
                </label>
              </Show>
            </>
          )}
        </Show>
      </div>
      <div class="au-scroll" ref={scroller} onWheel={wheel}>
        <Show when={timeline()} fallback={<p class="au-empty">{m.overviewLoading()}</p>}>
          {(tl) => (
            <div class="au-table" style={{ "--bw": `${barWidth()}px`, "--head": `${HEAD}px`, "--bars": tl().bars }}>
              <div class="au-row au-sections">
                <div class="au-head" />
                <div class="au-cells" aria-label={m.overviewSections()}>
                  <For each={overview()?.sections ?? []}>
                    {(section) => (
                      <span
                        class="au-section"
                        style={{ left: `${section.firstBar * barWidth()}px`, width: `${section.bars * barWidth()}px` }}
                        title={`${section.letter} ${section.name}`.trim()}
                      >
                        <b>{section.letter}</b> {section.name}
                      </span>
                    )}
                  </For>
                </div>
              </div>
              <div class="au-row au-numbers" aria-hidden="true">
                <div class="au-head" />
                <div class="au-cells">
                  <Index each={Array.from({ length: tl().bars })}>
                    {(_, bar) => {
                      const every = () => (barWidth() >= 28 ? 1 : barWidth() >= 14 ? 2 : barWidth() >= 8 ? 4 : 8);
                      return (
                        <span class="au-number" style={{ left: `${bar * barWidth()}px` }}>
                          {bar % every() === 0 ? barNumber(bar) : ""}
                        </span>
                      );
                    }}
                  </Index>
                </div>
              </div>
              <Show when={rows().length === 0}>
                <p class="au-empty">{m.automationEmpty()}</p>
              </Show>
              <For each={rows()}>
                {(row) => (
                  <div class="au-row au-lane" data-lane={row.key}>
                    <div class="au-head" style={{ "--lane-color": row.color }}>
                      <span class="au-name" title={`${row.label}: ${row.format(row.max)} … ${row.format(row.min)}`}>
                        {row.label}
                      </span>
                      <Show when={row.kind === "lane"}>
                        <button
                          type="button"
                          class="au-remove"
                          title={m.automationRemoveLane()}
                          aria-label={`${m.automationRemoveLane()}: ${row.label}`}
                          onClick={() => {
                            if (row.laneId) void guarded(() => editorApi().setAutomation({ op: "remove", lane: row.laneId as string }));
                            setPending((p) => p.filter((k) => k !== row.key));
                          }}
                        >
                          ×
                        </button>
                      </Show>
                    </div>
                    <svg
                      class="au-svg"
                      width={tl().bars * barWidth()}
                      height={ROW_H}
                      tabindex="0"
                      role="group"
                      aria-label={row.label}
                      onPointerDown={(e) => pointerDown(e, row)}
                      onPointerMove={pointerMove}
                      onPointerUp={pointerUp}
                      onPointerCancel={pointerUp}
                      onKeyDown={(e) => laneKeyDown(e, row)}
                      onContextMenu={(e) => {
                        const hit = (e.target as Element).closest("[data-point]") as SVGElement | null;
                        if (!hit) return;
                        e.preventDefault();
                        const id = hit.dataset.id ?? "";
                        if (!(selection().row === row.key && selection().ids.includes(id))) select(row.key, [id]);
                        setMenu({ x: e.clientX / uiZoom(), y: e.clientY / uiZoom(), row: row.key });
                      }}
                    >
                      <path class="au-grid" d={gridPath().bars} />
                      <path class="au-grid beat" d={gridPath().beats} />
                      <Show when={row.neutral !== null}>
                        <line class="au-neutral" x1="0" x2={tl().bars * barWidth()} y1={yOf(row, row.neutral as number)} y2={yOf(row, row.neutral as number)} />
                      </Show>
                      <path class="au-curve" d={curvePath(ordered(row), xOf, (v) => yOf(row, v), tl().end)} style={{ stroke: row.color }} />
                      <Index each={ordered(row)}>
                        {(point) => (
                          <circle
                            class="au-point"
                            classList={{ selected: selection().row === row.key && selection().ids.includes(point().id) }}
                            data-point=""
                            data-id={point().id}
                            cx={xOf(point().time)}
                            cy={yOf(row, point().value)}
                            r="5"
                            tabindex="0"
                            role="slider"
                            aria-label={m.automationPointLabel({
                              lane: row.label,
                              bar: barNumber(tl().place(point().time).bar),
                              shape: shapeName(point().shape),
                            })}
                            aria-valuemin={row.min}
                            aria-valuemax={row.max}
                            aria-valuenow={point().value}
                            aria-valuetext={row.format(point().value)}
                            style={{ fill: row.color }}
                            onFocus={() => {
                              if (!(selection().row === row.key && selection().ids.includes(point().id))) select(row.key, [point().id]);
                            }}
                            onKeyDown={(e) => pointKey(e, row, point().id)}
                            onDblClick={() => (scroller?.parentElement?.querySelector(".au-value") as HTMLInputElement | null)?.focus()}
                          />
                        )}
                      </Index>
                      <Show when={preview()?.row === row.key}>
                        {(() => {
                          const p = preview();
                          const anchor = () => ordered(row).find((x) => x.id === p?.anchor);
                          return (
                            <Show when={anchor()}>
                              {(a) => (
                                <text class="au-drag" x={Math.min(xOf(a().time) + 8, tl().bars * barWidth() - 80)} y={Math.max(yOf(row, a().value) - 8, 11)}>
                                  {row.format(row.kind === "tempo" ? tempoBpm(a()) : a().value)} · {barNumber(tl().place(a().time).bar)}
                                </text>
                              )}
                            </Show>
                          );
                        })()}
                      </Show>
                    </svg>
                  </div>
                )}
              </For>
              <Show when={cursor() !== null}>
                <div class="au-marker au-cursor" style={{ left: `calc(var(--head) + ${(cursor() ?? 0) * barWidth()}px)` }} />
              </Show>
              <Show when={playingBar() !== null}>
                <div class="au-marker au-playing" style={{ left: `calc(var(--head) + ${(playingBar() ?? 0) * barWidth()}px)` }} />
              </Show>
            </div>
          )}
        </Show>
      </div>
      <Show when={menu()}>
        {(at) => (
          <div class="au-menu" role="menu" style={{ left: `${at().x}px`, top: `${at().y}px` }}>
            <For each={rows().find((r) => r.key === at().row)?.shapes ?? []}>
              {(shape) => (
                <button
                  type="button"
                  role="menuitem"
                  onClick={() => {
                    setMenu(null);
                    void setShape(shape);
                  }}
                >
                  {shapeName(shape)}
                </button>
              )}
            </For>
            <button
              type="button"
              role="menuitem"
              onClick={() => {
                setMenu(null);
                void removeSelected();
              }}
            >
              {m.automationDelete()}
            </button>
          </div>
        )}
      </Show>
    </div>
  );
}

export const automationPanel: PanelDefinition = {
  id: "automation",
  title: () => m.panelAutomation(),
  defaultEdge: "bottom",
  // Tabbed after the track overview.
  order: 16,
  defaultSize: 300,
  minimumSize: 120,
  defaultVisible: false,
  shortcut: "panelAutomation",
  component: AutomationPanel,
};
