// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The settings of the built-in amp (Taktloft Amp, an insert like a plugin): a popover beside
// the insert rack with the preset and five knobs, Gain, Volume, Bass, Middle and Treble. The
// rack's name button opens it, as it opens a plugin's own window.
//
// A knob is a `slider` for screen readers and shows its value. Drag it up or down (Shift is
// finer), or use the arrow keys (Page Up and Page Down for bigger steps, Home and End for the
// ends); a double-click or Delete puts it back to the preset's value. The amp follows a drag
// at once; letting go (or a key) makes the change one step in the song's undo history. After
// an undo the panel shows the song's settings again. Escape closes it.

import { createMemo, createSignal, For, onCleanup, onMount, Show } from "solid-js";
import { Portal } from "solid-js/web";
import { editorApi } from "../editor-api";
import { m } from "../i18n";
import type { InsertsController } from "../inserts";
import { dbText } from "../tracks";
import type { AmpKnobs, AmpPreset, InsertAction, InsertInfo } from "../bridge/transport";

const PRESETS: AmpPreset[] = ["clean", "crunch", "high-gain", "bass"];

/** The name of a preset, for people. */
export function presetName(preset: AmpPreset): string {
  return {
    clean: m.ampPresetClean(),
    crunch: m.ampPresetCrunch(),
    "high-gain": m.ampPresetHighGain(),
    bass: m.ampPresetBass(),
  }[preset];
}

interface KnobSpec {
  key: keyof AmpKnobs;
  label: () => string;
  min: number;
  max: number;
  /** One arrow key; Shift is a tenth of it, Page Up or Down five times. */
  step: number;
  text: (value: number) => string;
}

const dial = (value: number) => value.toFixed(1);

const KNOBS: KnobSpec[] = [
  { key: "gain", label: () => m.ampGain(), min: 0, max: 10, step: 0.5, text: dial },
  { key: "volume", label: () => m.ampVolume(), min: -24, max: 12, step: 1, text: (db) => dbText(db) },
  { key: "bass", label: () => m.ampBass(), min: 0, max: 10, step: 0.5, text: dial },
  { key: "middle", label: () => m.ampMiddle(), min: 0, max: 10, step: 0.5, text: dial },
  { key: "treble", label: () => m.ampTreble(), min: 0, max: 10, step: 0.5, text: dial },
];

const SWEEP = 135; // degrees either side of the top

interface AmpKnobProps {
  spec: KnobSpec;
  value: number;
  /** The preset's value (double-click, Delete). */
  rest: number;
  /** While dragging: the amp follows, nothing is stored yet. */
  onPreview: (value: number) => void;
  /** The value to keep (one undo step). */
  onCommit: (value: number) => void;
  onLeave: () => void;
}

