// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The blocks of a channel besides its inserts, in the order the signal takes: input, (inserts),
// volume and pan, sends, output. On a full strip they are small; `wide` is the column's form,
// with sliders and words.

import { createSignal, For, onCleanup, Show } from "solid-js";
import type { AppStore } from "../app/store";
import { m } from "../i18n";
import { Icon } from "../icon";
import { VOLUME_MIN } from "../levels";
import { dbText, panText } from "../tracks";
import { dbToPos, Fader, posToDb } from "../widgets/fader";
import { Knob } from "../widgets/knob";
import type { createMixEditor } from "../widgets/mixeditor";
import { SoloButton } from "../widgets/solo";
import { ValueEditor } from "../widgets/valueeditor";
import { parseGain, volumeText } from "../widgets/valueparse";
import type { Channel } from "./channel";
import { MixField } from "./field";
import { Meter } from "./meter";
import { type Link, MAIN } from "./routes";
import { routing } from "./routing";

/** The most the input trim turns up or down, in decibels. */
const TRIM = 18;

export function InputBlock(props: { ch: Channel; wide?: boolean }) {
  const c = routing();
  const owner = () => props.ch.owner;
  const [preview, setPreview] = createSignal<number>();
  const db = () => preview() ?? c.input(owner()).db;
  const inverted = () => c.input(owner()).invert;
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
    await c.setInput(owner(), { db: gain });
    if (disposed) return;
    if (preview() === gain) {
      timer = undefined;
      setPreview(undefined);
    } else timer = setTimeout(() => void commit(), 35);
  }
  function adjust(value: number) {
    setPreview(Math.round(value * 10) / 10);
    timer ??= setTimeout(() => void commit(), 25);
  }
  const text = () => dbText(db());
  const [typing, setTyping] = createSignal<HTMLElement>();
  const phase = () => (
    <button
      type="button"
      class="phase"
      aria-pressed={inverted()}
      title={m.mixPhase()}
      aria-label={m.mixPhase()}
      onClick={() => void c.setInput(owner(), { toggle: true })}
    >
      <Icon name="phase" />
      <Show when={props.wide}>
        <span>{m.mixInvert()}</span>
      </Show>
    </button>
  );
  return (
    <div class="mix-block input-stage" data-flow="input">
      <h3>{m.mixInput()}</h3>
      <div class="input-row">
        <Knob
          value={db() / TRIM}
          decibels={TRIM}
          label={m.mixTrim()}
          valueText={text()}
          onChange={(v) => adjust(v * TRIM)}
          onLeave={c.app.actions.focusScore}
          onContextMenu={(event) => {
            event.preventDefault();
            setTyping(event.currentTarget as HTMLElement);
          }}
        />
        <b title={m.mixTrim()}>{props.wide ? text() : text().replace(/ dB$/, "")}</b>
        {phase()}
      </div>
      <Show when={typing()}>
        {(anchor) => (
          <ValueEditor
            anchor={anchor()}
            title={m.mixTrimOf({ name: props.ch.name() })}
            text={volumeText(db())}
            hint={m.mixTrimEditHint({ limit: TRIM })}
            parse={(typed) => parseGain(typed, TRIM)}
            onCommit={adjust}
            onClose={(keyed) => {
              setTyping(undefined);
              if (keyed) c.app.actions.focusScore();
            }}
          />
        )}
      </Show>
    </div>
  );
}

/** A send on a full strip: a click on it opens the channel's menu, P switches between before and
 * after the fader. */
function SmallSend(props: { send: Link }) {
  const c = routing();
  const pre = () => !!props.send.pre;
  return (
    <div class="send-row" style={{ "--fill": `${dbToPos(props.send.db) * 100}%` }}>
      <button
        type="button"
        class="send-pre"
        aria-pressed={pre()}
        aria-label={m.mixPreOf({ name: c.label(props.send) })}
        title={pre() ? m.mixPreHint() : m.mixPostHint()}
        onClick={() => c.setSend(props.send, { pre: !pre() })}
      >
        {m.mixPreLetter()}
      </button>
      <button
        type="button"
        class="send-open"
        title={`${c.label(props.send)}: ${dbText(props.send.db)} · ${pre() ? m.mixPre() : m.mixPost()}`}
        onClick={(e) => c.show(e, props.send.from)}
      >
        <span>{sendName(c, props.send)}</span>
        <b>{level(props.send.db)}</b>
      </button>
    </div>
  );
}

/** Where a send goes: a bus, or an insert's sidechain input there. */
function sendName(c: ReturnType<typeof routing>, s: Link): string {
  if (s.key === null) return c.name(s.to);
  const insert = c.list(s.to).find((i) => i.id === s.key);
  return "SC " + (insert?.name.replace(/^Taktloft /, "") ?? c.name(s.to));
}
const level = (db: number) => (db <= VOLUME_MIN ? "−∞" : db.toFixed(1).replace("-", "−"));

