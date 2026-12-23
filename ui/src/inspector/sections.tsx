// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The inspector's built-in sections. Other packages add theirs with `registerSection`:
//  - the editor core: rename, colour and notation options in "track.info", and the
//    "selection.*" sections that read `app.state.inspector` (it fills that with
//    `app.actions.setInspector`);
//  - the virtual instruments: a replacement for "track.sound" (`override: true`);
//  - tuning ("track.tuning") and playing style ("track.style") are registered below as hidden
//    until their packages exist.

import { For, onMount, Show } from "solid-js";
import type { AppStore } from "../app/store";
import { InsertPanel } from "../inserts";
import { m } from "../i18n";
import { Fader } from "../widgets/fader";
import { Knob } from "../widgets/knob";
import { createMixEditor } from "../widgets/mixeditor";
import { instrumentText, dbText, panText, TrackList } from "../tracks";
import { registerSection } from "../shell/registry";
import { registerSoundSection } from "../widgets/sound";

/** The track the inspector shows: the chosen one, else the first. */
const current = (app: AppStore) => app.state.selection.track ?? 0;
const hasTrack = (app: AppStore) => app.state.song.tracks[current(app)] !== undefined;

function typeName(app: AppStore): string {
  const info = app.state.song.tracks[current(app)];
  return info ? instrumentText(info) : "";
}

function SongInfo(props: { app: AppStore }) {
  return (
    <dl class="facts">
      <dt>{m.inspectorSongTitle()}</dt>
      <dd>{props.app.state.song.title || "–"}</dd>
      <Show when={props.app.state.song.fileName}>
        {(name) => (
          <>
            <dt>{m.inspectorSongFile()}</dt>
            <dd>{name()}</dd>
          </>
        )}
      </Show>
    </dl>
  );
}

function TrackInfo(props: { app: AppStore }) {
  const info = () => props.app.state.song.tracks[current(props.app)];
  return (
    <dl class="facts">
      <dt>{m.inspectorTrackName()}</dt>
      <dd>{info()?.name || m.trackUnnamed({ number: current(props.app) + 1 })}</dd>
      <dt>{m.inspectorTrackType()}</dt>
      <dd>{typeName(props.app)}</dd>
    </dl>
  );
}

function TrackMix(props: { app: AppStore }) {
  const track = () => current(props.app);
  const mix = () => props.app.state.mixer.tracks[track()];
  const change = props.app.actions.setMix;
  // A right-click on the fader or the knob: type an exact volume or pan.
  const editor = createMixEditor({
    name: () => props.app.state.song.tracks[track()]?.name || m.trackUnnamed({ number: track() + 1 }),
    volume: () => mix()?.volume ?? 0,
    pan: () => mix()?.pan ?? 0,
    onVolume: (volume) => change(track(), { volume }),
    onPan: (pan) => change(track(), { pan }),
    onLeave: props.app.actions.focusScore,
  });
  return (
    <div class="compact-mix">
      <div class="compact-controls">
        <Knob
          value={mix()?.pan ?? 0}
          label={m.mixPanKnob()}
          valueText={panText(mix()?.pan ?? 0)}
          onChange={(pan) => change(track(), { pan })}
          onLeave={props.app.actions.focusScore}
          onContextMenu={editor.open("pan")}
        />
        <button
          type="button"
          class="mix-toggle mute"
          aria-pressed={mix()?.mute ?? false}
          aria-label={m.mixMute()}
          title={m.mixMuteTooltip()}
          onClick={() => change(track(), { mute: !mix()?.mute })}
        >
          {m.mixMuteShort()}
        </button>
        <button
          type="button"
          class="mix-toggle solo"
          aria-pressed={mix()?.solo ?? false}
          aria-label={m.mixSolo()}
          title={m.mixSoloTooltip()}
          onClick={() => change(track(), { solo: !mix()?.solo })}
        >
          {m.mixSoloShort()}
        </button>
        <span class="compact-level">{dbText(mix()?.volume ?? 0)}</span>
      </div>
      <div class="compact-fader">
        <Fader
          value={mix()?.volume ?? 0}
          label={m.mixFader()}
          onChange={(volume) => change(track(), { volume })}
          onLeave={props.app.actions.focusScore}
          onContextMenu={editor.open("volume")}
        />
      </div>
      {editor.view()}
    </div>
  );
}

