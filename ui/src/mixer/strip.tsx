// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// A channel strip, top to bottom: the name with its icon, on a full strip the blocks (input,
// inserts, sends, output; blocks.tsx, inserts.tsx) and on a compact one how many there are, then
// pan, mute and solo, the fader with its scale and level meter, and the level as a number
// (click to type one). The name and the number stay visible at any panel height: the part
// between them (`.strip-body`) scrolls (#561).

import { type JSX, onCleanup, Show } from "solid-js";
import { showEditTab } from "../app/edit-tab";
import { goToTrack } from "../app/go-to-track";
import type { AppStore } from "../app/store";
import { channelColor, stripStyle } from "../channelcolors";
import { m } from "../i18n";
import { Icon } from "../icon";
import { Icon as TrackIcon } from "../tracks";
import type { Followed } from "../widgets/automated";
import { dropMove, endMove, marker, moving, overMove, startMove } from "../widgets/channelorder";
import { createMixEditor } from "../widgets/mixeditor";
import { FaderRow, InputBlock, LevelField, OutputBlock, PanMuteSolo, SendBlock } from "./blocks";
import { type Channel, createChannel } from "./channel";
import { InsertRack } from "./inserts";
import { MAIN } from "./routes";
import { routing } from "./routing";

export function ChannelIcon(props: { ch: Channel }): JSX.Element {
  const icon = () => props.ch.icon();
  return (
    <span class="channel-icon" aria-hidden="true">
      {(() => {
        const i = icon();
        return "track" in i ? <TrackIcon type={i.track} /> : <Icon name={i.icon} />;
      })()}
    </span>
  );
}

/** The colour of a strip; the master has the accent colour until it gets one of its own. */
export function stripColor(app: AppStore, id: number): string {
  return (id === MAIN ? stripStyle(app, id)?.color : channelColor(app, id)) ?? "var(--primary)";
}

/** The colour the field starts from: what the strip shows, as the `#rrggbb` the field needs. */
function fieldColor(app: AppStore, id: number): string | undefined {
  if (id !== MAIN) return channelColor(app, id);
  return stripStyle(app, id)?.color ?? getComputedStyle(document.documentElement).getPropertyValue("--primary").trim();
}

/** Folds the strips that belong to channel `id` (a kit's drums, a bus's members), or shows
 * them; nothing for a channel without any. */
export function FoldButton(props: { id: number }): JSX.Element {
  const c = routing();
  const label = () => (c.folded(props.id) ? m.mixExpand() : m.mixFold());
  return (
    <Show when={c.foldable(props.id)}>
      <button
        type="button"
        class="strip-fold"
        aria-expanded={!c.folded(props.id)}
        aria-label={label()}
        title={label()}
        onClick={() => c.fold(props.id)}
      >
        <Icon name={c.folded(props.id) ? "chevron-right" : "chevron-left"} />
      </button>
    </Show>
  );
}

/** The channel's icon on its colour: a click picks another colour. */
export function ColorField(props: { app: AppStore; ch: Channel }): JSX.Element {
  const c = routing();
  return (
    <label class="strip-swatch strip-color" title={m.mixChannelColor()}>
      <ChannelIcon ch={props.ch} />
      <input
        type="color"
        aria-label={m.mixChannelColor()}
        value={fieldColor(props.app, props.ch.id)}
        onChange={(e) => void c.style([props.ch.id], { color: e.currentTarget.value })}
      />
    </label>
  );
}

/** The window to type an exact volume or pan (a right-click on the fader or the knob). */
export function channelEditor(app: AppStore, ch: Channel) {
  return createMixEditor({
    name: ch.name,
    volume: ch.volume,
    pan: ch.pan,
    onVolume: ch.setVolume,
    onPan: ch.setPan,
    onLeave: app.actions.focusScore,
  });
}

const CLASSES: Record<Channel["kind"], string> = {
  track: "track-strip",
  drums: "track-strip drum-bus",
  bus: "bus-strip",
  fx: "bus-strip fx-strip",
  drum: "drum-lane instrument-out",
  output: "bus-strip instrument-out",
  master: "master-strip",
};

/** What a full strip says beside the name: a bus, an FX channel, a plugin's main output. */
function Tag(props: { ch: Channel }) {
  const c = routing();
  const text = () => {
    if (props.ch.kind === "fx") return m.mixTagFx();
    if (props.ch.kind === "bus" || props.ch.kind === "drums") return m.mixTagBus();
    // The strips of a plugin's other outputs count on from here.
    return c.data().buses.some((b) => b.port?.track === props.ch.id) ? "1/2" : "";
  };
  return (
    <Show when={text()}>
      <small class="strip-tag">{text()}</small>
    </Show>
  );
}

