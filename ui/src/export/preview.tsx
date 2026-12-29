// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The pages of the choice in the window "Print and export": the engine's own drawing of each
// page (the same the printer and the PDF get), with buttons through all of them.

import { createEffect, createMemo, createSignal, type JSX, on, onCleanup, Show } from "solid-js";
import type { Transport } from "../bridge/transport";
import { m } from "../i18n";
import { Icon } from "../icon";
import type { Sheet } from "./choices";

/** A page of what comes out: page `page` (0-based) of `count` of a sheet. */
export interface SheetPage {
  sheet: Sheet;
  page: number;
  count: number;
}

const sameTracks = (a: Sheet, b: Sheet): boolean => String(a.tracks) === String(b.tracks);

export function Preview(props: { transport: Transport; pages: SheetPage[]; several: boolean; error: string | null }): JSX.Element {
  const [at, setAt] = createSignal(0);
  const [image, setImage] = createSignal<string | null>(null);
  const [error, setError] = createSignal<string | null>(null);
  // A memo: a longer or shorter list with the same page at hand doesn't draw it again.
  const shown = createMemo(() => props.pages[Math.min(at(), props.pages.length - 1)]);
  const name = (page: SheetPage) => {
    const place = { page: page.page + 1, count: page.count };
    if (!props.several && page.sheet.part === null) return m.exportPageOf(place);
    return m.exportNamedPageOf({ name: page.sheet.part ?? m.exportScoreName(), ...place });
  };

  // Another choice of tracks: on with the same part if it is still there, else from the front.
  createEffect(
    on(
      () => props.pages,
      (pages, before) => {
        const old = before?.[Math.min(at(), before.length - 1)];
        const same = old ? pages.findIndex((p) => sameTracks(p.sheet, old.sheet) && p.page === old.page) : 0;
        setAt(Math.max(0, same));
      },
    ),
  );

  let asked = 0;
  createEffect(() => {
    const page = shown();
    const mine = ++asked;
    if (!page) {
      show(null);
      return;
    }
    props.transport.printPage(page.sheet.tracks, page.page).then(
      (svg) => {
        if (mine !== asked) return;
        setError(null);
        show(URL.createObjectURL(svg));
      },
      (reason) => {
        if (mine === asked) setError(String(reason));
      },
    );
  });
  function show(url: string | null): void {
    const old = image();
    setImage(url);
    if (old) URL.revokeObjectURL(old);
  }
  onCleanup(() => {
    asked++;
    show(null);
  });

  const turn = (step: number) => setAt(Math.max(0, Math.min(props.pages.length - 1, Math.min(at(), props.pages.length - 1) + step)));
  return (
    <section class="export-preview" aria-label={m.exportPreview()}>
      <div class="export-page">
        <Show when={props.error ?? error()} fallback={<Show when={image()}>{(url) => <img src={url()} alt={shown() ? name(shown()!) : ""} />}</Show>}>
          {(message) => <p class="export-note" role="alert">{m.exportPreviewFailed({ message: message() })}</p>}
        </Show>
      </div>
      <Show when={shown()}>
        {(page) => (
          <div class="export-turn">
            <button type="button" id="export-previous" aria-label={m.exportPagePrevious()} title={m.exportPagePrevious()} disabled={at() <= 0} onClick={() => turn(-1)}>
              <Icon name="chevron-left" />
            </button>
            <span id="export-page-name" aria-live="polite">{name(page())}</span>
            <button type="button" id="export-next" aria-label={m.exportPageNext()} title={m.exportPageNext()} disabled={at() >= props.pages.length - 1} onClick={() => turn(1)}>
              <Icon name="chevron-right" />
            </button>
          </div>
        )}
      </Show>
    </section>
  );
}
