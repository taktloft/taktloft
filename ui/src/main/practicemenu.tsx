// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The toolbar's speed button (#746, choice A): it shows the speed and the speed trainer's step,
// and opens a menu with the speed, the trainer, the count-in and the metronome. Beside it a
// light per beat while the song plays, and over the score the count-in's large numbers.

import "./practice.css";
import { createEffect, createSignal, For, type JSX, on, onCleanup, Show } from "solid-js";
import { barNumber } from "../barnumbers";
import { aboutTime, clampPercent, labelled, percentOf, speedRange, type Trainer, TRAINER_LIMITS, trainerLength, trainerSpeeds } from "../app/practice";
import { COUNT_INS, setSetting, settingDefinition, settingValue } from "../app/settings";
import type { AppStore } from "../app/store";
import type { Transport } from "../bridge/transport";
import { editorApi } from "../editor-api";
import { m } from "../i18n";
import { Icon } from "../icon";
import { VOLUME_MAX, VOLUME_MIN } from "../levels";
import { placeMenu } from "../menuposition";
import { useInspection } from "../widgets/edit-sections";
import type { ScoreView } from "../view";
import type { Practice } from "./practice";

/** More beats than this in a bar get one light that says which one it is. */
const MOST_LIGHTS = 12;
/** So many stairs of the trainer get their speed written below. */
const STAIR_LABELS = 9;

interface Props {
  app: AppStore;
  view: ScoreView;
  transport: Transport;
  practice: Practice;
}

/** What plays now, or null. */
function useNow(app: AppStore) {
  return () => {
    const status = app.state.playback.status;
    return status.state === "stopped" ? null : status;
  };
}

export function PracticeButton(props: Props): JSX.Element {
  const { app, practice } = props;
  const now = useNow(app);
  const [open, setOpen] = createSignal(false);
  const [style, setStyle] = createSignal<JSX.CSSProperties>({});
  let button!: HTMLButtonElement;
  let menu: HTMLDivElement | undefined;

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

  function show(): void {
    setOpen(true);
    queueMicrotask(() => {
      if (!menu) return;
      setStyle(placeMenu(button, menu));
      menu.focus();
    });
  }
  function close(focusButton: boolean): void {
    setOpen(false);
    if (focusButton) button.focus();
  }
  const outside = (event: Event) => {
    const target = event.target as Node | null;
    if (open() && !menu?.contains(target) && !button.contains(target)) close(false);
  };
  /** Esc closes the menu wherever the focus is: a control that is switched off loses it. */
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

  return (
    <>
      <button
        type="button"
        id="speed"
        ref={button}
        class="practice-button"
        classList={{ changed: percent() !== 100 || practice.trainer().on }}
        title={m.practiceTooltip()}
        aria-label={
          step() ? m.practiceButtonStep({ percent: percent(), step: step()!.step, steps: step()!.steps }) : m.practiceButton({ percent: percent() })
        }
        aria-haspopup="dialog"
        aria-expanded={open()}
        aria-controls="practice-menu"
        onClick={() => (open() ? close(false) : show())}
      >
        <Icon name="gauge" />
        <span class="practice-percent num">{percent()} %</span>
        <Show when={step()}>{(s) => <small>
              <span class="long">{m.practiceStep({ step: s().step, steps: s().steps })}</span>
              <span class="short">
                {s().step}/{s().steps}
              </span>
            </small>}</Show>
        <Icon name="chevron-down" />
      </button>
      <Show when={open()}>
        <div
          ref={menu}
          id="practice-menu"
          class="practice-menu"
          role="dialog"
          aria-label={m.practiceMenu()}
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
          <SpeedPart {...props} />
          <TrainerPart {...props} songSeconds={() => inspection()?.timing.songSeconds ?? null} />
          <CountInPart />
          <MetronomePart />
        </div>
      </Show>
    </>
  );
}

