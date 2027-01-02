// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The transport's four practice controls (#907, mock-up A): metronome, count-in, speed and
// hear edits, as four cells built like the display beside them. A click on a cell switches it
// (the speed opens its settings); ▾ opens the settings of that control and of no other.

import { createEffect, createSignal, type JSX, onCleanup, Show } from "solid-js";
import { clampPercent } from "../app/practice";
import { lastCountIn, setSetting, settingValue } from "../app/settings";
import type { AppStore } from "../app/store";
import type { Transport } from "../bridge/transport";
import { editorApi } from "../editor-api";
import { m } from "../i18n";
import { Icon } from "../icon";
import { placeMenu } from "../menuposition";
import { useInspection } from "../widgets/edit-sections";
import type { ScoreView } from "../view";
import type { Practice } from "./practice";
import { BeatLights, CountInPart, Head, MetronomePart, SpeedPart, TrainerPart, useNow } from "./practicemenu";

interface Props {
  app: AppStore;
  view: ScoreView;
  transport: Transport;
  practice: Practice;
}

type Panel = "metronome" | "count-in" | "speed";

/** The settings' ids: the speed's keeps the name it had as the practice menu. */
const PANEL_IDS: Record<Panel, string> = { metronome: "metronome-menu", "count-in": "count-in-menu", speed: "practice-menu" };

/** The panel's place: under its cell, or in the compact layout under the title bar, across
 *  the window (a small one has no room around the button). */
function placePanel(button: HTMLElement, panel: HTMLElement): JSX.CSSProperties {
  // Under the whole cell, not under its ▾ alone.
  if (!document.body.hasAttribute("data-compact")) return placeMenu(button.closest<HTMLElement>(".cell") ?? button, panel);
  const zoom = Number(getComputedStyle(document.documentElement).getPropertyValue("--ui-zoom")) || 1;
  const under = document.getElementById("titlebar")!.getBoundingClientRect().bottom + 2;
  return {
    left: `${4 / zoom}px`,
    top: `${under / zoom}px`,
    width: `${(window.innerWidth - 8) / zoom}px`,
    "max-width": "none",
    "max-height": `${(window.innerHeight - under - 4) / zoom}px`,
  };
}

