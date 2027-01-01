// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { createSignal, createMemo, createEffect, on, onCleanup, onMount, For, Show } from "solid-js";
import { createStore } from "solid-js/store";
import type { AppStore } from "../app/store";
import { ProblemError } from "../bridge/api";
import { idText } from "../bridge/protocol";
import { problemText } from "../editor";
import { matchesKey } from "../keys";
import { isRecording, keysOf, shortcutLabel } from "../shortcuts";
import type { ScoreView } from "../view";
import { changeSong, editorApi } from "../editor-api";
import { changeOf, lanePoints, type UiPoint } from "./curvepoints";
import { drawn, type Gesture, type Scale, same, tidy } from "./curvedraw";
import { m } from "../i18n";
import { channelColor } from "../channelcolors";
import { dbText, panText } from "../tracks";
import { Timeline, valueAt, type Knot } from "./curve";
import { ValueEditor } from "./valueeditor";
import { volumeText, panValueText, parseVolume, parsePan } from "./valueparse";
import { dbToPos, posToDb } from "./fader";
import { controllerFor } from "./sound";
import type { AutomationData, LaneTarget } from "../bridge/automation";

type PluginLane = {
  track: number;
  insert: number | null;
  plugin: string;
  param: number;
  name: string;
  binary?: boolean;
  points: Knot[];
};
/** A place of a gesture: with its bar in the score and how far into it that is. */
type Placed = Knot & { bar: string; offset: number };
type Plugin = { track: number; id: number | null; key: string; label: string };
type Cell = { key: string; track: number; top: number; height: number };
/** The system a cell belongs to: its key is "system:track". */
const systemOf = (cell: Cell) => Number(cell.key.split(":")[0]);
type Params = [number, string, number, boolean][];
const switchLabel = (v: number) => (v >= 0.5 ? "1 · " + m.auOn() : "0 · " + m.auOff());
const key = (p: PluginLane) => "v:" + p.insert + ":" + p.param;
/** A plugin's points: their time is their ID. */
const named = (points: readonly Knot[]): UiPoint[] => points.map((p) => ({ ...p, id: String(p.time) }));
const clamp = (x: number) => Math.max(0, Math.min(1, x));

/** Shows or hides the curves over the score (the search runs it, too). */
export let toggleScoreAutomation = (): void => {};

