// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// How the UI talks to the engine. In the desktop app: Tauri's IPC, binary in both directions
// where it matters. In a browser (tools/devserver): HTTP to the same engine. The UI above
// this file doesn't know which.

export interface Config {
  /** Run the keystroke benchmark with this many keys after the first page, then report. */
  benchKeys: number;
  /** Time IPC round trips of different sizes after the first page, then report. */
  benchIpc: boolean;
  /** Put the cursor on the first note and report every key and what it did. */
  keyboardTest: boolean;
}

/** How to play (the player's settings). */
export interface PlaySettings {
  speed: number;
  metronome: boolean;
  countIn: boolean;
  /** Loop these master bars, first and last (0-based). */
  loop?: [number, number];
}

/** Where playback is (`player::status_json`); `x` in staff spaces from the system start. */
export type PlaybackStatus =
  | { state: "stopped" }
  | { state: "countIn"; beat: number; beats: number }
  | { state: "playing"; bar: number; offset: number; x: number | null };

export interface Transport {
  readonly name: string;
  config(): Promise<Config>;
  atlas(): Promise<ArrayBuffer>;
  view(width: number): Promise<ArrayBuffer>;
  columns(from: number, to: number): Promise<ArrayBuffer>;
  edit(command: Uint8Array): Promise<ArrayBuffer>;
  /** Starts playback at master bar `bar` (0-based). */
  play(bar: number, settings: PlaySettings): Promise<void>;
  pause(): Promise<void>;
  playback(): Promise<PlaybackStatus>;
  /** Measurements for whoever started the app (printed by the desktop app). */
  report(kind: string, data: unknown): Promise<void>;
}

interface TauriGlobal {
  core: { invoke(command: string, args?: unknown, options?: unknown): Promise<unknown> };
}

class TauriTransport implements Transport {
  readonly name = "tauri";
  constructor(private readonly tauri: TauriGlobal) {}
  private async bytes(command: string, args?: unknown): Promise<ArrayBuffer> {
    const result = await this.tauri.core.invoke(command, args);
    if (result instanceof ArrayBuffer) return result;
    if (ArrayBuffer.isView(result)) return result.buffer as ArrayBuffer;
    // Older IPC paths deliver raw responses as arrays of numbers.
    return new Uint8Array(result as number[]).buffer;
  }
  async config(): Promise<Config> {
    return (await this.tauri.core.invoke("config")) as Config;
  }
  atlas() {
    return this.bytes("atlas");
  }
  view(width: number) {
    return this.bytes("view", { width });
  }
  columns(from: number, to: number) {
    return this.bytes("columns", { from, to });
  }
  edit(command: Uint8Array) {
    return this.bytes("edit", command);
  }
  async play(bar: number, settings: PlaySettings) {
    await this.tauri.core.invoke("play", {
      bar,
      speed: settings.speed,
      metronome: settings.metronome,
      countIn: settings.countIn,
      loopFrom: settings.loop?.[0] ?? null,
      loopTo: settings.loop?.[1] ?? null,
    });
  }
  async pause() {
    await this.tauri.core.invoke("pause");
  }
  async playback(): Promise<PlaybackStatus> {
    return JSON.parse((await this.tauri.core.invoke("playback")) as string) as PlaybackStatus;
  }
  async report(kind: string, data: unknown) {
    await this.tauri.core.invoke("report", { kind, data: JSON.stringify(data) });
  }
}

class HttpTransport implements Transport {
  readonly name = "http";
  private async bytes(path: string, body?: Uint8Array): Promise<ArrayBuffer> {
    const response = await fetch(path, body ? { method: "POST", body: body as BodyInit } : undefined);
    if (!response.ok) throw new Error(`${path}: ${response.status} ${await response.text()}`);
    return response.arrayBuffer();
  }
  async config(): Promise<Config> {
    const params = new URLSearchParams(location.search);
    return {
      benchKeys: Number(params.get("bench") ?? 0),
      benchIpc: params.has("ipc"),
      keyboardTest: params.has("keyboard"),
    };
  }
  atlas() {
    return this.bytes("api/atlas");
  }
  view(width: number) {
    return this.bytes(`api/view?width=${width}`);
  }
  columns(from: number, to: number) {
    return this.bytes(`api/columns?from=${from}&to=${to}`);
  }
  edit(command: Uint8Array) {
    return this.bytes("api/edit", command);
  }
  async play(bar: number, settings: PlaySettings) {
    const params = new URLSearchParams({
      bar: String(bar),
      speed: String(settings.speed),
      metronome: settings.metronome ? "1" : "0",
      countIn: settings.countIn ? "1" : "0",
    });
    if (settings.loop) {
      params.set("loopFrom", String(settings.loop[0]));
      params.set("loopTo", String(settings.loop[1]));
    }
    const response = await fetch(`api/play?${params}`, { method: "POST" });
    if (!response.ok) throw new Error(await response.text());
  }
  async pause() {
    await fetch("api/pause", { method: "POST" });
  }
  async playback(): Promise<PlaybackStatus> {
    const response = await fetch("api/playback");
    return (await response.json()) as PlaybackStatus;
  }
  async report(kind: string, data: unknown) {
    await fetch(`api/report?kind=${encodeURIComponent(kind)}`, { method: "POST", body: JSON.stringify(data) });
  }
}

export function connect(): Transport {
  const tauri = (window as unknown as { __TAURI__?: TauriGlobal }).__TAURI__;
  return tauri ? new TauriTransport(tauri) : new HttpTransport();
}