/** One knob of the amp, styled like the pan knob, with its name above and value below. */
function AmpKnob(props: AmpKnobProps) {
  const spec = () => props.spec;
  // The value while the knob is held, before the song has it.
  const [held, setHeld] = createSignal<number | null>(null);
  const shown = () => held() ?? props.value;
  const clamp = (v: number) => {
    const { min, max } = spec();
    return Math.max(min, Math.min(max, Math.round(v * 100) / 100));
  };
  const angle = () => {
    const { min, max } = spec();
    return -SWEEP + ((shown() - min) / (max - min)) * 2 * SWEEP;
  };
  function point(deg: number, radius: number): [number, number] {
    const rad = ((deg - 90) * Math.PI) / 180;
    return [18 + radius * Math.cos(rad), 18 + radius * Math.sin(rad)];
  }
  /** The arc from the lowest setting to the value. */
  const arc = () => {
    const to = angle();
    if (to + SWEEP < 0.5) return "";
    const [x0, y0] = point(-SWEEP, 15);
    const [x1, y1] = point(to, 15);
    return `M${x0} ${y0} A15 15 0 ${to + SWEEP > 180 ? 1 : 0} 1 ${x1} ${y1}`;
  };
  const text = () => spec().text(shown());

  function commit(value: number): void {
    if (value !== props.value) props.onCommit(value);
  }

  function keydown(event: KeyboardEvent): void {
    const { min, max, step } = spec();
    const by = event.shiftKey ? step / 10 : step;
    switch (event.key) {
      case "ArrowUp":
      case "ArrowRight":
        commit(clamp(props.value + by));
        break;
      case "ArrowDown":
      case "ArrowLeft":
        commit(clamp(props.value - by));
        break;
      case "PageUp":
        commit(clamp(props.value + step * 5));
        break;
      case "PageDown":
        commit(clamp(props.value - step * 5));
        break;
      case "Home":
        commit(min);
        break;
      case "End":
        commit(max);
        break;
      case "Delete":
        commit(props.rest);
        break;
      case "Escape":
        props.onLeave();
        break;
      default:
        return;
    }
    event.preventDefault();
    event.stopPropagation();
  }

  function pointerdown(event: PointerEvent): void {
    if (event.button !== 0) return;
    event.preventDefault();
    const element = event.currentTarget as HTMLElement;
    element.focus();
    element.setPointerCapture(event.pointerId);
    const startY = event.clientY;
    const start = props.value;
    const { min, max } = spec();
    const move = (e: PointerEvent) => {
      // 200 px of travel for the whole range; Shift is ten times finer.
      const speed = e.shiftKey || e.ctrlKey ? 0.1 : 1;
      const value = clamp(start + ((startY - e.clientY) / 200) * (max - min) * speed);
      if (value === shown()) return;
      setHeld(value);
      props.onPreview(value);
    };
    const up = () => {
      element.removeEventListener("pointermove", move);
      element.removeEventListener("pointerup", up);
      element.removeEventListener("pointercancel", up);
      const value = held();
      setHeld(null);
      // The previews may have brought the value already; the song takes it only now.
      if (value !== null && value !== start) props.onCommit(value);
    };
    element.addEventListener("pointermove", move);
    element.addEventListener("pointerup", up);
    element.addEventListener("pointercancel", up);
  }

  return (
    <div class="amp-knob" data-knob={spec().key}>
      <span class="amp-knob-label" aria-hidden="true">
        {spec().label()}
      </span>
      <div
        class="knob"
        role="slider"
        tabindex="0"
        aria-label={spec().label()}
        aria-valuemin={spec().min}
        aria-valuemax={spec().max}
        aria-valuenow={shown()}
        aria-valuetext={text()}
        title={`${spec().label()}: ${text()}`}
        onKeyDown={keydown}
        onPointerDown={pointerdown}
        onDblClick={() => commit(props.rest)}
      >
        <svg viewBox="0 0 36 36" aria-hidden="true">
          <circle class="knob-track" cx="18" cy="18" r="15" />
          <path class="knob-arc" d={arc()} />
          <circle class="knob-body" cx="18" cy="18" r="11" />
          <line class="knob-pointer" x1="18" y1="18" x2="18" y2="9" transform={`rotate(${angle()} 18 18)`} />
        </svg>
      </div>
      <span class="amp-knob-value" aria-hidden="true">
        {text()}
      </span>
    </div>
  );
}

export interface AmpPanelProps {
  ctl: InsertsController;
  /** The amp insert's id. */
  id: number;
  /** The channel's name: "Taktloft Amp: Lead guitar". */
  label: string;
  /** The rack button it opens from; the panel sits beside the rack. */
  anchor: HTMLElement;
  onClose: () => void;
}

