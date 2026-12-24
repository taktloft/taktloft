// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The options of a MusicXML file (#155): which staves of a fretted instrument it has, and
// whether it is packed. The engine reads them (`FORMATS` in crates/workspace/src/app/export.rs).

import { For, type JSX } from "solid-js";
import { m } from "../i18n";
import type { OptionsProps } from "./choices";

export function MusicXmlOptions(props: OptionsProps): JSX.Element {
  const staves = () => (props.value.staves === "standard" || props.value.staves === "tab" ? props.value.staves : "shown");
  const compressed = () => props.value.compressed === true;
  return (
    <>
      <fieldset>
        <legend>{m.exportMusicXmlStaves()}</legend>
        <For each={[["shown", m.exportMusicXmlShown()], ["standard", m.exportMusicXmlStandard()], ["tab", m.exportMusicXmlTab()]] as const}>
          {([value, label]) => (
            <label class="export-choice">
              <input type="radio" name="export-musicxml-staves" value={value} checked={staves() === value} onChange={() => props.set({ staves: value })} />
              {label}
            </label>
          )}
        </For>
      </fieldset>
      <section>
        <h3>{m.exportAudioFileType()}</h3>
        <label class="export-choice">
          <input type="checkbox" id="export-musicxml-compressed" checked={compressed()} onChange={(event) => props.set({ compressed: event.currentTarget.checked })} />
          {m.exportMusicXmlCompressed()}
        </label>
      </section>
    </>
  );
}
