// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The Edit panel's sections for the song and the track: the song's information, the track's
// name, colour and humanize amount, adding and removing tracks, notation and staves, tuning and capo.

import { createSignal, For, Show } from "solid-js";
import type { AppStore } from "../../app/store";
import { m } from "../../i18n";
import { openAddTrack, openChangeInstrument } from "./addtrack";
import { Check, Row, SelectField, SliderField, TextField } from "./fields";
import { change, useInspection } from "./inspection";

// ---- Song and track --------------------------------------------------------------------------

export function SongFields(props: { app: AppStore }) {
  const data = useInspection();
  const field = (key: "title" | "subtitle" | "artist" | "album" | "copyright" | "tabber", label: () => string) => (
    <TextField label={label()} value={data()?.song[key] ?? ""} onCommit={(v) => void change(props.app, { song: { [key]: v } })} />
  );
  return (
    <div class="edit-fields">
      {field("title", () => m.inspectorSongTitle())}
      {field("subtitle", () => m.inspectorSongSubtitle())}
      {field("artist", () => m.inspectorSongArtist())}
      {field("album", () => m.inspectorSongAlbum())}
      {field("copyright", () => m.inspectorSongCopyright())}
      {field("tabber", () => m.inspectorSongTabber())}
    </div>
  );
}

/** The Song tab's "Add track…": opens the Add Track dialog (#484). */
export function AddTrack(props: { app: AppStore }) {
  return (
    <div class="edit-fields">
      <button type="button" id="add-track-open" onClick={() => openAddTrack(props.app)}>
        {m.inspectorAddTrackOpen()}
      </button>
    </div>
  );
}

export function TrackFields(props: { app: AppStore }) {
  const data = useInspection(true);
  const track = () => data()?.track ?? null;
  return (
    <Show when={track()} fallback={<p class="pending">{m.inspectorNoTarget()}</p>}>
      {(t) => (
        <div class="edit-fields">
          <TextField label={m.inspectorTrackName()} value={t().name} onCommit={(name) => void change(props.app, { track: { name } }, true)} />
          <TextField
            label={m.inspectorTrackShortName()}
            value={t().shortName}
            onCommit={(shortName) => void change(props.app, { track: { shortName } }, true)}
          />
          <Row label={m.inspectorTrackColor()}>
            <input type="color" value={t().color} onChange={(event) => void change(props.app, { track: { color: event.currentTarget.value } }, true)} />
          </Row>
          <SliderField
            field="humanize"
            label={m.inspectorTrackHumanize()}
            sliderLabel={m.inspectorTrackHumanizeSlider()}
            min={0}
            max={100}
            step={1}
            value={t().humanize}
            onCommit={(humanize) => void change(props.app, { track: { track: t().id, humanize } }, true)}
          />
          <p class="pending">{m.inspectorTrackHumanizeHint()}</p>
          <button type="button" id="change-instrument-open" onClick={() => void openChangeInstrument(props.app)} title={m.inspectorChangeInstrumentTooltip()}>
            {m.inspectorChangeInstrument()}
          </button>
          <button
            type="button"
            onClick={() => void change(props.app, { removeTrack: t().id }, true)}
            title={m.inspectorRemoveTrackTooltip()}
          >
            {m.inspectorRemoveTrack()}
          </button>
        </div>
      )}
    </Show>
  );
}

/** The track's notation and staves (issue #141): standard notation and tab for tracks with
 *  strings, single or grand staff for any but drums, guitars and basses (#553; the engine's
 *  `tracks::takes_grand_staff`). */
