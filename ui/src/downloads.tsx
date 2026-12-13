// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Free instruments Taktloft downloads for the user (#383): Surge XT, into the user's standard
// plugin folder (#510), where other music programs find it too. If another copy of the plugin
// is installed, which Taktloft leaves as it is, a warning says the versions may differ
// (`OtherCopies`: in the settings, in the question at the first start and in the picker).
// Offered in four places: the instrument picker lists it as "not installed"
// (`DownloadEntries`), a song that uses it but opens without it gets a download button
// (`MissingDownload`), the first start asks once (`offerAtStart`: Download, Not now, Don't ask
// again), and the settings show it as installed or not with Download and Remove
// (`InstrumentDownloads`). The host does the work (`downloads::Downloads`); this side polls
// its progress while a download runs. Nothing is offered where the host has no build (macOS)
// or, in the devserver, without `--plugin-dir` or `--fake-downloads`.

import "./downloads.css";
import { createSignal, For, type JSX, Show } from "solid-js";
import { render } from "solid-js/web";
import { m } from "./i18n";
import type { DownloadAnswer, DownloadOffer, DownloadState, Transport } from "./bridge/transport";

export interface DownloadController {
  state: () => DownloadState;
  offer: (id: string) => DownloadOffer | undefined;
  /** The last request that failed (a removal the system refused, …). */
  problem: () => string | null;
  refresh: () => Promise<void>;
  start: (id: string) => Promise<void>;
  cancel: (id: string) => Promise<void>;
  remove: (id: string) => Promise<void>;
  answer: (id: string, answer: DownloadAnswer) => Promise<void>;
  /** Waits for the download of `id` to end and the plugin scan to find it: the plugin's
   *  catalog key, or null (failed, cancelled, or not found by the scan). */
  finished: (id: string) => Promise<string | null>;
}

const EMPTY: DownloadState = { scanning: false, offers: [] };
const POLL_MS = 400;

const sleep = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

/** Whether the state needs watching: a download runs, or an install waits for the scan. */
function busy(state: DownloadState): boolean {
  return state.offers.some((o) => o.state === "running" || (state.scanning && (o.installed || o.state === "done") && o.key === null));
}

export function createDownloadController(transport: Transport): DownloadController {
  const [state, setState] = createSignal<DownloadState>(EMPTY);
  const [problem, setProblem] = createSignal<string | null>(null);
  let polling: ReturnType<typeof setTimeout> | undefined;

  function take(next: DownloadState): void {
    setState(next);
    clearTimeout(polling);
    if (busy(next)) polling = setTimeout(() => void refresh(), POLL_MS);
  }

  let pending: Promise<void> | null = null;
  function refresh(): Promise<void> {
    pending ??= (async () => {
      try {
        take(await transport.downloads());
      } catch {
        // Without a host the offers stay as they were.
      } finally {
        pending = null;
      }
    })();
    return pending;
  }

  async function run(work: () => Promise<DownloadState>): Promise<void> {
    setProblem(null);
    try {
      take(await work());
    } catch (error) {
      setProblem(error instanceof Error ? error.message : String(error));
      void refresh();
    }
  }

  return {
    state,
    offer: (id) => state().offers.find((o) => o.id === id),
    problem,
    refresh,
    start: (id) => run(() => transport.downloadStart(id)),
    cancel: (id) => run(() => transport.downloadCancel(id)),
    remove: (id) => run(() => transport.downloadRemove(id)),
    answer: (id, answer) => run(() => transport.downloadAnswer(id, answer)),
    finished: async (id) => {
      for (;;) {
        await refresh();
        const current = state();
        const offer = current.offers.find((o) => o.id === id);
        if (!offer || offer.state === "failed" || offer.state === "cancelled") return null;
        if (offer.state !== "running") {
          if (offer.key !== null) return offer.key;
          if (!current.scanning) return null;
        }
        await sleep(POLL_MS);
      }
    },
  };
}

let controller: DownloadController | null = null;

