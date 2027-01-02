// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The search (issue #99, step 3; "like VS Code"): the song's title in the title bar is also a
// search field; a click or Ctrl+K opens it over the window. One index finds:
//  - Go to: bars ("17"), sections (by letter or name) and the bars whose lyrics match;
//  - Commands, with their keys (keymap.json and the message catalog);
//  - Settings of the Edit panel (where they are: "Edit › Bar") and of Page and style, and Preferences (the settings
//    panel, from settings/settings.tsx);
//  - Panels, with their keys; tracks;
//  - Handbook pages and their sections (handbook.ts, #990): Enter opens one in the browser.
// A prefix narrows it: ">" commands, "@" settings and preferences, ":" go to, "#" tracks, "?"
// the handbook; the
// chips under the field do the same. ↑/↓ choose, Tab and Shift+Tab jump between the groups,
// Enter does it, Esc closes and gives the focus back. Without a query it shows what was chosen
// lately, the panels and the prefixes. Synonyms in the catalog ("swing" finds Groove) work in
// English and German.

import "./search.css";
import { createEffect, createMemo, createSignal, For, type JSX, on, Show } from "solid-js";
import { render } from "solid-js/web";
import type { LyricText } from "../bridge/api";
import type { AppStore } from "../app/store";
import { openHandbook } from "../help";
import { Icon } from "../icon";
import { m, runningLanguage } from "../i18n";
import { type EditTab, showEditTab } from "../app/edit-tab";
import type { SectionInfo } from "../bridge/protocol";
import { SETTING_GROUPS, SETTING_TOPICS, settingShown, SETTINGS } from "../app/settings";
import { openPageStyle, STYLE_GROUPS, subjectTitle } from "../app/stylesheet";
import { panelDefinitions } from "../shell/registry";
import { commandName, matchesCommand, shortcutCommands, shortcutLabel } from "../shortcuts";
import { barIndex, barNumber } from "../barnumbers";
import { HANDBOOK_ONLY, type HandbookIndex, pageEntries, sectionEntries, wholeWordPoints } from "./handbook";

export type SearchGroup = "recent" | "goto" | "lyrics" | "commands" | "settings" | "preferences" | "panels" | "tracks" | "handbook";

export interface SearchResult {
  /** Stable (the recent list keeps it): group and what it stands for. */
  key: string;
  group: SearchGroup;
  label: string;
  /** Where it is, or its value ("Edit › Bar"). */
  detail?: string;
  /** The keys, for commands and panels. */
  keys?: string;
  /** Opens something outside the app: the focus stays where it was. */
  external?: boolean;
  /** What the query is matched against (lower case): the label, synonyms, the detail. */
  terms: string;
  run: () => void;
}

/** What the search needs from the app (main.ts). */
export interface SearchHooks {
  app: AppStore;
  /** Runs a keymap command (score or panel command). */
  runCommand(id: string): void;
  /** Whether `runCommand` can run it (a command only a list or a panel handles can't). */
  canRun(id: string): boolean;
  /** Shows a panel and focuses it. */
  showPanel(id: string): void;
  /** Shows the Edit panel (keeping the focus where it is). */
  showEditPanel(): void;
  /** Opens the Add Track dialog (#484). */
  addTrack(): void;
  /** Opens the Change Instrument dialog on the track at the cursor (#523). */
  changeInstrument(): void;
  /** The element of a panel, to find a setting's control in. */
  panelElement(id: string): HTMLElement | undefined;
  /** Opens the preferences at a setting (settings/settings.tsx's `focusSetting`). */
  focusPreference(id: string): void;
  /** Puts the cursor on a track's first beat in a bar (0-based) and scrolls there. */
  goTo(track: number, bar: number): void;
  /** Scrolls to the top of a page (0-based) and puts the cursor into its first bar. */
  goToPage(track: number, page: number): void;
  /** Puts the cursor on a track (a hidden one is shown): in the bar it is in, while playing
   * where the music is, without interrupting it (#716). */
  goToTrack(track: number): void;
  /** The track and bar of the cursor (0-based), or null. */
  cursorAt(): { track: number; bar: number } | null;
  /** The song's bars and sections. */
  barCount(): number;
  /** How many pages the view shows; 0 in a view without pages. */
  pageCount(): number;
  sections(): SectionInfo[];
  lyrics(): Promise<LyricText[]>;
}