export function createScoreAutomation(app: AppStore, view: ScoreView) {
  const [active, toggle] = createSignal(false),
    [tool, setTool] = createSignal("pen"),
    [cycles, setCycles] = createSignal(1);

  const [data, setData] = createSignal<AutomationData>();
  const [camera, update] = createSignal(0);
  const [selected, choose] = createStore<Record<number, string>>({});
  const [edit, dialog] = createSignal<number>();
  const [tip, hint] = createSignal("");
  const sounds = controllerFor(app);
  const timeline = createMemo(() => {
    const d = data();
    return d ? new Timeline(d.bars, d.signatures) : undefined;
  });
  const config = createMemo(() => JSON.parse(app.inserts.state().routing || '{"buses":[],"sends":[]}'));
  const assignments = createMemo<PluginLane[]>(() => config().parameters ?? []);
  const outputs = createMemo(
    () => (config().buses ?? []) as { id: number; name: string; port?: { track: number; pair: number } }[],
  );
  const drumsFor = (i: number) =>
    outputs().filter((b) => b.port?.track === i && b.port.pair >= 128 && !sounds.state().tracks[i]?.plugin);
  const effects = (track: number, prefix = "") =>
    app.inserts
      .of(track)
      .flatMap((p, j) =>
        p.format === "VST3" && !p.crashed
          ? [{ track, id: p.id, key: p.name, label: prefix + (j + 1) + " · " + p.name }]
          : [],
      );
  const groups = (i: number): Plugin[] => {
    const inst = sounds.state().tracks[i]?.plugin;
    return [
      ...(inst?.format === "VST3" ? [{ track: i, id: null, key: inst.key, label: inst.name }] : []),
      ...effects(i),
      ...drumsFor(i).flatMap((b) => effects(b.id, b.name + " · ")),
    ];
  };
  const available = (i: number) =>
    assignments().filter((p) => groups(i).some((g) => g.track === p.track && g.id === p.insert && g.key === p.plugin));
  const isPan = (i: number) => selected[i]?.startsWith("dp:");
  const plugin = (i: number): PluginLane | undefined => {
    if (!isPan(i)) return available(i).find((p) => key(p) === selected[i]);
    const track = Number(selected[i]?.slice(3));
    return (
      assignments().find((p) => p.track === track && p.plugin === "builtin:pan") ?? {
        track,
        insert: null,
        name: "Pan",
        plugin: "builtin:pan",
        param: 0,
        points: [],
      }
    );
  };
  const target = (i: number) =>
    selected[i]?.startsWith("v:") && !plugin(i) ? "trackVolume" : (selected[i] ?? "trackVolume");
  let serial = 0;
  async function reload() {
    const n = ++serial;
    try {
      const d = await app.transport.automation();
      if (n === serial) {
        setData(d);
        requested = "";
        refreshGrid();
      }
    } catch (e) {
      app.actions.showMessage(String(e));
    }
  }
  function modify(f: (list: PluginLane[]) => void) {
    return app.inserts.editRouting<{ parameters?: PluginLane[] }>((r) => f((r.parameters ??= [])));
  }
  /** Its own key (Shift+A unless changed), also from a list in its toolbar. */
  const shown = (e: KeyboardEvent) => keysOf("scoreAutomation").some((spec) => matchesKey(e, spec));
  function hotkey(e: KeyboardEvent) {
    if (
      e.isComposing ||
      isRecording() ||
      document.querySelector("dialog[open]") ||
      (e.target as Element)?.closest?.("textarea,input:not([type=range]),[contenteditable=true]")
    )
      return;
    const plain = !e.altKey && !e.ctrlKey && !e.metaKey && !e.shiftKey;
    if (!shown(e) && !(e.key === "Escape" && plain && active())) return;
    e.stopImmediatePropagation();
    e.preventDefault();
    if (!e.repeat) toggleScoreAutomation();
  }
  toggleScoreAutomation = () => {
    toggle((v) => !v);
    app.actions.focusScore();
  };
  window.addEventListener("keydown", hotkey, true);
  const [anchors, setAnchors] = createSignal(new Map<number, [number, number][]>());
  const [resolution, setResolution] = createSignal("auto"),
    [snapping, setSnap] = createSignal(true);
  const [play, playhead] = createSignal<{ x: number; bar: number }>();
  let requested = "",
    lastCamera = "",
    request = 0;
  function refreshGrid() {
    if (!active()) return;
    const [first, last] = view.visibleColumns();
    if (last < first) return;
    const k = [
      view.generation,
      view.isPage,
      first,
      last,
      ...Array.from({ length: last - first + 1 }, (_, j) => view.columns.get(j + first)?.width ?? 0),
    ].join();
    const v = [
      k,
      view.x,
      view.scale,
      view.canvas.clientWidth,
      view.canvas.clientHeight,
      view.offsets[first],
      view.offsets[last + 1],
    ].join();
    if (lastCamera !== v) {
      lastCamera = v;
      update((n) => n + 1);
    }
    if (view.playhead === null) playhead(undefined);
    else
      playhead({
        bar: view.playheadBar,
        x: ((view.isPage ? view.columnX(0) : 0) + view.playhead - view.x) * view.scale,
      });
    if (k === requested) return;
    requested = k;
    const rev = ++request;
    void app.transport
      .automationGrid(first, last + 1)
      .then((rows) => {
        if (rev === request) setAnchors(new Map(rows.map((row, j) => [j + first, row])));
      })
      .catch(() => {
        requested = "";
      });
  }
  const cameraOff = view.onCamera(refreshGrid);
  const divisions = [1, 2, 4, 8, 16, 32, 64];
  const autoDiv = createMemo(() => {
    camera();
    const [a, b] = view.visibleColumns(),
      tl = timeline();
    if (!tl || b < a) return 16;
    const sizes: number[] = [];
    for (let i = a; i <= b; i++) {
      const w = view.columns.get(i)?.width;
      const length = tl.lengths[i];
      if (w && length) sizes.push((w * view.scale) / length);
    }
    const w = sizes.sort((a, b) => a - b)[Math.floor(sizes.length / 2)] ?? 220;
    return [...divisions].reverse().find((d) => w / d >= 14) ?? 1;
  });
  const div = () => (resolution() === "auto" ? autoDiv() : Number(resolution()));
  const focusBar = createMemo(() => {
    const s = app.state.playback.status;
    return s.state === "playing" ? s.bar : undefined;
  });
  const line = (t: number, u: number, v: number) => clamp((t - u) / Math.max(1e-8, v - u));
  function mapping(system: number) {
    camera();
    const tl = timeline();
    if (!tl?.bars) return;
    const sys = view.isPage ? view.systems[system] : undefined;
    const start = sys?.first ?? 0,
      end = Math.min(sys?.end ?? tl.bars, tl.bars);
    if (start >= end) return;
    const scale = view.scale,
      offset = view.x,
      known = anchors();
    const col = (b: number) =>
      ((sys && b === end ? view.columnX(start) - sys.startWidth + sys.width : view.columnX(b)) - offset) * scale;
    const x = (t: number) => {
      const p = tl.place(t),
        b = Math.max(start, Math.min(end - 1, p.bar));
      const pts = known.get(b),
        u = t - (tl.starts[b] ?? 0);
      if (!pts?.length) return col(b) + (col(b + 1) - col(b)) * clamp(u / (tl.lengths[b] ?? 1));
      const j = pts.findIndex(([at]) => at >= u);
      const [t1, x1] = pts[j < 0 ? pts.length - 1 : j] ?? [0, 0],
        [t0, x0] = pts[Math.max(0, j - 1)] ?? [0, 0];
      return col(b) + scale * (j <= 0 ? x1 : x0 + (x1 - x0) * line(u, t0, t1));
    };
    const time = (px: number) => {
      let a = start,
        b = end;
      while (b - a > 1) {
        const mid = (a + b) >> 1;
        if (col(mid) <= px) a = mid;
        else b = mid;
      }
      const pts = known.get(a),
        u = (px - col(a)) / scale;
      if (!pts?.length) return tl.timeAt(a + line(px, col(a), col(a + 1)));
      const j = pts.findIndex(([, at]) => at >= u);
      const [t1, x1] = pts[j < 0 ? pts.length - 1 : j] ?? [0, 0],
        [t0, x0] = pts[Math.max(0, j - 1)] ?? [0, 0];
      return (tl.starts[a] ?? 0) + (j <= 0 ? t1 : t0 + (t1 - t0) * line(u, x0, x1));
    };
    const [first, last] = view.visibleColumns();
    const ticks: { px: number; kind: string; label: string; bar: number }[] = [];
    let lastText = -100;
    for (let b = Math.max(first, start); b <= Math.min(last, end - 1); b++) {
      const length = tl.lengths[b] ?? 0,
        beat = tl.beats[b] ?? 1,
        from = tl.starts[b] ?? 0,
        d = div();
      const parts = new Set<number>([0]);
      for (let j = 1; j / d < length - 1e-8; j++) parts.add(j / d);
      for (let j = 1; j * beat < length - 1e-8; j++) parts.add(j * beat);
      for (const dt of [...parts].sort((a, b) => a - b)) {
        const px = x(from + dt),
          beatNo = dt / beat,
          major = Math.abs(beatNo - Math.round(beatNo)) < 1e-6;
        const kind = !dt ? "bar" : major ? "beat" : "step";
        const label = !dt
          ? String(b + 1)
          : major && px - lastText > 38 && col(b + 1) - px > 24
            ? b + 1 + "." + Math.round(beatNo + 1)
            : "";
        if (label) lastText = px;
        ticks.push({ px, kind, label, bar: b });
      }
    }
    return {
      tl,
      x,
      time,
      left: Math.max(0, col(start)),
      right: Math.min(view.canvas.clientWidth, col(end)),
      min: tl.timeAt(start),
      max: tl.timeAt(end),
      ticks,
      start,
      end,
    };
  }
  function wheel(e: WheelEvent) {
    e.preventDefault();
    e.stopPropagation();
    if (e.ctrlKey) view.canvas.dispatchEvent(new WheelEvent("wheel", e));
    else {
      const delta = ((e.deltaY || e.deltaX) * (e.deltaMode === 1 ? 16 : 1)) / view.scale;
      view.scrollBy(e.shiftKey ? delta : e.deltaX / view.scale, e.shiftKey ? 0 : delta);
      view.userScrolled();
    }
  }
  function Ruler(props: { system: number; top: number }) {
    const geo = createMemo(() => mapping(props.system));
    return (
      <svg class="score-ruler" style={{ top: props.top + "px" }} onWheel={wheel}>
        <For each={geo()?.ticks}>
          {(t) => (
            <g class={t.kind} classList={{ current: t.bar === focusBar() }}>
              <line x1={t.px} x2={t.px} y1={t.kind === "bar" ? 0 : t.kind === "beat" ? 10 : 17} y2="23" />
              <Show when={t.label}>
                <text x={t.px + 4} y="14">
                  {t.label}
                </text>
              </Show>
            </g>
          )}
        </For>
        <Show when={play() && view.systemOf(play()!.bar) === props.system}>
          <path fill="#ffb872" d={`M${play()!.x - 5} 0h10v9l-5 5-5-5Z`} />
        </Show>
      </svg>
    );
  }
  onMount(() => {
    const off = editorApi().onChange(() => {
      if (active()) void reload();
    });
    onCleanup(off);
  });
  onCleanup(() => {
    cameraOff();
    window.removeEventListener("keydown", hotkey, true);
  });
  createEffect(
    on(
      () => [active(), app.state.song.fileName, app.state.song.title, app.state.song.tracks.length],
      () => {
        document.body.classList.toggle("score-automation", active());
        if (active()) {
          requested = "";
          lastCamera = "";
          refreshGrid();
          void reload();
          void sounds.refresh();
          void app.inserts.refresh();
        }
        requestAnimationFrame(() => view.resize());
      },
    ),
  );
  const tools = (): Array<[id: string, name: string]> => [
    ["pen", m.auPen()],
    ["linear", m.auLine()],
    ["step", m.auStep()],
    ["sCurve", m.auSCurve()],
    ["exponential", "Exp"],
    ["log", "Log"],
    ["sin", m.auSine()],
    ["saw", m.auSaw()],
    ["triangle", m.auTriangle()],
    ["square", m.auSquare()],
    ["erase", m.auErase()],
  ];
  const switchTools = ["pen", "step", "square", "erase"];
  const modeFor = (binary: boolean) => (binary && !switchTools.includes(tool()) ? "pen" : tool());
  function Toolbar() {
    const binary = () => {
      const i = app.state.selection.track;
      return i != null && !!plugin(i)?.binary;
    };
    const mode = () => modeFor(binary());
    return (
      <div class="score-tools">
        <b>A</b>
        <select aria-label={m.auTools()} value={mode()} onChange={(e) => setTool(e.currentTarget.value)}>
          <For each={tools().filter(([id]) => !binary() || switchTools.includes(id))}>
            {(t) => (
              <option value={t[0]} selected={t[0] === mode()}>
                {t[1]}
              </option>
            )}
          </For>
        </select>
        <button aria-pressed={snapping()} title={m.auSnap()} onClick={() => setSnap((v) => !v)}>
          Snap
        </button>
        <select
          aria-label={m.auResolution()}
          class="au-resolution"
          onChange={(e) => setResolution(e.currentTarget.value)}
        >
          <option value="auto" selected={resolution() === "auto"}>
            {m.auAuto()} (1/{autoDiv()})
          </option>
          <optgroup label={m.auStraight()}>
            <For each={divisions}>
              {(d) => (
                <option value={d} selected={resolution() === String(d)}>
                  1/{d}
                </option>
              )}
            </For>
          </optgroup>
          <optgroup label={m.auTriplet()}>
            <For each={divisions.slice(1)}>
              {(d) => (
                <option value={1.5 * d} selected={resolution() === String(1.5 * d)}>
                  1/{d}t
                </option>
              )}
            </For>
          </optgroup>
        </select>
        <Show when={["sin", "saw", "triangle", "square"].includes(mode())}>
          <label>
            {m.auCycles()}{" "}
            <input
              type="number"
              min="1"
              max="16"
              value={cycles()}
              onChange={(e) => setCycles(Math.min(16, Math.max(1, Math.round(+e.currentTarget.value))))}
            />
          </label>
        </Show>
        <output>{tip()}</output>
        <button onClick={() => toggle(false)}>{[m.auDone(), shortcutLabel("scoreAutomation")].filter(Boolean).join(" · ")}</button>
      </div>
    );
  }
  function Selector(props: { track: number }) {
    const i = () => props.track;
    const drums = createMemo(() => drumsFor(i()));
    return (
      <select
        class="score-lane-select"
        aria-label={m.panelAutomation()}
        onChange={(e) => {
          app.actions.selectTrack(i());
          const v = e.currentTarget.value;
          if (v === "add") {
            dialog(i());
            e.currentTarget.value = target(i());
          } else choose(i(), v);
        }}
      >
        <optgroup label={m.auChannel()}>
          <option selected={target(i()) === "trackVolume"} value="trackVolume">
            {m.mixFader()}
          </option>
          <option selected={target(i()) === "trackPan"} value="trackPan">
            {m.mixPan()}
          </option>
        </optgroup>
        <Show when={drums().length && !sounds.state().tracks[i()]?.plugin}>
          <optgroup label="Drums">
            <For each={drums()}>
              {(b) => (
                <>
                  <option
                    selected={target(i()) === "drumVolume" + (b.port!.pair - 128)}
                    value={"drumVolume" + (b.port!.pair - 128)}
                  >
                    {b.name} · dB
                  </option>
                  <option value={"dp:" + b.id} selected={target(i()) === "dp:" + b.id}>
                    {b.name} · Pan
                  </option>
                </>
              )}
            </For>
          </optgroup>
        </Show>
        <For each={groups(i())}>
          {(g) => (
            <Show when={available(i()).some((p) => p.insert === g.id)}>
              <optgroup label={g.label}>
                <For each={available(i()).filter((p) => p.insert === g.id)}>
                  {(p) => (
                    <option selected={target(i()) === key(p)} value={key(p)}>
                      {p.name}
                    </option>
                  )}
                </For>
              </optgroup>
            </Show>
          )}
        </For>
        <option value="add">{m.auAddNew()}</option>
      </select>
    );
  }
  function Picker(props: { track: number }) {
    const i = props.track;
    const [right, pick] = createSignal<PluginLane>(),
      [left, select] = createSignal<PluginLane>(),
      [filter, search] = createSignal("");
    const plugins = groups(i);
    function Group(g: Plugin) {
      const [params, load] = createSignal<Params>(),
        [pending, wait] = createSignal(false);
      async function fetchParams(el: HTMLDetailsElement) {
        if (!el.open || params() || pending()) return;
        wait(true);
        try {
          load(await app.transport.pluginParameters(g.track, g.id ?? 0));
        } catch (e) {
          app.actions.showMessage(String(e));
        } finally {
          wait(false);
        }
      }
      return (
        <details onToggle={(e) => void fetchParams(e.currentTarget)}>
          <summary>{g.label}</summary>
          <Show when={pending()}>…</Show>
          <For each={params()?.filter((p) => p[1].toLowerCase().includes(filter().toLowerCase()))}>
            {(p) => (
              <button
                disabled={available(i).some((l) => l.insert === g.id && l.param === p[0])}
                aria-pressed={right()?.insert === g.id && right()?.param === p[0]}
                onClick={() =>
                  pick({
                    track: g.track,
                    insert: g.id,
                    plugin: g.key,
                    param: p[0],
                    name: p[1],
                    binary: p[3],
                    points: [],
                  })
                }
              >
                {p[1]} <small>{p[3] ? switchLabel(p[2]) : (p[2] * 100).toFixed(1) + "%"}</small>
              </button>
            )}
          </For>
          <Show when={params()?.length === 0}>{m.auEmpty()}</Show>
        </details>
      );
    }
    return (
      <dialog
        class="score-pick"
        ref={(el) => queueMicrotask(() => el.isConnected && el.showModal())}
        onCancel={() => dialog(undefined)}
      >
        <header>
          <b>
            {app.state.song.tracks[i]?.name} · {m.panelAutomation()}
          </b>
          <button onClick={() => dialog(undefined)}>{m.auDone()}</button>
        </header>
        <div>
          <section>
            <strong>{m.auAssigned()}</strong>
            <For each={available(i)}>
              {(p) => (
                <button aria-pressed={key(p) === (left() && key(left()!))} onClick={() => select(p)}>
                  {plugins.find((g) => g.id === p.insert)?.label}
                  <br />
                  {p.name}
                </button>
              )}
            </For>
          </section>
          <aside>
            <button
              disabled={!right()}
              onClick={() => {
                const p = right()!;
                pick(undefined);
                void modify((l) => {
                  if (!l.some((v) => v.track === p.track && key(v) === key(p))) l.push(p);
                }).then(() => choose(i, key(p)));
              }}
            >
              {m.auAdd()}
            </button>
            <button
              disabled={!left()}
              onClick={() => {
                const p = left()!;
                if (p.points.length && !confirm(m.auConfirm())) return;
                select(undefined);
                void modify((l) => {
                  const j = l.findIndex((v) => v.track === p.track && key(v) === key(p));
                  if (j >= 0) l.splice(j, 1);
                }).then(() => {
                  if (selected[i] === key(p)) choose(i, "trackVolume");
                });
              }}
            >
              {m.auRemove()}
            </button>
          </aside>
          <section>
            <input type="search" placeholder={m.auFilter()} onInput={(e) => search(e.currentTarget.value)} />
            <For each={plugins} fallback={m.auEmpty()}>
              {(g) => Group(g)}
            </For>
          </section>
        </div>
      </dialog>
    );
  }

  function Lane(props: { cell: Cell }) {
    const cell = props.cell,
      i = () => cell.track;
    const lane = () => data()?.lanes.find((l) => l.trackIndex === i() && l.target === target(i()));
    const base = createMemo<UiPoint[]>(() => {
      const p = plugin(i());
      return p ? named(p.points) : lanePoints(lane(), timeline()!);
    });
    const [draft, set] = createSignal<UiPoint[]>();
    const points = () => draft() ?? base();
    const [editing, openPoint] = createSignal<{ el: Element; point: UiPoint; value: number }>();
    const pan = () => isPan(i()) || target(i()) === "trackPan";
    const binary = () => !!plugin(i())?.binary;
    const percent = () => !!plugin(i()) && !isPan(i());
    const reference = () => (plugin(i()) ? 0.5 : 0);
    const displayed = (value: number) => (isPan(i()) ? 2 * value - 1 : value);
    const format = (v: number) =>
      binary()
        ? switchLabel(v)
        : pan()
          ? panValueText(displayed(v))
          : percent()
            ? String(+(v * 100).toFixed(3)) + " %"
            : volumeText(v);
    const parse = (s: string) => {
      if (pan()) {
        const v = parsePan(s);
        return isPan(i()) && v !== null ? (1 + v) / 2 : v;
      }
      if (!percent()) return parseVolume(s);
      const raw = s.trim().replace(/%$/, "").trim().replace(",", ".");
      const n = Number(raw);
      return raw !== "" && Number.isFinite(n) && n >= 0 && n <= 100 ? n / 100 : null;
    };
    function context(e: MouseEvent) {
      e.preventDefault();
      e.stopPropagation();
      const el = (e.target as Element).closest("circle[data-idx]");
      if (!el) return;
      app.actions.selectTrack(i());
      const idx = Number(el.getAttribute("data-idx"));
      const point = points()[idx];
      if (point) openPoint({ el, point, value: point.value });
    }
    const visibleTop = () => Math.max(0, cell.top);
    const visibleHeight = () => {
      camera();
      return Math.max(
        20,
        Math.min(cell.height, view.canvas.clientHeight - visibleTop(), cell.height + Math.min(0, cell.top)),
      );
    };
    const inset = () => (binary() ? Math.min(20, visibleHeight() * 0.24) : 6);
    const h = () => visibleHeight() - 2 * inset();
    /** Kept as it is for a gesture, whatever lane is chosen meanwhile. */
    const scale = createMemo<Scale>(() => {
      const percent = !!plugin(i()),
        steps = binary(),
        pan = target(i()) === "trackPan";
      return {
        pos: (v) => (percent ? v : pan ? (v + 1) / 2 : dbToPos(v)),
        from: (v) => (steps ? Math.round(v) : percent ? v : pan ? 2 * v - 1 : posToDb(v)),
      };
    });
    const pos = (v: number) => scale().pos(v);
    const from = (v: number) => scale().from(v);
    const y = (v: number) => inset() + (1 - pos(v)) * h();
    let svg!: SVGSVGElement;
    const geometry = createMemo(() => mapping(systemOf(cell)));
    const trace = createMemo(() => {
      const geo = geometry(),
        list = points(),
        first = list[0];
      if (!geo || !first) return "";
      if (binary()) {
        // Draw vertical edges at the actual point, even when two transitions
        // are closer than the normal two-pixel sampling interval.
        let level = first.value;
        const path: string[] = [];
        for (const pt of list) {
          if (pt.time < geo.min || geo.x(pt.time) <= geo.left) {
            level = pt.value;
            continue;
          }
          if (pt.time > geo.max || geo.x(pt.time) > geo.right) break;
          if (!path.length) path.push("M" + geo.left + "," + y(level));
          path.push("H" + geo.x(pt.time) + "V" + y(pt.value));
        }
        if (!path.length) path.push("M" + geo.left + "," + y(level));
        return path.join("") + "H" + geo.right;
      }
      const path: string[] = [];
      let k = 0;
      for (let pixel = geo.left; pixel <= geo.right; pixel += 2) {
        const t = geo.time(pixel);
        while ((list[k + 1]?.time ?? Infinity) <= t) k++;
        const v = valueAt(list.slice(k, k + 2), t)!;
        path.push((path.length ? "L" : "M") + pixel + "," + y(v).toFixed(2));
      }
      return path.join("");
    });
    /** Counts the edits: one that is written takes only its own preview away. */
    let edits = 0;
    /** Changes the curve: `plan` works its points out from those it has when it is written; null:
     * nothing to do. `at` says when a place of the gesture is in the song; null: its bar is gone. */
    async function save(plan: (points: UiPoint[], at: (place: Placed) => Knot | null) => UiPoint[] | null) {
      const g = geometry(),
        p = plugin(i()),
        d = data(),
        mine = ++edits;
      if (!g || !d) return;
      try {
        if (p) {
          await modify((list) => {
            const dest = list.find((v) => v.track === p.track && key(v) === key(p));
            const next = plan(named(dest?.points ?? []), (place) => place);
            if (!next) return;
            const points = tidy(next).map(({ time, value, shape }) => ({ time, value, shape }));
            if (dest) dest.points = points;
            else if (p.plugin === "builtin:pan") list.push({ ...p, points });
          });
        } else {
          const row = { kind: "lane", target: target(i()) as LaneTarget, trackId: d.tracks[i()] ?? null } as const;
          await changeSong(editorApi(), () => app.transport.automation(), (song) =>
            changeOf(song, row, (points, tl) => {
              const next = plan(points, (place) => {
                const start = tl.starts[song.barIds.findIndex((id) => id === place.bar)];
                return start === undefined ? null : { ...place, time: start + place.offset };
              });
              return next && tidy(next);
            }),
          );
          await reload();
        }
      } catch (e) {
        app.actions.showMessage(e instanceof ProblemError ? problemText(e.problem, e.detail) : String(e));
      } finally {
        if (mine === edits) set(undefined);
      }
    }
    let gesture: (Gesture & { start: Placed; end: Placed }) | undefined,
      original: UiPoint[] = [];
    function sample(e: PointerEvent): Placed {
      const rect = svg.getBoundingClientRect(),
        g = geometry()!;
      const unit = clamp(1 - (((e.clientY - rect.top) * visibleHeight()) / rect.height - inset()) / h());
      const v = !e.altKey && !percent() && Math.abs(unit - pos(reference())) * h() <= 3 ? reference() : from(unit);
      const raw = g.time(((e.clientX - rect.left) * svg.clientWidth) / rect.width);
      const place = g.tl.place(raw);
      const snapped =
        snapping() && !e.altKey
          ? (g.tl.starts[place.bar] ?? 0) +
            Math.min(g.tl.lengths[place.bar] ?? 0, Math.round(place.offset * div()) / div())
          : raw;
      const time = Math.max(g.min, Math.min(g.max, snapped));
      const p = g.tl.place(time);
      hint(
        m.auBar() +
          " " +
          (p.bar + 1) +
          "." +
          (1 + Math.floor(p.offset / (g.tl.beats[p.bar] ?? 1))) +
          " · " +
          (binary()
            ? switchLabel(v)
            : isPan(i())
              ? panText(v * 2 - 1)
              : plugin(i())
                ? (100 * v).toFixed(1) + " %"
                : target(i()) === "trackPan"
                  ? panText(v)
                  : dbText(v)),
      );
      // The score's own bars: after an undo it has redrawn before the automation is read again.
      const bar = view.system?.masterBars[p.bar];
      return { time, value: v, shape: binary() ? "step" : "linear", bar: bar ? idText(bar) : "", offset: p.offset };
    }
    function draw(e: PointerEvent) {
      if (!geometry()) return;
      const end = sample(e);
      if (!gesture) return;
      gesture = { ...gesture, end };
      set(drawn(original, gesture, scale()) ?? original);
    }
    function down(e: PointerEvent) {
      if (!geometry() || e.button !== 0) return;
      e.preventDefault();
      app.actions.selectTrack(i());
      svg.setPointerCapture(e.pointerId);
      original = points();
      const hit = original[Number((e.target as SVGElement).dataset.idx ?? -1)];
      if (hit && tool() === "erase") {
        void save((now) => now.filter((p) => p !== same(now, hit)));
        return;
      }
      const mode = modeFor(binary());
      const start = sample(e);
      edits++;
      gesture = { mode, binary: binary(), cycles: cycles(), point: mode === "pen" ? hit : undefined, start, end: start };
      draw(e);
    }
    function up() {
      const g = gesture;
      if (!g) return;
      gesture = undefined;
      const by = scale();
      void save((now, at) => {
        const [start, end] = [at(g.start), at(g.end)];
        return start && end && drawn(now, { ...g, start, end }, by);
      });
    }
    const visible = createMemo(() => {
      const g = geometry();
      return g
        ? points().flatMap((pt, j) => {
            const x = g.x(pt.time);
            return pt.time >= g.min && pt.time <= g.max && x >= g.left - 5 && x <= g.right + 5
              ? [{ x, y: y(pt.value), j }]
              : [];
          })
        : [];
    });
    return (
      <>
        <svg
          ref={svg}
          class="score-curve"
          style={{ top: visibleTop() + "px", height: visibleHeight() + "px", color: channelColor(app, i()) }}
          onPointerDown={down}
          onPointerMove={draw}
          onPointerUp={up}
          onPointerCancel={() => {
            gesture = undefined;
            set(undefined);
          }}
          onContextMenu={context}
          onWheel={wheel}
        >
          <For each={geometry()?.ticks}>
            {(t) => <line class={"au-grid " + t.kind} x1={t.px} x2={t.px} y1={0} y2="100%" />}
          </For>
          <Show when={play() && (!view.isPage || view.systemOf(play()!.bar) === systemOf(cell))}>
            <line class="au-now" x1={play()!.x} x2={play()!.x} y1="0" y2="100%" />
          </Show>
          <Show
            when={!binary()}
            fallback={
              <g class="au-switch">
                <line x1="0" x2="100%" y1={y(1)} y2={y(1)} />
                <line x1="0" x2="100%" y1={y(0)} y2={y(0)} />
              </g>
            }
          >
            <line class="au-zero" x1="0" x2="100%" y1={y(reference())} y2={y(reference())} />
          </Show>
          <g class="au-scale">
            <text x="6" y="13">
              {binary() ? switchLabel(1) : pan() ? "100 R" : percent() ? "100 %" : "+10 dB"}
            </text>
            <Show when={!binary()}>
              <text x="6" y={y(reference()) + 3.5}>
                {pan() ? "0" : percent() ? "50 %" : "0 dB"}
              </text>
            </Show>
            <text x="6" y={visibleHeight() - (binary() ? 5 : 7)}>
              {binary() ? switchLabel(0) : pan() ? "100 L" : percent() ? "0 %" : "−∞"}
            </text>
          </g>
          <path d={trace()} stroke="currentColor" stroke-width="2" fill="none" />
          <For each={visible()}>
            {(p) => (
              <circle data-idx={p.j} cx={p.x} cy={p.y} r="4" fill="var(--bg1)" stroke="currentColor" stroke-width="2">
                <title>{format(points()[p.j]?.value ?? 0)}</title>
              </circle>
            )}
          </For>
        </svg>
        <Show when={editing()} keyed>
          {(point) => (
            <ValueEditor
              anchor={point.el}
              binary={binary() ? { value: point.value, off: switchLabel(0), on: switchLabel(1) } : undefined}
              title={
                (pan() ? m.mixPan() : (plugin(i())?.name ?? m.mixFader())) + " · " + (app.state.song.tracks[i()]?.name ?? "")
              }
              text={format(point.value)}
              hint={pan() ? m.overviewEditPanHint() : percent() ? m.auPercent() : m.overviewEditVolumeHint()}
              parse={parse}
              onCommit={(value) => void save((now) => now.map((p) => (p === same(now, point.point) ? { ...p, value } : p)))}
              onClose={(keyed) => {
                openPoint(undefined);
                if (keyed) app.actions.focusScore();
              }}
            />
          )}
        </Show>
      </>
    );
  }
  function Overlay(props: { cells: Cell[] }) {
    return (
      <Show when={active()}>
        <Toolbar />
        <div class="au-ruler-host">
          <Ruler system={props.cells[0] ? systemOf(props.cells[0]) : 0} top={0} />
        </div>
        <div class="track-lines score-lanes">
          <For
            each={props.cells.filter((cell, j) => {
              const above = props.cells[j - 1];
              return !!above && systemOf(cell) !== systemOf(above);
            })}
          >
            {(cell) => <Ruler system={systemOf(cell)} top={cell.top - 23} />}
          </For>
          <For each={props.cells}>{(cell) => <Lane cell={cell} />}</For>
        </div>
        <Show when={edit() !== undefined}>
          <Picker track={edit()!} />
        </Show>
      </Show>
    );
  }
  return { Selector, Overlay, active };
}
