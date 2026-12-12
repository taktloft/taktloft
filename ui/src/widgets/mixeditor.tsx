// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Typing an exact volume or pan for a channel (the track overview's heads, the mixer's strips):
// `createMixEditor` gives the handler for a right-click (or the context-menu key) on the
// slider, fader or knob, and the window it opens (value editor, valueeditor.tsx).

import { createSignal, type JSX, Show } from "solid-js";
import { m } from "../i18n";
import { ValueEditor } from "./valueeditor";
import { panValueText, parsePan, parseVolume, volumeText } from "./valueparse";

export interface MixEditorOptions {
  /** The channel's name, for the window's title. */
  name: () => string;
  /** What the control holds now: decibels, and a pan from -1 to 1 (absent for a master). */
  volume: () => number;
  pan?: () => number;
  onVolume: (db: number) => void;
  onPan?: (pan: number) => void;
  /** The window closed with Enter or Escape: the focus goes back to the score. */
  onLeave: () => void;
}

export function createMixEditor(options: MixEditorOptions): {
  /** The handler of a control's `contextmenu`. */
  open: (what: "volume" | "pan") => (event: MouseEvent) => void;
  /** The window, to put anywhere in the component (it is portalled to the document). */
  view: () => JSX.Element;
} {
  const [editing, setEditing] = createSignal<{ what: "volume" | "pan"; anchor: HTMLElement } | null>(null);
  const close = (keyed?: boolean) => {
    setEditing(null);
    if (keyed) options.onLeave();
  };
  return {
    open: (what) => (event) => {
      if (what === "pan" && !options.onPan) return;
      event.preventDefault();
      setEditing({ what, anchor: event.currentTarget as HTMLElement });
    },
    view: () => (
      <Show when={editing()}>
        {(at) => (
          <Show
            when={at().what === "volume"}
            fallback={
              <ValueEditor
                anchor={at().anchor}
                title={m.overviewEditPan({ track: options.name() })}
                text={panValueText(options.pan?.() ?? 0)}
                hint={m.overviewEditPanHint()}
                parse={parsePan}
                onCommit={(pan) => options.onPan?.(pan)}
                onClose={close}
              />
            }
          >
            <ValueEditor
              anchor={at().anchor}
              title={m.overviewEditVolume({ track: options.name() })}
              text={volumeText(options.volume())}
              hint={m.overviewEditVolumeHint()}
              parse={parseVolume}
              onCommit={options.onVolume}
              onClose={close}
            />
          </Show>
        )}
      </Show>
    ),
  };
}
