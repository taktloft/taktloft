// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The inspector: a panel on the right made of sections that other packages register
// (registry.ts): the song, the chosen track, and (once the editor core reports one) the
// selection. Each section is a `<details>`, so it works with the keyboard and screen readers;
// which are open is remembered.

import "./inspector.css";
import { createComponent, createSignal, For, type JSX, Show } from "solid-js";
import type { AppStore } from "../app/store";
import { m } from "../i18n";
import { type PanelDefinition, type PanelProps, type SectionDefinition, sections } from "../shell/registry";
import { registerBuiltinSections } from "./sections";

const STORAGE_KEY = "inspectorSections";

function loadOpen(): Record<string, boolean> {
  try {
    return JSON.parse(localStorage.getItem(STORAGE_KEY) ?? "{}") as Record<string, boolean>;
  } catch {
    return {};
  }
}

const [open, setOpen] = createSignal<Record<string, boolean>>(loadOpen());

function setSectionOpen(id: string, value: boolean): void {
  const next = { ...open(), [id]: value };
  setOpen(next);
  try {
    localStorage.setItem(STORAGE_KEY, JSON.stringify(next));
  } catch {
    // Only a preference.
  }
}

function Section(props: { app: AppStore; def: SectionDefinition }): JSX.Element {
  return (
    <details
      class="inspector-section"
      data-section={props.def.id}
      open={open()[props.def.id] ?? true}
      onToggle={(event) => setSectionOpen(props.def.id, event.currentTarget.open)}
    >
      <summary>{props.def.title()}</summary>
      <div class="section-body">{createComponent(props.def.component, { app: props.app })}</div>
    </details>
  );
}

function InspectorPanel(props: PanelProps) {
  const app = props.app;
  const all = sections("inspector");
  const visible = (group: string) => all().filter((s) => s.group === group && (s.when?.(app) ?? true));
  const track = () => app.state.selection.track ?? 0;
  const trackName = () => app.state.song.tracks[track()]?.name || m.trackUnnamed({ number: track() + 1 });
  const groups = (): Array<{ id: string; title: string }> => [
    { id: "song", title: m.inspectorSong() },
    { id: "track", title: m.inspectorTrack({ name: trackName() }) },
    ...(app.state.inspector !== null ? [{ id: "selection", title: m.inspectorSelection() }] : []),
  ];
  return (
    <div class="inspector" onKeyDown={(event) => {
      if (event.key === "Escape" && !(event.target as Element).matches("input, select, textarea")) {
        event.preventDefault();
        app.actions.focusScore();
      }
    }}>
      <For each={groups()}>
        {(group) => (
          <Show when={visible(group.id).length > 0}>
            <section class="inspector-group" data-group={group.id} aria-label={group.title}>
              <h2>{group.title}</h2>
              <For each={visible(group.id)}>{(def) => <Section app={app} def={def} />}</For>
            </section>
          </Show>
        )}
      </For>
    </div>
  );
}

registerBuiltinSections();

export const inspectorPanel: PanelDefinition = {
  id: "inspector",
  title: () => m.panelInspector(),
  defaultEdge: "right",
  order: 10,
  defaultSize: 300,
  minimumSize: 220,
  defaultVisible: true,
  shortcut: "panelInspector",
  component: InspectorPanel,
};
