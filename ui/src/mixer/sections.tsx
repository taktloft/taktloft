// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { createSignal, For } from "solid-js";
import { m } from "../i18n";

const sections = ["trim", "inserts", "sends", "outputs"] as const;
type Section = (typeof sections)[number];
const preference = "mixerSections.v1";
type View = { hidden: Section[]; compact: boolean };

function read(): View {
  try {
    const saved = JSON.parse(localStorage.getItem(preference) ?? "null");
    if (Array.isArray(saved?.hidden)) {
      return { hidden: sections.filter((v) => saved.hidden.includes(v)), compact: saved.compact === true };
    }
  } catch {
    // Storage is optional in pop-out windows.
  }
  return { hidden: [], compact: false };
}

export function createMixerSections() {
  const [view, setView] = createSignal(read());
  const hidden = () => (view().compact ? sections : view().hidden);
  function update(next: View) {
    setView(next);
    try {
      localStorage.setItem(preference, JSON.stringify(next));
    } catch {
      // The current view still works without persistent storage.
    }
  }
  function toggle(section: Section) {
    const next = sections.filter((v) => hidden().includes(v) !== (section === v));
    // Hiding the last section manually makes the global button restore all.
    update(next.length === sections.length ? { hidden: [], compact: true } : { hidden: next, compact: false });
  }
  const labels = { trim: () => "Trim", inserts: m.mixInserts, sends: m.mixSends, outputs: m.mixViewOutput };
  function Toolbar() {
    return (
      <div class="mixer-sections" role="group" aria-label={m.mixViewSections()}>
        <button
          type="button"
          class="faders-only"
          aria-pressed={view().compact}
          title={view().compact ? m.mixViewRestore() : m.mixViewCollapse()}
          onClick={() => update({ ...view(), compact: !view().compact })}
        >
          <svg width="14" height="14" viewBox="0 0 16 16" aria-hidden="true">
            <path d="M3 1v14M8 1v14M13 1v14" opacity=".58" />
            <path d="M1 6h4M6 11h4M11 4h4" stroke-width="2.4" />
          </svg>
          {m.mixViewOnly()}
        </button>
        <For each={sections}>
          {(section) => (
            <button
              type="button"
              data-section={section}
              aria-expanded={!hidden().includes(section)}
              title={section === "trim" ? m.mixTrim() : labels[section]()}
              onClick={() => toggle(section)}
            >
              <svg width="10" height="10" viewBox="0 0 10 10" aria-hidden="true">
                <path d="M2 3.5 5 6.5 8 3.5" />
              </svg>
              {labels[section]()}
            </button>
          )}
        </For>
      </div>
    );
  }
  return { hidden: () => hidden().join(" "), Toolbar };
}
