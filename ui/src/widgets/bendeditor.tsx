// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The bend editor (issue #107): a dialog with the note's bend curve as a graph, time across the
// note (snapped to twelfths, as Guitar Pro 5 stores it) and pitch upwards in quarter tones up to
// 3 tones. Click adds a point (2 to 4: Guitar Pro's origin, middle points and destination), a
// drag moves one, a double-click or Delete removes one; presets fill the curve. Apply writes
// it to the cursor's note or every selected note as one undo step; Cancel or Escape leaves the
// song alone. The same dialog edits the whammy bar of the beat, whose curve also goes down.

import "./bendeditor.css";
import { createMemo, createSignal, For, Index, onCleanup, onMount, Show } from "solid-js";
import { render } from "solid-js/web";
import { type Changes, type CurvePoint, ProblemError } from "../bridge/api";
import { problemText } from "../editor";
import { editorApi } from "../editor-api";
import { m } from "../i18n";
import { asError, asWarning } from "../messagestack";
import type { ShowMessage } from "../messagestackview";

export type CurveKind = "bend" | "whammy";

/** A point in the editor: time in twelfths of the note (0–12, fractional for imported curves
 *  until moved), pitch in hundredths of a whole tone. */
interface Point {
  t: number;
  v: number;
}

/** Twelve steps across the note (Guitar Pro 5's grid of 60 in steps of 5). */
const STEPS = 12;
/** A quarter tone in the curve's units. */
const QUARTER = 25;
/** The most points a curve holds (the engine's `MAX_CURVE_POINTS`). */
const MAX_POINTS = 4;

interface Range {
  low: number;
  high: number;
  /** The sizes the presets come in. */
  sizes: number[];
  /** Pitch labels every this many quarter tones. */
  labelEvery: number;
}

const RANGES: Record<CurveKind, Range> = {
  bend: { low: 0, high: 300, sizes: [25, 50, 75, 100, 125, 150, 200, 250, 300], labelEvery: 1 },
  whammy: { low: -300, high: 100, sizes: [50, 100, 150, 200, 250, 300], labelEvery: 2 },
};

/** "¼", "½", "full", "1½", "−½" … for hundredths of a whole tone, as the score labels bends. */
export function toneLabel(value: number): string {
  if (value === 0) return "0";
  const sign = value < 0 ? "−" : "";
  const amount = Math.abs(value);
  const whole = Math.floor(amount / 100);
  const fraction = ({ 25: "¼", 50: "½", 75: "¾" } as Record<number, string>)[Math.round(amount % 100)] ?? "";
  if (whole === 1 && fraction === "" && value > 0) return m.curveEditorFull();
  return `${sign}${whole === 0 ? fraction : `${whole}${fraction}`}`;
}

const snapValue = (v: number, range: Range) => Math.max(range.low, Math.min(range.high, Math.round(v / QUARTER) * QUARTER));

/** A preset's points for a size `a` (hundredths of a whole tone, positive). */
type Preset = { id: string; label: () => string; points: (a: number) => Array<[number, number]> };

const half = (a: number) => Math.max(QUARTER, Math.round(a / 2 / QUARTER) * QUARTER);

const PRESETS: Record<CurveKind, Preset[]> = {
  bend: [
    { id: "bend", label: () => m.inspectorBendBend(), points: (a) => [[0, 0], [4, a]] },
    { id: "bendRelease", label: () => m.inspectorBendBendRelease(), points: (a) => [[0, 0], [3, a], [6, a], [9, 0]] },
    { id: "bendReleaseBend", label: () => m.curveEditorBendReleaseBend(), points: (a) => [[0, 0], [3, a], [6, 0], [9, a]] },
    { id: "preBend", label: () => m.inspectorBendPreBend(), points: (a) => [[0, a], [12, a]] },
    {
      id: "preBendBend",
      label: () => m.curveEditorPreBendBend(),
      points: (a) => (a > QUARTER ? [[0, Math.min(half(a), a - QUARTER)], [4, a]] : [[0, 0], [4, a]]),
    },
    { id: "preBendRelease", label: () => m.inspectorBendPreBendRelease(), points: (a) => [[0, a], [4, a], [8, 0]] },
    { id: "release", label: () => m.inspectorBendRelease(), points: (a) => [[0, a], [4, 0]] },
  ],
  whammy: [
    { id: "dive", label: () => m.inspectorWhammyDive(), points: (a) => [[0, 0], [12, -a]] },
    { id: "dip", label: () => m.inspectorWhammyDip(), points: (a) => [[0, 0], [6, -a], [12, 0]] },
    { id: "hold", label: () => m.inspectorWhammyHold(), points: (a) => [[0, -a], [12, -a]] },
    { id: "release", label: () => m.inspectorWhammyRelease(), points: (a) => [[0, -a], [12, 0]] },
  ],
};

