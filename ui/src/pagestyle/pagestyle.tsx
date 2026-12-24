// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Page and style (#143, #146, #150): the song's stylesheet in a panel of its own, beside the
// live score. Subjects on the left (a list at the top in a narrow panel), a search over all of
// them, and at the bottom the user's default (behind ⋯ in a low panel). Every change applies at
// once and is one undo step. A dot marks what differs from the user's default; a click on it
// puts that setting back. The settings themselves are listed in app/stylesheet.ts.

import "./pagestyle.css";
import { createEffect, createMemo, createSignal, For, type JSX, on, onCleanup, onMount, Show } from "solid-js";
import type { AppStore } from "../app/store";
import {
  changesTo,
  defaultStylesheetJson,
  findSettings,
  keysOf,
  saveDefaultStylesheet,
  setPageStyleOpener,
  STYLE_GROUPS,
  STYLE_SUBJECTS,
  type StyleGroup,
  type StyleKey,
  type StyleSetting,
  type StyleSubject,
  subjectTitle,
  withDefaults,
} from "../app/stylesheet";
import { STYLE_DEFAULTS, type StylesheetChange, type StylesheetJson } from "../bridge/api";
import { layoutKind } from "../bridge/viewmodes";
import { editorApi } from "../editor-api";
import { m } from "../i18n";
import { Icon } from "../icon";
import { asDone } from "../messagestack";
import type { PanelDefinition } from "../shell/registry";
import { change, useInspection } from "../widgets/edit-sections";
import { MenuButton, type MenuEntry } from "../widgets/popupmenu";
import { Control, PageFields, sideName, type StyleControlProps } from "./controls";

/** Below this width the subjects are a list at the top, below this height the defaults are
 *  behind ⋯ (CSS px at interface size 1). */
const NARROW = 400;
const LOW = 240;

/** What the search or a button asked to show, until the panel has done it. */
const [wanted, setWanted] = createSignal<StyleKey | null>(null);
/** The subject stays while the panel is closed. */
const [subject, setSubject] = createSignal<StyleSubject>("page");

/** Lets `openPageStyle` open the panel: `show` brings it to the front. */
export function installPageStyle(show: () => void): void {
  setPageStyleOpener((key) => {
    if (key) setWanted(key);
    show();
  });
}

