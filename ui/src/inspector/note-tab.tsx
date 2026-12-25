// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The Edit panel's Note tab (issue #99, M1; issue #106): what was the edit palette and the
// inspector's selection group, in one place. Top to bottom: where the cursor is, the actions
// (beats, clipboard), the note value, voice and strum, the dynamic, the techniques (More opens
// the rest in place, Less closes them; remembered), pitch, and the details: the kind of an
// active technique, the bend, and folded rows for the whammy bar, the text, the chord and
// the lyrics.
// Every tile shows what the selected notes have (widgets/edit-tiles.tsx). The focus
// layout's More… shows this tab in a popover (focus.tsx).

import { createSignal, type JSX, Show } from "solid-js";
import { BEND_AMOUNTS, BEND_KINDS, RASGUEADO_NAMES, WHAMMY_AMOUNTS, WHAMMY_KINDS, type Inspection, type NotesJson, type RasgueadoName } from "../bridge/api";
import type { AppStore } from "../app/store";
import { editorApi } from "../editor-api";
import { m } from "../i18n";
import { lyricLine } from "../lyrics";
import { PaletteButtons, TILES } from "../widgets/edit-tiles";
import { PaletteButton, Toolbar } from "../widgets/palette";
import { TupletTile } from "../widgets/edit/tuplet";
import { registerSection } from "../shell/registry";
import { shortcutLabel } from "../shortcuts";
import {
  bendKindLabel,
  change,
  ChordFields,
  CurveFields,
  EditCurveButton,
  LyricsFields,
  StrumFields,
  TextFields,
  SelectField,
  Toggles,
  shownText,
  useInspection,
  whammyKindLabel,
} from "../widgets/edit-sections";
import { SectionLine, useEditLayout } from "./line";
import { barNumber } from "../barnumbers";

function remembered(key: string): boolean {
  try {
    return localStorage.getItem(key) === "true";
  } catch {
    return false;
  }
}

function remember(key: string, value: boolean): void {
  try {
    if (value) localStorage.setItem(key, "true");
    else localStorage.removeItem(key);
  } catch {
    // Only a preference.
  }
}

const [moreOpen, setMoreOpen] = createSignal(remembered("editMoreTechniques"));

/** A group: a small uppercase title (with something on its right), then its tiles. */
export function TileGroup(props: { id: string; title: string; columns: number; aside?: JSX.Element; children: JSX.Element }) {
  return (
    <section class="palette-group" data-group={props.id}>
      <h2>
        <span>{props.title}</span>
        {props.aside}
      </h2>
      <Toolbar label={props.title} columns={props.columns}>
        {props.children}
      </Toolbar>
    </section>
  );
}

/** "Guitar 1 › Bar 3 › Voice 1", or what is selected: "Bars 3–5 · 6 beats · 18 notes". */
export function Breadcrumb(props: { app: AppStore; data: Inspection | null; level: "note" | "bar" }) {
  const parts = (): string[] => {
    const d = props.data;
    if (!d) return [];
    const at = editorApi().cursorAt();
    const track = at ? props.app.state.song.tracks[at.track]?.name || m.trackUnnamed({ number: at.track + 1 }) : "";
    const target = editorApi().target();
    const selected = editorApi().selectedTrackBars();
    if (target && "selection" in target && selected) {
      const [first, last] = selected.bars;
      const bars = first === last ? m.editCrumbBar({ n: barNumber(first) }) : m.editCrumbBars({ first: barNumber(first), last: barNumber(last) });
      const counts =
        props.level === "note" && d.beats
          ? [m.editCrumbBeats({ count: d.beats.count }), ...(d.notes ? [m.editCrumbNotes({ count: d.notes.count })] : [])]
          : [];
      return [[bars, ...counts].join(" · ")];
    }
    const out = [track];
    if (d.bar) out.push(m.editCrumbBar({ n: barNumber(d.bar.index) }));
    if (props.level === "note" && target && "cursor" in target) out.push(m.editCrumbVoice({ n: target.cursor.voice + 1 }));
    return out.filter((p) => p !== "");
  };
  return (
    <p class="edit-crumbs" data-field="crumbs">
      {parts().map((part, k) => (
        <>
          {k > 0 ? <span class="edit-crumb-separator" aria-hidden="true"> › </span> : null}
          <span>{part}</span>
        </>
      ))}
    </p>
  );
}