/** The window's download controller (main.ts makes it with the window's transport). */
export function initDownloads(transport: Transport): DownloadController {
  controller ??= createDownloadController(transport);
  return controller;
}

export function downloadController(): DownloadController | null {
  return controller;
}

const percentOf = (offer: DownloadOffer) => (offer.total > 0 ? Math.floor((offer.done * 100) / offer.total) : 0);
const mb = (bytes: number) => Math.round(bytes / 1_000_000);

/** What a download is doing, in words. */
function progressText(offer: DownloadOffer): string {
  if (offer.cancelling) return m.downloadCancelling();
  if (offer.stage === "unpack") return m.downloadUnpacking({ name: offer.name, percent: percentOf(offer) });
  return m.downloadProgress({ name: offer.name, percent: percentOf(offer), done: mb(offer.done), total: mb(offer.total) });
}

/** What to tell the user when another copy of the plugin is installed: where, and that its
 *  version may differ. Nothing when there is none. */
export function otherCopiesText(offer: DownloadOffer): string | null {
  return offer.others.length > 0
    ? m.downloadOtherCopies({ name: offer.name, version: offer.version, paths: offer.others.join(", ") })
    : null;
}

function OtherCopies(props: { offer: DownloadOffer }): JSX.Element {
  return (
    <Show when={otherCopiesText(props.offer)}>
      {(text) => (
        <p class="download-text download-warning" role="status" data-download-warning={props.offer.id}>
          {text()}
        </p>
      )}
    </Show>
  );
}

/** A running download's bar with Cancel; a failure says why; a cancel says nothing was kept. */
export function DownloadProgress(props: { ctl: DownloadController; id: string }): JSX.Element {
  const offer = () => props.ctl.offer(props.id);
  return (
    <Show when={offer()}>
      {(o) => (
        <div class="download-progress" data-download={o().id} data-state={o().state}>
          <Show when={o().state === "running"}>
            <progress max={o().total || 1} value={o().done} aria-label={progressText(o())} />
            <div class="download-row">
              <span class="download-text" role="status">
                {progressText(o())}
              </span>
              <button type="button" class="download-cancel" disabled={o().cancelling} onClick={() => void props.ctl.cancel(o().id)}>
                {m.downloadCancel()}
              </button>
            </div>
          </Show>
          <Show when={o().state === "failed"}>
            <p class="download-text problem" role="alert">
              {m.downloadFailed({ name: o().name, error: o().error ?? "" })}
            </p>
          </Show>
          <Show when={o().state === "cancelled"}>
            <p class="download-text" role="status">
              {m.downloadCancelled({ name: o().name })}
            </p>
          </Show>
        </div>
      )}
    </Show>
  );
}

/** The offers that aren't there to choose: neither downloaded nor installed by the user. */
const missingOffers = (ctl: DownloadController) => ctl.state().offers.filter((o) => !o.installed && o.key === null);

/** The offers the picker lists for `query`: those whose name has every word, and a running one. */
function pickerOffers(ctl: DownloadController, query: string): DownloadOffer[] {
  const words = query.toLowerCase().split(/\s+/).filter(Boolean);
  return missingOffers(ctl).filter((o) => words.every((w) => o.name.toLowerCase().includes(w)) || o.state === "running");
}

/** Whether the instrument picker lists a download entry for `query` (`DownloadEntries`). */
export function offeredInPicker(query: string): boolean {
  const ctl = downloadController();
  return ctl !== null && pickerOffers(ctl, query).length > 0;
}

/**
 * The instrument picker's entries for instruments that aren't installed ("Surge XT (not
 * installed)"), filtered by the picker's search. Choosing one downloads it, then hands it to
 * `onInstalled` to load as the track's instrument.
 */
