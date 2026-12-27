// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The Edit panel's Note tab (issue #99, M1; issue #106): what was the edit palette and the
// inspector's selection group, in one place. Top to bottom: where the cursor is, the actions
// (beats, clipboard), then the signs by topic (#205): note values, techniques, strums, marks,
// dynamics; the most used have a tile, and each group's ▾ has all of them with their names. Then
// the voice, pitch, and the details: how a strum is played, and folded rows for the bend and
// whammy bar, the text, the chord and the lyrics.
// Every tile shows what the selected notes have (widgets/edit-tiles.tsx). The focus
// layout's More… shows this tab in a popover (focus.tsx).

import { type JSX, Show } from "solid-js";
import { BEND_AMOUNTS, BEND_KINDS, RASGUEADO_NAMES, WHAMMY_AMOUNTS, WHAMMY_KINDS, type Inspection, type NotesJson, type RasgueadoName } from "../bridge/api";
import type { AppStore } from "../app/store";
import { editorApi } from "../editor-api";
import { m } from "../i18n";
import { lyricLine } from "../lyrics";
import { PaletteButtons, TILES } from "../widgets/edit-tiles";
import { TileGroup } from "../widgets/palette";
import { MoreTile } from "../widgets/sign-menu";
import { anyTuplet, nestedTuplet, TupletTile } from "../widgets/edit/tuplet";
import { registerSection } from "../shell/registry";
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
  shownText,
  useInspection,
  whammyKindLabel,
} from "../widgets/edit-sections";
import { SectionLine, useEditLayout } from "./line";
import { barNumber } from "../barnumbers";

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

/** What the selected beats have beyond their signs: how a strum is played, curves and words. */
function Details(props: { app: AppStore; notes: NotesJson | null; data: Inspection | null }) {
  const notes = () => props.notes;
  const beats = () => props.data?.beats ?? null;
  return (
    <section class="palette-group edit-details" data-group="details">
      <div class="edit-fields">
        <Show when={beats()?.strum}>{(strum) => <StrumFields app={props.app} strum={strum()} />}</Show>
        <Show when={gracePlays(props.data)}>
          {(grace) => (
            <SelectField
              label={m.editGracePlays()}
              value={grace()}
              options={[
                ["before", m.editGraceBefore()],
                ["on", m.editGraceOn()],
              ]}
              onCommit={(grace) => void change(props.app, { beatEffects: { grace: grace as "before" | "on" } })}
            />
          )}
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
      </div>
      <Fold id="note.curves" title={m.editBendWhammy()} summary={() => curvesSummary(props.data)}>
        <div class="edit-fields">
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
                  onCommit={(bendPreset) => void change(props.app, { noteEffects: { bendPreset } })}
                />
                <EditCurveButton app={props.app} kind="bend" />
              </>
            )}
          </Show>
          <Show when={beats()}>
            {(b) => (
              <>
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
              </>
            )}
          </Show>
        </div>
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

/** When the selected grace notes play; null if other notes are selected as well. */
function gracePlays(data: Inspection | null): "before" | "on" | null {
  const grace = data?.beats?.grace;
  return grace === "before" || grace === "on" ? grace : null;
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

/** "None", or the kinds of the bend and the whammy bar that are there. */
function curvesSummary(d: Inspection | null): string {
  const bend = d?.notes?.bendPreset;
  const whammy = d?.beats?.whammy;
  if (bend === undefined && whammy === undefined) return "";
  const parts = [
    bend && (bend === "mixed" ? m.inspectorMixed() : bend.kind === "custom" ? m.inspectorBend() : bendKindLabel(bend.kind)),
    whammy && (whammy === "mixed" ? m.inspectorMixed() : whammy.kind === "custom" ? m.inspectorWhammy() : whammyKindLabel(whammy.kind)),
  ].filter(Boolean);
  return parts.length > 0 ? parts.join(" · ") : m.inspectorNone();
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
  return (
    <div class="note-tab">
      <Show when={data()?.beats} fallback={<p class="pending">{m.editNoCursor()}</p>}>
        <Breadcrumb app={props.app} data={data()} level="note" />
        <TileGroup id="actions" title={m.editActions()} columns={6} plain>
          <PaletteButtons items={TILES.noteActions} />
          <MoreTile group={m.signsPaste()} rare={TILES.pasteMore} />
        </TileGroup>
        <TileGroup id="durations" title={m.paletteDurations()} columns={8}>
          <PaletteButtons items={TILES.durations} />
          <TupletTile />
          <PaletteButtons items={TILES.slash} />
          <MoreTile
            group={m.paletteDurations()}
            used={[...TILES.durations, anyTuplet, ...TILES.slash]}
            rare={[...TILES.moreDurations, nestedTuplet]}
          />
        </TileGroup>
        <TileGroup id="effects" title={m.paletteTechnique()} columns={7}>
          <PaletteButtons items={TILES.effects} />
          <MoreTile group={m.paletteTechnique()} used={TILES.effects} rare={TILES.moreEffects} />
        </TileGroup>
        <TileGroup id="strum" title={m.paletteStrum()} columns={7}>
          <PaletteButtons items={TILES.strums} />
          <MoreTile group={m.paletteStrum()} used={TILES.strums} rare={TILES.moreStrums} />
        </TileGroup>
        <TileGroup id="marks" title={m.paletteMarks()} columns={8}>
          <PaletteButtons items={TILES.marks} />
          <MoreTile group={m.paletteMarks()} used={TILES.marks} rare={TILES.moreMarks} />
        </TileGroup>
        <TileGroup id="dynamics" title={m.paletteDynamics()} columns={8}>
          <PaletteButtons items={TILES.dynamics} />
        </TileGroup>
        <TileGroup id="voice" title={m.paletteVoice()} columns={4}>
          <PaletteButtons items={TILES.voices} />
        </TileGroup>
        <TileGroup id="pitch" title={m.palettePitch()} columns={6}>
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
      <TileGroup id="bar" title={m.editActions()} columns={3} plain>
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