/** How many inserts and sends a compact strip has. */
function Badges(props: { ch: Channel }) {
  const c = routing();
  const inserts = () => c.list(props.ch.id).length;
  const sends = () => c.links(props.ch.id).filter((s) => !s.group).length;
  return (
    <div class="strip-badges">
      <Show when={inserts()}>
        <span>{m.mixFxCount({ count: inserts() })}</span>
      </Show>
      <Show when={sends()}>
        <span>{sends() === 1 ? m.mixSendOne() : m.mixSendCount({ count: sends() })}</span>
      </Show>
    </div>
  );
}

export function Strip(props: { app: AppStore; id: number; followed: Followed; full: boolean }) {
  const app = props.app;
  const c = routing();
  const id = props.id;
  const ch = createChannel(app, props.followed, id);
  const editor = channelEditor(app, ch);
  const selected = () => (id === MAIN ? c.masterSelected() : c.group().includes(id));
  const parent = () => c.parent(id);
  let click: ReturnType<typeof setTimeout> | undefined;
  onCleanup(() => clearTimeout(click));

  function pressName(e: MouseEvent): void {
    if (id >= MAIN || e.ctrlKey || e.shiftKey || e.metaKey) return;
    // As a click on a track name beside the score or in the track overview: the cursor goes to
    // the track and the Edit panel shows its Track tab (#527).
    const navigate = () => {
      void goToTrack(app, id).then(() => {
        showEditTab("track");
        app.actions.focusScore();
      });
    };
    // A double click folds a kit: it must not move the cursor first.
    if (!c.foldable(id)) navigate();
    else {
      clearTimeout(click);
      if (e.detail <= 1) click = setTimeout(navigate, 320);
    }
  }
  const hint = () => {
    const into = parent();
    return [
      ch.name(),
      ch.about(),
      into === undefined ? "" : m.mixInto({ name: c.name(into) }),
      id === MAIN ? "" : m.mixRoutingHint(),
    ]
      .filter(Boolean)
      .join("\n");
  };

  return (
    <section
      class={`channel-strip ${CLASSES[ch.kind]}`}
      classList={{ selected: selected(), full: props.full, muted: ch.mute() }}
      role="group"
      aria-label={ch.kind === "track" || ch.kind === "drums" ? m.mixerStripOf({ track: ch.name() }) : ch.name()}
      data-track={id === MAIN ? undefined : id}
      data-parent={parent()}
      data-moving={moving() === id || undefined}
      data-place={marker()?.at === id ? (marker()?.after ? "after" : "before") : undefined}
      style={{
        "--track-color": stripColor(app, id),
        "--family": channelColor(app, parent() ?? id),
      }}
      onDragOver={(e) => {
        if (id !== MAIN) overMove(e, id);
      }}
      onDblClick={(e) => {
        // A double click on a free part folds the channel, as one on its name does.
        const free = !(e.target as Element).closest("button, input, select, label, [role=slider], .rack-slot");
        if (free && c.foldable(id)) c.fold(id);
      }}
      onDrop={(e) => {
        if (marker()?.at === id) void dropMove(e, app, c.reorder);
      }}
    >
      <div class="strip-name">
        <ColorField app={app} ch={ch} />
        <button
          type="button"
          class="scribble"
          draggable={id !== MAIN}
          aria-current={selected() ? "true" : undefined}
          title={hint()}
          onDragStart={(e) => startMove(e, id)}
          onDragEnd={endMove}
          onClick={pressName}
          onDblClick={() => {
            clearTimeout(click);
            if (c.foldable(id)) c.fold(id);
          }}
        >
          <span class="scribble-name">{ch.name()}</span>
          <Show when={props.full}>
            <Tag ch={ch} />
          </Show>
        </button>
        <FoldButton id={id} />
      </div>
      <div class="strip-body">
        <Show when={props.full} fallback={<Badges ch={ch} />}>
          <InputBlock ch={ch} />
          <InsertRack app={app} track={ch.owner} label={ch.kind === "master" ? m.insertsMaster() : ch.name()} />
          <SendBlock ch={ch} />
          <OutputBlock ch={ch} />
        </Show>
        <div class="mix-block fader-block">
          <PanMuteSolo app={app} ch={ch} editor={editor} />
          <FaderRow app={app} ch={ch} editor={editor} />
        </div>
      </div>
      <div class="strip-foot">
        <LevelField ch={ch} />
      </div>
      {editor.view()}
    </section>
  );
}