// ---- Opening --------------------------------------------------------------------------------

let open: { focus: () => void } | null = null;

export interface OpenCurveEditor {
  kind: CurveKind;
  /** The control it opens from; the focus goes back there. Without one, the dialog is centred
   *  and the focus goes back to where it was. */
  anchor?: HTMLElement | null;
  showMessage: ShowMessage;
}

/** Opens the editor for the cursor's note (or the selection's notes), or the beat's whammy bar. */
export async function openCurveEditor(options: OpenCurveEditor): Promise<void> {
  if (open) {
    open.focus();
    return;
  }
  const returnTo = options.anchor ?? (document.activeElement as HTMLElement | null);
  const data = await editorApi().inspect(false);
  const value = options.kind === "bend" ? data?.notes?.bendPoints : data?.beats?.whammyPoints;
  const count = options.kind === "bend" ? (data?.notes?.count ?? 0) : (data?.beats?.count ?? 0);
  if (!data || value === undefined || count === 0) {
    options.showMessage(options.kind === "bend" ? m.curveEditorNoNote() : m.curveEditorNoBeat());
    return;
  }
  const doc = options.anchor?.ownerDocument ?? document;
  const holder = doc.createElement("div");
  doc.body.appendChild(holder);
  let dispose = (): void => {};
  const close = () => {
    dispose();
    holder.remove();
    open = null;
    returnTo?.focus();
  };
  const initial = Array.isArray(value) ? value : null;
  dispose = render(
    () => (
      <CurveEditor
        kind={options.kind}
        initial={initial}
        mixed={value === "mixed"}
        anchor={options.anchor ?? null}
        onApply={async (points) => {
          const changes: Changes =
            options.kind === "bend" ? { noteEffects: { bendPoints: points } } : { beatEffects: { whammyPoints: points } };
          try {
            await editorApi().set(changes);
            close();
          } catch (error) {
            if (error instanceof ProblemError) options.showMessage(problemText(error.problem, error.detail), asWarning);
            else options.showMessage(m.error({ message: String(error) }), asError);
          }
        }}
        onClose={close}
        register={(focus) => (open = { focus })}
      />
    ),
    holder,
  );
}

// ---- The dialog -----------------------------------------------------------------------------

/** The graph's size in SVG units: the plot and the margins for the labels. */
const W = 360;
const H = 240;
const LEFT = 38;
const RIGHT = 10;
const TOP = 10;
const BOTTOM = 22;