const RECENT_KEY = "searchRecent";
const RECENT_MAX = 6;

function loadRecent(): string[] {
  try {
    const list = JSON.parse(localStorage.getItem(RECENT_KEY) ?? "[]") as unknown;
    return Array.isArray(list) ? list.filter((k): k is string => typeof k === "string").slice(0, RECENT_MAX) : [];
  } catch {
    return [];
  }
}

function remember(key: string): void {
  const list = [key, ...loadRecent().filter((k) => k !== key)].slice(0, RECENT_MAX);
  try {
    localStorage.setItem(RECENT_KEY, JSON.stringify(list));
  } catch {
    // Only a convenience.
  }
}

// ---- The settings of the Edit panel ------------------------------------------------------------

interface EditSetting {
  id: string;
  label: () => string;
  /** More words that find it (a catalog message, comma-separated, in the user's language). */
  synonyms?: () => string;
  tab: EditTab;
  /** A section or folded row to open first (`data-section`). */
  section?: string;
  /** The control to focus; without it, the row labelled `label`, else the section. */
  selector?: string;
  /** Does something else than showing the setting: opens a dialog. */
  run?: (hooks: SearchHooks) => void;
}

const EDIT_SETTINGS: EditSetting[] = [
  { id: "noteValue", label: () => m.paletteDurations(), synonyms: () => m.searchSynonymsNoteValue(), tab: "note", selector: '.palette-group[data-group="durations"] [role="toolbar"]' },
  { id: "voice", label: () => m.paletteVoice(), tab: "note", selector: '.palette-group[data-group="voice"] [role="toolbar"]' },
  { id: "strum", label: () => m.paletteStrum(), tab: "note", selector: '.palette-group[data-group="strum"] [role="toolbar"]' },
  { id: "dynamics", label: () => m.paletteDynamics(), synonyms: () => m.searchSynonymsDynamics(), tab: "note", selector: '.palette-group[data-group="dynamics"] [role="toolbar"]' },
  { id: "technique", label: () => m.paletteTechnique(), synonyms: () => m.searchSynonymsTechnique(), tab: "note", selector: '.palette-group[data-group="effects"] [role="toolbar"]' },
  { id: "marks", label: () => m.paletteMarks(), tab: "note", selector: '.palette-group[data-group="marks"] [role="toolbar"]' },
  { id: "pitch", label: () => m.palettePitch(), synonyms: () => m.searchSynonymsPitch(), tab: "note", selector: '.palette-group[data-group="pitch"] [role="toolbar"]' },
  { id: "bend", label: () => m.inspectorBend(), tab: "note", section: "note.curves", selector: 'select[data-field="bend"]' },
  { id: "whammy", label: () => m.inspectorWhammy(), synonyms: () => m.searchSynonymsWhammy(), tab: "note", section: "note.curves", selector: 'select[data-field="whammy"]' },
  { id: "chord", label: () => m.inspectorChord(), synonyms: () => m.searchSynonymsChord(), tab: "note", section: "note.chord", selector: ".chord-fields select" },
  { id: "lyrics", label: () => m.inspectorLyrics(), synonyms: () => m.searchSynonymsLyrics(), tab: "note", section: "note.lyrics", selector: ".lyric-syllable" },
  { id: "text", label: () => m.textLabel(), tab: "note", section: "note.text", selector: ".beat-text" },
  { id: "timeSignature", label: () => m.inspectorTimeSignature(), synonyms: () => m.searchSynonymsTimeSignature(), tab: "bar", selector: '[data-field="time"]' },
  { id: "freeTime", label: () => m.barFreeTime(), tab: "bar", selector: '[data-field="time"]' },
  { id: "keySignature", label: () => m.inspectorKeySignature(), synonyms: () => m.searchSynonymsKeySignature(), tab: "bar", selector: '[data-field="key"]' },
  { id: "clef", label: () => m.barClef(), tab: "bar", selector: '[data-field="clef"]' },
  { id: "tempo", label: () => m.inspectorTempo(), synonyms: () => m.searchSynonymsTempo(), tab: "bar", selector: '[data-field="tempo"] input' },
  { id: "section", label: () => m.inspectorSection(), synonyms: () => m.searchSynonymsSection(), tab: "bar", selector: '[data-field="section"] input' },
  { id: "repeat", label: () => m.inspectorRepeatStart(), synonyms: () => m.searchSynonymsRepeat(), tab: "bar", selector: '.palette-group[data-group="repeats"] [role="toolbar"]' },
  { id: "endings", label: () => m.inspectorEndings(), synonyms: () => m.searchSynonymsEndings(), tab: "bar", selector: '.palette-group[data-group="repeats"] [role="toolbar"]' },
  { id: "jump", label: () => m.inspectorJump(), synonyms: () => m.searchSynonymsJump(), tab: "bar", selector: '.palette-group[data-group="signs"] [role="toolbar"]' },
  { id: "groove", label: () => m.inspectorGroove(), synonyms: () => m.searchSynonymsGroove(), tab: "bar", section: "bar.groove" },
  { id: "tripletFeel", label: () => m.inspectorTripletFeel(), synonyms: () => m.searchSynonymsGroove(), tab: "bar" },
  { id: "meter", label: () => m.inspectorMeterTitle(), synonyms: () => m.searchSynonymsMeter(), tab: "bar", section: "bar.meter" },
  { id: "trackName", label: () => m.inspectorTrackName(), tab: "track", section: "track.info" },
  { id: "trackColor", label: () => m.inspectorTrackColor(), tab: "track", section: "track.info" },
  { id: "changeInstrument", label: () => m.inspectorChangeInstrument(), synonyms: () => m.searchSynonymsChangeInstrument(), tab: "track", section: "track.info", run: (hooks) => hooks.changeInstrument() },
  { id: "trackMix", label: () => m.inspectorTrackMix(), synonyms: () => m.searchSynonymsMix(), tab: "track", section: "track.mix" },
  { id: "sound", label: () => m.inspectorSound(), synonyms: () => m.searchSynonymsSound(), tab: "track", section: "track.sound" },
  { id: "inserts", label: () => m.inspectorInserts(), synonyms: () => m.searchSynonymsInserts(), tab: "track", section: "track.inserts" },
  { id: "tuning", label: () => m.inspectorTuning(), synonyms: () => m.searchSynonymsTuning(), tab: "track", section: "track.tuning" },
  { id: "capo", label: () => m.inspectorCapo(), tab: "track", section: "track.tuning" },
  { id: "songTitle", label: () => m.inspectorSongTitle(), synonyms: () => m.searchSynonymsSongInfo(), tab: "song", section: "song.info" },
  { id: "artist", label: () => m.inspectorSongArtist(), tab: "song", section: "song.info" },
  { id: "humanize", label: () => m.inspectorTrackHumanize(), synonyms: () => m.searchSynonymsHumanize(), tab: "track", section: "track.info" },
  { id: "tracks", label: () => m.inspectorTracks(), tab: "song", section: "song.tracks" },
  { id: "addTrack", label: () => m.inspectorAddTrack(), synonyms: () => m.searchSynonymsAddTrack(), tab: "song", section: "song.addTrack", run: (hooks) => hooks.addTrack() },
  { id: "master", label: () => m.inspectorMasterInserts(), tab: "song", section: "song.master" },
];

