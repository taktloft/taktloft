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

export interface Transport {
  readonly name: string;
  config(): Promise<Config>;
  atlas(): Promise<ArrayBuffer>;
  view(width: number): Promise<ArrayBuffer>;
  columns(from: number, to: number): Promise<ArrayBuffer>;
  edit(command: Uint8Array): Promise<ArrayBuffer>;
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
  async report(kind: string, data: unknown) {
    await fetch(`api/report?kind=${encodeURIComponent(kind)}`, { method: "POST", body: JSON.stringify(data) });
  }
}

export function connect(): Transport {
  const tauri = (window as unknown as { __TAURI__?: TauriGlobal }).__TAURI__;
  return tauri ? new TauriTransport(tauri) : new HttpTransport();
}
