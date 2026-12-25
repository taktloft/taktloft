// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// In a strip, a section too tall for it is one line with its current value; a click opens its
// controls in place, in a box beside the line (#726, widgets/popover.tsx).

import { type Accessor, createContext, createSignal, type JSX, Show, useContext } from "solid-js";
import { Popover } from "../widgets/popover";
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
        <Popover
          anchor={button}
          label={props.title}
          onClose={(refocus) => {
            setOpen(false);
            if (refocus) button.focus();
          }}
        >
          {props.children}
        </Popover>
      </Show>
    </div>
  );
}
