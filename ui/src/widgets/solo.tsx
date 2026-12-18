// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import type { AppStore } from "../app/store";
import { m } from "../i18n";

export function SoloButton(props: {
  app: AppStore;
  id: number;
  keepFocus?: boolean;
  onChange?: (solo: boolean) => void;
}) {
  const mode = () => props.app.solo(props.id);
  const description = () =>
    mode() === "bus" ? m.mixSoloFromBus() : mode() === "source" ? m.mixSoloFromSource() : m.mixSoloTooltip();
  const title = () => description() + "\n" + m.mixSoloExclusive();
  return (
    <button
      type="button"
      class="mix-toggle solo"
      data-solo={mode()}
      aria-pressed={!!mode()}
      aria-label={m.mixSolo()}
      aria-description={title()}
      title={title()}
      onMouseDown={(e) => {
        if (props.keepFocus) e.preventDefault();
      }}
      onClick={(event) => {
        if (event.altKey) {
          void props.app.soloOnly(props.id);
          return;
        }
        const solo = mode() !== "direct";
        if (props.onChange) props.onChange(solo);
        else props.app.actions.setMix(props.id, { solo });
      }}
    >
      {m.mixSoloShort()}
    </button>
  );
}