/** One of a few choices, as buttons in a row: the arrow keys choose. */
function Segments<T>(props: { id: string; label: string; options: { value: T; label: string }[]; value: T; choose: (value: T) => void }) {
  let row!: HTMLDivElement;
  const go = (by: number) => {
    const at = props.options.findIndex((o) => o.value === props.value);
    const next = props.options[(at + by + props.options.length) % props.options.length];
    if (!next) return;
    props.choose(next.value);
    queueMicrotask(() => row.querySelector<HTMLElement>('[aria-checked="true"]')?.focus());
  };
  return (
    <div
      ref={row}
      id={props.id}
      class="practice-segments"
      role="radiogroup"
      aria-label={props.label}
      onKeyDown={(event) => {
        const by = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[event.key];
        if (!by) return;
        event.preventDefault();
        event.stopPropagation();
        go(by);
      }}
    >
      <For each={props.options}>
        {(option) => (
          <button
            type="button"
            role="radio"
            data-value={String(option.value)}
            aria-checked={option.value === props.value}
            tabindex={option.value === props.value ? 0 : -1}
            onClick={() => props.choose(option.value)}
          >
            {option.label}
          </button>
        )}
      </For>
    </div>
  );
}

/** A whole number to type; anything else goes back to what it was. */
function NumberField(props: { id: string; label: string; value: number; low: number; high: number; class?: string; disabled?: boolean; set: (value: number) => void }) {
  return (
    <input
      type="number"
      id={props.id}
      class={`practice-number num ${props.class ?? ""}`}
      aria-label={props.label}
      min={props.low}
      max={props.high}
      step="1"
      disabled={props.disabled}
      style={{ "--digits": String(props.value).length }}
      value={props.value}
      onChange={(event) => {
        const field = event.currentTarget;
        const typed = Math.round(Number(field.value));
        const value = field.value.trim() === "" || !Number.isFinite(typed) ? props.value : Math.max(props.low, Math.min(props.high, typed));
        if (value !== props.value) props.set(value);
        field.value = String(value);
      }}
    />
  );
}

function Toggle(props: { id: string; label: string; on: boolean; set: (on: boolean) => void }) {
  return (
    <label class="practice-row" for={props.id}>
      <span>{props.label}</span>
      <input type="checkbox" class="style-switch" id={props.id} checked={props.on} onChange={(event) => props.set(event.currentTarget.checked)} />
    </label>
  );
}

function SpeedPart(props: Props) {
  const { app, practice } = props;
  const now = useNow(app);
  const training = () => practice.trainer().on;
  /** The speed shown: the trainer's while it is on. */
  const speed = () => {
    if (!training()) return practice.speed();
    const status = now();
    return { unit: "percent", value: Math.round(status ? status.speed * 100 : practice.trainer().from) } as const;
  };
  const percent = () => percentOf(speed(), practice.songBpm());
  const bpm = () => {
    const song = practice.songBpm();
    return song === null ? null : Math.round((song * percent()) / 100);
  };
  const unit = () => speed().unit;
  const range = () => speedRange(unit(), practice.songBpm());
  const set = (value: number) => practice.setSpeed({ unit: practice.speed().unit, value });
  const unitName = () => (unit() === "bpm" ? "BPM" : "%");
  return (
    <section class="practice-speed">
      <div class="practice-line">
        <button type="button" id="speed-slower" title={m.practiceSlower()} aria-label={m.practiceSlower()} disabled={training() && !now()} onClick={() => practice.nudge(-1)}>
          −
        </button>
        <span class="practice-value">
          <NumberField
            id="speed-value"
            class="practice-big"
            label={m.practiceSpeedSlider({ unit: unitName() })}
            value={Math.round(speed().value)}
            low={range()[0]}
            high={range()[1]}
            disabled={training()}
            set={set}
          />
          <b aria-hidden="true">{unitName()}</b>
        </span>
        <button type="button" id="speed-faster" title={m.practiceFaster()} aria-label={m.practiceFaster()} disabled={training() && !now()} onClick={() => practice.nudge(1)}>
          +
        </button>
        <span class="practice-other num">{unit() === "bpm" ? `${Math.round(percent())} %` : bpm() === null ? "" : `${bpm()} BPM`}</span>
        <Show when={!training() && practice.songBpm() !== null}>
          <Segments
            id="speed-unit"
            label={m.practiceSpeedUnit()}
            options={[
              { value: "percent" as const, label: "%" },
              { value: "bpm" as const, label: "BPM" },
            ]}
            value={practice.speed().unit}
            choose={practice.setUnit}
          />
        </Show>
      </div>
      <input
        type="range"
        id="speed-slider"
        aria-label={m.practiceSpeedSlider({ unit: unitName() })}
        aria-valuetext={`${Math.round(speed().value)} ${unitName()}`}
        min={range()[0]}
        max={range()[1]}
        step="1"
        value={Math.round(speed().value)}
        disabled={training()}
        onInput={(event) => set(Number(event.currentTarget.value))}
        onDblClick={() => practice.setSpeed({ unit: "percent", value: 100 })}
      />
      <div class="practice-scale num" aria-hidden="true">
        <span>
          {range()[0]} {unitName()}
        </span>
        <span>
          {range()[1]} {unitName()}
        </span>
      </div>
    </section>
  );
}