const tabName = (tab: EditTab): string =>
  ({ note: m.editTabNote(), bar: m.editTabBar(), track: m.editTabTrack(), song: m.editTabSong() })[tab];

/** Opens the Edit panel at a setting: its tab, the section or row it is in, and focuses and
 *  flashes its control. */
function openEditSetting(hooks: SearchHooks, setting: EditSetting): void {
  // The Note and Bar tabs need a cursor: without one, the first bar's.
  if ((setting.tab === "note" || setting.tab === "bar") && !hooks.cursorAt()) hooks.goTo(0, 0);
  showEditTab(setting.tab);
  hooks.showEditPanel();
  let tries = 0;
  const attempt = () => {
    const panel = hooks.panelElement("inspector");
    const section = setting.section ? panel?.querySelector<HTMLElement>(`[data-section="${setting.section}"]`) : null;
    if (section instanceof HTMLDetailsElement && !section.open) section.open = true;
    const label = setting.label();
    const row = panel
      ? [...panel.querySelectorAll<HTMLElement>(".edit-row")].find((r) => r.firstElementChild?.textContent?.trim() === label)
      : undefined;
    const control =
      (setting.selector ? panel?.querySelector<HTMLElement>(setting.selector) : null) ??
      row?.querySelector<HTMLElement>("input, select, button, textarea") ??
      section?.querySelector<HTMLElement>("summary, input, select, button") ??
      null;
    if (!control) {
      if (tries++ < 30) requestAnimationFrame(attempt);
      return;
    }
    control.scrollIntoView({ block: "center" });
    control.focus();
    const flash = (row ?? control) as HTMLElement;
    flash.classList.add("search-flash");
    setTimeout(() => flash.classList.remove("search-flash"), 1400);
  };
  requestAnimationFrame(attempt);
}

