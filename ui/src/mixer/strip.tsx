// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// A channel strip like a mixing desk's (Studio One's console as the model), top to bottom: the
// insert rack (a guitar's amp is its first insert), (a place for an EQ), pan knob, mute and
// solo, the fader with its scale and level meter, the level as a number (click to type one)
// and, at the foot, the scribble strip with the track's icon and name. The master has the same
// strip without pan, mute and solo. The level field and the scribble strip stay visible at any
// panel height: the part above them (`.strip-body`) gives up height, the fader first (#561).

import { createMemo, createSignal, For, type JSX, onCleanup, Show } from "solid-js";
import { moving, marker, dropMove, overMove, startMove, endMove } from "../widgets/channelorder";
import { showEditTab } from "../app/edit-tab";
import { goToTrack } from "../app/go-to-track";
import type { AppStore } from "../app/store";
import { SoloButton } from "../widgets/solo";
import { m } from "../i18n";
import { Icon, instrumentType, dbText, panText } from "../tracks";
import type { Followed } from "./automated";
import { parsePan, panValueText, parseVolume, volumeText } from "../widgets/valueparse";
import { Fader } from "../widgets/fader";
import { AmpPanel } from "./amppanel";
import { InsertPopover } from "./insertpopover";
import { Knob } from "../widgets/knob";
import { createMixEditor } from "../widgets/mixeditor";
import { channelColor, stripStyle } from "../channelcolors";
import { MAIN, routing, SendRack, OutputMenu } from "./routing";
import { Meter } from "./meter";

function InputStage(props: { track: number | null }) {
  const c = routing();
  const current = () => c.input(props.track);
  const [preview, setPreview] = createSignal<number>();
  const db = () => preview() ?? current().db;
  // Coalesce pointer events while the host applies a gain change, retaining the final value.
  let timer: ReturnType<typeof setTimeout> | undefined;
  let disposed = false;
  onCleanup(() => {
    disposed = true;
    clearTimeout(timer);
  });
  async function commit() {
    const gain = preview();
    if (gain === undefined || disposed) return;
    await c.setInput(props.track, { db: gain });
    if (disposed) return;
    if (preview() === gain) {
      timer = undefined;
      setPreview(undefined);
    } else timer = setTimeout(() => void commit(), 35);
  }
  function adjust(value: number) {
    setPreview(Math.round(value * 180) / 10);
    timer ??= setTimeout(() => void commit(), 25);
  }
  return (
    <div class="input-stage">
      <Knob value={db() / 18} label={m.mixTrim()} valueText={dbText(db())} onChange={adjust} />
      <div title={m.mixTrim()}>
        <span>TRIM</span>
        <strong>
          {db() > 0 ? "+" : ""}
          {db().toFixed(1)} dB
        </strong>
      </div>
      <button
        class="phase"
        type="button"
        aria-pressed={current().invert}
        title={m.mixPhase()}
        aria-label={m.mixPhase()}
        onClick={() => void c.setInput(props.track, { toggle: true })}
      >
        Ø
      </button>
    </div>
  );
}

/**
 * The insert rack of one channel, like Studio One's: a header with "+" (the plugin search,
 * in a popover) and one row per insert in processing order. A row's power button bypasses
 * the plugin, its name shows the plugin's window (the amp's: its settings beside the rack),
 * × removes it. Drag a row or press Alt+Up/Down on its name to reorder.
 * "⋯" opens load/save for the chain.
 */