/** The kinds of the techniques that are on, and the bend: shown only when they matter. */
function Details(props: { app: AppStore; notes: NotesJson | null; data: Inspection | null }) {
  const notes = () => props.notes;
  const slide = () => notes()?.slide;
  const harmonic = () => notes()?.harmonic;
  const accent = () => notes()?.accent;
  const beats = () => props.data?.beats ?? null;
  const set = (noteEffects: NonNullable<Parameters<typeof change>[1]["noteEffects"]>) => void change(props.app, { noteEffects });
  return (
    <section class="palette-group edit-details" data-group="details">
      <h2>
        <span>{m.editDetails()}</span>
      </h2>
      <div class="edit-fields">
        <Show when={beats()?.strum}>{(strum) => <StrumFields app={props.app} strum={strum()} />}</Show>
        <Show when={slide() && slide() !== "none" && slide() !== "mixed"}>
          <Toggles
            label={m.editSlideKind()}
            items={[
              { text: m.inspectorSlideShift(), title: m.inspectorSlideShift(), pressed: slide() === "shift", onToggle: () => set({ slide: "shift" }) },
              { text: m.inspectorSlideLegato(), title: m.inspectorSlideLegato(), pressed: slide() === "legato", onToggle: () => set({ slide: "legato" }) },
            ]}
          />
        </Show>
        <Show when={accent() && accent() !== "none" && accent() !== "mixed"}>
          <Toggles
            label={m.editAccentKind()}
            items={[
              { text: m.inspectorAccent(), title: m.inspectorAccent(), pressed: accent() === "accent", onToggle: () => set({ accent: "accent" }) },
              { text: m.inspectorHeavyAccent(), title: m.inspectorHeavyAccent(), pressed: accent() === "heavy", onToggle: () => set({ accent: "heavy" }) },
            ]}
          />
        </Show>
        <Show when={harmonic() !== undefined && harmonic() !== null}>
          <SelectField
            label={m.editHarmonicKind()}
            value={String(harmonic())}
            options={[
              ["natural", m.inspectorHarmonicNatural()],
              ["artificial", m.inspectorHarmonicArtificial()],
              ["pinch", m.inspectorHarmonicPinch()],
            ]}
            onCommit={(kind) => set({ harmonic: kind })}
          />
        </Show>
        <Show when={beats()?.rasgueado}>
          {(pattern) => (
            <SelectField
              label={m.editRasgueado()}
              value={pattern()}
              options={RASGUEADO_NAMES.map((name) => [name, rasgueadoLabel(name)])}
              onCommit={(rasgueado) => void change(props.app, { beatEffects: { rasgueado: rasgueado as RasgueadoName } })}
            />
          )}
        </Show>
        <Show when={notes()}>
          {(n) => (
            <>
              <CurveFields
                id="bend"
                label={m.inspectorBend()}
                amountLabel={m.inspectorBendAmount()}
                value={n().bendPreset}
                kinds={BEND_KINDS}
                kindLabel={bendKindLabel}
                amounts={BEND_AMOUNTS}
                defaultAmount={100}
                onCommit={(bendPreset) => set({ bendPreset })}
              />
              <EditCurveButton app={props.app} kind="bend" />
            </>
          )}
        </Show>
      </div>
      <Fold id="note.whammy" title={m.inspectorWhammy()} summary={() => whammySummary(props.data)}>
        <Show when={beats()}>
          {(b) => (
            <div class="edit-fields">
              <CurveFields
                id="whammy"
                label={m.inspectorWhammy()}
                amountLabel={m.inspectorWhammyAmount()}
                value={b().whammy}
                kinds={WHAMMY_KINDS}
                kindLabel={whammyKindLabel}
                amounts={WHAMMY_AMOUNTS}
                defaultAmount={100}
                onCommit={(whammy) => void change(props.app, { beatEffects: { whammy } })}
              />
              <EditCurveButton app={props.app} kind="whammy" />
            </div>
          )}
        </Show>
      </Fold>
      <Fold id="note.text" title={m.textTitle()} summary={() => shownText(props.data) ?? m.inspectorMixed()}>
        <TextFields app={props.app} />
      </Fold>
      <Fold id="note.chord" title={m.inspectorChord()} summary={() => chordSummary(props.data)}>
        <ChordFields app={props.app} />
      </Fold>
      <Fold id="note.lyrics" title={m.inspectorLyrics()} summary={() => lyricsSummary(props.data)}>
        <LyricsFields app={props.app} />
      </Fold>
    </section>
  );
}

