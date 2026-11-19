// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// A channel strip like a mixing desk's, top to bottom: insert slots, (a place for an EQ), pan
// knob, mute and solo, the fader with its scale and level meter, the level as a number (click
// to type one) and, at the foot, the scribble strip with the track's icon and name. The
// master has the same strip without pan, mute and solo.

import { createSignal, For, type JSX, Show } from "solid-js";
import type { AppStore } from "../app/store";
import { m } from "../i18n";
import { Icon, instrumentType, dbText, panText } from "../tracks";
import { Fader, MAX_DB, MIN_DB } from "./fader";
import { InsertPopover } from "./insertpopover";
import { Knob } from "./knob";
import { Meter } from "./meter";

const abbreviate = (name: string) => (name.length > 9 ? `${name.slice(0, 8)}…` : name);

/** The insert slots of one channel; a click opens the inserts in a popover. */
function InsertSlots(props: { app: AppStore; track: number | null; label: string }) {
  const [anchor, setAnchor] = createSignal<HTMLElement | null>(null);
  const list = () => props.app.inserts.of(props.track);
  const full = () => list().length >= props.app.inserts.state().max;

  function open(element: HTMLElement): void {
    void props.app.inserts.refresh();
    setAnchor(element);
  }
  function close(): void {
    const element = anchor();
    setAnchor(null);
    // The slot that opened it may be gone (the insert was removed): the "+" slot then.
    const target = element?.isConnected ? element : element?.closest(".insert-slots")?.querySelector<HTMLElement>(".add");
    target?.focus();
  }

  return (
    <div class="insert-slots" role="group" aria-label={props.label}>
      <For each={list()}>
        {(insert, index) => (
          <button
            type="button"
            class="insert-slot"
            classList={{ bypassed: insert.bypass }}
            title={insert.bypass ? m.mixInsertBypassed({ name: insert.name }) : insert.name}
            aria-label={m.mixInsertSlot({
              number: index() + 1,
              name: insert.bypass ? m.mixInsertBypassed({ name: insert.name }) : insert.name,
            })}
            aria-expanded={anchor() !== null}
            onClick={(event) => open(event.currentTarget)}
          >
            {abbreviate(insert.name)}
          </button>
        )}
      </For>
      <Show when={!full()}>
        <button
          type="button"
          class="insert-slot add"
          title={m.mixInsertEmpty()}
          aria-label={m.mixInsertEmpty()}
          aria-expanded={anchor() !== null}
          onClick={(event) => open(event.currentTarget)}
        >
          +
        </button>
      </Show>
      <Show when={anchor()}>
        {(element) => (
          <InsertPopover
            ctl={props.app.inserts}
            track={props.track}
            label={m.insertsOf({ track: props.label })}
            anchor={element()}
            onClose={close}
          />
        )}
      </Show>
    </div>
  );
}

/** The level in decibels as text on a button; a click turns it into a field to type one. */
function DbField(props: { value: number; onChange: (db: number) => void; onLeave: () => void }) {
  const [editing, setEditing] = createSignal(false);
  let button: HTMLButtonElement | undefined;

  function apply(input: HTMLInputElement): void {
    const typed = Number(input.value.replace(",", "."));
    if (input.value.trim() !== "" && Number.isFinite(typed)) {
      props.onChange(Math.max(MIN_DB, Math.min(MAX_DB, typed)));
    }
    finish();
  }
  function finish(): void {
    setEditing(false);
    queueMicrotask(() => button?.focus());
  }

  return (
    <Show
      when={editing()}
      fallback={
        <button
          type="button"
          ref={button}
          class="db-readout"
          title={m.mixTypeValue()}
          aria-label={`${m.mixTypeValue()}: ${dbText(props.value)}`}
          onClick={() => setEditing(true)}
        >
          {dbText(props.value)}
        </button>
      }
    >
      <input
        type="number"
        class="db-input"
        step="0.1"
        min={MIN_DB}
        max={MAX_DB}
        aria-label={m.mixTypeValue()}
        value={props.value <= MIN_DB ? "" : props.value.toFixed(1)}
        ref={(input) => queueMicrotask(() => (input.focus(), input.select()))}
        onKeyDown={(event) => {
          // Typing must not reach the score's shortcuts.
          event.stopPropagation();
          if (event.key === "Enter") {
            event.preventDefault();
            apply(event.currentTarget);
          } else if (event.key === "Escape") {
            event.preventDefault();
            finish();
          }
        }}
        onBlur={() => setEditing(false)}
      />
    </Show>
  );
}

