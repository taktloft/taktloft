// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// A panel of topics (Page and style #143, the settings #745): the topics on the left, a search
// over all of them above. In a narrow panel the topics are a list beside the search instead.
// The up and down arrows, Home and End go through the topics; Esc clears the search.

import "./topics.css";
import { createSignal, For, type JSX, onCleanup, onMount, Show } from "solid-js";
import { Icon } from "../icon";

/** Below this width the topics are a list at the top, below this height there is no room for
 *  more than the content (CSS px at interface size 1). */
const NARROW = 400;
const LOW = 240;

export interface TopicPanelProps<T extends string> {
  class?: string;
  ref?: (element: HTMLDivElement) => void;
  topics: ReadonlyArray<{ id: T; title: () => string }>;
  topic: T;
  onTopic: (topic: T) => void;
  query: string;
  onQuery: (query: string) => void;
  /** What the list of topics is called for a screen reader, and the search. */
  listLabel: string;
  searchLabel: string;
  /** Right of the search in a low panel, and below everything in a higher one. */
  more?: () => JSX.Element;
  end?: () => JSX.Element;
  /** Above `end`, or at the bottom of a low panel. */
  above?: () => JSX.Element;
  children: JSX.Element;
}

export function TopicPanel<T extends string>(props: TopicPanelProps<T>): JSX.Element {
  let root!: HTMLDivElement;
  let nav: HTMLElement | undefined;
  const [room, setRoom] = createSignal({ narrow: false, low: false });
  const searching = () => props.query.trim() !== "";
  const title = () => props.topics.find((t) => t.id === props.topic)?.title() ?? "";
  const show = (topic: T) => {
    props.onQuery("");
    props.onTopic(topic);
  };

  onMount(() => {
    props.ref?.(root);
    const observer = new ResizeObserver(() => {
      const next = { narrow: root.clientWidth < NARROW, low: root.clientHeight < LOW };
      setRoom((before) => (before.narrow === next.narrow && before.low === next.low ? before : next));
    });
    observer.observe(root);
    onCleanup(() => observer.disconnect());
  });

  function onNavKey(event: KeyboardEvent): void {
    const buttons = [...(nav?.querySelectorAll<HTMLElement>("button") ?? [])];
    const at = buttons.indexOf(event.target as HTMLElement);
    const to = { ArrowUp: at - 1, ArrowDown: at + 1, Home: 0, End: buttons.length - 1 }[event.key];
    if (at < 0 || to === undefined) return;
    event.preventDefault();
    event.stopPropagation();
    buttons[Math.min(Math.max(to, 0), buttons.length - 1)]?.focus();
  }

  return (
    <div
      class={`topic-panel ${props.class ?? ""}`}
      ref={root}
      data-narrow={room().narrow}
      data-low={room().low}
      onKeyDown={(event) => {
        if (event.key !== "Escape" || event.defaultPrevented || !searching()) return;
        event.preventDefault();
        event.stopPropagation();
        props.onQuery("");
      }}
    >
      <div class="style-top">
        <Show when={room().narrow}>
          <select class="style-subject" aria-label={props.listLabel} value={props.topic} onChange={(event) => show(event.currentTarget.value as T)}>
            <For each={props.topics}>
              {(t) => (
                <option value={t.id} selected={t.id === props.topic}>
                  {t.title()}
                </option>
              )}
            </For>
          </select>
        </Show>
        <label class="style-search">
          <Icon name="search" />
          <input
            type="search"
            value={props.query}
            placeholder={props.searchLabel}
            aria-label={props.searchLabel}
            onInput={(event) => props.onQuery(event.currentTarget.value)}
          />
        </label>
        <Show when={room().low}>{props.more?.()}</Show>
      </div>
      <div class="style-middle">
        <Show when={!room().narrow}>
          <nav class="style-nav" ref={(element) => (nav = element)} aria-label={props.listLabel} onKeyDown={onNavKey}>
            <For each={props.topics}>
              {(t) => (
                <button type="button" data-subject={t.id} aria-pressed={!searching() && t.id === props.topic} onClick={() => show(t.id)}>
                  {t.title()}
                </button>
              )}
            </For>
          </nav>
        </Show>
        <div class="style-body" role="region" aria-label={searching() ? props.searchLabel : title()}>
          {props.children}
        </div>
      </div>
      {props.above?.()}
      <Show when={!room().low}>{props.end?.()}</Show>
    </div>
  );
}