export function DownloadEntries(props: { query: string; onInstalled: (plugin: { key: string; name: string }) => void }): JSX.Element {
  const ctl = downloadController();
  if (!ctl) return null;
  void ctl.refresh();
  const [notFound, setNotFound] = createSignal<string | null>(null);
  const [otherCopies, setOtherCopies] = createSignal<string | null>(null);
  const shown = () => pickerOffers(ctl, props.query);
  async function choose(offer: DownloadOffer): Promise<void> {
    setNotFound(null);
    setOtherCopies(null);
    if (offer.state !== "running") await ctl!.start(offer.id);
    const key = await ctl!.finished(offer.id);
    const now = ctl!.offer(offer.id);
    if (now) setOtherCopies(otherCopiesText(now));
    if (key !== null) props.onInstalled({ key, name: offer.name });
    else if (now?.state === "done") setNotFound(m.downloadNotFound({ name: offer.name }));
  }
  return (
    <>
      <For each={shown()}>
      {(offer) => (
        <li class="download-entry">
          <button
            type="button"
            class="picker-item download-offer"
            disabled={offer.state === "running"}
            title={m.downloadPickerHint({ size: offer.megabytes })}
            onClick={() => void choose(offer)}
          >
            <span class="picker-name">{m.downloadNotInstalled({ name: offer.name })}</span>
            <span class="picker-vendor">{m.downloadPickerHint({ size: offer.megabytes })}</span>
          </button>
          <DownloadProgress ctl={ctl} id={offer.id} />
          <Show when={notFound()}>{(text) => <p class="download-text">{text()}</p>}</Show>
        </li>
      )}
      </For>
      <Show when={otherCopies()}>
        {(text) => (
          <li class="download-entry">
            <p class="download-text download-warning" role="status">
              {text()}
            </p>
          </li>
        )}
      </Show>
    </>
  );
}

/**
 * Next to the notice that a song's instrument plugin is missing: "Download Surge XT", when the
 * missing plugin is one Taktloft can download. Once it is in, the song's saved instruments
 * are loaded again (`onInstalled`).
 */
export function MissingDownload(props: { name: string; onInstalled: () => void }): JSX.Element {
  const ctl = downloadController();
  if (!ctl) return null;
  void ctl.refresh();
  const offer = () => missingOffers(ctl).find((o) => o.name.toLowerCase() === props.name.toLowerCase());
  async function download(id: string): Promise<void> {
    await ctl!.start(id);
    if ((await ctl!.finished(id)) !== null) props.onInstalled();
  }
  return (
    <Show when={offer()}>
      {(o) => (
        <div class="download-missing">
          <Show when={o().state !== "running"}>
            <button type="button" class="download-start" onClick={() => void download(o().id)}>
              {m.downloadMissingAction({ name: o().name, size: o().megabytes })}
            </button>
          </Show>
          <DownloadProgress ctl={ctl} id={o().id} />
        </div>
      )}
    </Show>
  );
}

/** The settings' "Free instruments": each offer installed or not, with Download and Remove. */
export function InstrumentDownloads(): JSX.Element {
  const ctl = downloadController();
  if (!ctl) return null;
  void ctl.refresh();
  const status = (o: DownloadOffer) =>
    o.installed ? m.downloadInstalled({ version: o.version }) : o.key !== null ? m.downloadInstalledByYou() : m.downloadNotInstalledShort();
  return (
    <div class="instrument-downloads">
      <p class="setting-hint">{m.downloadSettingsHint()}</p>
      <For each={ctl.state().offers}>
        {(offer) => (
          <div class="download-setting" data-download-setting={offer.id}>
            <span class="download-name">{offer.name}</span>
            <span class="download-status">{status(offer)}</span>
            <Show
              when={offer.installed}
              fallback={
                <button
                  type="button"
                  class="download-start"
                  disabled={offer.state === "running"}
                  title={m.downloadPickerHint({ size: offer.megabytes })}
                  onClick={() => void ctl.start(offer.id)}
                >
                  {m.downloadStart()}
                </button>
              }
            >
              <button type="button" class="download-remove" onClick={() => void ctl.remove(offer.id)}>
                {m.downloadRemove()}
              </button>
            </Show>
            <DownloadProgress ctl={ctl} id={offer.id} />
            <OtherCopies offer={offer} />
          </div>
        )}
      </For>
      <Show when={ctl.problem()}>
        {(text) => (
          <p class="download-text problem" role="alert">
            {m.downloadError({ message: text() })}
          </p>
        )}
      </Show>
    </div>
  );
}