/** "ami, triplet": the fingers of a rasgueado, and which rhythm where there are two. */
function rasgueadoLabel(name: RasgueadoName): string {
  const [fingers = name, rhythm] = name.split("_");
  if (!RASGUEADO_NAMES.some((n) => n === `${fingers}_2`)) return fingers;
  return rhythm === "2" ? m.editRasgueadoShortLong({ fingers }) : m.editRasgueadoTriplet({ fingers });
}

const FOLDS_KEY = "editFolds";

function foldsOpen(): Record<string, boolean> {
  try {
    return JSON.parse(localStorage.getItem(FOLDS_KEY) ?? "{}") as Record<string, boolean>;
  } catch {
    return {};
  }
}

/** A rare group folded to one line with its value; whether it is open is remembered. */
export function Fold(props: { id: string; title: string; summary?: () => string; children: JSX.Element }) {
  const layout = useEditLayout();
  // A strip has no height to unfold into: the row opens its controls beside itself.
  const folding = () => (
    <details
      class="edit-fold"
      data-section={props.id}
      open={foldsOpen()[props.id] ?? false}
      onToggle={(event) => {
        const next = { ...foldsOpen(), [props.id]: event.currentTarget.open };
        try {
          localStorage.setItem(FOLDS_KEY, JSON.stringify(next));
        } catch {
          // Only a preference.
        }
      }}
    >
      <summary>
        <span>{props.title}</span>
        <Show when={props.summary?.()}>
          <span class="edit-fold-value">{props.summary?.()}</span>
        </Show>
      </summary>
      <div class="edit-fold-body">{props.children}</div>
    </details>
  );
  return (
    <Show when={layout().shape === "strip"} fallback={folding()}>
      <SectionLine id={props.id} title={props.title} value={props.summary?.()}>
        <div class="edit-fold-body">{props.children}</div>
      </SectionLine>
    </Show>
  );
}

function whammySummary(d: Inspection | null): string {
  const w = d?.beats?.whammy;
  if (w === undefined) return "";
  if (w === "mixed") return m.inspectorMixed();
  return w === null ? m.inspectorNone() : w.kind === "custom" ? m.inspectorCustom() : whammyKindLabel(w.kind);
}

function chordSummary(d: Inspection | null): string {
  const id = d?.beats?.chord;
  if (id === undefined) return "";
  if (id === "mixed") return m.inspectorMixed();
  if (id === null) return m.inspectorChordNone();
  return d?.chords?.find((c) => c.id === id)?.name || m.inspectorChordUnnamed();
}

function lyricsSummary(d: Inspection | null): string {
  const lyrics = d?.beats?.lyrics;
  if (!lyrics || lyrics === "mixed") return "";
  const text = lyrics[lyricLine()] ?? "";
  return text ? m.editLyricsSummary({ line: lyricLine() + 1, text }) : "";
}