/** How many plugins a track or the master (`null`) has, for a strip's one line. */
function InsertsValue(props: { app: AppStore; track: number | null }) {
  // The list is read by the panel that shows it; this line may be there before it.
  onMount(() => void props.app.inserts.refresh());
  const count = () => props.app.inserts.of(props.track).length;
  return <>{count() === 0 ? m.inspectorNone() : String(count())}</>;
}

let registered = false;

export function registerBuiltinSections(): void {
  if (registered) return;
  registered = true;

  registerSection({
    id: "song.info",
    host: "inspector",
    group: "song",
    order: 10,
    title: () => m.inspectorSongInfo(),
    component: SongInfo,
  });
  registerSection({
    id: "song.tracks",
    host: "inspector",
    group: "song",
    order: 20,
    title: () => m.inspectorTracks(),
    value: (props) => <>{props.app.state.song.tracks.length}</>,
    component: (props) => (
      <TrackList
        tracks={() => props.app.state.song.tracks}
        onShow={(shown) => void props.app.actions.showTracks(shown)}
        onSelect={props.app.actions.selectTrack}
        onLeave={props.app.actions.focusScore}
      />
    ),
  });
  registerSection({
    id: "song.master",
    host: "inspector",
    group: "song",
    order: 30,
    title: () => m.inspectorMasterInserts(),
    value: (props) => <InsertsValue app={props.app} track={null} />,
    component: (props) => (
      <InsertPanel
        ctl={props.app.inserts}
        track={null}
        label={m.insertsOf({ track: m.insertsMaster() })}
        onClose={props.app.actions.focusScore}
      />
    ),
  });

  registerSection({
    id: "track.info",
    host: "inspector",
    group: "track",
    order: 10,
    title: () => m.inspectorTrackInfo(),
    when: hasTrack,
    // Extension point: the editor core adds rename, colour and notation options here.
    component: TrackInfo,
  });
  registerSection({
    id: "track.mix",
    host: "inspector",
    group: "track",
    order: 20,
    title: () => m.inspectorTrackMix(),
    value: (props) => <>{dbText(props.app.state.mixer.tracks[current(props.app)]?.volume ?? 0)}</>,
    when: hasTrack,
    component: TrackMix,
  });
  registerSection({
    id: "track.sound",
    host: "inspector",
    group: "track",
    order: 30,
    title: () => m.inspectorSound(),
    when: hasTrack,
    // Replaced by the virtual instruments' section (sound.tsx, registered below).
    component: () => <></>,
  });
  registerSoundSection();
  registerSection({
    id: "track.inserts",
    host: "inspector",
    group: "track",
    order: 40,
    title: () => m.inspectorInserts(),
    value: (props) => <InsertsValue app={props.app} track={current(props.app)} />,
    when: hasTrack,
    component: (props) => (
      <For each={[current(props.app)]}>
        {(track) => (
          <InsertPanel
            ctl={props.app.inserts}
            track={track}
            label={m.insertsOf({ track: props.app.state.song.tracks[track]?.name ?? "" })}
            onClose={props.app.actions.focusScore}
          />
        )}
      </For>
    ),
  });
  // Hidden until the packages that own them exist (the editor core: tuning; the virtual
  // instruments: playing style).
  registerSection({
    id: "track.tuning",
    host: "inspector",
    group: "track",
    order: 50,
    title: () => m.inspectorTuning(),
    when: () => false,
    component: () => <></>,
  });
  registerSection({
    id: "track.style",
    host: "inspector",
    group: "track",
    order: 60,
    title: () => m.inspectorStyle(),
    when: () => false,
    component: () => <></>,
  });
}
