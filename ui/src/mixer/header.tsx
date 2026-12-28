// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The mixer's buttons in the panel header, right of the tabs (#695): the picked channel's column,
// full or compact strips, and a new bus. They keep their words while the tabs leave room.

import { createSignal, onCleanup, onMount, Show } from "solid-js";
import { Portal } from "solid-js/web";
import { m } from "../i18n";
import { Icon } from "../icon";
import { MAIN } from "./routes";
import { routing } from "./routing";
import type { MixerView } from "./view";

/** Whether the tabs, the other header buttons and these with their words fit in the header. */
function wordsFit(slot: HTMLElement, bar: HTMLElement): boolean {
  const header = slot.closest<HTMLElement>(".dv-tabs-and-actions-container, .sheet-head");
  if (!header) return true;
  const tabs = header.querySelector<HTMLElement>(".dv-tabs-container");
  // What the words take, measured while they may be hidden: the hidden copy has them.
  const words = bar.querySelector<HTMLElement>(".head-measure")?.scrollWidth ?? 0;
  const tabWidth = [...(tabs?.children ?? [])].reduce((sum, tab) => sum + (tab as HTMLElement).offsetWidth, 0);
  return tabWidth + words + 24 <= header.clientWidth;
}

function Buttons(props: { slot: HTMLElement; view: MixerView; name: string }) {
  const c = routing();
  const view = props.view;
  const [narrow, setNarrow] = createSignal(false);
  let bar!: HTMLDivElement;
  onMount(() => {
    const measure = () => setNarrow(!wordsFit(props.slot, bar));
    const observer = new ResizeObserver(measure);
    const header = props.slot.closest(".dv-tabs-and-actions-container, .sheet-head");
    if (header) observer.observe(header);
    for (const el of header?.querySelectorAll(".dv-tabs-container, .dv-tab") ?? []) observer.observe(el);
    const copy = bar.querySelector(".head-measure");
    if (copy) observer.observe(copy);
    onCleanup(() => observer.disconnect());
  });
  const auto = () => view.wanted() && !view.room();
  const channelHint = () =>
    view.column() ? m.mixChannelHide({ name: props.name }) : m.mixChannelShow({ name: props.name });
  const fullHint = () => (auto() || !view.room() ? m.mixFullNoRoom() : view.full() ? m.mixFullOff() : m.mixFullOn());
  return (
    <div ref={bar} class="mixer-head" classList={{ narrow: narrow() }} role="toolbar" aria-label={m.mixToolbar()}>
      <div class="head-measure" aria-hidden="true">
        <Show when={!view.full()}>
          <span>{props.name}</span>
        </Show>
        <span>{m.mixFullStrips()}</span>
        <span>{m.mixAddBus()}</span>
      </div>
      <Show when={!view.full()}>
        <button
          type="button"
          class="channel-toggle"
          aria-pressed={view.column()}
          aria-label={channelHint()}
          title={channelHint()}
          onClick={() => view.setColumn(!view.column())}
        >
          <Icon name="panel-left" />
          <span>{props.name}</span>
        </button>
      </Show>
      <button
        type="button"
        class="view-toggle"
        aria-pressed={view.full()}
        aria-disabled={view.room() ? undefined : "true"}
        aria-label={m.mixFullStrips()}
        title={fullHint()}
        onClick={() => {
          if (view.room()) view.setWanted(!view.full());
        }}
      >
        <Icon name={view.full() ? "rows-3" : "columns-3"} />
        <span>{m.mixFullStrips()}</span>
      </button>
      <button
        type="button"
        class="add-bus"
        aria-label={m.mixCreateBus()}
        title={m.mixCreateBus()}
        onClick={(e) => {
          const box = e.currentTarget.getBoundingClientRect();
          c.open({ source: MAIN, empty: true, group: false, x: box.left, y: box.bottom + 4 });
        }}
      >
        <Icon name="plus" />
        <span>{m.mixAddBus()}</span>
      </button>
    </div>
  );
}

export function MixerHead(props: { slot: HTMLElement | null; view: MixerView; name: string }) {
  return (
    <Show when={props.slot} keyed>
      {(slot) => (
        <Portal mount={slot}>
          <Buttons slot={slot} view={props.view} name={props.name} />
        </Portal>
      )}
    </Show>
  );
}
