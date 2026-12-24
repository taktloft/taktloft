// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Where the sound comes out (#203): the devices there are, the user's choice (kept on this
// computer like every setting, sent to the player when Taktloft starts and when it changes) and
// the message when the choice can't be had. The player falls back by itself (crates/player,
// output.rs).

import { createSignal } from "solid-js";
import type { AudioOutput, OutputChoice, OutputProblem, Transport } from "../bridge/transport";
import { m } from "../i18n";
import { asWarning } from "../messagestack";
import type { ShowMessage } from "../messagestackview";

/** The devices and what is wrong with the choice, as the player last said; null before. */
const [output, setOutput] = createSignal<AudioOutput | null>(null, {
  equals: (a, b) => JSON.stringify(a) === JSON.stringify(b),
});
export const audioOutput = output;
/** Whether the computer has devices for one program alone (Windows). A signal of its own: which
 * settings are shown follows it, and must not follow every change of the output. */
const [canBeExclusive, setCanBeExclusive] = createSignal(false);
export { canBeExclusive };

function show(state: AudioOutput): void {
  setOutput(state);
  setCanBeExclusive(state.canBeExclusive);
}

/** Whether music plays (the test sound would cut into it). */
export const [musicPlaying, setMusicPlaying] = createSignal(false);

/** The buffer sizes to choose from, in samples; 0 is the device's own. */
export const BUFFER_SIZES = [0, 64, 128, 256, 512, 1024, 2048];

/** What a device setting holds for the system's default device. */
export const DEFAULT_DEVICE = "system";

/** A chosen device as its setting keeps it: its ID, and its name to say which one is missing. */
export function deviceValue(id: string, name: string): string {
  return JSON.stringify([id, name]);
}

export function parseDevice(value: string): { id: string; name: string } | null {
  try {
    const [id, name] = JSON.parse(value) as unknown[];
    return typeof id === "string" && typeof name === "string" ? { id, name } : null;
  } catch {
    return null; // "system", or nothing usable
  }
}

/** The devices to choose from: the default, those there are, and the chosen one if it is gone. */
export function deviceOptions(state: AudioOutput | null, chosen: string): { value: string; label: () => string }[] {
  const options = [
    { value: DEFAULT_DEVICE, label: () => (state?.default ? m.audioDefaultDevice({ device: state.default }) : m.audioDefault()) },
    ...(state?.devices ?? []).map((d) => {
      const value = deviceValue(d.id, d.name);
      return { value, label: () => d.name };
    }),
  ];
  const device = parseDevice(chosen);
  if (device && !options.some((o) => o.value === chosen)) {
    options.push({ value: chosen, label: () => (state ? m.audioDeviceMissing({ device: device.name }) : device.name) });
  }
  return options;
}

export function bufferLabel(frames: number, sampleRate: number | null | undefined): string {
  if (frames === 0) return m.audioBufferAutomatic();
  const ms = (frames / (sampleRate || 48000)) * 1000;
  return m.audioBufferSize({ frames, ms: ms.toFixed(1) });
}

export function problemText(problem: OutputProblem): string {
  const { wanted, device } = problem;
  switch (problem.kind) {
    case "device":
      return m.audioProblemDevice({ wanted, device });
    case "exclusive":
      return m.audioProblemExclusive({ device });
    case "buffer":
      return m.audioProblemBuffer({ device });
  }
}

let transport: Transport | null = null;
let showMessage: ShowMessage | null = null;
/** The problem the user has been told about. */
let told = "";

/** Tells the user once that the output isn't the one chosen (the playback's status says so with
 *  every poll); again when it happens after it had been fine. */
export function tellOutputProblem(problem: OutputProblem | null | undefined): void {
  const text = problem ? problemText(problem) : "";
  if (text === told) return;
  told = text;
  if (text) showMessage?.(text, asWarning);
  void refreshAudioOutput();
}

function took(state: AudioOutput): void {
  show(state);
  tellOutputProblem(state.problem);
}

/** Asks which devices there are now. */
export async function refreshAudioOutput(): Promise<void> {
  const state = await transport?.audioOutput().catch(() => null);
  if (state) show(state);
}

let sending: Promise<void> = Promise.resolve();

/** Plays there from now on; one change after the other. */
export function chooseAudioOutput(choice: OutputChoice): Promise<void> {
  sending = sending.then(async () => {
    try {
      if (transport) took(await transport.setAudioOutput(choice));
    } catch (error) {
      showMessage?.(m.playError({ message: String(error) }), asWarning);
      await refreshAudioOutput();
    }
  });
  return sending;
}

/** Plays a few notes on the output. */
export async function testAudioOutput(): Promise<void> {
  await sending;
  try {
    if (transport) took(await transport.testSound());
  } catch (error) {
    showMessage?.(m.playError({ message: String(error) }), asWarning);
  }
}

export function installAudioOutput(to: Transport, message: ShowMessage): void {
  transport = to;
  showMessage = message;
}
