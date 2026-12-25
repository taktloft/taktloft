// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Where sound comes in (#202): the input devices there are and the user's choice of one, kept on
// this computer like every setting. The tuner listens on it; nothing is opened here.

import { createSignal } from "solid-js";
import type { AudioInputs, InputChoice, Transport } from "../bridge/transport";
import { m } from "../i18n";
import { DEFAULT_DEVICE } from "./audiooutput";

/** What the setting holds when nothing is to be listened to. */
export const NO_INPUT = "none";

const [inputs, setInputs] = createSignal<AudioInputs | null>(null, {
  equals: (a, b) => JSON.stringify(a) === JSON.stringify(b),
});
export const audioInputs = inputs;

/** A chosen input as its setting keeps it: the device's ID and name, and which of its channels
 * (from 0; null: it has only one, or all of them together). */
export function inputValue({ id, name, channel }: InputChoice): string {
  return JSON.stringify([id, name, channel]);
}

export function parseInput(value: string): InputChoice | null {
  try {
    const [id, name, channel] = JSON.parse(value) as unknown[];
    if (typeof id !== "string" || typeof name !== "string") return null;
    return { id, name, channel: typeof channel === "number" && Number.isInteger(channel) && channel >= 0 ? channel : null };
  } catch {
    return null; // "system", "none", or nothing usable
  }
}

/** What an input is called: the device, and which of its sockets. */
export const inputName = ({ name, channel }: InputChoice): string => (channel === null ? name : m.audioInputChannel({ device: name, channel: channel + 1 }));

/** The inputs to choose from: none, the default, every socket there is, and the chosen one if it
 * is gone. */
export function inputOptions(state: AudioInputs | null, chosen: string): { value: string; label: () => string }[] {
  const options = [
    { value: NO_INPUT, label: () => m.audioNoInput() },
    { value: DEFAULT_DEVICE, label: () => (state?.default ? m.audioDefaultDevice({ device: state.default }) : m.audioDefault()) },
    ...(state?.devices ?? []).flatMap(({ id, name, channels }) =>
      Array.from({ length: Math.max(channels, 1) }, (_, channel) => {
        const input = { id, name, channel: channels > 1 ? channel : null };
        return { value: inputValue(input), label: () => inputName(input) };
      }),
    ),
  ];
  const input = parseInput(chosen);
  if (input && !options.some((o) => o.value === chosen)) {
    options.push({ value: chosen, label: () => (state ? m.audioDeviceMissing({ device: inputName(input) }) : inputName(input)) });
  }
  return options;
}

let transport: Transport | null = null;

/** Asks which inputs there are now. */
export async function refreshAudioInputs(): Promise<void> {
  const state = await transport?.audioInputs().catch(() => null);
  if (state) setInputs(state);
}

export function installAudioInput(to: Transport): void {
  transport = to;
}