function WideSend(props: { send: Link }) {
  const c = routing();
  const [held, setHeld] = createSignal<number>();
  const db = () => held() ?? props.send.db;
  const name = () => c.label(props.send);
  const tap = (pre: boolean) => (
    <button
      type="button"
      class="send-tap"
      aria-pressed={!!props.send.pre === pre}
      title={pre ? m.mixPreHint() : m.mixPostHint()}
      onClick={() => c.setSend(props.send, { pre })}
    >
      {pre ? m.mixPreShort() : m.mixPostShort()}
    </button>
  );
  return (
    <div class="send-wide" data-tap={props.send.pre ? "pre" : "post"}>
      <span class="send-name" title={name()}>
        <Icon name="arrow-right" />
        <span>{sendName(c, props.send)}</span>
      </span>
      <output>{dbText(db())}</output>
      <button
        type="button"
        class="rack-remove"
        aria-label={m.insertRemoveNamed({ name: name() })}
        title={m.mixSendRemove()}
        onClick={() => c.removeSend(props.send)}
      >
        <Icon name="x" />
      </button>
      <input
        type="range"
        class="track-volume"
        min="0"
        max="1000"
        value={Math.round(dbToPos(db()) * 1000)}
        style={{ "--fill": `${dbToPos(db()) * 100}%` }}
        aria-label={m.mixSendLevel({ name: name() })}
        aria-valuetext={dbText(db())}
        onInput={(e) => setHeld(Math.round(posToDb(e.currentTarget.valueAsNumber / 1000) * 10) / 10)}
        onChange={() => {
          const value = held();
          if (value !== undefined) c.setSend(props.send, { db: value });
          setHeld(undefined);
        }}
      />
      <span class="send-taps" role="group" aria-label={m.mixSendTap()}>
        {tap(true)}
        {tap(false)}
      </span>
    </div>
  );
}

export function SendBlock(props: { ch: Channel; wide?: boolean }) {
  const c = routing();
  const links = () => c.links(props.ch.id).filter((s) => !s.group);
  return (
    <div class="mix-block send-rack" data-flow="sends">
      <h3>{m.mixSends()}</h3>
      <Show when={props.ch.kind !== "master"} fallback={<span class="block-none">—</span>}>
        <For each={links()}>
          {(s) => (
            <Show when={props.wide} fallback={<SmallSend send={s} />}>
              <WideSend send={s} />
            </Show>
          )}
        </For>
        <button
          type="button"
          class="add-row send-add"
          title={m.mixBusTargets()}
          aria-label={m.mixAddSend()}
          onClick={(e) => c.show(e, props.ch.id)}
        >
          <Icon name="plus" />
          <Show when={props.wide}>
            <span>{m.mixAddSend()}</span>
          </Show>
        </button>
      </Show>
    </div>
  );
}

export function OutputBlock(props: { ch: Channel }) {
  const c = routing();
  const id = () => props.ch.id;
  const dest = () => c.links(id()).find((a) => a.group)?.to ?? MAIN;
  const track = () => c.port(id())?.track;
  const buses = () =>
    c.data().buses.filter((b) => !b.port && (!b.fx || dest() === b.id) && !c.blocked(id(), b.id));
  return (
    <div class="mix-block route-output" data-flow="output">
      <h3>{m.mixBusOutput()}</h3>
      <Show when={props.ch.kind !== "master"} fallback={<span class="block-none">—</span>}>
        <label class="route-select">
          <Icon name="arrow-right" />
          <select
            aria-label={m.mixBusOutput()}
            title={m.mixBusOutput()}
            onChange={(e) => c.output(id(), Number(e.currentTarget.value))}
          >
            {/* A drum of a kit or a separate output: back into its track. */}
            <Show when={track() !== undefined}>
              <option value={track()} selected={dest() === track()}>
                {c.name(track()!)}
              </option>
            </Show>
            <option value={MAIN} selected={dest() === MAIN}>
              {m.mixMasterStrip()}
            </option>
            <For each={buses()}>
              {(b) => (
                <option value={b.id} selected={dest() === b.id}>
                  {b.name}
                </option>
              )}
            </For>
          </select>
        </label>
      </Show>
    </div>
  );
}

type Editor = ReturnType<typeof createMixEditor>;

/** Pan, mute and solo. The master keeps their place empty, so the faders stay in line. */
export function PanMuteSolo(props: { app: AppStore; ch: Channel; editor: Editor }) {
  const ch = () => props.ch;
  return (
    <Show when={ch().setPan} fallback={<div class="pan-ms" />} keyed>
      {(setPan) => (
        <div class="pan-ms">
          <div class="pan-row">
            <Knob
              value={ch().pan()}
              label={m.mixPanKnob()}
              valueText={panText(ch().pan())}
              display={ch().shownPan()}
              onChange={setPan}
              onLeave={props.app.actions.focusScore}
              onContextMenu={props.editor.open("pan")}
            />
            <MixField pan value={ch().pan()} display={ch().shownPan()} onChange={setPan} />
            <AutoBadge on={ch().shownPan() !== null} pan />
          </div>
          <div class="mute-solo">
            <button
              type="button"
              class="mix-toggle mute"
              aria-pressed={ch().mute()}
              aria-label={m.mixMute()}
              title={m.mixMuteTooltip()}
              onClick={() => ch().setMute(!ch().mute())}
            >
              {m.mixMuteShort()}
            </button>
            <SoloButton app={props.app} id={ch().id} onChange={ch().setSolo} />
          </div>
        </div>
      )}
    </Show>
  );
}

export function FaderRow(props: { app: AppStore; ch: Channel; editor: Editor }) {
  return (
    <div class="fader-row">
      <Fader
        value={props.ch.volume()}
        label={props.ch.kind === "master" ? m.mixMaster() : m.mixFader()}
        display={props.ch.shownVolume()}
        onChange={props.ch.setVolume}
        onLeave={props.app.actions.focusScore}
        onContextMenu={props.editor.open("volume")}
      />
      <Meter rms={props.ch.rms} level={props.ch.peak} />
      <AutoBadge on={props.ch.shownVolume() !== null} />
    </div>
  );
}

export function LevelField(props: { ch: Channel }) {
  return <MixField value={props.ch.volume()} display={props.ch.shownVolume()} onChange={props.ch.setVolume} />;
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
