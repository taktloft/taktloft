// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The menus of the undo and redo buttons (#865): the last changes, each with its place, to take
// back (or make again) any one of them. A click on a button still takes the next one.

import { createSignal, type JSX } from "solid-js";
import type { AppStore } from "../app/store";
import type { History, HistoryStep } from "../bridge/api";
import { EditCode } from "../bridge/protocol";
import { m } from "../i18n";
import type { ScoreView } from "../view";
import { HoldMenu, type MenuEntry } from "../widgets/popupmenu";
import { busName } from "./busname";
import { stepText } from "./replaytag";

export function UndoMenus(props: { app: AppStore; view: ScoreView; undo: HTMLButtonElement; redo: HTMLButtonElement }): JSX.Element {
  const [history, setHistory] = createSignal<History>({ undo: [], redo: [] });

  /** After what is on its way: an edit, a fader just let go. */
  async function ready(): Promise<void> {
    setHistory(await props.view.queued(() => props.app.transport.history()));
  }

  function label(step: HistoryStep): string {
    const bus = step.bus === null ? null : busName(props.app, step.bus);
    const track = step.master ? m.replayMaster() : bus !== null ? bus : step.track === null ? null : props.app.state.song.tracks[step.track]?.name || null;
    const text = stepText(step.kind, track);
    const place = step.bar === null ? text : m.undoMenuInBar({ what: text, bar: step.bar + 1 });
    return place.charAt(0).toLocaleUpperCase() + place.slice(1);
  }

  const entries = (undo: boolean): MenuEntry[] => {
    const also = (count: number) =>
      undo
        ? count === 1 ? m.undoMenuAlsoUndoOne() : m.undoMenuAlsoUndo({ count })
        : count === 1 ? m.undoMenuAlsoRedoOne() : m.undoMenuAlsoRedo({ count });
    return [
      { heading: undo ? m.undoMenuUndo() : m.undoMenuRedo() },
      ...history()[undo ? "undo" : "redo"].map((step) => ({
        id: String(step.step),
        label: label(step),
        note: step.also > 0 ? also(step.also) : undefined,
        run: () => void props.view.history(undo ? EditCode.Undo : EditCode.Redo, performance.now(), step.step),
      })),
    ];
  };

  return (
    <>
      <HoldMenu id="undo" label={m.undo()} button={props.undo} ready={ready} entries={() => entries(true)} overlay />
      <HoldMenu id="redo" label={m.redo()} button={props.redo} ready={ready} entries={() => entries(false)} overlay />
    </>
  );
}
