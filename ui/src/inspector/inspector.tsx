// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The Edit panel (issue #99, M1; until then the inspector and the edit palette): four tabs,
// Note · Bar · Track · Song, each made of the sections other packages register for its group
// (registry.ts). The Note tab is the palette's tiles with what the selected notes have
// (note-tab.tsx); the Bar tab the bar's actions and fields; Track and Song the track's and the
// song's settings. Shift+F1…F4 switch tabs (Alt with a digit types a character on
// some keyboards, so it is never a shortcut here), F2 opens the Note tab. The tab follows the cursor:
// when the cursor's level changes (whole bars selected: Bar; a note or beats: Note), the panel
// shows that level's tab, and stays where you put it while the level stays the same.
// Sections that fold are `<details>`, so they work with the keyboard and screen readers;
// which are open is remembered. The panel's id stays "inspector" (saved layouts).
// The layout follows the panel's size (shape.ts, #726): one column at the side, columns when
// there is room, and in a strip the tabs on a rail, with tall sections as one line (line.tsx).

import "./inspector.css";
import "./shapes.css";
import { createComponent, createSignal, For, type JSX, onCleanup, onMount, Show } from "solid-js";
import type { AppStore } from "../app/store";
import { EDIT_TABS, type EditTab, cursorLevelShown, editTab as tab, levelShown, showEditTab } from "../app/edit-tab";
import { editorApi } from "../editor-api";
import { m } from "../i18n";
import { type PanelDefinition, type PanelProps, type SectionDefinition, sections } from "../shell/registry";
import { matchesCommand } from "../shortcuts";
import { whenIdle } from "../widgets/edit-sections";
import { type EditLayout, EditLayoutContext, SectionLine, useEditLayout } from "./line";
import { registerBuiltinSections } from "./sections";
import { editShape } from "./shape";

/** The keymap commands that switch to each tab (Shift+F1…F4). */
const TAB_COMMANDS: Record<EditTab, string> = { note: "editTabNote", bar: "editTabBar", track: "editTabTrack", song: "editTabSong" };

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

/** The height each section needed in full, the last time a strip showed it. */
const stripHeights = new Map<string, number>();

function Section(props: { app: AppStore; def: SectionDefinition }): JSX.Element {
  if (props.def.plain) {
    return (
      <div class="inspector-plain" data-section={props.def.id}>
        {createComponent(props.def.component, { app: props.app })}
      </div>
    );
  }
  const layout = useEditLayout();
  const [natural, setNatural] = createSignal(stripHeights.get(props.def.id) ?? 0);
  const measured = (height: number) => {
    if (layout().shape === "strip") stripHeights.set(props.def.id, height);
    setNatural(height);
  };
  // A strip shows as one line what is folded (by itself or by the user) or too tall for it.
  const line = () =>
    layout().shape === "strip" && (props.def.folded === true || open()[props.def.id] === false || natural() > layout().height);
  return (
    <Show when={line()} fallback={<FoldingSection app={props.app} def={props.def} onHeight={measured} />}>
      <SectionLine
        id={props.def.id}
        title={props.def.title()}
        value={props.def.value ? createComponent(props.def.value, { app: props.app }) : props.def.summary?.(props.app)}
      >
        <div class="section-body">{createComponent(props.def.component, { app: props.app })}</div>
      </SectionLine>
    </Show>
  );
}

function FoldingSection(props: { app: AppStore; def: SectionDefinition; onHeight: (height: number) => void }) {
  let details!: HTMLDetailsElement;
  let summary!: HTMLElement;
  let body!: HTMLDivElement;
  onMount(() => {
    const observer = new ResizeObserver(() => {
      // Never under the user's hands: a section that grows while it is used stays (and scrolls).
      if (details.contains(details.ownerDocument.activeElement)) return;
      // A folded-away body counts nothing; a clipped one everything it holds.
      if (summary.offsetHeight > 0) props.onHeight(summary.offsetHeight + (body.offsetHeight > 0 ? body.scrollHeight : 0));
    });
    observer.observe(summary);
    observer.observe(body);
    onCleanup(() => observer.disconnect());
  });
  return (
    <details
      ref={details}
      class="inspector-section"
      data-section={props.def.id}
      open={open()[props.def.id] ?? !props.def.folded}
      onToggle={(event) => setSectionOpen(props.def.id, event.currentTarget.open)}
    >
      <summary ref={summary}>
        <span>{props.def.title()}</span>
        <Show when={props.def.summary?.(props.app)}>
          <span class="edit-fold-value">{props.def.summary?.(props.app)}</span>
        </Show>
      </summary>
      <div class="section-body" ref={body}>
        {createComponent(props.def.component, { app: props.app })}
      </div>
    </details>
  );
}

