// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { createSignal, For, Show, onMount } from "solid-js";
import { controllerFor } from "../widgets/sound";
import { m } from "../i18n";
import type { Ctx } from "./context";

interface Groove {
  track: number;
  grid: number;
  quantize: number;
  swing: number;
  unit: number;
  random: number;
  nudge: number;
  human: number;
}
export function DrumInstrument(props: { ctx: Ctx }) {
  const c = props.ctx;
  const ctl = controllerFor(c.props.app);
  const index = () => c.shown() ?? -1;
  const track = () => ctl.state().tracks[index()];
  const plugin = () => track()?.plugin;
  onMount(() => {
    void ctl.refresh();
  });
  return (
    <Show when={index() >= 0}>
      <select
        class="drum-instrument"
        aria-label={m.gridInstrument()}
        title={plugin()?.name ?? m.gridInstrument()}
        disabled={!!ctl.loading()}
        onChange={(e) => {
          const key = e.currentTarget.value;
          const instrument = ctl.state().instruments.find((i) => i.key === key);
          if (instrument) void ctl.set(index(), "plugin", instrument);
          else if (key === "kit" || key === "soundfont") void ctl.set(index(), key);
          else if (key === "scan") {
            e.currentTarget.value = plugin()?.key ?? track()?.plays ?? "";
            void ctl.rescan();
          }
        }}
      >
        <For each={track()?.options.filter((v) => v === "kit" || v === "soundfont")}>
          {(v) => (
            <option value={v} selected={track()?.plays === v}>
              {v === "kit" ? "Taktloft Kit" : "SoundFont"}
            </option>
          )}
        </For>
        <optgroup label="VST3 / CLAP">
          <For each={[...ctl.state().instruments].sort((a, b) => Number(b.drum) - Number(a.drum))}>
            {(i) => (
              <option value={i.key} selected={plugin()?.key === i.key}>
                {i.name} · {i.format}
              </option>
            )}
          </For>
        </optgroup>
        <option value="scan">{ctl.state().scanning ? m.insertScanning() : m.insertRescan()}</option>
      </select>
      <Show when={plugin()}>
        {(p) => (
          <button
            type="button"
            class="grid-control"
            disabled={!p().editor}
            aria-pressed={p().editorOpen}
            title={p().name}
            onClick={() => void ctl.editor(index(), !p().editorOpen)}
          >
            Edit
          </button>
        )}
      </Show>
      <Show when={ctl.problem()}>
        {(msg) => (
          <span class="drumgrid-warning" role="alert">
            {msg()}
          </span>
        )}
      </Show>
    </Show>
  );
}

export function Timing(props: { ctx: Ctx }) {
  const c = props.ctx,
    app = c.props.app;
  const [open, toggle] = createSignal(false);
  const track = () => c.shown() ?? -1;
  const defaults = (): Groove => ({
    track: track(),
    grid: Number(c.nominal()),
    quantize: 0,
    swing: 0,
    unit: 8,
    random: 0,
    nudge: 0,
    human: 0,
  });
  const config = () => JSON.parse(app.inserts.state().routing || '{"buses":[],"sends":[]}');
  const current = (): Groove =>
    (config().grooves as Groove[] | undefined)?.find((g) => g.track === track()) ?? defaults();
  let queue = Promise.resolve();
  function change(patch: Partial<Groove>) {
    const id = track();
    if (id < 0) return;
    const base = defaults();
    queue = queue.then(async () => {
      const next = config();
      const grooves: Groove[] = next.grooves ?? [];
      const g = { ...(grooves.find((x) => x.track === id) ?? base), ...patch };
      next.grooves = grooves.filter((x) => x.track !== id);
      if (g.quantize || g.swing || g.random || g.nudge || g.human) next.grooves.push(g);
      await app.inserts.change(0, { action: "route", routing: JSON.stringify(next) });
    });
  }
  const controls = [
    ["quantize", m.gridQuantize],
    ["swing", () => "Swing"],
    ["random", m.gridJitter],
    ["human", () => "Humanize"],
  ] as const;
  return (
    <Show when={track() >= 0}>
      <button
        type="button"
        class="grid-control"
        aria-pressed={current().human > 0}
        onClick={() => change({ human: current().human ? 0 : 45 })}
      >
        Humanize
      </button>
      <button
        type="button"
        class="grid-control"
        aria-expanded={open()}
        title={m.gridTimingHint()}
        onClick={() => toggle(!open())}
      >
        Timing {open() ? "▴" : "▾"}
      </button>
      <Show when={open()}>
        <div class="grid-timing" title={m.gridTimingHint()}>
          <For each={controls}>
            {([key, label]) => (
              <label>
                {label()} <output>{current()[key]}%</output>
                <input
                  type="range"
                  min="0"
                  max="100"
                  step="1"
                  value={current()[key]}
                  aria-label={label()}
                  onInput={(e) => {
                    e.currentTarget.previousElementSibling!.textContent = e.currentTarget.value + "%";
                  }}
                  onChange={(e) =>
                    change({
                      [key]: e.currentTarget.valueAsNumber,
                      ...(key === "quantize" ? { grid: Number(c.nominal()) } : {}),
                    })
                  }
                />
              </label>
            )}
          </For>
          <label>
            Swing
            <select value={current().unit} onChange={(e) => change({ unit: +e.currentTarget.value })}>
              <For each={[8, 16, 32]}>
                {(v) => (
                  <option value={v} selected={v === current().unit}>
                    1/{v}
                  </option>
                )}
              </For>
            </select>
          </label>
          <div class="grid-nudge">
            <button type="button" onClick={() => change({ nudge: Math.max(-100, current().nudge - 1) })}>
              ‹
            </button>
            <span>Nudge {current().nudge} ms</span>
            <button type="button" onClick={() => change({ nudge: Math.min(100, current().nudge + 1) })}>
              ›
            </button>
          </div>
          <button type="button" class="grid-control" onClick={() => change(defaults())}>
            {m.gridReset()}
          </button>
          <Show when={app.inserts.problem()}>{(msg) => <span role="alert">{msg()}</span>}</Show>
        </div>
      </Show>
    </Show>
  );
}