// ---- The index ----------------------------------------------------------------------------

const lower = (text: string) => text.toLocaleLowerCase();

/** The commands the search offers: the score's and the panels', not the digits. */
function commandResults(hooks: SearchHooks): SearchResult[] {
  return shortcutCommands()
    .filter((c) => (c.context === "score" || c.context === "panels") && c.id !== "search" && hooks.canRun(c.id))
    .map((c) => {
      const label = commandName(c.id);
      const keys = shortcutLabel(c.id);
      return {
        key: `command:${c.id}`,
        group: "commands" as const,
        label,
        keys,
        terms: lower(`${label} ${keys} ${c.id}`),
        run: () => hooks.runCommand(c.id),
      };
    });
}

function settingResults(hooks: SearchHooks): SearchResult[] {
  const edit = EDIT_SETTINGS.map((s) => {
    const detail = `${m.panelInspector()} › ${tabName(s.tab)}`;
    return {
      key: `setting:${s.id}`,
      group: "settings" as const,
      label: s.label(),
      detail,
      terms: lower(`${s.label()} ${s.synonyms?.() ?? ""} ${detail}`),
      run: () => (s.run ? s.run(hooks) : openEditSetting(hooks, s)),
    };
  });
  const preferences = SETTINGS.filter(settingShown).map((s) => {
    const group = SETTING_GROUPS.find((x) => x.id === s.group);
    const topic = SETTING_TOPICS.find((x) => x.id === group?.topic);
    const detail = `${m.settings()} › ${topic?.title() ?? ""}`;
    return {
      key: `preference:${s.id}`,
      group: "preferences" as const,
      label: s.label(),
      detail,
      terms: lower(`${s.label()} ${group?.title() ?? ""} ${s.description?.() ?? ""} ${detail}`),
      run: () => hooks.focusPreference(s.id),
    };
  });
  const style = STYLE_GROUPS.flatMap((group) =>
    group.settings.map((s) => {
      const detail = `${m.stylePanel()} › ${subjectTitle(group.subject)}`;
      return {
        key: `style:${s.key}`,
        group: "settings" as const,
        label: s.label(),
        detail,
        terms: lower(`${s.label()} ${group.title()} ${detail} ${m.searchSynonymsStyle()}`),
        run: () => openPageStyle(s.key),
      };
    }),
  );
  return [...edit, ...style, ...preferences];
}

