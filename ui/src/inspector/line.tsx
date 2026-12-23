// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// In a strip, a section too tall for it is one line with its current value; a click opens its
// controls in place, in a box beside the line (#726). The box is placed in the document of the
// window the panel is in, so it also works in a pop-out window. Escape closes it and the focus
// goes back to the line.

import { type Accessor, createContext, createSignal, type JSX, onCleanup, onMount, Show, useContext } from "solid-js";
import { Portal } from "solid-js/web";
import type { EditShape } from "./shape";

/** The panel's shape and the height of its content area (layout px). */
export interface EditLayout {
  shape: EditShape;
  height: number;
}

/** Outside the panel (the focus layout's popover) everything is one column. */
const OUTSIDE: EditLayout = { shape: "column", height: 0 };
export const EditLayoutContext = createContext<Accessor<EditLayout>>(() => OUTSIDE);
export const useEditLayout = (): Accessor<EditLayout> => useContext(EditLayoutContext);

const WIDTH = 300;
/** A press or the focus there doesn't close the box: what its own controls open. (These lie
 *  over it; anything else, like the search, closes it.) */
const KEEPS_OPEN = "dialog, .curve-editor, .value-editor, .insert-popover";

function LinePopover(props: { anchor: HTMLElement; label: string; children: JSX.Element; onClose: (refocus: boolean) => void }) {
  const doc = props.anchor.ownerDocument;
  const view = doc.defaultView ?? window;
  const zoom = Number(getComputedStyle(doc.documentElement).getPropertyValue("--ui-zoom")) || 1;
  const rect = props.anchor.getBoundingClientRect();
  const left = Math.max(4, Math.min(rect.left, view.innerWidth - WIDTH * zoom - 4)) / zoom;
  // Below the line in the upper half of the window (a strip at the top), else above it.
  const below = rect.top + rect.height / 2 < view.innerHeight / 2;
  const room = (below ? view.innerHeight - rect.bottom : rect.top) - 8;
  const style = {
    left: `${left}px`,
    "max-height": `${Math.max(80, room) / zoom}px`,
    ...(below ? { top: `${(rect.bottom + 2) / zoom}px` } : { bottom: `${(view.innerHeight - rect.top + 2) / zoom}px` }),
  };
  let element!: HTMLDivElement;
  const inside = (target: EventTarget | null) => {
    const node = target as Element | null;
    return !!node && (element.contains(node) || props.anchor.contains(node) || !!node.closest?.(KEEPS_OPEN));
  };
  const outside = (event: PointerEvent) => {
    if (!inside(event.target)) props.onClose(false);
  };
  const resized = () => props.onClose(false);
  onMount(() => {
    doc.addEventListener("pointerdown", outside, true);
    view.addEventListener("resize", resized);
    (element.querySelector<HTMLElement>("button:not(:disabled), input, select, textarea") ?? element).focus();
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
        style={style}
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

export function SectionLine(props: { id: string; title: string; value?: JSX.Element; children: JSX.Element }) {
  const [open, setOpen] = createSignal(false);
  let button!: HTMLButtonElement;
  return (
    <div class="edit-line" data-section={props.id}>
      <button
        type="button"
        ref={button}
        aria-haspopup="dialog"
        aria-expanded={open()}
        onClick={() => setOpen(!open())}
      >
        <span>{props.title}</span>
        <span class="edit-fold-value">{props.value}</span>
      </button>
      <Show when={open()}>
        <LinePopover
          anchor={button}
          label={props.title}
          onClose={(refocus) => {
            setOpen(false);
            if (refocus) button.focus();
          }}
        >
          {props.children}
        </LinePopover>
      </Show>
    </div>
  );
}