/** The cursor's level: whole bars selected, or a note (or beats). Null without a cursor, or
 *  while the cursor's bar isn't loaded yet. */
function cursorLevel(): EditTab | null {
  try {
    const target = editorApi().target();
    if (!target) return null;
    return "selection" in target && target.selection.wholeBars ? "bar" : "note";
  } catch {
    return null;
  }
}

let following = false;

/** The tab follows the cursor: when its level changes between a note and whole bars, the
 *  panel shows that level's tab. A cursor that appears or goes changes nothing. */
function followCursorLevel(): void {
  if (following) return;
  following = true;
  try {
    levelShown(cursorLevel());
    // Once typing pauses, as the inspection does: never in a keystroke's way (plan §5.1).
    let cancel: (() => void) | undefined;
    editorApi().onTargetChange(() => {
      cancel?.();
      cancel = whenIdle(() => {
        const now = cursorLevel();
        const before = cursorLevelShown();
        if (now !== null && before !== null && now !== before) showEditTab(now);
        levelShown(now);
      });
    });
  } catch {
    // No editor yet (a test page): the tab stays where it is.
    following = false;
  }
}

/** Whether a wheel over `element` scrolls it (a glyph a little taller than its box doesn't). */
function scrollsDown(element: HTMLElement): boolean {
  if (element.scrollHeight <= element.clientHeight + 1) return false;
  return /auto|scroll/.test(element.ownerDocument.defaultView?.getComputedStyle(element).overflowY ?? "");
}

