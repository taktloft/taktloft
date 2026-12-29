// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The mark of a triplet feel as the score has it (#139, crates/layout/src/column/feel.rs), small,
// under the Bar tab's choice.

import { For, type JSX, Show } from "solid-js";
import type { TripletFeel } from "../../bridge/api";

/** A note of a pair: its beams (0: a quarter), and whether it is dotted. */
type Half = [beams: number, dotted: boolean];
interface Pair {
  notes: [Half, Half];
  triplet?: boolean;
}

const PLAYED: Record<Exclude<TripletFeel, "none">, Pair> = {
  triplet8th: { notes: [[0, false], [1, false]], triplet: true },
  triplet16th: { notes: [[1, false], [2, false]], triplet: true },
  dotted8th: { notes: [[1, true], [2, false]] },
  dotted16th: { notes: [[2, true], [3, false]] },
  scottish8th: { notes: [[2, false], [1, true]] },
  scottish16th: { notes: [[3, false], [2, true]] },
};

const STEP = 12;
const STEM = 5.6;

function PairMark(props: { pair: Pair; x: number }): JSX.Element {
  const [first, second] = props.pair.notes;
  const beams = Array.from({ length: Math.max(first[0], second[0]) }, (_, level) => level);
  return (
    <g transform={`translate(${props.x} 0)`}>
      <For each={props.pair.notes}>
        {([, dotted], k) => (
          <>
            <ellipse cx={3 + k() * STEP} cy="20" rx="3" ry="2.2" transform={`rotate(-20 ${3 + k() * STEP} 20)`} />
            <path d={`M${STEM + k() * STEP} 19.5V8`} />
            <Show when={dotted}>
              <circle cx={8 + k() * STEP} cy="20" r="1" />
            </Show>
          </>
        )}
      </For>
      <Show when={first[0] > 0} fallback={<path d={`M${STEM + STEP} 8q0.5 3 3 4.5t1 4.5`} fill="none" />}>
        <For each={beams}>
          {(level) => {
            const from = first[0] > level ? STEM : STEM + STEP - 4;
            const to = second[0] > level ? STEM + STEP : STEM + 4;
            return <path d={`M${from} ${8.6 + level * 2.8}H${to}`} stroke-width="1.8" />;
          }}
        </For>
      </Show>
      <Show when={props.pair.triplet}>
        <path d={`M1 5.5V3H6M14 3H${STEM + STEP + 1}V5.5`} fill="none" stroke-width="0.8" />
        <text x="10" y="5.6" text-anchor="middle" font-size="7" stroke="none">
          3
        </text>
      </Show>
    </g>
  );
}

/** Drawn only: the choice above it says the same in words. */
export function FeelMark(props: { feel: Exclude<TripletFeel, "none"> }): JSX.Element {
  const even = (): Pair => {
    const beams = props.feel.endsWith("16th") ? 2 : 1;
    return { notes: [[beams, false], [beams, false]] };
  };
  return (
    <svg class="edit-feel-mark" data-field="feel-mark" viewBox="0 0 66 24" width="83" height="30" aria-hidden="true">
      <PairMark pair={even()} x={1} />
      <path d="M26 14H32M26 17H32" />
      <PairMark pair={PLAYED[props.feel]} x={38} />
    </svg>
  );
}
