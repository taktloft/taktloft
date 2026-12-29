// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// What the tuner's panel follows: the strings of the cursor's track, and what the tuner hears of
// them. The input is open only while the panel can be seen: it is asked for again and again, and
// closed when the panel goes (or, should that message get lost, when nobody asks any more).

import { batch, createEffect, createMemo, createSignal, on, onCleanup } from "solid-js";
import { audioInputs, NO_INPUT, parseInput, refreshAudioInputs } from "../app/audioinput";
import { settingValue } from "../app/settings";
import { idText } from "../bridge/protocol";
import type { TunerStatus } from "../bridge/transport";
import { editorApi } from "../editor-api";
import type { PanelProps } from "../shell/registry";
import { whenIdle } from "../widgets/edit-sections";
import { GUITAR } from "./model";

/** From an answer to the next question, in ms; after a failure. */
const PAUSE = 50;
const PAUSE_FAILED = 1000;

interface Strings {
  /** The track's name; empty for a guitar that isn't in the song. */
  track: string;
  /** MIDI notes, lowest string first. */
  tuning: readonly number[];
  capo: number;
}

const same = (a: Strings, b: Strings) => a.track === b.track && a.capo === b.capo && a.tuning.join() === b.tuning.join();

export function createTunerState(props: PanelProps) {
  const api = editorApi();
  const [visible, setVisible] = createSignal(false);
  const [strings, setStrings] = createSignal<Strings>({ track: "", tuning: GUITAR, capo: 0 }, { equals: same });
  const [status, setStatus] = createSignal<TunerStatus | null>(null);
  /** Something was heard since the input was opened. */
  const [heard, setHeard] = createSignal(false);

  // ---- The strings ----------------------------------------------------------------------------

  /** The track whose strings are shown: it stays while the cursor is on one without strings. */
  let track = -1;
  let generation = 0;
  async function follow(): Promise<void> {
    const tracks = props.app.state.song.tracks;
    const fretted = (i: number) => tracks[i]?.instrument === 0;
    const at = api.cursorBeat();
    const target = api.target(true);
    if (at && fretted(at.track)) track = at.track;
    else if (!fretted(track)) track = tracks.findIndex((_, i) => fretted(i));
    const info = tracks[track];
    const cursor = target && "cursor" in target ? target.cursor?.staff : undefined;
    const staff = at?.track === track && cursor ? cursor : info?.staves[0] && idText(info.staves[0]);
    const mine = ++generation;
    if (!info || !staff) return void setStrings({ track: "", tuning: GUITAR, capo: 0 });
    try {
      const { tuning, capo } = await props.app.transport.instrumentNotes({ staff, firstBar: 0, bars: 1 });
      if (mine === generation && tuning.length > 0) setStrings({ track: info.name, tuning, capo });
    } catch {
      // The staff is gone: the next change brings another one.
    }
  }

  let frame = 0;
  let cancel: (() => void) | undefined;
  const offTarget = api.onTargetChange(() => {
    if (!visible() || frame) return;
    frame = requestAnimationFrame(() => {
      frame = 0;
      void follow();
    });
  });
  const offChange = api.onChange(() => {
    if (!visible()) return;
    cancel?.();
    cancel = whenIdle(() => void follow());
  });
  // Another song, or its tracks changed.
  createEffect(on([visible, () => props.app.state.song.tracks], ([shown]) => shown && void follow()));

  // ---- Listening ------------------------------------------------------------------------------

  const input = () => settingValue<string>("inputDevice");
  const reference = () => settingValue<number>("tunerReference");
  const one = () => settingValue<boolean>("tunerOneString");
  const listening = createMemo(() => visible() && input() !== NO_INPUT);

  let timer = 0;
  /** Which run of questions this is; an answer to an earlier one doesn't count. */
  let run = 0;
  async function ask(mine: number): Promise<void> {
    let pause = PAUSE;
    try {
      // A window that can't be seen doesn't listen: the input closes by itself.
      if (props.panel.window().document.visibilityState === "visible") {
        const tuning = strings().tuning;
        const now = await props.app.transport.tuner({ input: parseInput(input()), strings: [...tuning], a4: reference(), one: one() });
        // Not what was asked for another track's strings.
        if (mine === run && tuning === strings().tuning) {
          batch(() => {
            if (now.problem !== status()?.problem) void refreshAudioInputs();
            if (now.strings.some((s) => s)) setHeard(true);
            setStatus(now);
          });
        }
      } else pause = PAUSE_FAILED;
    } catch {
      pause = PAUSE_FAILED;
    }
    if (mine === run) timer = window.setTimeout(() => void ask(mine), pause);
  }
  function stop(): void {
    run++;
    clearTimeout(timer);
    batch(() => {
      setStatus(null);
      setHeard(false);
    });
  }
  createEffect(
    on([listening, input], ([on]) => {
      stop();
      if (on) void ask(run);
      else void props.app.transport.tunerStop().catch(() => undefined);
    }, { defer: true }),
  );

  // The inputs there are now, also after one was plugged in while another window was in front.
  const refresh = () => void refreshAudioInputs();
  createEffect(() => {
    if (!visible()) return;
    const win = props.panel.window();
    refresh();
    win.addEventListener("focus", refresh);
    onCleanup(() => win.removeEventListener("focus", refresh));
  });

  onCleanup(() => {
    offTarget();
    offChange();
    cancel?.();
    cancelAnimationFrame(frame);
    stop();
    void props.app.transport.tunerStop().catch(() => undefined);
  });

  return { setVisible, strings, status, heard, input, reference, one, inputs: audioInputs };
}

export type TunerState = ReturnType<typeof createTunerState>;
