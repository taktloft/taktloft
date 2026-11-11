// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Keystroke latency (plan §5.1, §16: < 8 ms p99). For every edit key: when the key event was
// created, when the engine's answer arrived, when the new frame was drawn, and when the next
// animation frame began, i.e. the frame that shows the change. What the compositor and the
// screen add after that can't be seen from here (ADR 0004).

export interface Sample {
  /** Milliseconds from the key event. */
  response: number;
  drawn: number;
  /** The UI's own part: decoding, uploading and drawing (drawn − response). */
  draw: number;
  frame: number;
  /** The engine's own time, in microseconds. */
  engine: number;
}

export class LatencyLog {
  readonly samples: Sample[] = [];

  add(sample: Sample): void {
    this.samples.push(sample);
    if (this.samples.length > 10000) this.samples.shift();
  }

  clear(): void {
    this.samples.length = 0;
  }

  stats(field: keyof Sample = "frame") {
    const values = this.samples.map((s) => s[field]).sort((a, b) => a - b);
    const at = (q: number) => values[Math.min(values.length - 1, Math.floor(q * values.length))] ?? NaN;
    return {
      n: values.length,
      p50: at(0.5),
      p90: at(0.9),
      p99: at(0.99),
      max: values[values.length - 1] ?? NaN,
    };
  }
}

/** Resolves at the start of the next animation frame, with its timestamp. */
export function nextFrame(): Promise<number> {
  return new Promise((resolve) => requestAnimationFrame(resolve));
}
