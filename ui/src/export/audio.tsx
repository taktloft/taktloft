// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The audio export's options (#157, Guitar Pro's "Export → Audio"): the file type and its
// quality, what to export (the whole song, the selected bars or the loop), the mix or one file
// per track, with or without the metronome and the count-in. The engine renders
// (player::export); this only builds the request.

import { For, type JSX } from "solid-js";
import type { AudioExportRequest, AudioFormat } from "../bridge/transport";
import { m } from "../i18n";
import type { FormatOptions, OptionsProps } from "./choices";
import { barNumber } from "../barnumbers";

type Range = "song" | "selection" | "loop";

interface AudioChoices {
  format: AudioFormat;
  /** Per file type: bits per sample, kbit/s or Vorbis' quality level. */
  quality: Record<AudioFormat, number>;
  range: Range;
  perTrack: boolean;
  metronome: boolean;
  countIn: boolean;
}

const FILE_TYPES: [AudioFormat, string][] = [
  ["wav", "WAV"],
  ["flac", "FLAC"],
  ["mp3", "MP3"],
  ["ogg", "Ogg Vorbis"],
];

/** The qualities of a file type: value and label. The first number of a Vorbis quality is its
 *  level, the second its nominal stereo bit rate. */
const QUALITIES: Record<AudioFormat, () => [number, string][]> = {
  wav: () => [
    [16, m.exportAudioBits16()],
    [24, m.exportAudioBits24()],
    [32, m.exportAudioBitsFloat()],
  ],
  flac: () => [
    [16, m.exportAudioBits16()],
    [24, m.exportAudioBits24()],
  ],
  mp3: () => [128, 192, 256, 320].map((kbps) => [kbps, m.exportAudioKbps({ kbps })]),
  ogg: () => [[4, 128], [6, 192], [8, 256], [10, 500]].map(([quality, kbps]) => [quality!, m.exportAudioOggQuality({ quality: quality!, kbps: kbps! })]),
};
const DEFAULT_QUALITY: Record<AudioFormat, number> = { wav: 24, flac: 24, mp3: 320, ogg: 6 };

/** The choices a song's data holds, with defaults for the rest. */
function audioChoices(kept: FormatOptions): AudioChoices {
  const quality = (typeof kept.quality === "object" && kept.quality !== null ? kept.quality : {}) as Record<string, unknown>;
  const level = (type: AudioFormat): number => QUALITIES[type]().find(([value]) => value === quality[type])?.[0] ?? DEFAULT_QUALITY[type];
  return {
    format: FILE_TYPES.find(([type]) => type === kept.format)?.[0] ?? "wav",
    quality: { wav: level("wav"), flac: level("flac"), mp3: level("mp3"), ogg: level("ogg") },
    range: kept.range === "selection" || kept.range === "loop" ? kept.range : "song",
    perTrack: kept.perTrack === true,
    metronome: kept.metronome === true,
    countIn: kept.countIn === true,
  };
}

/** What the export starts with each time the window opens: a loop is what plays, so it is what
 *  is exported; else the whole song. */
export const audioStart = (loop: [number, number] | null): FormatOptions => ({ range: loop ? "loop" : "song" });

export function audioRequest(kept: FormatOptions, name: string, bars: Pick<OptionsProps, "selection" | "loop">): AudioExportRequest {
  const { format, quality, range, perTrack, metronome, countIn } = audioChoices(kept);
  const span = range === "song" ? null : bars[range];
  return {
    format,
    bits: format === "flac" ? quality.flac : quality.wav,
    kbps: quality.mp3,
    quality: quality.ogg,
    from: span ? span[0] : 0,
    until: span ? span[1] + 1 : null,
    metronome,
    countIn,
    perTrack,
    metronomeName: m.exportAudioMetronomeFile(),
    name,
  };
}

export function AudioOptions(props: OptionsProps): JSX.Element {
  const now = () => audioChoices(props.value);
  const bars = (span: [number, number]) => ({ first: barNumber(span[0]), last: barNumber(span[1]) });
  const ranges = (): [Range, string, boolean][] => [
    ["song", m.exportAudioWhole(), true],
    ["selection", props.selection ? m.exportAudioSelection(bars(props.selection)) : m.exportAudioNoSelection(), props.selection !== null],
    ["loop", props.loop ? m.exportAudioLoop(bars(props.loop)) : m.exportAudioNoLoop(), props.loop !== null],
  ];
  const Check = (check: { id: "metronome" | "countIn"; label: string }) => (
    <label class="export-choice">
      <input type="checkbox" id={`export-audio-${check.id}`} checked={now()[check.id]} onChange={(event) => props.set({ [check.id]: event.currentTarget.checked })} />
      {check.label}
    </label>
  );
  return (
    <>
      <section>
        <h3>{m.exportAudioFormat()}</h3>
        <label class="export-field">
          {m.exportAudioFileType()}
          <select id="export-audio-type" onChange={(event) => props.set({ format: event.currentTarget.value })}>
            <For each={FILE_TYPES}>{([value, label]) => <option value={value} selected={value === now().format}>{label}</option>}</For>
          </select>
        </label>
        <label class="export-field">
          {m.exportAudioQuality()}
          <select
            id="export-audio-quality"
            onChange={(event) => props.set({ quality: { ...now().quality, [now().format]: Number(event.currentTarget.value) } })}
          >
            <For each={QUALITIES[now().format]()}>{([value, label]) => <option value={value} selected={value === now().quality[now().format]}>{label}</option>}</For>
          </select>
        </label>
      </section>
      <fieldset>
        <legend>{m.exportAudioRange()}</legend>
        <For each={ranges()}>
          {([value, label, enabled]) => (
            <label class="export-choice">
              <input type="radio" name="export-audio-range" value={value} disabled={!enabled} checked={now().range === value} onChange={() => props.set({ range: value })} />
              {label}
            </label>
          )}
        </For>
      </fieldset>
      <fieldset>
        <legend>{m.exportFiles()}</legend>
        <For each={[[false, "mix", m.exportAudioMix()], [true, "tracks", m.exportAudioPerTrack()]] as const}>
          {([perTrack, value, label]) => (
            <label class="export-choice">
              <input type="radio" name="export-audio-files" value={value} checked={now().perTrack === perTrack} onChange={() => props.set({ perTrack })} />
              {label}
            </label>
          )}
        </For>
        <Check id="metronome" label={m.exportAudioMetronome()} />
        <Check id="countIn" label={m.exportAudioCountIn()} />
      </fieldset>
    </>
  );
}
