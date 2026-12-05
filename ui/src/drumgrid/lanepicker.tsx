// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The "Add lane" menu.

import { For, Show, createEffect, createSignal, on, onCleanup, onMount } from "solid-js";
import { Portal } from "solid-js/web";
import type { DrumGroupId } from "../bridge/api";
import { m } from "../i18n";
import { GROUPS, type Offer, RESET, groupClass, groupLabel, matches, shortName } from "./model";

/** "Add lane": a search field over the sounds that have no lane yet, under their groups' names
 * (issue #338), each group's kit sounds before the General MIDI sounds the kit lacks, with the
 * sound's number and a dot in its group's colour. A click or Enter adds the sound's lane and keeps the list open,
 * so several can be added in a row; the arrows choose, Escape or a click elsewhere closes it.
 * Placed in the document of the window the panel is in, so it works in a pop-out window too. */
export function LanePicker(props: {
  anchor: HTMLElement;
  kit: Offer[];
  more: Offer[];
  /** The groups in the grid's order (the others follow in a drum set's order). */
  order: DrumGroupId[];
  canReset: boolean;
  onPick: (key: string) => void;
  onClose: () => void;
}) {
  const doc = props.anchor.ownerDocument;
  const view = doc.defaultView ?? window;
  const zoom = Number(getComputedStyle(doc.documentElement).getPropertyValue("--ui-zoom")) || 1;
  const rect = props.anchor.getBoundingClientRect();
  const width = 300 * zoom;
  const left = Math.max(4, Math.min(rect.left, view.innerWidth - width - 4)) / zoom;
  // Above the button when it sits in the lower half of the window (the grid is at the bottom).
  const above = rect.bottom > view.innerHeight / 2;
  const room = (above ? rect.top : view.innerHeight - rect.bottom) - 12;
  const style = {
    left: `${left}px`,
    "max-height": `${Math.min(420 * zoom, room) / zoom}px`,
    ...(above ? { bottom: `${(view.innerHeight - rect.top + 2) / zoom}px` } : { top: `${(rect.bottom + 2) / zoom}px` }),
  };
  const [query, setQuery] = createSignal("");
  const [chosen, setChosen] = createSignal(0);
  /** The matching sounds by group, in the grid's order of the groups. */
  const sections = () => {
    const found = [...props.kit, ...props.more].filter((o) => matches({ ...o, name: `${o.name} ${groupLabel(o.group ?? "percussion")}` }, query()));
    const order = [...props.order, ...GROUPS.map((g) => g.id).filter((g) => !props.order.includes(g))];
    return order.flatMap((id) => {
      const offers = found.filter((o) => (o.group ?? "percussion") === id);
      return offers.length > 0 ? [{ id, offers }] : [];
    });
  };
  const reset = () => props.canReset && matches({ key: RESET, name: m.drumGridResetLanes() }, query());
  /** Everything listed, in order, for the arrows and Enter. */
  const all = () => [...sections().flatMap((s) => s.offers), ...(reset() ? [{ key: RESET, name: m.drumGridResetLanes() }] : [])];
  createEffect(on(query, () => setChosen(0)));
  createEffect(() => {
    if (chosen() >= all().length) setChosen(Math.max(0, all().length - 1));
  });
  let element!: HTMLDivElement;
  let input!: HTMLInputElement;
  const outside = (event: MouseEvent) => {
    const target = event.target as Node;
    if (!element.contains(target) && !props.anchor.contains(target)) props.onClose();
  };
  onMount(() => {
    doc.addEventListener("mousedown", outside);
    input.focus();
  });
  onCleanup(() => doc.removeEventListener("mousedown", outside));
  function pick(key: string): void {
    props.onPick(key);
    if (key === RESET) props.onClose();
    else input.focus();
  }
  function onKeyDown(event: KeyboardEvent): void {
    const list = all();
    if (event.key === "Escape") props.onClose();
    else if (event.key === "ArrowDown") setChosen(Math.min(list.length - 1, chosen() + 1));
    else if (event.key === "ArrowUp") setChosen(Math.max(0, chosen() - 1));
    else if (event.key === "Enter") {
      if (list[chosen()]) pick(list[chosen()].key);
    } else return;
    event.preventDefault();
    event.stopPropagation();
    element.querySelector(".drumgrid-pick.chosen")?.scrollIntoView({ block: "nearest" });
  }
  const item = (o: Offer) => (
    <li>
      <button
        type="button"
        class="drumgrid-pick"
        classList={{ chosen: all()[chosen()]?.key === o.key }}
        tabIndex={-1}
        title={o.name}
        onMouseEnter={() => setChosen(all().findIndex((a) => a.key === o.key))}
        onClick={() => pick(o.key)}
      >
        <Show when={o.group}>
          <span class={`drumgrid-pick-dot ${groupClass(o.group!)}`} />
        </Show>
        <span class="drumgrid-pick-name">{o.label ? `${o.label} – ${shortName(o.name)}` : shortName(o.name)}</span>
        <Show when={o.midi !== undefined}>
          <span class="drumgrid-lane-midi">{o.midi}</span>
        </Show>
      </button>
    </li>
  );
  return (
    <Portal mount={doc.body}>
      <div ref={element} class="drumgrid-picker" role="dialog" aria-label={m.drumGridAddLaneTooltip()} style={style} onKeyDown={onKeyDown}>
        <input
          ref={input}
          type="search"
          class="drumgrid-search"
          placeholder={m.drumGridSearchSounds()}
          aria-label={m.drumGridSearchSounds()}
          value={query()}
          onInput={(event) => setQuery(event.currentTarget.value)}
        />
        <div class="drumgrid-picks">
          <For each={sections()}>
            {(section) => (
              <>
                <p class="drumgrid-picks-title">{groupLabel(section.id)}</p>
                <ul>
                  <For each={section.offers}>{item}</For>
                </ul>
              </>
            )}
          </For>
          <Show when={reset()}>
            <ul class="drumgrid-picks-reset">{item({ key: RESET, name: m.drumGridResetLanes() })}</ul>
          </Show>
          <Show when={all().length === 0}>
            <p class="drumgrid-picks-none">{m.drumGridNoSounds()}</p>
          </Show>
        </div>
      </div>
    </Portal>
  );
}
