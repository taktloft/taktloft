// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { For, Show, onMount } from "solid-js";
import { controllerFor } from "../widgets/sound";
import { m } from "../i18n";
import type { Ctx } from "./context";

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
              {v === "kit" ? m.soundOptKit() : m.soundOptSoundFont()}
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
            {m.insertEditorShort()}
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