/** Whether there is anything to show in the settings. */
export function hasDownloadOffers(): boolean {
  return (controller?.state().offers.length ?? 0) > 0;
}

/**
 * The start (and any start until it is answered): asks once whether to download each
 * instrument that isn't installed *and that the host asks about at the start* (`ask`), in a
 * dialog with Download (the default), Not now (asked again on the next start) and Don't ask
 * again. The app asks about none for now (#583: the Surge team hasn't agreed to an offer at
 * installation yet; `downloads::OFFER_AT_START`), so this shows nothing there; the fake
 * downloads of the devserver ask, for the browser tests.
 */
export async function offerAtStart(transport: Transport): Promise<void> {
  const ctl = initDownloads(transport);
  // The plugin scan decides whether the user has it already.
  for (let i = 0; i < 150; i++) {
    await ctl.refresh();
    if (!ctl.state().scanning) break;
    await sleep(POLL_MS);
  }
  const offer = missingOffers(ctl).find((o) => o.ask && o.state === "idle");
  if (!offer || document.querySelector("dialog[open]")) return;
  showOffer(ctl, offer);
}

function showOffer(ctl: DownloadController, first: DownloadOffer): void {
  const element = document.createElement("dialog");
  element.id = "download-offer";
  element.setAttribute("aria-labelledby", "download-offer-question");
  document.body.append(element);
  const [started, setStarted] = createSignal(false);
  const [result, setResult] = createSignal<string | null>(null);
  const answer = (a: DownloadAnswer) => {
    void ctl.answer(first.id, a);
    element.close();
  };
  async function download(): Promise<void> {
    setStarted(true);
    await ctl.start(first.id);
    const key = await ctl.finished(first.id);
    const now = ctl.offer(first.id);
    if (key !== null) setResult(m.downloadDone({ name: first.name }));
    else if (now?.state === "done") setResult(m.downloadNotFound({ name: first.name }));
    // A failure or a cancel shows in the progress; Close (or Esc) ends the dialog.
    element.querySelector<HTMLElement>(".download-close")?.focus();
  }
  const dispose = render(
    () => (
      <>
        <p id="download-offer-question" class="download-question">
          {m.downloadOfferQuestion({ name: first.name, size: first.megabytes })}
        </p>
        <p class="download-detail">{m.downloadOfferDetail({ name: first.name })}</p>
        <Show
          when={started()}
          fallback={
            <div class="dialog-buttons">
              <button type="button" class="download-yes" autofocus onClick={() => void download()}>
                {m.downloadStart()}
              </button>
              <button type="button" class="download-later" onClick={() => answer("later")}>
                {m.downloadLater()}
              </button>
              <button type="button" class="download-never" onClick={() => answer("never")}>
                {m.downloadNever()}
              </button>
            </div>
          }
        >
          <DownloadProgress ctl={ctl} id={first.id} />
          <Show when={result()}>
            {(text) => (
              <p class="download-text" role="status">
                {text()}
              </p>
            )}
          </Show>
          <Show when={ctl.offer(first.id)}>{(now) => <OtherCopies offer={now()} />}</Show>
          <div class="dialog-buttons">
            <button
              type="button"
              class="download-close"
              disabled={ctl.offer(first.id)?.state === "running"}
              onClick={() => element.close()}
            >
              {m.downloadClose()}
            </button>
          </div>
        </Show>
      </>
    ),
    element,
  );
  // Esc before deciding is "Not now"; while it downloads, Esc does nothing (Cancel stops it).
  element.addEventListener("cancel", (event) => {
    if (ctl.offer(first.id)?.state === "running") event.preventDefault();
    else if (!started()) void ctl.answer(first.id, "later");
  });
  element.addEventListener("close", () => {
    dispose();
    element.remove();
  });
  element.showModal();
  element.querySelector<HTMLElement>(".download-yes")?.focus();
}
