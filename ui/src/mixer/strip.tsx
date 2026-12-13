// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// A channel strip like a mixing desk's (Studio One's console as the model), top to bottom: the
// insert rack (a guitar's amp is its first insert), (a place for an EQ), pan knob, mute and
// solo, the fader with its scale and level meter, the level as a number (click to type one)
// and, at the foot, the scribble strip with the track's icon and name. The master has the same
// strip without pan, mute and solo. The level field and the scribble strip stay visible at any
// panel height: the part above them (`.strip-body`) gives up height, the fader first (#561).

import { createMemo, createSignal, For, type JSX, Show } from "solid-js";
import { showEditTab } from "../app/edit-tab";
import { goToTrack } from "../app/go-to-track";
import type { AppStore } from "../app/store";
import { m } from "../i18n";
import { Icon, instrumentType, dbText, panText } from "../tracks";
import type { Followed } from "./automated";
import { Fader, MAX_DB, MIN_DB } from "../widgets/fader";
import { AmpPanel } from "./amppanel";
import { InsertPopover } from "./insertpopover";
import { Knob } from "../widgets/knob";
import { createMixEditor } from "../widgets/mixeditor";
import { Meter } from "./meter";

/**
 * The insert rack of one channel, like Studio One's: a header with "+" (the plugin search,
 * in a popover) and one row per insert in processing order. A row's power button bypasses
 * the plugin, its name shows the plugin's window (the amp's: its settings beside the rack),
 * × removes it; drag a row to move it. "⋯" opens the full list with the buttons to move
 * inserts by keyboard.
 */
