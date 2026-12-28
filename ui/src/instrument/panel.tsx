// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The instrument panel (issue #192, mock-up A): the track's fretboard, a keyboard or the drum
// kit, wide under the score. It shows the notes at the cursor, or those that sound while the
// music plays; a click enters a note or takes it away, as typing it does.

import "./instrument.css";
import { createEffect, createMemo, createSignal, Match, on, onCleanup, onMount, Show, Switch } from "solid-js";
import { onSetting, setSetting, settingValue } from "../app/settings";
import { m } from "../i18n";
import { Icon } from "../icon";
import type { PanelDefinition, PanelProps } from "../shell/registry";
import { MenuButton, type MenuEntry } from "../widgets/popupmenu";
import { Keys } from "./keys";
import { createKit, KitChips, KitView, otherEntries } from "./kitview";
import { noteName } from "./model";
import { Neck } from "./neck";
import type { Size } from "./parts";
import { createInstrumentState } from "./state";

type View = "fretboard" | "keyboard" | "drums";
/** Lower than this, the options go behind a button at the side; narrower, the lesser ones do. */
const LOW = 150;
const NARROW = 600;

const VIEW_KEY = "instrumentView";
function loadKeyboard(): boolean {
  try {
    return localStorage.getItem(VIEW_KEY) === "keyboard";
  } catch {
    return false;
  }
}
/** A guitar's notes on a keyboard instead of its neck: remembered for all of them. */
const [keyboard, setKeyboard] = createSignal(loadKeyboard());
function showKeyboard(on: boolean): void {
  setKeyboard(on);
  try {
    if (on) localStorage.setItem(VIEW_KEY, "keyboard");
    else localStorage.removeItem(VIEW_KEY);
  } catch {
    // Only a preference.
  }
}

const viewName = (view: View) => (view === "drums" ? m.instrumentDrumKit() : view === "keyboard" ? m.instrumentKeyboard() : m.instrumentFretboard());