function panelResults(hooks: SearchHooks): SearchResult[] {
  return panelDefinitions().map((def) => {
    const keys = def.shortcut ? shortcutLabel(def.shortcut) : "";
    return {
      key: `panel:${def.id}`,
      group: "panels" as const,
      label: def.title(),
      keys,
      terms: lower(`${def.title()} ${keys}`),
      run: () => hooks.showPanel(def.id),
    };
  });
}

function trackResults(hooks: SearchHooks): SearchResult[] {
  return hooks.app.state.song.tracks.map((track, index) => {
    const name = track.name || m.trackUnnamed({ number: index + 1 });
    return {
      key: `track:${index}`,
      group: "tracks" as const,
      label: name,
      detail: m.searchTrackDetail({ n: index + 1 }),
      terms: lower(`${name} ${m.editTabTrack()}`),
      run: () => {
        hooks.goToTrack(index);
      },
    };
  });
}

/** The handbook's pages, then its sections (all of them without words, for the recent list). */
function handbookResults(index: HandbookIndex | null, words: string[]): SearchResult[] {
  if (!index) return [];
  const language = runningLanguage();
  return [...pageEntries(index, language), ...sectionEntries(index, language, words)].map((entry) => ({
    key: `handbook:${entry.page}`,
    group: "handbook" as const,
    label: entry.label,
    detail: entry.detail,
    terms: entry.terms,
    external: true,
    run: () => openHandbook(entry.page),
  }));
}

function sectionResults(hooks: SearchHooks): SearchResult[] {
  return hooks.sections().map((section) => {
    const label = [section.letter, section.name].filter((p) => p !== "").join(" ") || m.inspectorSection();
    return {
      key: `section:${section.firstBar}`,
      group: "goto" as const,
      label,
      detail: m.editCrumbBar({ n: barNumber(section.firstBar) }),
      terms: lower(`${label} ${m.inspectorSection()}`),
      run: () => hooks.goTo(hooks.cursorAt()?.track ?? 0, section.firstBar),
    };
  });
}

/** "17", "bar 17", "takt 17": the bar, if there is one; "3", "page 3", "seite 3": the page, in
 * a view that has pages (#808). */
function placeResults(hooks: SearchHooks, query: string): SearchResult[] {
  const match = /^(.*?)\s*(\d+)$/.exec(query.trim());
  if (!match) return [];
  const typed = lower(match[1]!);
  const n = Number(match[2]);
  const names = (...words: string[]) => words.some((word) => lower(word).startsWith(typed));
  const track = () => hooks.cursorAt()?.track ?? 0;
  const place = (key: string, label: string, run: () => void): SearchResult => ({ key, group: "goto", label, terms: "", run });
  const out: SearchResult[] = [];
  const bar = barIndex(n);
  if (bar >= 0 && bar < hooks.barCount() && names("bar", m.editTabBar())) {
    out.push(place(`bar:${n}`, m.searchGoToBar({ n }), () => hooks.goTo(track(), bar)));
  }
  if (n >= 1 && n <= hooks.pageCount() && names("page", m.searchGoToPage({ n }))) {
    out.push(place(`page:${n}`, m.searchGoToPage({ n }), () => hooks.goToPage(track(), n - 1)));
  }
  return out;
}

function lyricResults(hooks: SearchHooks, lyrics: LyricText[], words: string[]): SearchResult[] {
  if (words.length === 0 || words.join("").length < 2) return [];
  const tracks = hooks.app.state.song.tracks;
  return lyrics
    .filter((l) => words.every((w) => lower(l.text).includes(w)))
    .slice(0, 8)
    .map((l) => ({
      key: `lyrics:${l.track}:${l.bar}:${l.line}`,
      group: "lyrics" as const,
      label: l.text,
      detail: `${m.editCrumbBar({ n: barNumber(l.bar) })} · ${tracks[l.track]?.name ?? ""}`,
      terms: lower(l.text),
      run: () => hooks.goTo(l.track, l.bar),
    }));
}