function InsertRack(props: { app: AppStore; track: number | null; label: string }) {
  const [anchor, setAnchor] = createSignal<HTMLElement | null>(null);
  const [picking, setPicking] = createSignal(false);
  const [dragging, setDragging] = createSignal<number | null>(null);
  // The amp whose settings are open, and the button they belong to.
  const [ampOpen, setAmpOpen] = createSignal<{ id: number; anchor: HTMLElement } | null>(null);
  let rack!: HTMLDivElement;
  const ctl = props.app.inserts;
  const list = () => ctl.of(props.track);
  const full = () => list().length >= ctl.state().max;

  function open(element: HTMLElement, pick: boolean): void {
    void ctl.refresh();
    setPicking(pick);
    setAnchor(element);
  }
  function close(): void {
    const element = anchor();
    setAnchor(null);
    const target = element?.isConnected ? element : element?.closest(".insert-rack")?.querySelector<HTMLElement>(".rack-add");
    target?.focus();
  }
  function showAmp(id: number, anchor?: HTMLElement): void {
    const button =
      anchor ?? rack.querySelectorAll<HTMLElement>(".rack-name")[list().findIndex((i) => i.id === id)] ?? rack;
    setAnchor(null);
    setAmpOpen(ampOpen()?.id === id && anchor ? null : { id, anchor: button });
  }
  function closeAmp(): void {
    const open = ampOpen();
    setAmpOpen(null);
    const index = list().findIndex((i) => i.id === open?.id);
    (rack.querySelectorAll<HTMLElement>(".rack-name")[index] ?? rack.querySelector<HTMLElement>(".rack-add"))?.focus();
  }

  return (
    <div ref={rack} class="insert-rack" role="group" aria-label={m.mixInsertsOf({ track: props.label })}>
      <div class="rack-header">
        <span class="rack-title">{m.mixInserts()}</span>
        <button
          type="button"
          class="rack-more"
          title={m.mixInsertsAll()}
          aria-label={m.mixInsertsAll()}
          aria-expanded={anchor() !== null && !picking()}
          onClick={(event) => open(event.currentTarget, false)}
        >
          ⋯
        </button>
        <button
          type="button"
          class="rack-add"
          disabled={full() || ctl.loading() !== null}
          title={full() ? m.insertFull({ max: ctl.state().max }) : m.mixInsertAdd()}
          aria-label={m.mixInsertAdd()}
          aria-expanded={anchor() !== null && picking()}
          onClick={(event) => open(event.currentTarget, true)}
        >
          +
        </button>
      </div>
      <ul class="rack-list">
        <For each={list()}>
          {(insert, index) => (
            <li
              class="rack-slot"
              classList={{ bypassed: insert.bypass, "drop-target": dragging() !== null && dragging() !== insert.id }}
              draggable={true}
              onDragStart={(event) => {
                setDragging(insert.id);
                event.dataTransfer?.setData("text/x-taktloft-insert", String(insert.id));
                if (event.dataTransfer) event.dataTransfer.effectAllowed = "move";
              }}
              onDragEnd={() => setDragging(null)}
              onDragOver={(event) => {
                if (dragging() === null) return;
                event.preventDefault();
              }}
              onDrop={(event) => {
                const id = dragging();
                setDragging(null);
                if (id === null || id === insert.id) return;
                event.preventDefault();
                void ctl.change(id, { action: "move", to: index() });
              }}
            >
              <button
                type="button"
                class="rack-power"
                aria-pressed={!insert.bypass}
                aria-label={m.mixInsertPower({ name: insert.name })}
                title={insert.bypass ? m.mixInsertBypassed({ name: insert.name }) : m.mixInsertOn({ name: insert.name })}
                onClick={() => void ctl.change(insert.id, { action: "bypass", on: !insert.bypass })}
              >
                ⏻
              </button>
              <button
                type="button"
                class="rack-name"
                aria-pressed={insert.amp ? ampOpen()?.id === insert.id : insert.editorOpen}
                aria-label={m.mixInsertSlot({ number: index() + 1, name: insert.name })}
                title={
                  insert.amp || insert.editor ? m.mixInsertOpen({ name: insert.name }) : `${insert.name}: ${m.insertNoEditor()}`
                }
                onClick={(event) => {
                  if (insert.amp) showAmp(insert.id, event.currentTarget);
                  else if (insert.editor) void ctl.change(insert.id, { action: "editor", on: !insert.editorOpen });
                }}
              >
                {insert.name}
              </button>
              <button
                type="button"
                class="rack-remove"
                aria-label={m.insertRemoveNamed({ name: insert.name })}
                title={m.insertRemove()}
                onClick={() => void ctl.change(insert.id, { action: "remove" })}
              >
                ×
              </button>
            </li>
          )}
        </For>
      </ul>
      <Show when={ctl.loading()}>{(name) => <p class="rack-status">{m.insertLoading({ name: name() })}</p>}</Show>
      <Show when={anchor()}>
        {(element) => (
          <InsertPopover
            ctl={ctl}
            track={props.track}
            label={m.insertsOf({ track: props.label })}
            anchor={element()}
            pick={picking()}
            onClose={close}
            onAmp={(id) => showAmp(id)}
          />
        )}
      </Show>
      <Show when={ampOpen()} keyed>
        {(open) => (
          <AmpPanel ctl={ctl} id={open.id} label={m.ampOf({ track: props.label })} anchor={open.anchor} onClose={closeAmp} />
        )}
      </Show>
    </div>
  );
}