/** "2½ minutes". */
function timeText(seconds: number): string {
  const time = aboutTime(seconds);
  if ("seconds" in time) return m.practiceSeconds({ seconds: time.seconds });
  return m.practiceMinutes({ minutes: `${Math.floor(time.minutes)}${time.minutes % 1 ? "½" : ""}` });
}

function TrainerPart(props: Props & { songSeconds: () => number | null }) {
  const { app, practice, view, transport } = props;
  const now = useNow(app);
  const trainer = practice.trainer;
  const speeds = () => trainerSpeeds(trainer());
  const at = () => (trainer().on ? now()?.trainer : undefined);

  /** What repeats: the looped bars (their indices) and how long they last. Asked again when the loop changes. */
  const [loop, setLoop] = createSignal<{ first: number; last: number; seconds: number } | null>(null);
  createEffect(
    on([() => app.state.playback.looping, () => app.state.selection.cursor, props.songSeconds], () => {
      const target = app.state.playback.looping && view.selection ? editorApi().target() : null;
      let stale = false;
      onCleanup(() => (stale = true));
      if (!target) return void setLoop(null);
      void transport
        .statusBar(target)
        .then((info) => {
          const found = info?.selection;
          if (!stale) setLoop(found ? { first: found.firstBar, last: found.lastBar, seconds: found.seconds } : null);
        })
        .catch(() => undefined);
    }),
  );

  const hint = () => {
    const place = at();
    if (place) {
      const next = speeds()[place.step];
      return next === undefined ? m.practiceNowLast() : m.practiceNow({ pass: Math.min(place.pass, place.passes), passes: place.passes, next });
    }
    const part = loop();
    const seconds = part?.seconds ?? props.songSeconds();
    if (seconds === null) return "";
    const length = trainerLength(trainer(), seconds);
    const texts = { times: length.times, time: timeText(length.seconds) };
    if (!part) return m.practiceSongLength(texts);
    const [first, last] = [barNumber(part.first), barNumber(part.last)];
    return first === last ? m.practiceLoopLengthOne({ first, ...texts }) : m.practiceLoopLength({ first, last, ...texts });
  };

  const field = (key: keyof typeof TRAINER_LIMITS, label: string) => (
    <NumberField
      id={`trainer-${key}`}
      label={label}
      value={trainer()[key]}
      low={TRAINER_LIMITS[key][0]}
      high={TRAINER_LIMITS[key][1]}
      set={(value) => practice.setTrainer({ [key]: value } as Partial<Trainer>)}
    />
  );
  return (
    <section>
      <label class="practice-row practice-head" for="trainer-on">
        <span>{m.practiceTrainer()}</span>
        <input
          type="checkbox"
          class="style-switch"
          id="trainer-on"
          aria-describedby="trainer-hint"
          checked={trainer().on}
          onChange={(event) => practice.setTrainer({ on: event.currentTarget.checked })}
        />
      </label>
      <div class="practice-line">
        {m.practiceFrom()} {field("from", m.practiceFromField())} {m.practiceTo()} {field("to", m.practiceToField())} %
      </div>
      <div class="practice-line">
        {field("step", m.practiceStepField())} {trainer().to < trainer().from ? m.practiceSlowerEvery() : m.practiceFasterEvery()}{" "}
        {field("repeats", m.practiceRepeatsField())} {m.practiceTimes()}
      </div>
      <Stairs speeds={speeds()} at={at()?.step} on={trainer().on} />
      <p class="practice-hint" id="trainer-hint">
        {hint()}
      </p>
    </section>
  );
}

const STAIRS = { width: 300, height: 74, labels: 14 };