/** Higher is better: a label that starts with the query, then words that start, then anywhere. */
function score(result: SearchResult, words: string[]): number {
  const label = lower(result.label);
  let points = 0;
  for (const word of words) {
    if (!result.terms.includes(word) && !label.includes(word)) return -1;
    if (label.startsWith(word)) points += 4;
    else if (label.split(/[\s/–-]+/).some((w) => w.startsWith(word))) points += 2;
    else if (label.includes(word)) points += 1;
  }
  return result.group === "handbook" ? points + wholeWordPoints(label, words) : points;
}

const PREFIXES: Record<string, SearchGroup[]> = {
  ">": ["commands"],
  "@": ["settings", "preferences"],
  ":": ["goto", "lyrics"],
  "#": ["tracks"],
  "?": ["handbook"],
};

const GROUP_ORDER: SearchGroup[] = ["recent", "goto", "lyrics", "commands", "settings", "preferences", "panels", "tracks", "handbook"];

const groupTitle = (group: SearchGroup): string =>
  ({
    recent: m.searchGroupRecent(),
    goto: m.searchGroupGoTo(),
    lyrics: m.searchGroupLyrics(),
    commands: m.searchGroupCommands(),
    settings: m.searchGroupSettings(),
    preferences: m.searchGroupPreferences(),
    panels: m.searchGroupPanels(),
    tracks: m.searchGroupTracks(),
    handbook: m.searchGroupHandbook(),
  })[group];

/** Splits "@ bend" into the prefix's groups and the words. */
function parse(query: string): { groups: SearchGroup[] | null; words: string[]; rest: string } {
  const trimmed = query.trimStart();
  const prefix = PREFIXES[trimmed[0] ?? ""];
  const rest = prefix ? trimmed.slice(1) : trimmed;
  const words = lower(rest).split(/\s+/).filter((w) => w !== "");
  return { groups: prefix ?? null, words, rest };
}

/** The results for a query, grouped and in order (at most `perGroup` per group, more of the
 *  handbook's when `?` narrows to it). */
export function searchResults(
  hooks: SearchHooks,
  query: string,
  lyrics: LyricText[],
  handbook: HandbookIndex | null = null,
  perGroup = 6,
): SearchResult[] {
  const { groups, words, rest } = parse(query);
  const all = [
    ...sectionResults(hooks),
    ...commandResults(hooks),
    ...settingResults(hooks),
    ...panelResults(hooks),
    ...trackResults(hooks),
    ...handbookResults(handbook, words),
  ];
  if (words.length === 0) {
    if (groups) return all.filter((r) => groups.includes(r.group)).slice(0, perGroup * 3);
    const byKey = new Map(all.map((r) => [r.key, r]));
    const recent = loadRecent()
      .map((k) => byKey.get(k))
      .filter((r): r is SearchResult => r !== undefined)
      .map((r) => ({ ...r, group: "recent" as const }));
    return [...recent, ...panelResults(hooks)];
  }
  const found: SearchResult[] = [];
  found.push(...placeResults(hooks, rest));
  const scored = all
    .map((r) => ({ r, s: score(r, words) }))
    .filter((x) => x.s >= 0)
    .sort((a, b) => b.s - a.s);
  found.push(...scored.map((x) => x.r));
  found.push(...lyricResults(hooks, lyrics, words));
  const allowed = groups ?? GROUP_ORDER;
  const out: SearchResult[] = [];
  for (const group of GROUP_ORDER) {
    if (!allowed.includes(group)) continue;
    const most = group === "handbook" && groups ? HANDBOOK_ONLY : perGroup;
    out.push(...found.filter((r) => r.group === group).slice(0, most));
  }
  return out;
}

// ---- The view -------------------------------------------------------------------------------