export function AmpPanel(props: AmpPanelProps) {
  const doc = props.anchor.ownerDocument;
  const view = doc.defaultView ?? window;
  const zoom = Number(getComputedStyle(doc.documentElement).getPropertyValue("--ui-zoom")) || 1;
  const rack = (props.anchor.closest(".insert-rack") as HTMLElement | null) ?? props.anchor;
  const rect = rack.getBoundingClientRect();
  const width = 300 * zoom;
  // Right of the rack, or left of it where the window ends.
  const right = rect.right + 4 + width <= view.innerWidth;
  const left = (right ? rect.right + 4 : Math.max(4, rect.left - width - 4)) / zoom;
  const above = rect.bottom > view.innerHeight / 2;
  const style = above
    ? { left: `${left}px`, bottom: `${Math.max(4, view.innerHeight - rect.bottom) / zoom}px` }
    : { left: `${left}px`, top: `${rect.top / zoom}px` };
  let element!: HTMLDivElement;

  const insert = createMemo((): InsertInfo | undefined => {
    const state = props.ctl.state();
    return [state.master, ...state.tracks].flat().find((i) => i.id === props.id);
  });
  const amp = () => insert()?.amp ?? null;

  // Changes go one at a time; a preview waiting behind another one is replaced by the next.
  const queue: Extract<InsertAction, { action: "amp" }>[] = [];
  let sending = false;
  async function send(change: Extract<InsertAction, { action: "amp" }>): Promise<void> {
    const last = queue[queue.length - 1];
    if (last && !last.commit && !change.commit) queue[queue.length - 1] = change;
    else queue.push(change);
    if (sending) return;
    sending = true;
    try {
      for (let next = queue.shift(); next; next = queue.shift()) await props.ctl.change(props.id, next);
    } finally {
      sending = false;
    }
  }
  const knob = (key: keyof AmpKnobs, value: number, commit: boolean) => void send({ action: "amp", knobs: { [key]: value }, commit });

  const outside = (event: MouseEvent) => {
    const target = event.target as Node;
    if (!element.contains(target) && !props.anchor.contains(target)) props.onClose();
  };
  onMount(() => {
    doc.addEventListener("mousedown", outside);
    element.querySelector<HTMLElement>("select")?.focus();
    // An undo or redo can change the amp: show the song's settings again.
    const off = editorApi().onChange(() => void props.ctl.refresh());
    onCleanup(off);
  });
  onCleanup(() => doc.removeEventListener("mousedown", outside));

  function keydown(event: KeyboardEvent): void {
    if (event.key !== "Escape") return;
    event.preventDefault();
    event.stopPropagation();
    props.onClose();
  }

  return (
    <Portal mount={doc.body}>
      <div ref={element} class="amp-panel" style={style} role="group" aria-label={props.label} onKeyDown={keydown}>
        <Show when={amp()} fallback={<p class="inserts-status">{m.ampGone()}</p>}>
          {(settings) => (
            <>
              <div class="amp-panel-head">
                <span class="amp-panel-title">{m.ampTitle()}</span>
                <label class="amp-preset">
                  <span>{m.ampPreset()}</span>
                  <select
                    value={settings().preset}
                    onChange={(event) => void send({ action: "amp", preset: event.currentTarget.value as AmpPreset, commit: true })}
                  >
                    <For each={PRESETS}>{(preset) => <option value={preset}>{presetName(preset)}</option>}</For>
                  </select>
                </label>
                <button type="button" class="amp-panel-close" aria-label={m.ampClose()} title={m.ampClose()} onClick={() => props.onClose()}>
                  ×
                </button>
              </div>
              <div class="amp-knobs">
                <For each={KNOBS}>
                  {(spec) => (
                    <AmpKnob
                      spec={spec}
                      value={settings()[spec.key]}
                      rest={settings().defaults[spec.key]}
                      onPreview={(value) => knob(spec.key, value, false)}
                      onCommit={(value) => knob(spec.key, value, true)}
                      onLeave={() => props.onClose()}
                    />
                  )}
                </For>
              </div>
              <p class="amp-panel-hint">{m.ampHint()}</p>
            </>
          )}
        </Show>
        <Show when={props.ctl.problem()}>
          {(problem) => (
            <p class="inserts-status problem" role="alert">
              {problem()}
            </p>
          )}
        </Show>
      </div>
    </Portal>
  );
}