function PageStyle(props: { app: AppStore }): JSX.Element {
  const app = props.app;
  let root!: HTMLDivElement;
  const [query, setQuery] = createSignal("");
  const [room, setRoom] = createSignal({ narrow: false, low: false });
  const [mine, setMine] = createSignal(withDefaults(defaultStylesheetJson()));
  const [hasMine, setHasMine] = createSignal(defaultStylesheetJson() !== undefined);

  // The inspection catches up when edits pause; what was just set shows at once.
  const data = useInspection();
  const [draft, setDraft] = createSignal<StylesheetChange>({});
  let inFlight = 0;
  createEffect(on(data, () => inFlight === 0 && setDraft({}), { defer: true }));
  const style = createMemo<StylesheetJson | null>(() => {
    const known = data()?.stylesheet;
    return known ? ({ ...known, ...draft() } as StylesheetJson) : null;
  });
  const set = (changes: StylesheetChange): void => {
    if (Object.keys(changes).length === 0) return;
    setDraft((before) => ({ ...before, ...changes }));
    inFlight++;
    void change(app, { stylesheet: changes }).then((made) => {
      inFlight--;
      if (!made) setDraft({});
    });
  };

  onMount(() => {
    const observer = new ResizeObserver(() => {
      const next = { narrow: root.clientWidth < NARROW, low: root.clientHeight < LOW };
      setRoom((before) => (before.narrow === next.narrow && before.low === next.low ? before : next));
    });
    observer.observe(root);
    onCleanup(() => observer.disconnect());
  });

  const searching = () => query().trim() !== "";
  const groups = createMemo<StyleGroup[]>(() => (searching() ? findSettings(query()) : STYLE_GROUPS.filter((g) => g.subject === subject())));
  const onPaper = () => layoutKind(app.state.ui.viewMode) === "paper";
  /** How much of what is shown needs pages. */
  const needsPages = () => {
    const settings = groups().flatMap((group) => group.settings);
    const some = settings.some((setting) => setting.pages);
    return some && !onPaper() ? (settings.every((setting) => setting.pages) ? "all" : "some") : null;
  };

  // The setting asked for (Ctrl+K): its subject, the focus on its control, a short flash.
  createEffect(() => {
    const key = wanted();
    if (!key || !style()) return;
    const group = STYLE_GROUPS.find((g) => g.settings.some((s) => keysOf(s).includes(key)));
    setWanted(null);
    if (!group) return;
    setQuery("");
    setSubject(group.subject);
    requestAnimationFrame(() => {
      const row = root.querySelector<HTMLElement>(`[data-setting="${key}"]`);
      row?.scrollIntoView({ block: "center" });
      row?.querySelector<HTMLElement>("input, select, button:not(.style-dot)")?.focus();
      row?.classList.add("search-flash");
      setTimeout(() => row?.classList.remove("search-flash"), 1400);
    });
  });

  const differs = () => {
    const now = style();
    return now !== null && Object.keys(changesTo(now, mine())).length > 0;
  };
  const allTo = (target: StylesheetJson) => {
    const now = style();
    if (now) set(changesTo(now, target));
  };
  async function saveDefault(): Promise<void> {
    // Asked afresh: the inspection catches up with edits only when they pause.
    const now = (await editorApi().inspect())?.stylesheet ?? style();
    if (!now) return;
    saveDefaultStylesheet(now);
    setMine(withDefaults(defaultStylesheetJson()));
    setHasMine(true);
    app.actions.showMessage(m.styleDefaultSaved(), asDone);
  }
  const defaults = (): MenuEntry[] => [
    { id: "save-default", label: m.styleSaveDefault(), run: () => void saveDefault() },
    { id: "use-default", label: m.styleUseDefault(), disabled: !hasMine(), run: () => allTo(mine()) },
    { id: "factory", label: m.styleFactory(), run: () => allTo(STYLE_DEFAULTS) },
  ];
  const everything = (): MenuEntry[] => [...defaults(), "separator", { id: "reset-all", label: m.styleResetAll(), disabled: !differs(), run: () => allTo(mine()) }];

  return (
    <div
      class="page-style"
      ref={root}
      data-narrow={room().narrow}
      data-low={room().low}
      onKeyDown={(event) => {
        if (event.key !== "Escape" || event.defaultPrevented || !searching()) return;
        event.preventDefault();
        event.stopPropagation();
        setQuery("");
      }}
    >
      <div class="style-top">
        <Show when={room().narrow}>
          <select class="style-subject" aria-label={m.styleSubject()} value={subject()} onChange={(event) => (setQuery(""), setSubject(event.currentTarget.value as StyleSubject))}>
            <For each={STYLE_SUBJECTS}>
              {(s) => (
                <option value={s.id} selected={s.id === subject()}>
                  {s.title()}
                </option>
              )}
            </For>
          </select>
        </Show>
        <label class="style-search">
          <Icon name="search" />
          <input type="search" value={query()} placeholder={m.styleSearch()} aria-label={m.styleSearch()} onInput={(event) => setQuery(event.currentTarget.value)} />
        </label>
        <Show when={room().low}>
          <MenuButton id="style-more" label={m.styleMore()} title={m.styleMore()} entries={everything}>
            <Icon name="ellipsis" />
          </MenuButton>
        </Show>
      </div>
      <div class="style-middle">
        <Show when={!room().narrow}>
          <nav class="style-nav" aria-label={m.stylePanel()}>
            <For each={STYLE_SUBJECTS}>
              {(s) => (
                <button type="button" data-subject={s.id} aria-pressed={!searching() && s.id === subject()} onClick={() => (setQuery(""), setSubject(s.id))}>
                  {s.title()}
                </button>
              )}
            </For>
          </nav>
        </Show>
        <div class="style-body">
          <Show when={style()} fallback={<p class="pending">{m.inspectorNoTarget()}</p>}>
            {(now) => (
              <>
                <Show when={needsPages()}>
                  {(how) => (
                    <p class="style-pages">
                      <span>{how() === "all" ? m.stylePagesOnly() : m.stylePagesPartly()}</span>
                      <button type="button" onClick={() => app.actions.setViewMode("pages")}>
                        {m.styleShowPages()}
                      </button>
                    </p>
                  )}
                </Show>
                <Show when={groups().length === 0}>
                  <p class="pending">{m.styleNothingFound()}</p>
                </Show>
                <For each={groups()}>
                  {(group) => (
                    <section>
                      <h3>{searching() ? `${subjectTitle(group.subject)} › ${group.title()}` : group.title()}</h3>
                      <div class="style-rows">
                        <For each={group.settings}>
                          {(setting) => <Row app={app} setting={setting} style={now()} mine={mine()} set={set} />}
                        </For>
                      </div>
                    </section>
                  )}
                </For>
                <Show when={groups().some((group) => group.settings.some((s) => s.control.kind === "text"))}>
                  <PageFields />
                </Show>
              </>
            )}
          </Show>
        </div>
      </div>
      <Show when={!room().low}>
        <div class="style-end">
          <MenuButton id="style-default" label={m.styleMyDefault()} title={m.styleMyDefault()} entries={defaults}>
            {m.styleMyDefault()}
            <Icon name="chevron-down" />
          </MenuButton>
          <button type="button" id="style-reset-all" title={m.styleResetAllTooltip()} disabled={!differs()} onClick={() => allTo(mine())}>
            {m.styleResetAll()}
          </button>
        </div>
      </Show>
    </div>
  );
}

/** One setting: its name, the dot if it isn't the user's default, and its control. */
function Row(props: StyleControlProps & { mine: StylesheetJson }): JSX.Element {
  const back = () => changesTo(props.style, props.mine, keysOf(props.setting));
  const differs = () => Object.keys(back()).length > 0;
  const name = () => (props.setting.control.kind === "text" ? sideName(props.setting.control.side) : props.setting.label());
  const idle = () => props.setting.idle?.(props.style) ?? false;
  return (
    <div class="style-row" data-setting={props.setting.key} data-control={props.setting.control.kind} data-idle={idle()}>
      <span class="style-label">
        {name()}
        <Show when={differs()}>
          <button
            type="button"
            class="style-dot"
            title={m.styleDiffers()}
            aria-label={m.styleDiffersLabel({ setting: props.setting.label() })}
            onClick={() => props.set(back())}
          />
        </Show>
      </span>
      <Control app={props.app} setting={props.setting as StyleSetting} style={props.style} set={props.set} />
    </div>
  );
}

export const pageStylePanel: PanelDefinition = {
  id: "pagestyle",
  title: () => m.stylePanel(),
  defaultEdge: "right",
  order: 80,
  defaultSize: 430,
  minimumSize: 260,
  defaultVisible: false,
  shortcut: "panelPageStyle",
  rail: false,
  component: (p) => <PageStyle app={p.app} />,
};