/** The query's words marked in a label. */
function Marked(props: { text: string; words: string[] }): JSX.Element {
  const parts = () => {
    const text = props.text;
    const low = lower(text);
    const marks: Array<[number, number]> = [];
    for (const word of props.words) {
      const at = low.indexOf(word);
      if (at >= 0) marks.push([at, at + word.length]);
    }
    marks.sort((a, b) => a[0] - b[0]);
    const out: Array<{ text: string; mark: boolean }> = [];
    let from = 0;
    for (const [start, end] of marks) {
      if (start < from) continue;
      if (start > from) out.push({ text: text.slice(from, start), mark: false });
      out.push({ text: text.slice(start, end), mark: true });
      from = end;
    }
    if (from < text.length) out.push({ text: text.slice(from), mark: false });
    return out;
  };
  return <For each={parts()}>{(part) => (part.mark ? <mark>{part.text}</mark> : <>{part.text}</>)}</For>;
}

const CHIPS: Array<{ prefix: string; label: () => string }> = [
  { prefix: ">", label: () => m.searchGroupCommands() },
  { prefix: "@", label: () => m.searchGroupSettings() },
  { prefix: ":", label: () => m.searchGroupGoTo() },
  { prefix: "#", label: () => m.searchGroupTracks() },
  { prefix: "?", label: () => m.searchGroupHandbook() },
];

function SearchDialog(props: { hooks: SearchHooks; initial: string; close: (run?: () => void, external?: boolean) => void }): JSX.Element {
  const [query, setQuery] = createSignal(props.initial);
  const [active, setActive] = createSignal(0);
  const [lyrics, setLyrics] = createSignal<LyricText[]>([]);
  props.hooks
    .lyrics()
    .then(setLyrics)
    .catch(() => setLyrics([]));
  // A chunk of its own, loaded when the search opens first; without it, no handbook group.
  const [handbook, setHandbook] = createSignal<HandbookIndex | null>(null);
  import("virtual:handbook-index")
    .then((module) => setHandbook(() => module.default))
    .catch((error: unknown) => console.warn("handbook index:", error));
  const results = createMemo(() => searchResults(props.hooks, query(), lyrics(), handbook()));
  const words = () => parse(query()).words;
  createEffect(on(query, () => setActive(0)));
  let input!: HTMLInputElement;
  let list!: HTMLUListElement;

  const choose = (index: number) => {
    const result = results()[index];
    if (!result) return;
    remember(result.key);
    props.close(result.run, result.external);
  };
  const move = (to: number) => {
    const count = results().length;
    if (count === 0) return;
    const next = (to + count) % count;
    setActive(next);
    list.querySelector<HTMLElement>(`[data-index="${next}"]`)?.scrollIntoView({ block: "nearest" });
  };
  /** The first result of the next (1) or previous (-1) group. */
  const jumpGroup = (direction: 1 | -1) => {
    const list = results();
    if (list.length === 0) return;
    const group = list[active()]?.group;
    if (direction === 1) {
      const at = list.findIndex((r, k) => k > active() && r.group !== group);
      move(at < 0 ? 0 : at);
    } else {
      const starts = list.map((r, k) => (k === 0 || list[k - 1].group !== r.group ? k : -1)).filter((k) => k >= 0);
      const mine = starts.filter((k) => k <= active()).pop() ?? 0;
      const before = starts.filter((k) => k < mine).pop();
      move(before ?? starts[starts.length - 1]);
    }
  };
  const setPrefix = (prefix: string) => {
    const { rest, groups } = parse(query());
    const same = groups && PREFIXES[prefix] === groups;
    setQuery(same ? rest.trimStart() : `${prefix}${rest.trimStart()}`);
    input.focus();
  };

  return (
    <div
      class="search-backdrop"
      onMouseDown={(event) => {
        if (event.target === event.currentTarget) props.close();
      }}
    >
      <div class="search-dialog" role="dialog" aria-modal="true" aria-label={m.searchLabel()}>
        <div class="search-field">
          <Icon name="search" />
          <input
            ref={(element) => {
              input = element;
              queueMicrotask(() => {
                element.focus();
                element.setSelectionRange(element.value.length, element.value.length);
              });
            }}
            id="search-input"
            type="text"
            role="combobox"
            aria-expanded="true"
            aria-controls="search-results"
            aria-activedescendant={results().length > 0 ? `search-result-${active()}` : undefined}
            aria-label={m.searchLabel()}
            placeholder={m.searchPlaceholder()}
            autocomplete="off"
            spellcheck={false}
            value={query()}
            onInput={(event) => setQuery(event.currentTarget.value)}
            onKeyDown={(event) => {
              switch (event.key) {
                case "ArrowDown":
                  move(active() + 1);
                  break;
                case "ArrowUp":
                  move(active() - 1);
                  break;
                case "Tab":
                  jumpGroup(event.shiftKey ? -1 : 1);
                  break;
                case "Enter":
                  choose(active());
                  break;
                case "Escape":
                  props.close();
                  break;
                default:
                  return;
              }
              event.preventDefault();
              event.stopPropagation();
            }}
          />
          <kbd>Esc</kbd>
        </div>
        <div class="search-chips" role="group" aria-label={m.searchFilters()}>
          <For each={CHIPS}>
            {(chip) => (
              <button
                type="button"
                tabindex="-1"
                aria-pressed={parse(query()).groups === PREFIXES[chip.prefix]}
                onMouseDown={(event) => event.preventDefault()}
                onClick={() => setPrefix(chip.prefix)}
              >
                <kbd>{chip.prefix}</kbd> {chip.label()}
              </button>
            )}
          </For>
        </div>
        <ul class="search-results" id="search-results" role="listbox" aria-label={m.searchLabel()} ref={list}>
          <For each={results()}>
            {(result, index) => (
              <>
                <Show when={index() === 0 || results()[index() - 1].group !== result.group}>
                  <li class="search-group" role="presentation">
                    {groupTitle(result.group)}
                  </li>
                </Show>
                <li
                  id={`search-result-${index()}`}
                  class="search-result"
                  role="option"
                  data-index={index()}
                  data-key={result.key}
                  aria-selected={active() === index()}
                  onMouseMove={() => setActive(index())}
                  onMouseDown={(event) => event.preventDefault()}
                  onClick={() => choose(index())}
                >
                  <span class="search-result-label">
                    <Marked text={result.label} words={words()} />
                  </span>
                  <Show when={result.detail}>
                    <span class="search-result-detail">{result.detail}</span>
                  </Show>
                  <Show when={result.keys}>
                    <kbd class="search-result-keys">{result.keys}</kbd>
                  </Show>
                </li>
              </>
            )}
          </For>
        </ul>
        <Show when={results().length === 0}>
          <p class="search-none">{m.searchNothing()}</p>
        </Show>
        <p class="search-help">{m.searchHelp()}</p>
      </div>
    </div>
  );
}

