// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The Song tab's way to Page and style (#146): a button that opens the panel (pagestyle/).

import { openPageStyle } from "../app/stylesheet";
import { m } from "../i18n";
import { registerSection } from "../shell/registry";
import { useInspection } from "../widgets/edit-sections";

/** The paper, for a strip's one line (#726). */
function PaperValue() {
  const data = useInspection();
  const paper = () => data()?.stylesheet?.paper;
  const names = (): Record<string, string> => ({
    letter: m.stylePaperLetter(),
    legal: m.stylePaperLegal(),
    tabloid: m.stylePaperTabloid(),
    custom: m.stylePaperCustom(),
  });
  return <>{paper() ? (names()[paper()!] ?? paper()!.toUpperCase()) : ""}</>;
}

function PageStyleButton() {
  return (
    <div class="edit-fields">
      <p class="hint">{m.styleOpenHint()}</p>
      <div class="edit-buttons">
        <button type="button" id="open-page-style" onClick={() => openPageStyle()}>
          {m.styleOpen()}
        </button>
      </div>
    </div>
  );
}

let registered = false;

export function registerStylesheetSection(): void {
  if (registered) return;
  registered = true;
  registerSection({
    id: "song.stylesheet",
    host: "inspector",
    group: "song",
    order: 15,
    title: () => m.stylePanel(),
    value: PaperValue,
    component: () => <PageStyleButton />,
  });
}