/** The trainer's speeds as stairs: the ones done, the one that plays (`at`, from 1), the rest. */
function Stairs(props: { speeds: number[]; at?: number; on: boolean }) {
  const count = () => props.speeds.length;
  const each = () => STAIRS.width / count();
  const gap = () => Math.min(3, each() / 4);
  const highest = () => Math.max(...props.speeds);
  const lowest = () => Math.min(...props.speeds);
  const height = (percent: number) => {
    const room = STAIRS.height - STAIRS.labels;
    const share = highest() === lowest() ? 1 : (percent - lowest()) / (highest() - lowest());
    return room * (0.15 + 0.85 * share);
  };
  return (
    <svg class="practice-stairs" classList={{ off: !props.on }} viewBox={`0 0 ${STAIRS.width} ${STAIRS.height}`} aria-hidden="true">
      <For each={props.speeds}>
        {(percent, index) => (
          <>
            <rect
              data-state={props.at === undefined || index() + 1 > props.at ? "ahead" : index() + 1 === props.at ? "now" : "done"}
              x={index() * each() + gap() / 2}
              y={STAIRS.height - STAIRS.labels - height(percent)}
              width={each() - gap()}
              height={height(percent)}
              rx={Math.min(3, each() / 4)}
            />
            <Show when={labelled(index(), count(), STAIR_LABELS)}>
              <text x={(index() + 0.5) * each()} y={STAIRS.height - 2} data-state={index() + 1 === props.at ? "now" : undefined}>
                {percent}
              </text>
            </Show>
          </>
        )}
      </For>
    </svg>
  );
}

function CountInPart() {
  return (
    <section>
      <div class="practice-row practice-head">{m.practiceCountIn()}</div>
      <div class="practice-line">
        <Segments
          id="count-in"
          label={m.practiceCountIn()}
          options={COUNT_INS.map((bars) => ({ value: bars, label: bars === 0 ? m.practiceOff() : String(bars) }))}
          value={settingValue<number>("countIn")}
          choose={(bars) => setSetting("countIn", bars)}
        />
        {m.practiceBars()}
      </div>
      <label class="practice-line" for="count-in-silent">
        <input
          type="checkbox"
          id="count-in-silent"
          checked={settingValue<boolean>("silentCountIn")}
          onChange={(event) => setSetting("silentCountIn", event.currentTarget.checked)}
        />
        {m.practiceSilent()}
      </label>
    </section>
  );
}

function MetronomePart() {
  const volume = () => settingValue<number>("metronomeVolume");
  const text = () => {
    const def = settingDefinition("metronomeVolume");
    return def?.type === "range" ? def.text(volume()) : "";
  };
  return (
    <section>
      <div class="practice-row practice-head">{m.practiceMetronome()}</div>
      <div class="practice-row">
        <label for="metronome-volume">{m.practiceClickVolume()}</label>
        <span class="practice-volume">
          <input
            type="range"
            id="metronome-volume"
            min={VOLUME_MIN}
            max={VOLUME_MAX}
            step="1"
            value={volume()}
            aria-valuetext={text()}
            onInput={(event) => setSetting("metronomeVolume", Number(event.currentTarget.value))}
            onDblClick={() => setSetting("metronomeVolume", 0)}
          />
          <output class="num" for="metronome-volume">
            {text()}
          </output>
        </span>
      </div>
      <Toggle id="beat-lights-on" label={m.practiceBeatLights()} on={settingValue("beatLights")} set={(on) => setSetting("beatLights", on)} />
      <Toggle id="countdown-on" label={m.practiceCountdown()} on={settingValue("countdown")} set={(on) => setSetting("countdown", on)} />
    </section>
  );
}

/** A light per beat of the bar that plays, or is counted in. */
export function BeatLights(props: { app: AppStore }): JSX.Element {
  const now = useNow(props.app);
  const beats = () => now()?.beats ?? 0;
  return (
    <Show when={settingValue<boolean>("beatLights") && beats() > 0}>
      <span class="beat-lights" aria-hidden="true">
        <Show
          when={beats() <= MOST_LIGHTS}
          fallback={
            <>
              <i data-on={String((now()?.beat ?? 0) % 2 === 1)} />
              <small class="num">
                {now()?.beat}/{beats()}
              </small>
            </>
          }
        >
          <For each={Array.from({ length: beats() }, (_, k) => k + 1)}>{(beat) => <i data-on={String(now()?.beat === beat)} />}</For>
        </Show>
      </span>
    </Show>
  );
}

/** The count-in in large numbers over the score. */
export function Countdown(props: { app: AppStore }): JSX.Element {
  const counting = () => {
    const status = props.app.state.playback.status;
    return settingValue<boolean>("countdown") && status.state === "countIn" ? status : null;
  };
  return (
    <Show when={counting()}>
      {(count) => (
        <div class="countdown-circle num">
          <b>{count().beat}</b>
          <span>{m.practiceCountdownBar({ bar: count().bar, bars: count().bars })}</span>
        </div>
      )}
    </Show>
  );
}