/** The Note tab. */
export function NoteTab(props: { app: AppStore }): JSX.Element {
  const data = useInspection();
  const [pasteOpen, setPasteOpen] = createSignal(false);
  const toggleMore = () => {
    setMoreOpen(!moreOpen());
    remember("editMoreTechniques", moreOpen());
  };
  return (
    <div class="note-tab">
      <Show when={data()?.beats} fallback={<p class="pending">{m.editNoCursor()}</p>}>
        <Breadcrumb app={props.app} data={data()} level="note" />
        <TileGroup id="actions" title={m.editActions()} columns={6}>
          <PaletteButtons items={TILES.noteActions} />
          <PaletteButton
            label={() => m.editPasteMore()}
            text={() => "▾"}
            pressed={pasteOpen}
            onPress={() => setPasteOpen(!pasteOpen())}
          />
          <Show when={pasteOpen()}>
            <PaletteButtons items={TILES.pasteMore.map((item) => ({ ...item, span: 2 }))} />
          </Show>
        </TileGroup>
        <TileGroup
          id="durations"
          title={m.paletteDurations()}
          columns={7}
          aside={
            <span class="palette-aside">
              <Toolbar label={m.editShorterLonger()} columns={2}>
                <PaletteButtons items={TILES.shorterLonger} />
              </Toolbar>
            </span>
          }
        >
          <PaletteButtons items={TILES.durations} />
          <TupletTile />
          <PaletteButtons items={TILES.restAndTie} />
          <PaletteButtons items={TILES.slash} />
        </TileGroup>
        <div class="palette-pair">
          <TileGroup
            id="voice"
            title={m.paletteVoice()}
            columns={4}
            aside={
              <Show when={shortcutLabel("voice1")}>
                <kbd class="palette-hint">{`${shortcutLabel("voice1")}…4`}</kbd>
              </Show>
            }
          >
            <PaletteButtons items={TILES.voices} />
          </TileGroup>
          <TileGroup id="strum" title={m.paletteStrum()} columns={2}>
            <PaletteButtons items={TILES.strums} />
          </TileGroup>
        </div>
        <TileGroup id="dynamics" title={m.paletteDynamics()} columns={8}>
          <PaletteButtons items={TILES.dynamics} />
        </TileGroup>
        <TileGroup id="effects" title={m.paletteTechnique()} columns={4}>
          <PaletteButtons items={TILES.effects} />
          <Show when={moreOpen()}>
            <PaletteButtons items={TILES.moreEffects} />
          </Show>
          {/* One tile for More and Less, so the focus stays on it. */}
          <PaletteButton
            label={() => (moreOpen() ? m.paletteLessEffects() : m.paletteMoreEffects())}
            text={() => (moreOpen() ? m.paletteShortLess() : m.paletteShortMore())}
            expanded={moreOpen}
            onPress={toggleMore}
          />
        </TileGroup>
        <TileGroup id="pitch" title={m.palettePitch()} columns={2}>
          <PaletteButtons items={TILES.pitch} />
        </TileGroup>
        <Details app={props.app} notes={data()?.notes ?? null} data={data()} />
      </Show>
    </div>
  );
}

/** The Bar tab's actions: insert, delete, duplicate. */
export function BarActions(props: { app: AppStore }): JSX.Element {
  const data = useInspection();
  return (
    <Show when={data()?.bar} fallback={<p class="pending">{m.editNoCursor()}</p>}>
      <Breadcrumb app={props.app} data={data()} level="bar" />
      <TileGroup id="bar" title={m.editActions()} columns={3}>
        <PaletteButtons items={TILES.barActions} />
      </TileGroup>
    </Show>
  );
}

let registered = false;

/** Registers the Note tab's tiles and the Bar tab's actions (the editor core). */
export function registerNoteTab(): void {
  if (registered) return;
  registered = true;
  registerSection({
    id: "note.tiles",
    host: "inspector",
    group: "note",
    order: 10,
    title: () => m.editTabNote(),
    plain: true,
    component: (p) => <NoteTab app={p.app} />,
  });
  registerSection({
    id: "bar.actions",
    host: "inspector",
    group: "bar",
    order: 10,
    title: () => m.editActions(),
    plain: true,
    component: (p) => <BarActions app={p.app} />,
  });
}
