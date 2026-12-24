// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Below the output's settings (#203): what is wrong with the choice, and the test sound.

import { type JSX, onCleanup, onMount } from "solid-js";
import { audioOutput, musicPlaying, problemText, refreshAudioOutput, testAudioOutput } from "../app/audiooutput";
import { m } from "../i18n";

export function OutputExtra(): JSX.Element {
  let root!: HTMLDivElement;
  onMount(() => {
    // The devices there are now, also after one was plugged in while another window was in front.
    const refresh = () => void refreshAudioOutput();
    const win = root.ownerDocument.defaultView ?? window;
    refresh();
    win.addEventListener("focus", refresh);
    onCleanup(() => win.removeEventListener("focus", refresh));
  });
  const problem = () => audioOutput()?.problem;
  return (
    <div class="output-extra" ref={root}>
      <p class="setting-hint output-problem" role="status">
        {problem() ? problemText(problem()!) : ""}
      </p>
      <button type="button" id="audio-test" disabled={musicPlaying()} onClick={() => void testAudioOutput()}>
        {m.audioTest()}
      </button>
    </div>
  );
}
