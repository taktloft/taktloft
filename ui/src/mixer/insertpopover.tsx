// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The plugin inserts of a channel (inserts.tsx) in a popover next to the strip's insert
// slot. It is placed in the document of the window the strip is in, so it also works in a
// pop-out window. Escape closes it and the focus goes back to the slot; Tab keeps its order.

import { onCleanup, onMount } from "solid-js";
import { Portal } from "solid-js/web";
import { type InsertsController, InsertPanel } from "../inserts";

export interface InsertPopoverProps {
  ctl: InsertsController;
  /** The track (0-based), or `null` for the master. */
  track: number | null;
  label: string;
  /** The slot the popover opens from. */
  anchor: HTMLElement;
  /** Opens with the plugin search. */
  pick?: boolean;
  onClose: () => void;
}

export function InsertPopover(props: InsertPopoverProps) {
  const doc = props.anchor.ownerDocument;
  const view = doc.defaultView ?? window;
  const zoom = Number(getComputedStyle(doc.documentElement).getPropertyValue("--ui-zoom")) || 1;
  const rect = props.anchor.getBoundingClientRect();
  const width = 300 * zoom;
  const left = Math.max(4, Math.min(rect.left, view.innerWidth - width - 4)) / zoom;
  // Above the slot when it sits in the lower half of the window (the mixer is at the bottom).
  const above = rect.bottom > view.innerHeight / 2;
  const style = above
    ? { left: `${left}px`, bottom: `${(view.innerHeight - rect.top + 2) / zoom}px` }
    : { left: `${left}px`, top: `${(rect.bottom + 2) / zoom}px` };
  let element!: HTMLDivElement;

  const outside = (event: MouseEvent) => {
    const target = event.target as Node;
    if (!element.contains(target) && !props.anchor.contains(target)) props.onClose();
  };
  onMount(() => {
    doc.addEventListener("pointerdown", outside, true);
    if (!props.pick) element.querySelector<HTMLElement>("button:not(:disabled), input:not([hidden])")?.focus();
  });
  onCleanup(() => doc.removeEventListener("pointerdown", outside, true));

  return (
    <Portal mount={doc.body}>
      <div ref={element} class="insert-popover" style={style}>
        <InsertPanel
          ctl={props.ctl}
          track={props.track}
          label={props.label}
          pick={props.pick}
          onClose={props.onClose}
        />
      </div>
    </Portal>
  );
}