function CurveEditor(props: {
  kind: CurveKind;
  initial: CurvePoint[] | null;
  mixed: boolean;
  anchor: HTMLElement | null;
  onApply: (points: CurvePoint[] | null) => Promise<void>;
  onClose: () => void;
  register: (focus: () => void) => void;
}) {
  const range = RANGES[props.kind];
  const presets = PRESETS[props.kind];
  const fromCurve = (curve: CurvePoint[]): Point[] =>
    curve.map(([offset, value]) => ({
      t: Math.max(0, Math.min(STEPS, Math.round((offset * STEPS) / 100 * 1000) / 1000)),
      v: Math.max(range.low, Math.min(range.high, value)),
    }));
  const presetPoints = (id: string, size: number): Point[] =>
    (presets.find((p) => p.id === id) ?? presets[0]).points(size).map(([t, v]) => ({ t, v }));
  const startSize = () => {
    const biggest = Math.max(0, ...(props.initial ?? []).map(([, v]) => Math.abs(v)));
    return range.sizes.includes(biggest) ? biggest : 100;
  };
  const [size, setSize] = createSignal(startSize());
  const [points, setPoints] = createSignal<Point[]>(
    props.initial && props.initial.length >= 2 ? fromCurve(props.initial) : presetPoints(presets[0].id, size()),
  );
  const [selected, setSelected] = createSignal(points().length - 1);
  const [dragging, setDragging] = createSignal<number | null>(null);
  let dialog!: HTMLDivElement;
  let graph!: SVGSVGElement;

  const rows = (range.high - range.low) / QUARTER;
  const plotW = W - LEFT - RIGHT;
  const plotH = H - TOP - BOTTOM;
  const x = (t: number) => LEFT + (t / STEPS) * plotW;
  const y = (v: number) => TOP + ((range.high - v) / (range.high - range.low)) * plotH;

  /** The time a point may take: after the one before, before the one after. */
  const limits = (list: Point[], i: number): [number, number] => [
    i === 0 ? 0 : Math.floor(list[i - 1].t) + 1,
    i === list.length - 1 ? STEPS : Math.ceil(list[i + 1].t) - 1,
  ];

  const move = (i: number, t: number, v: number) => {
    const list = points().slice();
    const [lo, hi] = limits(list, i);
    list[i] = { t: Math.max(lo, Math.min(hi, t)), v: snapValue(v, range) };
    setPoints(list);
  };

  const add = (t: number, v: number): number | null => {
    const list = points();
    if (list.length >= MAX_POINTS) return null;
    const step = Math.max(0, Math.min(STEPS, Math.round(t)));
    if (list.some((p) => Math.abs(p.t - step) < 1)) return null;
    const next = [...list, { t: step, v: snapValue(v, range) }].sort((a, b) => a.t - b.t);
    setPoints(next);
    const at = next.findIndex((p) => p.t === step);
    setSelected(at);
    return at;
  };

  /** Adds a point halfway to the next one (or the one before, at the end). */
  const addNear = () => {
    const list = points();
    const i = selected();
    const here = list[i];
    const other = list[i + 1] ?? list[i - 1];
    if (!here || !other) return;
    const t = Math.round((here.t + other.t) / 2);
    add(t, (here.v + other.v) / 2);
  };

  const remove = (i: number) => {
    const list = points();
    if (list.length <= 2) return;
    setPoints(list.filter((_, k) => k !== i));
    setSelected(Math.min(i, list.length - 2));
  };

  const applyPreset = (id: string) => {
    setPoints(presetPoints(id, size()));
    setSelected(points().length - 1);
  };

  const changeSize = (next: number) => {
    const old = Math.max(0, ...points().map((p) => Math.abs(p.v)));
    setSize(next);
    if (old === 0) return;
    setPoints(points().map((p) => ({ ...p, v: snapValue((p.v * next) / old, range) })));
  };

  const toCurve = (): CurvePoint[] =>
    points().map((p) => [Math.round(((p.t * 100) / STEPS) * 100) / 100, p.v] as CurvePoint);

  /** Graph coordinates of a pointer event, in steps and curve units. */
  const at = (event: PointerEvent | MouseEvent): { t: number; v: number } => {
    const matrix = graph.getScreenCTM();
    if (!matrix) return { t: 0, v: 0 };
    const p = new DOMPoint(event.clientX, event.clientY).matrixTransform(matrix.inverse());
    return {
      t: Math.round(((p.x - LEFT) / plotW) * STEPS),
      v: range.high - ((p.y - TOP) / plotH) * (range.high - range.low),
    };
  };

  const pointerDown = (event: PointerEvent) => {
    if (event.button !== 0) return;
    graph.focus();
    const hit = (event.target as Element).closest<SVGElement>("[data-point]");
    let i: number | null = hit ? Number(hit.dataset.point) : null;
    if (i === null) {
      const p = at(event);
      i = add(p.t, p.v);
    }
    if (i === null) return;
    setSelected(i);
    setDragging(i);
    graph.setPointerCapture(event.pointerId);
    event.preventDefault();
  };
  const pointerMove = (event: PointerEvent) => {
    const i = dragging();
    if (i === null) return;
    const p = at(event);
    move(i, p.t, p.v);
  };
  const pointerUp = () => setDragging(null);

  const graphKey = (event: KeyboardEvent) => {
    const i = selected();
    const p = points()[i];
    if (!p) return;
    const handled = (() => {
      switch (event.key) {
        case "ArrowUp":
          move(i, p.t, p.v + QUARTER);
          return true;
        case "ArrowDown":
          move(i, p.t, p.v - QUARTER);
          return true;
        case "ArrowLeft":
          move(i, Math.ceil(p.t) - 1, p.v);
          return true;
        case "ArrowRight":
          move(i, Math.floor(p.t) + 1, p.v);
          return true;
        case "PageUp":
          setSelected(Math.max(0, i - 1));
          return true;
        case "PageDown":
          setSelected(Math.min(points().length - 1, i + 1));
          return true;
        case "Insert":
        case "+":
          addNear();
          return true;
        case "Delete":
        case "Backspace":
          remove(i);
          return true;
        case "Enter":
          void props.onApply(toCurve());
          return true;
        default:
          return false;
      }
    })();
    if (handled) {
      event.preventDefault();
      event.stopPropagation();
    }
  };

  /** Escape cancels; Tab stays in the dialog; no key reaches the score. */
  const dialogKey = (event: KeyboardEvent) => {
    if (event.key === "Escape") {
      props.onClose();
      event.preventDefault();
    } else if (event.key === "Tab") {
      const fields = [...dialog.querySelectorAll<HTMLElement>("button:not(:disabled), select:not(:disabled), svg[tabindex]")];
      const at = fields.indexOf(document.activeElement as HTMLElement);
      fields[(at + (event.shiftKey ? -1 : 1) + fields.length) % fields.length]?.focus();
      event.preventDefault();
    }
    event.stopPropagation();
  };

  const position = (): Record<string, string> => {
    const view = dialog?.ownerDocument.defaultView ?? window;
    const zoom = Number(getComputedStyle(document.documentElement).getPropertyValue("--ui-zoom")) || 1;
    const width = 400 * zoom;
    const height = dialog.offsetHeight * zoom;
    if (!props.anchor) {
      return { left: "50%", top: `${Math.max(4, (view.innerHeight - height) / 2) / zoom}px`, transform: "translateX(-50%)" };
    }
    const rect = props.anchor.getBoundingClientRect();
    // Beside the inspector, on the score's side, and inside the window.
    const left = rect.left - width - 8 >= 4 ? rect.left - width - 8 : Math.max(4, Math.min(rect.left, view.innerWidth - width - 4));
    const top = Math.max(4, Math.min(rect.top - height / 2, view.innerHeight - height - 4));
    return { left: `${left / zoom}px`, top: `${top / zoom}px` };
  };
  const [style, setStyle] = createSignal<Record<string, string>>({});

  onMount(() => {
    setStyle(position());
    graph.focus();
    props.register(() => graph.focus());
    const outside = (event: MouseEvent) => {
      if (!dialog.contains(event.target as Node) && !props.anchor?.contains(event.target as Node)) props.onClose();
    };
    dialog.ownerDocument.addEventListener("mousedown", outside);
    onCleanup(() => dialog.ownerDocument.removeEventListener("mousedown", outside));
  });

  const path = createMemo(() => {
    const list = points();
    const first = list[0];
    const last = list[list.length - 1];
    const line = list.map((p) => `${x(p.t)},${y(p.v)}`).join(" L ");
    return { line: `M ${line}`, before: first.t > 0 ? `M ${x(0)},${y(first.v)} L ${x(first.t)},${y(first.v)}` : "", after: last.t < STEPS ? `M ${x(last.t)},${y(last.v)} L ${x(STEPS)},${y(last.v)}` : "" };
  });
  const sel = () => points()[selected()];
  const timeText = (t: number) => `${Math.round(t * 100) / 100}/${STEPS}`;
  const title = () => (props.kind === "bend" ? m.bendEditorTitle() : m.whammyEditorTitle());

  return (
    <div
      ref={dialog}
      class="curve-editor"
      role="dialog"
      aria-label={title()}
      data-kind={props.kind}
      style={style()}
      onKeyDown={dialogKey}
    >
      <h2>{title()}</h2>
      <Show when={props.mixed}>
        <p class="curve-hint">{props.kind === "bend" ? m.curveEditorMixed() : m.curveEditorMixedWhammy()}</p>
      </Show>
      <div class="curve-presets" role="group" aria-label={m.curveEditorPresets()}>
        <For each={presets}>
          {(preset) => (
            <button type="button" data-preset={preset.id} onClick={() => applyPreset(preset.id)}>
              {preset.label()}
            </button>
          )}
        </For>
      </div>
      <label class="curve-row">
        <span>{m.curveEditorSize()}</span>
        <select data-field="curve-size" value={String(size())} onChange={(e) => changeSize(Number(e.currentTarget.value))}>
          <For each={range.sizes}>{(s) => <option value={String(s)}>{toneLabel(s).replace("−", "")}</option>}</For>
        </select>
      </label>
      <svg
        ref={graph}
        class="curve-graph"
        classList={{ dragging: dragging() !== null }}
        viewBox={`0 0 ${W} ${H}`}
        tabindex="0"
        role="application"
        aria-label={m.curveEditorGraph()}
        aria-describedby="curve-keys"
        onPointerDown={pointerDown}
        onPointerMove={pointerMove}
        onPointerUp={pointerUp}
        onPointerCancel={pointerUp}
        onDblClick={(event) => {
          const hit = (event.target as Element).closest<SVGElement>("[data-point]");
          if (hit) remove(Number(hit.dataset.point));
        }}
        onKeyDown={graphKey}
      >
        <rect class="curve-plot" x={LEFT} y={TOP} width={plotW} height={plotH} />
        <Index each={Array.from({ length: rows + 1 }, (_, k) => range.low + k * QUARTER)}>
          {(v) => (
            <>
              <line
                class="curve-grid"
                classList={{ major: v() % 100 === 0, zero: v() === 0 }}
                x1={LEFT}
                x2={W - RIGHT}
                y1={y(v())}
                y2={y(v())}
              />
              <Show when={(v() / QUARTER) % range.labelEvery === 0}>
                <text class="curve-label" x={LEFT - 4} y={y(v()) + 3.5} text-anchor="end">
                  {toneLabel(v())}
                </text>
              </Show>
            </>
          )}
        </Index>
        <Index each={Array.from({ length: STEPS + 1 }, (_, k) => k)}>
          {(t) => (
            <>
              <line class="curve-grid" classList={{ major: t() % 3 === 0 }} x1={x(t())} x2={x(t())} y1={TOP} y2={H - BOTTOM} />
              <Show when={t() % 3 === 0}>
                <text class="curve-label" x={x(t())} y={H - BOTTOM + 14} text-anchor="middle">
                  {t() === 0 ? "0" : t() === STEPS ? "1" : `${t() / 3}/4`}
                </text>
              </Show>
            </>
          )}
        </Index>
        <path class="curve-hold" d={path().before} />
        <path class="curve-hold" d={path().after} />
        <path class="curve-line" d={path().line} />
        <Index each={points()}>
          {(p, i) => (
            <g
              class="curve-point"
              classList={{ selected: i === selected() }}
              data-point={i}
              role="img"
              aria-label={m.curveEditorPointLabel({ n: i + 1, time: timeText(p().t), pitch: toneLabel(p().v) })}
            >
              <circle cx={x(p().t)} cy={y(p().v)} r="12" class="curve-hit" />
              <circle cx={x(p().t)} cy={y(p().v)} r={i === selected() ? 6 : 5} class="curve-dot" />
            </g>
          )}
        </Index>
      </svg>
      <p id="curve-keys" class="curve-hint">
        {m.curveEditorHelp()}
      </p>
      <Show when={sel()}>
        {(p) => (
          <div class="curve-point-fields" role="group" aria-label={m.curveEditorPoint({ n: selected() + 1, count: points().length })}>
            <span class="curve-point-name">{m.curveEditorPoint({ n: selected() + 1, count: points().length })}</span>
            <label class="curve-row">
              <span>{m.curveEditorTime()}</span>
              <select
                data-field="curve-time"
                onChange={(e) => move(selected(), Number(e.currentTarget.value), p().v)}
              >
                <Show when={!Number.isInteger(p().t)}>
                  <option value={String(p().t)} selected>
                    {timeText(p().t)}
                  </option>
                </Show>
                <For each={Array.from({ length: STEPS + 1 }, (_, k) => k)}>
                  {(t) => {
                    const [lo, hi] = limits(points(), selected());
                    return (
                      <option value={String(t)} selected={t === p().t} disabled={t < lo || t > hi}>
                        {timeText(t)}
                      </option>
                    );
                  }}
                </For>
              </select>
            </label>
            <label class="curve-row">
              <span>{m.curveEditorPitch()}</span>
              <select data-field="curve-pitch" onChange={(e) => move(selected(), p().t, Number(e.currentTarget.value))}>
                <For each={Array.from({ length: rows + 1 }, (_, k) => range.high - k * QUARTER)}>
                  {(v) => (
                    <option value={String(v)} selected={v === snapValue(p().v, range)}>
                      {toneLabel(v)}
                    </option>
                  )}
                </For>
              </select>
            </label>
            <div class="curve-buttons">
              <button type="button" data-action="add-point" disabled={points().length >= MAX_POINTS} onClick={addNear}>
                {m.curveEditorAdd()}
              </button>
              <button type="button" data-action="remove-point" disabled={points().length <= 2} onClick={() => remove(selected())}>
                {m.curveEditorRemovePoint()}
              </button>
            </div>
          </div>
        )}
      </Show>
      <div class="curve-buttons curve-actions">
        <button type="button" data-action="clear" onClick={() => void props.onApply(null)}>
          {props.kind === "bend" ? m.bendEditorClear() : m.whammyEditorClear()}
        </button>
        <span class="curve-spacer" />
        <button type="button" data-action="cancel" onClick={() => props.onClose()}>
          {m.curveEditorCancel()}
        </button>
        <button type="button" class="primary" data-action="apply" onClick={() => void props.onApply(toCurve())}>
          {m.curveEditorApply()}
        </button>
      </div>
    </div>
  );
}