/** The level in decibels as text on a button; a click turns it into a field to type one. */
function DbField(props: { value: number; display?: number | null; onChange: (db: number) => void; onLeave: () => void }) {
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
          aria-label={`${m.mixTypeValue()}: ${dbText(props.display ?? props.value)}`}
          onClick={() => setEditing(true)}
        >
          {dbText(props.display ?? props.value)}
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

/** The marker of a control an automation lane drives: it shows the lane's value, the control sets the trim. */
function AutoBadge(props: { on: boolean; pan?: boolean }) {
  return (
    <Show when={props.on}>
      <span class="auto-badge" role="img" title={props.pan ? m.mixAutomatedPan() : m.mixAutomatedVolume()} aria-label={m.mixAutomated()}>
        A
      </span>
    </Show>
  );
}

export function ChannelStrip(props: { track: number; app: AppStore; followed: Followed }) {
  const app = props.app;
  const info = () => app.state.song.tracks[props.track];
  const mix = () => app.state.mixer.tracks[props.track];
  const name = () => info()?.name || m.trackUnnamed({ number: props.track + 1 });
  const selected = () => app.state.selection.track === props.track;
  const change = app.actions.setMix;
  // Memos, so a value that does not change (most frames) updates nothing.
  const shownVolume = createMemo(() => props.followed.volume(props.track, mix()?.volume ?? 0));
  const shownPan = createMemo(() => props.followed.pan(props.track));
  // A right-click on the fader or the knob: type an exact volume or pan.
  const editor = createMixEditor({
    name,
    volume: () => mix()?.volume ?? 0,
    pan: () => mix()?.pan ?? 0,
    onVolume: (volume) => change(props.track, { volume }),
    onPan: (pan) => change(props.track, { pan }),
    onLeave: app.actions.focusScore,
  });

  return (
    <Strip class="track-strip" track={props.track} label={m.mixerStripOf({ track: name() })} selected={selected()}>
      <div class="strip-body">
        <InsertRack app={app} track={props.track} label={name()} />
        <div class="eq-slot" hidden>
          {/* 3-band EQ: later (extension point) */}
        </div>
        <div class="pan-row">
          <Knob
            value={mix()?.pan ?? 0}
            label={m.mixPanKnob()}
            valueText={panText(mix()?.pan ?? 0)}
            display={shownPan()}
            onChange={(pan) => change(props.track, { pan })}
            onLeave={app.actions.focusScore}
            onContextMenu={editor.open("pan")}
          />
          <AutoBadge on={shownPan() !== null} pan />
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
            display={shownVolume()}
            onChange={(volume) => change(props.track, { volume })}
            onLeave={app.actions.focusScore}
            onContextMenu={editor.open("volume")}
          />
          <Show when={app.state.meters}>
            <Meter level={() => app.state.meters?.tracks[props.track] ?? 0} />
          </Show>
          <AutoBadge on={shownVolume() !== null} />
        </div>
      </div>
      <DbField
        value={mix()?.volume ?? 0}
        display={shownVolume()}
        onChange={(volume) => change(props.track, { volume })}
        onLeave={app.actions.focusScore}
      />
      <button
        type="button"
        class="scribble"
        aria-current={selected() ? "true" : undefined}
        title={m.mixSelectTrack()}
        onClick={() => {
          // As a click on a track name beside the score or in the track overview: the cursor
          // goes to the track and the Edit panel shows its Track tab (#527).
          void goToTrack(app, props.track).then(() => {
            showEditTab("track");
            app.actions.focusScore();
          });
        }}
      >
        <Show when={info()}>{(track) => <Icon type={instrumentType(track())} />}</Show>
        <span class="scribble-name">{name()}</span>
      </button>
      {editor.view()}
    </Strip>
  );
}

export function MasterStrip(props: { app: AppStore; followed: Followed }) {
  const app = props.app;
  const shownVolume = createMemo(() => props.followed.volume(null, app.state.mixer.master));
  const editor = createMixEditor({
    name: () => m.mixMasterStrip(),
    volume: () => app.state.mixer.master,
    onVolume: (master) => app.actions.setMix(null, { master }),
    onLeave: app.actions.focusScore,
  });
  return (
    <Strip class="master-strip" label={m.mixMasterStrip()}>
      <div class="strip-body">
        <InsertRack app={app} track={null} label={m.insertsMaster()} />
        <div class="pan-row" />
        <div class="mute-solo" />
        <div class="fader-row">
          <Fader
            value={app.state.mixer.master}
            label={m.mixMaster()}
            display={shownVolume()}
            onChange={(master) => app.actions.setMix(null, { master })}
            onLeave={app.actions.focusScore}
            onContextMenu={editor.open("volume")}
          />
          <Show when={app.state.meters}>
            <Meter level={() => app.state.meters?.master ?? [0, 0]} />
          </Show>
          <AutoBadge on={shownVolume() !== null} />
        </div>
      </div>
      <DbField
        value={app.state.mixer.master}
        display={shownVolume()}
        onChange={(master) => app.actions.setMix(null, { master })}
        onLeave={app.actions.focusScore}
      />
      <div class="scribble master-label">
        <span class="scribble-name">{m.mixMasterStrip()}</span>
      </div>
      {editor.view()}
    </Strip>
  );
}