function InsertRack(props: { app: AppStore; track: number | null; label: string }) {
  const [anchor, setAnchor] = createSignal<HTMLElement | null>(null);
  const [picking, setPicking] = createSignal(false);
  const c = routing();
  const instrument = () => (props.track === null ? undefined : c.instrument(props.track));
  const target = () => (c.target()?.track === props.track ? c.target()?.slot : undefined);
  const clear = () => {
    c.setDrag(undefined);
    c.setTarget(undefined);
  };
  const dragOver = (e: DragEvent) => {
    const d = c.drag();
    if (!d || !e.dataTransfer) return;
    const copy = d.track !== props.track;
    if (copy && full()) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = copy ? "copy" : "move";
    const rows = [...rack.querySelectorAll(".rack-effect")];
    const slot = rows.filter((el) => {
      const box = el.getBoundingClientRect();
      return e.clientY > box.top + box.height / 2;
    }).length;
    if (slot !== target()) c.setTarget({ track: props.track, slot });
  };
  const drop = (e: DragEvent) => {
    const d = c.drag(),
      at = target();
    if (!d || at === undefined) return;
    e.preventDefault();
    e.stopPropagation();
    clear();
    if (d.track !== props.track) void ctl.change(d.id, { action: "copy", track: props.track, to: at });
    else {
      const to = at - Number(at > d.index);
      if (to !== d.index) void ctl.change(d.id, { action: "move", to });
    }
  };
  // The amp whose settings are open, and the button they belong to.
  const [ampOpen, setAmpOpen] = createSignal<{ id: number; anchor: HTMLElement } | null>(null);
  let rack!: HTMLDivElement;
  const ctl = props.app.inserts;
  const list = () => ctl.of(props.track);
  const full = () => list().length >= ctl.state().max;

  function open(element: HTMLElement, pick: boolean): void {
    void ctl.refresh();
    setPicking(pick);
    // The context menu can open a chain or picker even in the fader-only view.
    const family = rack.closest(".channel-strip")?.querySelector<HTMLElement>(".strip-family");
    setAnchor(element.getClientRects().length ? element : (family ?? element));
  }
  function close(): void {
    const element = anchor();
    setAnchor(null);
    const target = element?.isConnected
      ? element
      : element?.closest(".insert-rack")?.querySelector<HTMLElement>(".rack-add");
    target?.focus();
  }
  function showAmp(id: number, anchor: HTMLElement): void {
    setAnchor(null);
    setAmpOpen(ampOpen()?.id === id ? null : { id, anchor });
  }
  function closeAmp(): void {
    const open = ampOpen();
    setAmpOpen(null);
    const index = list().findIndex((i) => i.id === open?.id);
    (
      rack.querySelectorAll<HTMLElement>(".rack-effect .rack-name")[index] ??
      rack.querySelector<HTMLElement>(".rack-add")
    )?.focus();
  }

  return (
    <>
      <InputStage track={props.track} />
      <div
        ref={rack}
        onDragOver={dragOver}
        onDrop={drop}
        onDragLeave={(e) => {
          if (!rack.contains(e.relatedTarget as Node | null) && target() !== undefined) c.setTarget(undefined);
        }}
        class="insert-rack"
        role="group"
        aria-label={m.mixInsertsOf({ track: props.label })}
      >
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
          <Show when={instrument()}>
            {(plugin) => (
              <li class="rack-slot rack-instrument">
                <button
                  class="rack-name"
                  title={plugin().name}
                  aria-pressed={plugin().editorOpen}
                  disabled={!plugin().editor}
                  onClick={() => void c.sounds.editor(props.track!, !plugin().editorOpen)}
                >
                  ♫ {plugin().name}
                </button>
                <button
                  class="rack-remove"
                  title={m.insertRemove()}
                  onClick={() =>
                    void c.sounds.set(
                      props.track!,
                      c.sounds.state().tracks[props.track!]?.options.find((o) => o !== "plugin") ?? "soundfont",
                    )
                  }
                >
                  ×
                </button>
              </li>
            )}
          </Show>
          <Show when={target() !== undefined && c.drag()}>
            {(d) => (
              <li class="rack-destination" style={{ top: ((target() ?? 0) + Number(!!instrument())) * 17 + "px" }}>
                <span>
                  {d().track === props.track ? m.mixDragMove() : m.mixDragCopy()} · #
                  {(target() ?? 0) +
                    1 +
                    Number(!!instrument()) -
                    Number(d().track === props.track && (target() ?? 0) > d().index)}
                </span>
              </li>
            )}
          </Show>
          <For each={list()}>
            {(insert, index) => (
              <li
                class="rack-slot rack-effect"
                classList={{ bypassed: insert.bypass, "rack-origin": c.drag()?.id === insert.id }}
                draggable={!insert.crashed}
                onDragStart={(e) => {
                  if (!e.dataTransfer) return;
                  e.dataTransfer.effectAllowed = "copyMove";
                  e.dataTransfer.setData("text/x-taktloft-insert", String(insert.id));
                  c.setDrag({
                    id: insert.id,
                    track: props.track,
                    index: index(),
                    name: insert.name,
                    source: props.label,
                  });
                }}
                onDragEnd={clear}
              >
                <button
                  type="button"
                  class="rack-power"
                  disabled={insert.crashed}
                  aria-pressed={!insert.bypass}
                  aria-label={m.mixInsertPower({ name: insert.name })}
                  title={
                    insert.bypass ? m.mixInsertBypassed({ name: insert.name }) : m.mixInsertOn({ name: insert.name })
                  }
                  onClick={() => void ctl.change(insert.id, { action: "bypass", on: !insert.bypass })}
                >
                  ⏻
                </button>
                <button
                  type="button"
                  class="rack-name"
                  aria-pressed={insert.amp ? ampOpen()?.id === insert.id : insert.editorOpen}
                  aria-label={m.mixInsertSlot({ number: index() + 1, name: insert.name })}
                  aria-keyshortcuts="Alt+ArrowUp Alt+ArrowDown"
                  onKeyDown={(e) => {
                    if (!e.altKey || (e.key !== "ArrowUp" && e.key !== "ArrowDown")) return;
                    e.stopPropagation();
                    e.preventDefault();
                    const to = index() + (e.key === "ArrowUp" ? -1 : 1);
                    if (to < 0 || to >= list().length) return;
                    void ctl.change(insert.id, { action: "move", to }).then(() => {
                      const at = list().findIndex((v) => v.id === insert.id);
                      rack.querySelectorAll<HTMLElement>(".rack-effect .rack-name")[at]?.focus();
                    });
                  }}
                  title={
                    insert.crashed
                      ? m.pluginStopped({ name: insert.name })
                      : [
                          insert.amp || insert.editor
                            ? m.mixInsertOpen({ name: insert.name })
                            : `${insert.name}: ${m.insertNoEditor()}`,
                          insert.latency > 0 ? m.insertLatency({ frames: insert.latency }) : "",
                        ]
                          .filter(Boolean)
                          .join("\n")
                  }
                  onClick={(event) => {
                    if (insert.amp) showAmp(insert.id, event.currentTarget);
                    else if (insert.editor) void ctl.change(insert.id, { action: "editor", on: !insert.editorOpen });
                  }}
                >
                  {(insert.crashed ? "⚠ " : "") +
                    (insert.format === "VST3" ? insert.name.replace(/^Taktloft /, "") : insert.name)}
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
          <For each={Array.from({ length: full() ? 0 : list().length || instrument() ? 1 : 2 }, (_, i) => i)}>
            {() => (
              <li class="rack-empty">
                <button
                  type="button"
                  aria-label={m.mixInsertAdd()}
                  title={m.mixInsertAdd()}
                  disabled={ctl.loading() !== null}
                  onClick={(event) => open(event.currentTarget, true)}
                >
                  +
                </button>
              </li>
            )}
          </For>
        </ul>
        <Show when={ctl.loading(props.track)}>
          {(name) => <p class="rack-status">{m.insertLoading({ name: name() })}</p>}
        </Show>
        <Show when={anchor()}>
          {(element) => (
            <InsertPopover
              ctl={ctl}
              track={props.track}
              label={m.insertsOf({ track: props.label })}
              anchor={element()}
              pick={picking()}
              onClose={close}
            />
          )}
        </Show>
        <Show when={ampOpen()} keyed>
          {(open) => (
            <AmpPanel
              ctl={ctl}
              id={open.id}
              label={m.ampOf({ track: props.label })}
              anchor={open.anchor}
              onClose={closeAmp}
            />
          )}
        </Show>
      </div>
    </>
  );
}

/** Compact, directly editable readout below the corresponding control. */
export function MixField(props: {
  pan?: boolean;
  value: number;
  display?: number | null;
  onChange: (value: number) => void;
}) {
  const label = () => (props.pan ? m.mixPanKnob() : m.mixTypeValue());
  const text = () => (props.pan ? panValueText : dbText)(props.display ?? props.value);
  const [editing, setEditing] = createSignal(false);
  let button: HTMLButtonElement | undefined;

  function apply(input: HTMLInputElement): void {
    const typed = (props.pan ? parsePan : parseVolume)(input.value);
    if (typed === null) {
      input.setAttribute("aria-invalid", "true");
      input.select();
      return;
    }
    props.onChange(typed);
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
          class={props.pan ? "pan-readout" : "db-readout"}
          title={label()}
          aria-label={`${label()}: ${text()}`}
          onClick={() => setEditing(true)}
        >
          {text()}
        </button>
      }
    >
      <input
        type="text"
        class={props.pan ? "pan-input" : "db-input"}
        aria-label={label()}
        onInput={(event) => event.currentTarget.removeAttribute("aria-invalid")}
        value={(props.pan ? panValueText : volumeText)(props.value)}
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

function stripPeak(app: AppStore, id: number, pair?: [number, number]): number | [number, number] {
  return app.inserts.state().mono?.includes(id) ? Math.max(...(pair ?? [0, 0])) : (pair ?? [0, 0]);
}

function Strip(props: { class: string; children: JSX.Element; label: string; track?: number; selected?: boolean }) {
  const c = routing();
  const id = () => props.track ?? MAIN;
  return (
    <section
      onDragOver={(e) => {
        if (props.track !== undefined) overMove(e, id());
      }}
      onDrop={(e) => {
        if (marker()?.at === id()) void dropMove(e, c.app, c.reorder);
      }}
      data-moving={moving() === id() || undefined}
      data-place={marker()?.at === id() ? (marker()?.after ? "after" : "before") : undefined}
      data-parent={c.parent(id())}
      style={{ "--strip-accent": channelColor(c.app, id()), "--family": channelColor(c.app, c.parent(id()) ?? id()) }}
      data-accent={stripStyle(c.app, id())?.color ?? c.app.state.song.colors?.[id()]}
      onDblClick={(e) => {
        if (c.foldable(id()) && !(e.target as Element).closest(".fader-input,.knob,input,select,button:not(.scribble)"))
          c.fold(id());
      }}
      class={`channel-strip ${props.class}`}
      classList={{ selected: props.selected === true }}
      data-track={props.track}
      role="group"
      aria-label={props.label}
    >
      <div
        class="strip-family"
        draggable={props.track !== undefined}
        onDragStart={(e) => startMove(e, id())}
        onDragEnd={endMove}
        onClick={() => {
          if (c.foldable(id())) c.fold(id());
        }}
      >
        {c.foldable(id())
          ? (c.folded(id()) ? "▸ " : "▾ ") + c.name(id()) + " · BUS"
          : c.instrument(id())
            ? "♫ " + c.instrument(id())?.name
            : c.parent(id()) !== undefined
              ? "↳ " + c.name(c.parent(id())!)
              : (c.port(id())?.label ??
                (props.track === undefined
                  ? "MAIN"
                  : c.data().buses.find((b) => b.id === id())?.fx
                    ? "FX"
                    : "≡  " + c.name(id())))}
      </div>
      {props.children}
      <input
        class="strip-color"
        type="color"
        title={m.mixChannelColor()}
        aria-label={m.mixChannelColor()}
        value={stripStyle(c.app, id())?.color ?? channelColor(c.app, c.parent(id()) ?? id())}
        onChange={(e) => void c.style([id()], { color: e.currentTarget.value })}
      />
    </section>
  );
}

/** The marker of a control an automation lane drives: it shows the lane's value, the control sets the trim. */
export function AutoBadge(props: { on: boolean; pan?: boolean }) {
  return (
    <Show when={props.on}>
      <span
        class="auto-badge"
        role="img"
        title={props.pan ? m.mixAutomatedPan() : m.mixAutomatedVolume()}
        aria-label={m.mixAutomated()}
      >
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
  const c = routing();
  const selected = () => c.group().includes(props.track);
  const change = app.actions.setMix;
  // Memos, so a value that does not change (most frames) updates nothing.
  let drumClick: ReturnType<typeof setTimeout> | undefined;
  onCleanup(() => clearTimeout(drumClick));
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
    <Strip
      class={c.drums(props.track) ? "track-strip drum-bus" : "track-strip"}
      track={props.track}
      label={m.mixerStripOf({ track: name() })}
      selected={selected()}
    >
      <div class="strip-body">
        <InsertRack app={app} track={props.track} label={name()} />
        <SendRack id={props.track} />
        <OutputMenu id={props.track} />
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
          <MixField pan value={mix()?.pan ?? 0} display={shownPan()} onChange={(pan) => change(props.track, { pan })} />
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
          <SoloButton app={app} id={props.track} />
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
          <Meter
            rms={() => stripPeak(app, props.track, app.state.meters?.rms?.[props.track])}
            level={() => stripPeak(app, props.track, app.state.meters?.tracks[props.track])}
          />
          <AutoBadge on={shownVolume() !== null} />
        </div>
      </div>
      <MixField
        value={mix()?.volume ?? 0}
        display={shownVolume()}
        onChange={(volume) => change(props.track, { volume })}
      />
      <button
        type="button"
        class="scribble"
        draggable={true}
        onDragStart={(e) => startMove(e, props.track)}
        onDragEnd={endMove}
        aria-current={selected() ? "true" : undefined}
        title={m.mixRoutingHint()}
        onClick={(e) => {
          if (e.ctrlKey || e.shiftKey || e.metaKey) return;
          const navigate = () => {
            // As a click on a track name beside the score or in the track overview: the cursor
            // goes to the track and the Edit panel shows its Track tab (#527).
            void goToTrack(app, props.track).then(() => {
              showEditTab("track");
              app.actions.focusScore();
            });
          };
          if (c.drums(props.track)) {
            clearTimeout(drumClick);
            if (e.detail <= 1) drumClick = setTimeout(navigate, 320);
          } else navigate();
        }}
      >
        <Show when={info()}>{(track) => <Icon type={instrumentType(track())} />}</Show>
        <Show when={c.drums(props.track)}>{c.folded(props.track) ? "▸" : "▾"}</Show>
        <span class="scribble-name">{name()}</span>
        <Show when={c.instrument(props.track) && c.outputs(props.track).length}>
          <b class="port-first">1/2</b>
        </Show>
      </button>
      {editor.view()}
    </Strip>
  );
}

export function MasterStrip(props: { app: AppStore; followed: Followed }) {
  const app = props.app;
  const c = routing();
  const shownVolume = createMemo(() => props.followed.volume(null, app.state.mixer.master));
  const editor = createMixEditor({
    name: () => m.mixMasterStrip(),
    volume: () => app.state.mixer.master,
    onVolume: (master) => app.actions.setMix(null, { master }),
    onLeave: app.actions.focusScore,
  });
  return (
    <Strip class="master-strip" label={m.mixMasterStrip()} selected={c.masterSelected()}>
      <div class="strip-body">
        <InsertRack app={app} track={null} label={m.insertsMaster()} />
        <SendRack />
        <OutputMenu />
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
          <Meter rms={() => app.state.meters?.master_rms ?? [0, 0]} level={() => app.state.meters?.master ?? [0, 0]} />
          <AutoBadge on={shownVolume() !== null} />
        </div>
      </div>
      <MixField
        value={app.state.mixer.master}
        display={shownVolume()}
        onChange={(master) => app.actions.setMix(null, { master })}
      />
      <div class="scribble master-label">
        <span class="scribble-name">{m.mixMasterStrip()}</span>
      </div>
      {editor.view()}
    </Strip>
  );
}

export function BusStrip(props: { id: number; app: AppStore; followed: Followed }) {
  const c = routing(),
    id = props.id;
  const bus = () => c.data().buses.find((b) => b.id === id)!;
  const [db, setDb] = createSignal<number>(),
    [pan, setPan] = createSignal<number>();
  const display = createMemo(() => {
    const p = c.drumPort(id);
    return p ? props.followed.volume(p.track, db() ?? bus()?.db ?? 0, p.pair - 128) : null;
  });
  const volume = () => db() ?? bus().db,
    position = () => pan() ?? bus().pan;
  let timer: ReturnType<typeof setTimeout>;
  onCleanup(() => clearTimeout(timer));
  const update = (patch: { db?: number; pan?: number }) => {
    if (patch.db !== undefined) setDb(patch.db);
    if (patch.pan !== undefined) setPan(patch.pan);
    clearTimeout(timer);
    timer = setTimeout(() => c.changeBus(id, { db: volume(), pan: position() }), 80);
  };
  return (
    <Strip
      class={
        c.drumPort(id)
          ? "drum-lane instrument-out"
          : bus().port
            ? "bus-strip instrument-out"
            : bus().fx
              ? "bus-strip fx-strip"
              : "bus-strip"
      }
      track={id}
      label={bus().name}
      selected={c.group().includes(id)}
    >
      <div class="strip-body">
        <InsertRack app={props.app} track={id} label={bus().name} />
        <SendRack id={id} />
        <OutputMenu id={id} />
        <div class="pan-row">
          <Knob
            value={position()}
            display={props.followed.busPan(id)}
            label={m.mixPanKnob()}
            valueText={panText(position())}
            onChange={(pan) => update({ pan })}
          />
          <MixField pan value={position()} display={props.followed.busPan(id)} onChange={(pan) => update({ pan })} />
        </div>
        <div class="mute-solo">
          <button
            class="mix-toggle mute"
            aria-pressed={bus().mute}
            title={m.mixMute()}
            onClick={() => c.changeBus(id, { mute: !bus().mute })}
          >
            {m.mixMuteShort()}
          </button>
          <Show when={bus()}>
            <SoloButton app={props.app} id={id} onChange={(solo) => c.changeBus(id, { solo })} />
          </Show>
          <button
            class="mix-toggle"
            aria-label={bus().port ? m.mixOutputName() : m.mixBusName()}
            onClick={(e) => c.show(e, id)}
          >
            ⋯
          </button>
        </div>
        <div class="fader-row">
          <Fader value={volume()} display={display()} label={m.mixFader()} onChange={(db) => update({ db })} />
          <Meter
            rms={() => stripPeak(props.app, id, props.app.state.meters?.bus_rms?.[id - 1_000_000])}
            level={() => stripPeak(props.app, id, props.app.state.meters?.buses?.[id - 1_000_000])}
          />
        </div>
      </div>
      <MixField value={volume()} display={display()} onChange={(db) => update({ db })} />
      <button
        class="scribble"
        draggable={true}
        onDragStart={(e) => startMove(e, id)}
        onDragEnd={endMove}
        title={[bus().port?.label, bus().name, m.mixRoutingHint()].filter(Boolean).join(" · ")}
      >
        <Show when={bus().fx}>
          <b class="fx-badge">FX</b>
        </Show>
        <Show when={c.foldable(id)}>{c.folded(id) ? "▸" : "▾"}</Show>
        <span class="scribble-name">{bus().name}</span>
      </button>
    </Strip>
  );
}