function InstrumentPanel(props: PanelProps) {
  const state = createInstrumentState(props);
  const kit = createKit(state);
  const setting = (id: string) => {
    const [value, setValue] = createSignal(settingValue<boolean>(id));
    onCleanup(onSetting<boolean>(id, setValue));
    return value;
  };
  const left = setting("leftHanded");
  const numbers = setting("fretNumbers");

  let root!: HTMLDivElement;
  let main: HTMLDivElement | undefined;
  let ruler!: HTMLDivElement;
  const [room, setRoom] = createSignal({ width: 0, height: 0, bar: 0 }, { equals: (a, b) => a.width === b.width && a.height === b.height && a.bar === b.bar });
  const [low, setLow] = createSignal(false);
  const [narrow, setNarrow] = createSignal(false);
  // Its size is all that is measured, and only when it changes. Behind another tab it is 0.
  function measure(): void {
    setLow(root.clientHeight <= LOW);
    setNarrow(root.clientWidth < NARROW);
    state.setVisible(root.clientWidth > 0 && root.clientHeight > 0);
    // With its scrollbars, if there are any: which ones it needs is worked out from this (`roomFor`).
    // One pixel less, because the sizes are rounded.
    if (main) setRoom({ width: main.offsetWidth - 1, height: main.offsetHeight - 1, bar: ruler.offsetWidth - ruler.clientWidth });
  }
  const observer = new ResizeObserver(measure);
  onMount(() => {
    observer.observe(root);
    measure();
  });
  onCleanup(() => observer.disconnect());

  const view = createMemo<View | null>(() => {
    const kind = state.data()?.kind;
    if (!kind) return null;
    if (kind === "drums") return "drums";
    return kind === "fretted" && !keyboard() ? "fretboard" : "keyboard";
  });
  createEffect(
    on(view, (now) => {
      if (now) props.panel.setTitle(viewName(now));
    }),
  );

  const track = () => props.app.state.song.tracks[state.place()?.track ?? -1]?.name ?? "";
  const size = (): Size => {
    const names = state.shown().map((s) => (view() === "drums" ? (state.data()?.pieces.find((p) => p.midi === s.note.midi)?.name ?? "") : noteName(s.note.midi, state.key())));
    const now = view();
    return { ...room(), label: m.instrumentShown({ view: now ? viewName(now) : "", notes: names.join(", ") || m.instrumentNothing() }) };
  };
  const fretted = () => state.data()?.kind === "fretted";

  /** What the options button holds: all options where the panel is low, else the lesser ones. */
  const entries = (): MenuEntry[] => {
    const list: MenuEntry[] = [];
    if (low() && fretted()) {
      for (const [id, on] of [["fretboard", false], ["keyboard", true]] as const) {
        list.push({ id, label: viewName(id), checked: keyboard() === on, run: () => showKeyboard(on) });
      }
    }
    const pad = kit.current();
    if (low() && view() === "drums" && pad) {
      for (const sound of pad.sounds) {
        const now = kit.hitOn(pad.sounds)?.note.midi ?? kit.next(pad);
        list.push({ id: `sound-${sound.midi}`, label: `${pad.name()}: ${sound.name()}`, checked: now === sound.midi, run: () => kit.choose(pad, sound.midi) });
      }
      list.push(...otherEntries(state, kit));
    }
    if (view() === "fretboard") {
      if (list.length > 0) list.push("separator");
      list.push({ id: "left", label: m.instrumentLeftHanded(), checked: left(), run: () => setSetting("leftHanded", !left()) }, "separator");
      for (const [id, on] of [["notes", false], ["frets", true]] as const) {
        list.push({ id, label: on ? m.instrumentFrets() : m.instrumentNotes(), checked: numbers() === on, run: () => setSetting("fretNumbers", on) });
      }
    }
    return list;
  };

  return (
    <div ref={root} class="instrument" data-low={low()} data-view={view() ?? undefined}>
      <div ref={ruler} class="instrument-ruler" aria-hidden="true" />
      <Show when={state.data()} fallback={<p class="instrument-empty">{state.place() ? "" : m.instrumentNoCursor()}</p>}>
        <div class="instrument-bar">
          <Show when={!low()}>
            <Show when={!narrow()}>
              <b class="instrument-track">{track()}</b>
            </Show>
            <Show when={fretted()}>
              <Choice label={m.instrumentView()} options={[{ id: "fretboard", label: m.instrumentFretboard(), on: !keyboard() }, { id: "keyboard", label: m.instrumentKeyboard(), on: keyboard() }]} choose={(id) => showKeyboard(id === "keyboard")} />
            </Show>
            <Show when={view() === "drums"}>
              <KitChips state={state} kit={kit} />
            </Show>
          </Show>
          <Show when={!low()}>
            <span class="instrument-spacer" />
          </Show>
          <Show when={props.app.state.playback.playing && !low() && !narrow()}>
            <span class="instrument-hint">{m.instrumentPaused()}</span>
          </Show>
          <Show when={view() === "fretboard" && !low() && !narrow()}>
            <label class="instrument-left">
              {m.instrumentLeftHanded()}
              <input type="checkbox" role="switch" class="style-switch" checked={left()} onChange={(e) => setSetting("leftHanded", e.currentTarget.checked)} />
            </label>
            <Choice label={m.instrumentLabels()} options={[{ id: "notes", label: m.instrumentNotes(), on: !numbers() }, { id: "frets", label: m.instrumentFrets(), on: numbers() }]} choose={(id) => setSetting("fretNumbers", id === "frets")} />
          </Show>
          <Show when={(low() || narrow()) && entries().length > 0}>
            <MenuButton id="instrument-options" class="instrument-options" title={m.instrumentOptions()} label={m.instrumentOptions()} entries={entries} overlay>
              <Icon name="ellipsis" />
            </MenuButton>
          </Show>
        </div>
        <div
          class="instrument-main"
          ref={(element) => {
            main = element;
            observer.observe(element);
          }}
        >
          <Switch>
            <Match when={view() === "drums"}>
              <KitView state={state} kit={kit} size={size()} />
            </Match>
            <Match when={view() === "fretboard"}>
              <Neck state={state} size={size()} left={left()} numbers={numbers()} />
            </Match>
            <Match when={view() === "keyboard"}>
              <Keys state={state} size={size()} />
            </Match>
          </Switch>
        </div>
      </Show>
    </div>
  );
}

/** One of two, side by side. */
function Choice(props: { label: string; options: { id: string; label: string; on: boolean }[]; choose: (id: string) => void }) {
  function keydown(event: KeyboardEvent): void {
    if (!["ArrowLeft", "ArrowRight", "ArrowUp", "ArrowDown"].includes(event.key)) return;
    event.preventDefault();
    event.stopPropagation();
    const other = props.options.find((o) => !o.on);
    if (!other) return;
    const group = event.currentTarget as HTMLElement;
    props.choose(other.id);
    group.querySelector<HTMLElement>(`[data-choice="${other.id}"]`)?.focus();
  }
  return (
    <div class="segmented" role="radiogroup" aria-label={props.label} onKeyDown={keydown}>
      {props.options.map((_, i) => (
        <button type="button" role="radio" data-choice={props.options[i]?.id} aria-checked={props.options[i]?.on} tabIndex={props.options[i]?.on ? 0 : -1} onClick={() => props.choose(props.options[i]?.id ?? "")}>
          {props.options[i]?.label}
        </button>
      ))}
    </div>
  );
}

export const instrumentPanel: PanelDefinition = {
  id: "instrument",
  title: () => m.panelInstrument(),
  defaultEdge: "bottom",
  // Tabbed after the mixer.
  order: 15,
  defaultSize: 280,
  minimumSize: 100,
  defaultVisible: false,
  shortcut: "panelInstrument",
  component: InstrumentPanel,
};
