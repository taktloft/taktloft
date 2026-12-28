// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// One channel with all its blocks, in the order the signal takes them, and a thin line that
// shows the way: input, inserts, volume and pan, output, with a branch to each send from where
// it takes the signal (#695). Beside the mixer's compact strips, and in the Edit panel's Track
// tab (`fader`: with a fader and a meter of its own, since no strip is beside it).

import { createEffect, createSignal, For, type JSX, on, onCleanup, onMount, Show } from "solid-js";
import type { AppStore } from "../app/store";
import { channelColor } from "../channelcolors";
import { m } from "../i18n";
import { Icon } from "../icon";
import type { Followed } from "../widgets/automated";
import { FaderRow, InputBlock, LevelField, OutputBlock, PanMuteSolo, SendBlock } from "./blocks";
import { createChannel } from "./channel";
import { InsertRack } from "./inserts";
import { routing } from "./routing";
import { ChannelIcon, channelEditor } from "./strip";

/** The main line's distance from the column's left edge, and the lane of the pre-fader sends. */
const LINE = 9;
const LANE = 3;

interface Mark {
  kind: "main" | "branch" | "head" | "node" | "tap";
  d: string;
}
const dot = (kind: "node" | "tap", y: number): Mark => {
  const r = kind === "node" ? 2.6 : 2;
  return { kind, d: `M${LINE - r} ${y}a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0` };
};

/** The signal's way through the blocks of `root`, measured from where they are. */
function measureFlow(root: HTMLElement): Mark[] {
  const box = root.getBoundingClientRect();
  const zoom = box.width / root.offsetWidth || 1;
  const top = (el: Element) => (el.getBoundingClientRect().top - box.top) / zoom;
  const bottom = (el: Element) => (el.getBoundingClientRect().bottom - box.top) / zoom;
  const block = (name: string) => root.querySelector(`[data-flow="${name}"]`);
  const heads = ["input", "inserts", "fader", "output"].flatMap((name) => {
    const title = block(name)?.querySelector("h3");
    return title ? [(top(title) + bottom(title)) / 2] : [];
  });
  const [first, inserts, fader, output] = [heads[0], block("inserts"), block("fader"), block("output")];
  if (first === undefined || !inserts || !fader || !output) return [];
  const marks: Mark[] = [{ kind: "main", d: `M${LINE} ${first}V${bottom(output) - 6}` }];
  heads.forEach((y, i) => {
    const next = heads[i + 1];
    // An arrowhead halfway between two blocks, pointing down the chain.
    if (next !== undefined) marks.push({ kind: "head", d: `M${LINE - 3} ${(y + next) / 2 - 2}l3 3 3-3` });
    marks.push(dot("node", y));
  });
  const beforeFader = (bottom(inserts) + top(fader)) / 2 - 3;
  let pre = false;
  for (const send of root.querySelectorAll<HTMLElement>("[data-tap]")) {
    const y = top(send) + (bottom(send) - top(send)) * 0.3;
    const x = (send.getBoundingClientRect().left - box.left) / zoom;
    if (send.dataset.tap === "pre") {
      pre = true;
      marks.push({ kind: "branch", d: `M${LINE} ${beforeFader}H${LANE}V${y}H${x}` });
    } else marks.push({ kind: "branch", d: `M${LINE} ${y}H${x}` }, dot("tap", y));
  }
  if (pre) marks.push(dot("tap", beforeFader));
  return marks;
}

export function ChannelColumn(props: {
  app: AppStore;
  id: number;
  followed: Followed;
  fader?: boolean;
  onClose?: () => void;
}): JSX.Element {
  const app = props.app;
  const c = routing();
  const id = props.id;
  const ch = createChannel(app, props.followed, id);
  const editor = channelEditor(app, ch);
  let root!: HTMLDivElement;
  const [flow, setFlow] = createSignal<Mark[]>([]);
  const redraw = () => setFlow(measureFlow(root));
  onMount(() => {
    // Adding a row makes its block taller; a wider or narrower column moves nothing else.
    const observer = new ResizeObserver(redraw);
    for (const el of root.querySelectorAll("[data-flow]")) observer.observe(el);
    onCleanup(() => observer.disconnect());
  });
  createEffect(on(() => c.links(id).map((s) => `${s.to} ${s.key} ${s.pre}`).join(), redraw, { defer: true }));

  return (
    <aside
      class="channel-column"
      data-track={id}
      aria-label={m.mixChannelOf({ name: ch.name() })}
      style={{ "--track-color": ch.kind === "master" ? "var(--primary)" : channelColor(app, id) }}
    >
      <header>
        <ChannelIcon ch={ch} />
        <div>
          <b>{ch.name()}</b>
          <small>{ch.about()}</small>
        </div>
        <Show when={ch.kind !== "master"}>
          <input
            class="strip-color"
            type="color"
            title={m.mixChannelColor()}
            aria-label={m.mixChannelColor()}
            value={channelColor(app, id)}
            onChange={(e) => void c.style([id], { color: e.currentTarget.value })}
          />
        </Show>
        <Show when={props.onClose}>
          {(close) => (
            <button
              type="button"
              class="column-close"
              title={m.mixChannelHide({ name: ch.name() })}
              aria-label={m.mixChannelHide({ name: ch.name() })}
              onClick={() => close()()}
            >
              <Icon name="x" />
            </button>
          )}
        </Show>
      </header>
      <div class="column-blocks" ref={root}>
        <svg class="flow" aria-hidden="true">
          <For each={flow()}>{(mark) => <path class={mark.kind} d={mark.d} />}</For>
        </svg>
        <InputBlock ch={ch} wide />
        <InsertRack app={app} track={ch.owner} label={ch.kind === "master" ? m.insertsMaster() : ch.name()} wide />
        <div class="mix-block" data-flow="fader">
          <h3>{ch.kind === "master" ? m.mixVolume() : m.mixVolumePan()}</h3>
          <div class="volume-pan">
            <PanMuteSolo app={app} ch={ch} editor={editor} />
            <LevelField ch={ch} />
          </div>
          <Show when={props.fader}>
            <FaderRow app={app} ch={ch} editor={editor} />
          </Show>
        </div>
        <SendBlock ch={ch} wide />
        <OutputBlock ch={ch} />
      </div>
      {editor.view()}
    </aside>
  );
}