export function NotationFields(props: { app: AppStore }) {
  const data = useInspection(true);
  const track = () => data()?.track ?? null;
  return (
    <Show when={track()} fallback={<p class="pending">{m.inspectorNoTarget()}</p>}>
      {(t) => {
        const fretted = () => t().instrument.kind === "fretted" && (t().staves[0]?.tuning.length ?? 0) > 0;
        const setNotation = (standard: boolean, tab: boolean) => {
          if (standard || tab) void change(props.app, { track: { track: t().id, notation: { standard, tab } } }, true);
        };
        const guitarOrBass = () => t().instrument.program >= 24 && t().instrument.program <= 39;
        const grandStaff = () => t().instrument.kind === "pitched" || (t().instrument.kind === "fretted" && !guitarOrBass());
        // Neither ticked shows standard notation; the last one ticked can't be cleared.
        const standard = () => t().notation.standard || !t().notation.tab;
        return (
          <div class="edit-fields">
            <Show when={fretted()}>
              <Check
                label={m.inspectorNotationStandard()}
                value={standard()}
                disabled={!t().notation.tab}
                title={!t().notation.tab ? m.inspectorNotationOneNeeded() : undefined}
                onCommit={(on) => setNotation(on, t().notation.tab)}
              />
              <Check
                label={m.inspectorNotationTab()}
                value={t().notation.tab}
                disabled={t().notation.tab && !standard()}
                title={t().notation.tab && !standard() ? m.inspectorNotationOneNeeded() : undefined}
                onCommit={(on) => setNotation(standard(), on)}
              />
            </Show>
            <Show when={grandStaff() || t().staves.length > 1}>
              <SelectField
                label={m.inspectorStaves()}
                value={t().staves.length > 1 ? "grand" : "single"}
                options={[
                  ["single", m.inspectorStavesSingle()],
                  ["grand", m.inspectorStavesGrand()],
                ]}
                onCommit={(v) => void change(props.app, { track: { track: t().id, grandStaff: v === "grand" } }, true)}
              />
              <p class="pending">{m.inspectorStavesHint()}</p>
            </Show>
          </div>
        );
      }}
    </Show>
  );
}

const NOTE_NAMES = ["C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B"];
const noteName = (midi: number): string => `${NOTE_NAMES[midi % 12]}${Math.floor(midi / 12) - 1}`;

export function TuningFields(props: { app: AppStore }) {
  const data = useInspection(true);
  const [keep, setKeep] = createSignal<"frets" | "pitches">("pitches");
  const staff = () => data()?.track?.staves[0] ?? null;
  const setString = (strings: number[]) => {
    const s = staff();
    if (s) void change(props.app, { tuning: { staff: s.id, strings, keep: keep() } }, true);
  };
  return (
    <Show when={staff()}>
      {(s) => (
        <div class="edit-fields">
          <For each={s().tuning.map((midi, k) => ({ midi, k })).reverse()}>
            {({ midi, k }) => (
              <Row label={m.inspectorString({ n: k + 1, note: noteName(midi) })}>
                <span class="edit-stepper">
                  <button type="button" aria-label={m.inspectorLower()} onClick={() => setString(s().tuning.map((v, j) => (j === k ? Math.max(0, v - 1) : v)))}>
                    −
                  </button>
                  <output>{midi}</output>
                  <button type="button" aria-label={m.inspectorRaise()} onClick={() => setString(s().tuning.map((v, j) => (j === k ? Math.min(127, v + 1) : v)))}>
                    +
                  </button>
                </span>
              </Row>
            )}
          </For>
          <div class="edit-buttons">
            <button type="button" onClick={() => setString([...s().tuning, Math.max(0, s().tuning[s().tuning.length - 1] + 5)])} disabled={s().tuning.length >= 12}>
              {m.inspectorAddString()}
            </button>
            <button type="button" onClick={() => setString(s().tuning.slice(0, -1))} disabled={s().tuning.length <= 1}>
              {m.inspectorRemoveString()}
            </button>
          </div>
          <SelectField
            label={m.inspectorKeep()}
            value={keep()}
            options={[
              ["pitches", m.inspectorKeepPitches()],
              ["frets", m.inspectorKeepFrets()],
            ]}
            onCommit={(v) => setKeep(v as "frets" | "pitches")}
          />
          <Row label={m.inspectorCapo()}>
            <input
              type="number"
              min="0"
              max="30"
              value={s().capo}
              onChange={(event) =>
                void change(props.app, { capo: { staff: s().id, fret: Number(event.currentTarget.value), keep: keep() } }, true)
              }
            />
          </Row>
        </div>
      )}
    </Show>
  );
}