export function PracticeCells(props: Props): JSX.Element {
  const { app, practice } = props;
  const now = useNow(app);
  const [open, setOpen] = createSignal<Panel | null>(null);
  const [style, setStyle] = createSignal<JSX.CSSProperties>({});
  const buttons = new Map<Panel, HTMLButtonElement>();
  let panel: HTMLDivElement | undefined;

  // A speed in BPM is the tempo where playing starts: the loop's first bar, else the one the
  // display shows.
  const inspection = useInspection(true);
  createEffect(() => {
    const shown = inspection()?.bar?.tempo?.beatsPerMinute ?? null;
    const loop = app.state.playback.looping && props.view.selection ? props.view.loopSpan() : null;
    if (!loop) return practice.setSongBpm(shown);
    let stale = false;
    onCleanup(() => (stale = true));
    void editorApi()
      .inspectTrackBar(app.state.selection.track ?? 0, loop.from.bar)
      .then((found) => !stale && practice.setSongBpm(found?.bar?.tempo?.beatsPerMinute ?? shown))
      .catch(() => undefined);
  });

  const percent = () => {
    if (!practice.trainer().on) return Math.round(practice.percent());
    const status = now();
    return Math.round(status ? status.speed * 100 : clampPercent(practice.trainer().from));
  };
  const step = () => now()?.trainer;

  function show(which: Panel): void {
    setOpen(which);
    queueMicrotask(() => {
      const button = buttons.get(which);
      if (!panel || !button) return;
      setStyle(placePanel(button, panel));
      panel.focus();
    });
  }
  function close(focusButton: boolean): void {
    const which = open();
    setOpen(null);
    if (focusButton && which) buttons.get(which)?.focus();
  }
  const toggle = (which: Panel) => (open() === which ? close(false) : show(which));
  const outside = (event: Event) => {
    const which = open();
    const target = event.target as Node | null;
    if (which && !panel?.contains(target) && !buttons.get(which)?.contains(target)) close(false);
  };
  /** Esc closes the panel wherever the focus is: a control that is switched off loses it. */
  const escape = (event: KeyboardEvent) => {
    if (event.key !== "Escape" || !open()) return;
    event.preventDefault();
    event.stopPropagation();
    close(true);
  };
  const resized = () => open() && close(false);
  document.addEventListener("pointerdown", outside);
  window.addEventListener("resize", resized);
  window.addEventListener("keydown", escape, true);
  onCleanup(() => {
    document.removeEventListener("pointerdown", outside);
    window.removeEventListener("resize", resized);
    window.removeEventListener("keydown", escape, true);
  });

  /** What opens a panel says so. */
  const opens = (which: Panel) => ({
    ref: (element: HTMLButtonElement) => buttons.set(which, element),
    "aria-haspopup": "dialog" as const,
    "aria-controls": PANEL_IDS[which],
    onClick: () => toggle(which),
  });
  const More = (more: { which: Panel; name: string }) => (
    <button type="button" id={`${more.which}-more`} class="cell-more" aria-label={m.practiceSettings({ name: more.name })} aria-expanded={open() === more.which} {...opens(more.which)}>
      <Icon name="chevron-down" />
    </button>
  );
  /** A cell that switches something on and off: a checkbox, drawn as its name over its state. */
  const Switch = (cell: { id: string; box: string; name: string; value: string; on: boolean; title?: string; set: (on: boolean) => void }) => (
    <label class="cell-main" id={cell.id} title={cell.title}>
      <input type="checkbox" id={cell.box} aria-label={cell.name} checked={cell.on} onChange={(event) => cell.set(event.currentTarget.checked)} />
      <small>{cell.name}</small>
      <b>{cell.value}</b>
    </label>
  );

  const onOff = (on: boolean) => (on ? m.practiceOn() : m.practiceOff());
  const metronome = () => settingValue<boolean>("metronome");
  const bars = () => settingValue<number>("countIn");
  const barsText = () => (bars() === 0 ? m.practiceOff() : bars() === 1 ? m.practiceOneBar() : m.practiceBarsValue({ bars: bars() }));
  const hears = () => settingValue<boolean>("hearEdits");
  const changed = () => percent() !== 100 || practice.trainer().on;

  return (
    <>
      <div class="lcd num practice-cells" role="group" aria-label={m.practiceCells()}>
        <div class="cell" data-on={metronome()}>
          <Switch id="metronome-toggle" box="metronome" name={m.metronome()} value={onOff(metronome())} on={metronome()} set={(on) => setSetting("metronome", on)} />
          <More which="metronome" name={m.metronome()} />
        </div>
        <div class="cell" data-on={bars() > 0}>
          <Switch
            id="count-in-toggle"
            box="count-in-on"
            name={m.practiceCountIn()}
            value={barsText()}
            title={m.countInTooltip()}
            on={bars() > 0}
            set={(on) => setSetting("countIn", on ? lastCountIn() : 0)}
          />
          <More which="count-in" name={m.practiceCountIn()} />
        </div>
        <div class="cell" data-on={changed()}>
          <button
            type="button"
            id="speed"
            class="cell-main practice-button"
            classList={{ changed: changed() }}
            title={m.practiceTooltip()}
            aria-label={
              step() ? m.practiceButtonStep({ percent: percent(), step: step()!.step, steps: step()!.steps }) : m.practiceButton({ percent: percent() })
            }
            aria-expanded={open() === "speed"}
            {...opens("speed")}
          >
            <small>
              {m.practiceSpeedShort()}
              <Show when={step()}>
                {(s) => (
                  <span class="practice-step">
                    {" "}
                    {s().step}/{s().steps}
                  </span>
                )}
              </Show>
            </small>
            <b class="practice-percent">{percent()} %</b>
            <Icon name="chevron-down" />
          </button>
        </div>
        <div class="cell" data-on={hears()}>
          <Switch
            id="hear-toggle"
            box="hear-on"
            name={m.practiceHearEdits()}
            value={onOff(hears())}
            title={m.settingsHearEdits()}
            on={hears()}
            set={(on) => setSetting("hearEdits", on)}
          />
        </div>
      </div>
      <BeatLights app={app} />
      <Show when={open()} keyed>
        {(which) => (
          <div
            ref={panel}
            id={PANEL_IDS[which]}
            class="practice-menu"
            role="dialog"
            aria-label={{ metronome: m.metronome(), "count-in": m.practiceCountIn(), speed: m.speed() }[which]}
            tabindex="-1"
            style={style()}
            onKeyDown={(event) => {
              const target = event.target as HTMLInputElement;
              // Space plays everywhere (#112), so Enter switches.
              if (event.key !== "Enter" || target.type !== "checkbox") return;
              target.click();
              event.preventDefault();
              event.stopPropagation();
            }}
          >
            <Show when={which === "metronome"}>
              <Head id="metronome-menu-on" label={m.metronome()} on={metronome()} set={(on) => setSetting("metronome", on)} />
              <MetronomePart />
            </Show>
            <Show when={which === "count-in"}>
              <Head id="count-in-menu-on" label={m.practiceCountIn()} on={bars() > 0} set={(on) => setSetting("countIn", on ? lastCountIn() : 0)} />
              <CountInPart />
            </Show>
            <Show when={which === "speed"}>
              <div class="practice-row practice-head">{m.speed()}</div>
              <SpeedPart {...props} />
              <TrainerPart {...props} songSeconds={() => inspection()?.timing.songSeconds ?? null} />
            </Show>
          </div>
        )}
      </Show>
    </>
  );
}
