// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// A box beside a button with more controls: a strip's section (inspector/line.tsx, #726), the
// signs behind a group's ▾ and the bar's signatures (#205). It lies in the document of the window
// its button is in, so it also works in a pop-out window. Escape closes it and the focus goes back
// to the button.

import "./popover.css";
import { type JSX, onCleanup, onMount } from "solid-js";
import { Portal } from "solid-js/web";

/** A press or the focus there doesn't close the box: what its own controls open. (These lie
 *  over it; anything else, like the search, closes it.) */
const KEEPS_OPEN = "dialog, .curve-editor, .value-editor, .insert-popover";

export interface PopoverProps {
  anchor: HTMLElement;
  label: string;
  /** In layout px (default 300); less in a window that is narrower. */
  width?: number;
  /** "line": below or above the anchor. "beside": to its right where there is room. */
  place?: "line" | "beside";
  onClose: (refocus: boolean) => void;
  children: JSX.Element;
}

export function Popover(props: PopoverProps): JSX.Element {
  const doc = props.anchor.ownerDocument;
  const view = doc.defaultView ?? window;
  const zoom = Number(getComputedStyle(doc.documentElement).getPropertyValue("--ui-zoom")) || 1;
  const width = Math.min(props.width ?? 300, view.innerWidth / zoom - 8);
  const rect = props.anchor.getBoundingClientRect();
  const left = Math.max(4, Math.min(rect.left, view.innerWidth - width * zoom - 4)) / zoom;
  // Below the line in the upper half of the window (a strip at the top), else above it.
  const below = rect.top + rect.height / 2 < view.innerHeight / 2;
  const room = (below ? view.innerHeight - rect.bottom : rect.top) - 8;
  const line = {
    width: `${width}px`,
    left: `${left}px`,
    "max-height": `${Math.max(80, room) / zoom}px`,
    ...(below ? { top: `${(rect.bottom + 2) / zoom}px` } : { bottom: `${(view.innerHeight - rect.top + 2) / zoom}px` }),
  };
  let element!: HTMLDivElement;
  /** Beside the anchor, moved up as far as it takes to show all of it. */
  const placeBeside = () => {
    element.style.maxHeight = `${(view.innerHeight - 8) / zoom}px`;
    const { width: w, height: h } = element.getBoundingClientRect();
    const right = rect.right + 6 + w <= view.innerWidth - 4;
    const top = Math.max(4, Math.min(right ? rect.top - 8 : rect.bottom + 4, view.innerHeight - h - 4));
    element.style.left = `${Math.max(4, right ? rect.right + 6 : Math.min(rect.left, view.innerWidth - w - 4)) / zoom}px`;
    element.style.top = `${top / zoom}px`;
  };
  const inside = (target: EventTarget | null) => {
    const node = target as Element | null;
    return !!node && (element.contains(node) || props.anchor.contains(node) || !!node.closest?.(KEEPS_OPEN));
  };
  const outside = (event: PointerEvent) => {
    if (!inside(event.target)) props.onClose(false);
  };
  const resized = () => props.onClose(false);
  onMount(() => {
    if (props.place === "beside") {
      placeBeside();
      // Its controls can come and go while it is open.
      const observer = new ResizeObserver(placeBeside);
      observer.observe(element);
      onCleanup(() => observer.disconnect());
    }
    doc.addEventListener("pointerdown", outside, true);
    view.addEventListener("resize", resized);
    (element.querySelector<HTMLElement>("button:not(:disabled), input, select, textarea") ?? element).focus({ preventScroll: true });
  });
  onCleanup(() => {
    doc.removeEventListener("pointerdown", outside, true);
    view.removeEventListener("resize", resized);
  });

  return (
    <Portal mount={doc.body}>
      <div
        ref={element}
        class="edit-popover"
        role="dialog"
        aria-label={props.label}
        tabindex="-1"
        style={props.place === "beside" ? { width: `${width}px` } : line}
        onKeyDown={(event) => {
          if (event.key !== "Escape" || event.defaultPrevented) return;
          event.preventDefault();
          event.stopPropagation();
          props.onClose(true);
        }}
        onFocusOut={(event) => {
          // Tabbed out. (A control that redraws itself leaves no related target.)
          if (event.relatedTarget && !inside(event.relatedTarget)) props.onClose(false);
        }}
      >
        <p class="edit-popover-title">{props.label}</p>
        {props.children}
      </div>
    </Portal>
  );
}