export interface SearchControl {
  open(query?: string): void;
  close(): void;
  isOpen(): boolean;
}

/**
 * Turns the title bar's title into the search field and installs Ctrl+K. Returns the control.
 */
export function installSearch(button: HTMLElement, hooks: SearchHooks): SearchControl {
  const host = document.createElement("div");
  host.id = "search-host";
  document.body.append(host);
  const [openWith, setOpenWith] = createSignal<string | null>(null);
  let back: HTMLElement | null = null;
  const close = (run?: () => void, external = false) => {
    setOpenWith(null);
    const target = back;
    back = null;
    if (!run || external) target?.focus();
    run?.();
  };
  const control: SearchControl = {
    open(query = "") {
      if (openWith() !== null) return;
      back = document.activeElement as HTMLElement | null;
      setOpenWith(query);
    },
    close: () => close(),
    isOpen: () => openWith() !== null,
  };
  render(
    () => (
      <Show when={openWith() !== null}>
        <SearchDialog hooks={hooks} initial={openWith() ?? ""} close={close} />
      </Show>
    ),
    host,
  );
  button.addEventListener("click", () => control.open());
  window.addEventListener("keydown", (event) => {
    if (document.body.dataset.landing === "true") return;
    if (!matchesCommand(event, "search")) return;
    event.preventDefault();
    if (control.isOpen()) control.close();
    else control.open();
  });
  return control;
}
