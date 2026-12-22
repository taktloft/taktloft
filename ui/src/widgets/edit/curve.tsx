// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Bend and whammy bar: the preset's type and size, and the button that opens the curve editor.

import { For, Show } from "solid-js";
import type { AppStore } from "../../app/store";
import type { CurvePreset } from "../../bridge/api";
import { m } from "../../i18n";
import { type CurveKind, openCurveEditor } from "../bendeditor";
import { Row } from "./fields";

export function bendKindLabel(kind: string): string {
  switch (kind) {
    case "bend":
      return m.inspectorBendBend();
    case "bendRelease":
      return m.inspectorBendBendRelease();
    case "preBend":
      return m.inspectorBendPreBend();
    case "preBendRelease":
      return m.inspectorBendPreBendRelease();
    default:
      return m.inspectorBendRelease();
  }
}

export function whammyKindLabel(kind: string): string {
  switch (kind) {
    case "dive":
      return m.inspectorWhammyDive();
    case "dip":
      return m.inspectorWhammyDip();
    case "hold":
      return m.inspectorWhammyHold();
    default:
      return m.inspectorWhammyRelease();
  }
}

/** Tones as a fraction: 25 → ¼, 50 → ½, 100 → 1, 150 → 1½ (hundredths of a whole tone). */
function tonesLabel(amount: number): string {
  const whole = Math.floor(amount / 100);
  const fraction = ({ 25: "¼", 50: "½", 75: "¾" } as Record<number, string>)[amount % 100] ?? "";
  return whole === 0 ? fraction : `${whole}${fraction}`;
}

/** A curve's preset and size as two selects: the type, and the size in tones. `mixed` stands
 *  for a selection whose notes differ; a curve that matches no preset reads "custom". */
export function CurveFields(props: {
  id: string;
  label: string;
  amountLabel: string;
  value: CurvePreset | null | "mixed";
  kinds: ReadonlyArray<string>;
  kindLabel: (kind: string) => string;
  amounts: ReadonlyArray<number>;
  defaultAmount: number;
  onCommit: (preset: { kind: string; amount: number } | null) => void;
}) {
  const current = () => (props.value && props.value !== "mixed" ? props.value : null);
  const preset = () => {
    const c = current();
    return c && c.kind !== "custom" && "amount" in c ? c : null;
  };
  const kind = () => (props.value === "mixed" ? "mixed" : props.value === null ? "none" : props.value.kind);
  const amount = () => preset()?.amount ?? props.defaultAmount;
  return (
    <>
      <Row label={props.label}>
        <select
          data-field={props.id}
          value={kind()}
          onChange={(event) => {
            const value = event.currentTarget.value;
            if (value === "none") props.onCommit(null);
            else if (value !== "custom" && value !== "mixed") props.onCommit({ kind: value, amount: amount() });
          }}
        >
          <Show when={kind() === "mixed"}>
            <option value="mixed">{m.inspectorMixed()}</option>
          </Show>
          <option value="none">{m.inspectorNone()}</option>
          <For each={props.kinds}>{(k) => <option value={k}>{props.kindLabel(k)}</option>}</For>
          <Show when={kind() === "custom"}>
            <option value="custom">{m.inspectorCustom()}</option>
          </Show>
        </select>
      </Row>
      <Show when={preset()}>
        <Row label={props.amountLabel}>
          <select
            data-field={`${props.id}-amount`}
            value={String(amount())}
            onChange={(event) => props.onCommit({ kind: preset()!.kind, amount: Number(event.currentTarget.value) })}
          >
            <For each={props.amounts}>{(a) => <option value={String(a)}>{tonesLabel(a)}</option>}</For>
          </select>
        </Row>
      </Show>
    </>
  );
}

/** Opens the bend editor (or the whammy bar's) beside the inspector. */
export function EditCurveButton(props: { app: AppStore; kind: CurveKind }) {
  const label = () => (props.kind === "bend" ? m.inspectorEditBend() : m.inspectorEditWhammy());
  return (
    <div class="edit-row">
      <span />
      <button
        type="button"
        data-action={props.kind === "bend" ? "edit-bend" : "edit-whammy"}
        title={props.kind === "bend" ? `${label()} (Shift+B)` : label()}
        onClick={(event) =>
          void openCurveEditor({
            kind: props.kind,
            anchor: event.currentTarget,
            showMessage: (text, options) => props.app.actions.showMessage(text, options),
          })
        }
      >
        {label()}
      </button>
    </div>
  );
}