function InspectorPanel(props: PanelProps) {
  followCursorLevel();
  const app = props.app;
  const all = sections("inspector");
  const inTab = (id: EditTab) =>
    all().filter((s) => (s.group === id || (id === "note" && s.group === "selection")) && (s.when?.(app) ?? true));
  const track = () => app.state.selection.track ?? 0;
  const trackName = () => app.state.song.tracks[track()]?.name || m.trackUnnamed({ number: track() + 1 });
  const label = (id: EditTab): string =>
    ({ note: m.editTabNote(), bar: m.editTabBar(), track: m.editTabTrack(), song: m.editTabSong() })[id];
  const tooltip = (id: EditTab): string =>
    ({ note: m.editTabNote(), bar: m.editTabBar(), track: m.inspectorTrack({ name: trackName() }), song: m.editTabSong() })[id];

  let root!: HTMLDivElement;
  const [layout, setLayout] = createSignal<EditLayout>(
    { shape: "column", height: 0 },
    { equals: (a, b) => a.shape === b.shape && a.height === b.height },
  );
  onMount(() => {
    const observer = new ResizeObserver(() => {
      // Hidden (another tab of its group is in front): keep the shape.
      const { clientWidth: width, clientHeight: height } = root;
      if (width > 0 && height > 0) setLayout({ shape: editShape(width, height), height });
    });
    observer.observe(root);
    onCleanup(() => observer.disconnect());
  });
  const railed = () => layout().shape === "strip" || layout().shape === "cramped";
  // A plain mouse wheel moves a strip sideways, unless something under it scrolls itself.
  const wheel = (event: WheelEvent & { currentTarget: HTMLElement }) => {
    const group = event.currentTarget;
    if (layout().shape !== "strip" || event.ctrlKey || event.metaKey || Math.abs(event.deltaX) >= Math.abs(event.deltaY)) return;
    for (let at = event.target as HTMLElement | null; at && at !== group; at = at.parentElement) {
      if (at.matches("input, select, textarea") || scrollsDown(at)) return;
    }
    group.scrollLeft += event.deltaY;
    event.preventDefault();
  };

  let tabs!: HTMLDivElement;
  const focusTab = (id: EditTab) => tabs.querySelector<HTMLElement>(`[data-tab="${id}"]`)?.focus();
  return (
    <EditLayoutContext.Provider value={layout}>
    <div
      class="inspector"
      ref={root}
      data-shape={layout().shape}
      onKeyDown={(event) => {
        if (event.key === "Escape" && !(event.target as Element).matches("input, select, textarea")) {
          event.preventDefault();
          app.actions.focusScore();
        }
      }}
    >
      <div class="edit-tabs-bar">
        <div
          class="edit-tabs"
          role="tablist"
          aria-label={m.panelInspector()}
          aria-orientation={railed() ? "vertical" : "horizontal"}
          ref={tabs}
          onKeyDown={(event) => {
            const at = EDIT_TABS.indexOf(tab());
            let next = -1;
            const [back, on] = railed() ? ["ArrowUp", "ArrowDown"] : ["ArrowLeft", "ArrowRight"];
            if (event.key === on) next = (at + 1) % EDIT_TABS.length;
            else if (event.key === back) next = (at - 1 + EDIT_TABS.length) % EDIT_TABS.length;
            else if (event.key === "Home") next = 0;
            else if (event.key === "End") next = EDIT_TABS.length - 1;
            else return;
            event.preventDefault();
            showEditTab(EDIT_TABS[next]);
            focusTab(EDIT_TABS[next]);
          }}
        >
          <For each={EDIT_TABS}>
            {(id) => (
              <button
                type="button"
                role="tab"
                id={`edit-tab-${id}`}
                data-tab={id}
                aria-selected={tab() === id}
                aria-controls="edit-tabpanel"
                tabindex={tab() === id ? 0 : -1}
                title={tooltip(id)}
                onClick={() => showEditTab(id)}
              >
                {label(id)}
              </button>
            )}
          </For>
        </div>
      </div>
      <For each={EDIT_TABS}>
        {(id) => (
          <Show when={tab() === id}>
            <section
              class="inspector-group"
              id="edit-tabpanel"
              role="tabpanel"
              data-group={id}
              aria-labelledby={`edit-tab-${id}`}
              onWheel={wheel}
            >
              <Show when={id === "track"}>
                <h2>{m.inspectorTrack({ name: trackName() })}</h2>
              </Show>
              <Show when={inTab(id).length > 0} fallback={<p class="pending edit-empty">{m.editNoCursor()}</p>}>
                <For each={inTab(id)}>{(def) => <Section app={app} def={def} />}</For>
              </Show>
            </section>
          </Show>
        )}
      </For>
    </div>
    </EditLayoutContext.Provider>
  );
}

registerBuiltinSections();

export const inspectorPanel: PanelDefinition = {
  id: "inspector",
  title: () => m.panelInspector(),
  // On the left, as in Guitar Pro (#350).
  defaultEdge: "left",
  order: 10,
  defaultSize: 300,
  minimumSize: 220,
  defaultVisible: true,
  shortcut: "panelInspector",
  component: InspectorPanel,
};

export interface EditKeysDock {
  show(id: string, focus: boolean): void;
  hide(id: string): void;
  isVisible(id: string): boolean;
  elementOf(id: string): HTMLElement | undefined;
}

/**
 * The Edit panel's keys: Shift+F1…F4 show its tabs (and the panel, keeping the focus where it
 * is); F2 (the old palette key) shows the Note tab and focuses it, and hides the panel when
 * pressed again there.
 */
export function installEditKeys(dock: EditKeysDock): (event: KeyboardEvent) => boolean {
  const handle = (event: KeyboardEvent): boolean => {
    if (document.body.dataset.landing === "true") return false;
    for (const id of EDIT_TABS) {
      if (!matchesCommand(event, TAB_COMMANDS[id])) continue;
      event.preventDefault();
      showEditTab(id);
      if (!dock.isVisible("inspector")) dock.show("inspector", false);
      return true;
    }
    if (matchesCommand(event, "panelPalette")) {
      event.preventDefault();
      const element = dock.elementOf("inspector");
      const focused = element?.contains(element.ownerDocument.activeElement) ?? false;
      if (focused && tab() === "note") {
        dock.hide("inspector");
        return true;
      }
      showEditTab("note");
      dock.show("inspector", true);
      return true;
    }
    return false;
  };
  window.addEventListener("keydown", handle);
  return handle;
}