function Strip(props: { class: string; children: JSX.Element; label: string; track?: number; selected?: boolean }) {
  return (
    <section
      class={`channel-strip ${props.class}`}
      classList={{ selected: props.selected === true }}
      data-track={props.track}
      role="group"
      aria-label={props.label}
    >
      {props.children}
    </section>
  );
}

export function ChannelStrip(props: { track: number; app: AppStore }) {
  const app = props.app;
  const info = () => app.state.song.tracks[props.track];
  const mix = () => app.state.mixer.tracks[props.track];
  const name = () => info()?.name || m.trackUnnamed({ number: props.track + 1 });
  const selected = () => app.state.selection.track === props.track;
  const change = app.actions.setMix;

  return (
    <Strip class="track-strip" track={props.track} label={m.mixerStripOf({ track: name() })} selected={selected()}>
      <InsertSlots app={app} track={props.track} label={name()} />
      <div class="eq-slot" hidden>
        {/* 3-band EQ: later (extension point) */}
      </div>
      <div class="pan-row">
        <Knob
          value={mix()?.pan ?? 0}
          label={m.mixPanKnob()}
          valueText={panText(mix()?.pan ?? 0)}
          onChange={(pan) => change(props.track, { pan })}
          onLeave={app.actions.focusScore}
        />
      </div>
      <div class="mute-solo">
        <button
          type="button"
          class="mix-toggle mute"
          aria-pressed={mix()?.mute ?? false}
          aria-label={m.mixMute()}
          title={m.mixMuteTooltip()}
          onClick={() => change(props.track, { mute: !mix()?.mute })}
        >
          {m.mixMuteShort()}
        </button>
        <button
          type="button"
          class="mix-toggle solo"
          aria-pressed={mix()?.solo ?? false}
          aria-label={m.mixSolo()}
          title={m.mixSoloTooltip()}
          onClick={() => change(props.track, { solo: !mix()?.solo })}
        >
          {m.mixSoloShort()}
        </button>
      </div>
      <div class="fader-row">
        <Fader
          value={mix()?.volume ?? 0}
          label={m.mixFader()}
          onChange={(volume) => change(props.track, { volume })}
          onLeave={app.actions.focusScore}
        />
        <Show when={app.state.meters}>
          <Meter level={() => app.state.meters?.tracks[props.track] ?? 0} />
        </Show>
      </div>
      <DbField
        value={mix()?.volume ?? 0}
        onChange={(volume) => change(props.track, { volume })}
        onLeave={app.actions.focusScore}
      />
      <button
        type="button"
        class="scribble"
        aria-current={selected() ? "true" : undefined}
        title={m.mixSelectTrack()}
        onClick={() => app.actions.selectTrack(props.track)}
      >
        <Show when={info()}>{(track) => <Icon type={instrumentType(track())} />}</Show>
        <span class="scribble-name">{name()}</span>
      </button>
    </Strip>
  );
}

export function MasterStrip(props: { app: AppStore }) {
  const app = props.app;
  return (
    <Strip class="master-strip" label={m.mixMasterStrip()}>
      <InsertSlots app={app} track={null} label={m.insertsMaster()} />
      <div class="pan-row" />
      <div class="mute-solo" />
      <div class="fader-row">
        <Fader
          value={app.state.mixer.master}
          label={m.mixMaster()}
          onChange={(master) => app.actions.setMix(null, { master })}
          onLeave={app.actions.focusScore}
        />
        <Show when={app.state.meters}>
          <Meter level={() => app.state.meters?.master ?? [0, 0]} />
        </Show>
      </div>
      <DbField
        value={app.state.mixer.master}
        onChange={(master) => app.actions.setMix(null, { master })}
        onLeave={app.actions.focusScore}
      />
      <div class="scribble master-label">
        <span class="scribble-name">{m.mixMasterStrip()}</span>
      </div>
    </Strip>
  );
}
