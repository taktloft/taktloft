// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// What the panels and their sections register (M2 UI shell). A panel is a dockable window of
// the workspace (the mixer, the inspector, ...); the inspector and the edit palette are made
// of sections that other packages (the editor core, the virtual instruments) register
// without touching the shell.

import { createSignal, type JSX } from "solid-js";
import type { AppStore } from "../app/store";

/** The id of the score panel: always there, in the middle of the dock. */
export const SCORE_ID = "score";

export type DockEdge = "left" | "right" | "top" | "bottom";

export interface PanelHandle {
  readonly id: string;
  /** The window the panel is in now (the main window, or a pop-out). Use its document for
   *  popovers and getElementById. */
  window(): Window;
  visible(): boolean;
  /** Shows the panel if needed, then focuses its first focusable element. */
  focus(): void;
  close(): void;
  /** Another title on its tab, while it is open (the instrument panel says which view shows). */
  setTitle(title: string): void;
  /** Where the panel can put buttons of its own in the header, right of the tabs (a Solid
   *  signal; mount a Portal there), or null while the panel isn't the one in front. */
  header(): HTMLElement | null;
}

export interface PanelProps {
  app: AppStore;
  panel: PanelHandle;
}

export interface PanelDefinition {
  /** Stable: it is stored in saved layouts. Lower case, e.g. "mixer". */
  id: string;
  /** A message function (Paraglide), e.g. m.panelMixer. */
  title: () => string;
  /** A shorter name for the label under its button in the compact layout's bottom bar
   *  ("Tracks"); the title when there is none. */
  shortTitle?: () => string;
  defaultEdge: DockEdge;
  /** Panels that share an edge are tabbed in this order. */
  order: number;
  /** Width (left and right) or height (top and bottom) in CSS px at --ui-zoom 1. */
  defaultSize: number;
  minimumSize?: number;
  /** Shown in the default layout (true), or only from the View menu (false). */
  defaultVisible: boolean;
  /** The keymap command that shows and hides the panel ("panelMixer": F8 unless the user
   *  changed it; shortcuts.ts). */
  shortcut?: string;
  /** Its key works on the start page too (the settings). */
  global?: boolean;
  /** A button in the icon rail (default true; the settings have the gear instead). */
  rail?: boolean;
  /** Shown for the first time as a floating window over the dock (this size, in CSS px at
   *  --ui-zoom 1), not at `defaultEdge`; dragged or moved to an edge it docks there. */
  float?: { width: number; height: number };
  component: (props: PanelProps) => JSX.Element;
}

const EDGE_ORDER: DockEdge[] = ["left", "right", "bottom", "top"];
const definitions = new Map<string, PanelDefinition>();

export function registerPanel(def: PanelDefinition): void {
  if (definitions.has(def.id)) throw new Error(`panel "${def.id}" is registered twice`);
  definitions.set(def.id, def);
}

export function panelDefinition(id: string): PanelDefinition | undefined {
  return definitions.get(id);
}

/** Sorted by edge (left, right, bottom, top), then order. */
export function panelDefinitions(): readonly PanelDefinition[] {
  return [...definitions.values()].sort(
    (a, b) => EDGE_ORDER.indexOf(a.defaultEdge) - EDGE_ORDER.indexOf(b.defaultEdge) || a.order - b.order,
  );
}

export type SectionHost = "inspector";
/** The Edit panel's groups, one per tab (inspector.tsx): "note" | "bar" | "track" | "song".
 *  "selection" (the group before issue #99) shows in the Note tab. */
export interface SectionDefinition {
  id: string;
  host: SectionHost;
  group: string;
  order: number;
  title: () => string;
  /** Hidden while false (e.g. no track chosen). */
  when?: (app: AppStore) => boolean;
  component: (props: { app: AppStore }) => JSX.Element;
  /** Shown as it is, without a heading to fold it (the Note tab's tiles, the bar's fields). */
  plain?: boolean;
  /** Folded until opened (rare settings); the opened ones are remembered. */
  folded?: boolean;
  /** A short value beside the heading of a folded section ("off", "E5"). */
  summary?: (app: AppStore) => string;
  /** The current value where a strip shows the section as one line (#726); a component, so
   *  it can follow what it reads. Without it, `summary`. */
  value?: (props: { app: AppStore }) => JSX.Element;
  /** Replaces the section with the same id (the virtual instruments do this for
   *  "track.sound"); without it a second registration of an id is an error. */
  override?: boolean;
}

const [sectionList, setSectionList] = createSignal<SectionDefinition[]>([]);

export function registerSection(def: SectionDefinition): void {
  const exists = sectionList().some((s) => s.id === def.id);
  if (exists && !def.override) throw new Error(`section "${def.id}" is registered twice`);
  setSectionList((list) => [...list.filter((s) => s.id !== def.id), def]);
}

/** The sections of one host, by order; reactive. */
export function sections(host: SectionHost): () => SectionDefinition[] {
  return () => sectionList().filter((s) => s.host === host).sort((a, b) => a.order - b.order);
}
