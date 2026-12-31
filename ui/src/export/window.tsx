// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The window "Print and export" (#152, #151, #149, #157): everything that leaves Taktloft. The
// formats (formats.tsx) are on the left, the tracks, files and options of the chosen one in the
// middle, and its pages on the right. Ctrl+P opens it at Print, Ctrl+Shift+E at Audio, the
// toolbar's button where it was left. The engine writes the files (export.rs) and draws the
// pages; this only asks. The last choices are remembered per song (choices.ts).
//
// A modal <dialog>: the button that does it has the focus, so Ctrl+P, Enter prints. Esc
// cancels what runs, else closes. Small windows lose the preview, then the list of formats
// (a select in the title takes its place), see export.css.

import "./export.css";
import { createEffect, createMemo, createSignal, For, type JSX, on, onMount, Show } from "solid-js";
import { createStore, reconcile, unwrap } from "solid-js/store";
import { render } from "solid-js/web";
import { openPageStyle } from "../app/stylesheet";
import { idText, type TrackInfo } from "../bridge/protocol";
import type { AudioExportStatus, ExportStart, PrintLayout, Transport } from "../bridge/transport";
import { m, runningLanguage } from "../i18n";
import { Icon } from "../icon";
import { audioRequest, audioStart } from "./audio";
import { type Choices, CHOICES_KEY, choicesFrom, type Files, type FormatOptions, pagesFrom, paperName, type Sheet, sheets } from "./choices";
import { FORMATS, formatOf } from "./formats";
import { issuesText, missingText } from "./issues";
import { Preview, type SheetPage } from "./preview";
import { printPages } from "./printing";

export interface ExportDeps {
  transport: Transport;
  tracks(): readonly TrackInfo[];
  /** The bars selected (0-based, first and last), if any. */
  selectedBars(): [number, number] | null;
  /** The bars looped, if looping is on. */
  loopBars(): [number, number] | null;
  /** The song's name, for the file names. */
  songName(): string;
  /** Stops the music in the UI (the audio export stops it in the engine). */
  stopMusic(): Promise<void>;
  /** Gives the focus back to the score. */
  done(): void;
}

export interface ExportWindow {
  /** Opens it at a format, or at the one chosen last for this song. */
  open(format?: string): Promise<void>;
}

/** What the window is doing. */
type Work =
  | { kind: "choose" }
  /** `progress` from 0 to 1; null: no telling how long (the system's print window is open). */
  | { kind: "running"; text: string; progress: number | null; cancel: () => void }
  | { kind: "exist"; files: string[] }
  | { kind: "done"; files: string[] }
  | { kind: "failed"; message: string };

/** How often the progress is asked for while an export runs. */
const POLL_MS = 150;

/** The last part of a path. */
const fileName = (path: string): string => path.split(/[\\/]/).pop() ?? path;

/** The sheets' choice of tracks as a key. */
const keyOf = (sheet: Sheet): string => sheet.tracks?.join(",") ?? "all";

export function installExport(deps: ExportDeps): ExportWindow {
  let opening = false;
  return {
    async open(format) {
      if (opening) return;
      opening = true;
      const ids = FORMATS.map((f) => f.id);
      const data = await deps.transport.songData().catch(() => ({}) as Record<string, unknown>);
      const choices = choicesFrom(data[CHOICES_KEY], ids, FORMATS[0]!.id);
      if (format) choices.format = format;
      choices.options = { ...choices.options, audio: { ...(choices.options.audio as object | undefined), ...audioStart(deps.loopBars()) } };
      const holder = document.createElement("div");
      document.body.append(holder);
      const dispose = render(
        () => (
          <Window
            deps={deps}
            start={choices}
            closed={(focus) => {
              dispose();
              holder.remove();
              opening = false;
              void deps.transport.printDone().catch(() => undefined);
              if (focus) deps.done();
            }}
          />
        ),
        holder,
      );
    },
  };
}

function Window(props: { deps: ExportDeps; start: Choices; closed(focus: boolean): void }): JSX.Element {
  const { deps } = props;
  const { transport } = deps;
  const tracks = deps.tracks().map((track, k) => ({
    id: track.staves[0] ? idText(track.staves[0]) : String(k),
    name: track.name.trim() || m.exportUnnamedTrack({ number: k + 1 }),
  }));
  const names = tracks.map((track) => track.name);
  const [selection, loop] = [deps.selectedBars(), deps.loopBars()];

  const [choices, setChoices] = createStore<Choices>(props.start);
  const [work, setWork] = createSignal<Work>({ kind: "choose" });
  const format = createMemo(() => formatOf(choices.format));
  const chosen = createMemo(() => tracks.flatMap((track, k) => (choices.without.includes(track.id) ? [] : [k])));
  const out = createMemo(() => sheets(names, chosen(), choices.files));
  let dialog!: HTMLDialogElement;
  let action!: HTMLButtonElement;
  let focusScore = true;

  // ---- The pages ----------------------------------------------------------------------------

  const layouts = new Map<string, PrintLayout>();
  const [pages, setPages] = createSignal<SheetPage[]>([]);
  const [paper, setPaper] = createSignal<PrintLayout | null>(null);
  /** The characters that the pages of all sheets show as "?". */
  const [missing, setMissing] = createSignal<ReadonlySet<string>>(new Set());
  /** Whether every sheet's pages are counted. */
  const [counted, setCounted] = createSignal(false);
  const [problem, setProblem] = createSignal<string | null>(null);
  const [some, setSome] = createSignal(false);
  const [range, setRange] = createSignal("");
  let asked = 0;
  let counting: Promise<void> = Promise.resolve();
  createEffect(
    on([out, () => format().pages], ([list, hasPages]) => {
      const mine = ++asked;
      if (hasPages) counting = count(list, mine);
    }),
  );
  /** Counts the pages of every sheet; the first one's show at once. */
  async function count(list: Sheet[], mine: number): Promise<void> {
    setCounted(false);
    setProblem(null);
    const found: SheetPage[] = [];
    const without = new Set<string>();
    try {
      for (const sheet of list) {
        const key = keyOf(sheet);
        const layout = layouts.get(key) ?? (await transport.printLayout(sheet.tracks));
        layouts.set(key, layout);
        if (mine !== asked) return;
        setPaper(layout);
        for (const character of layout.missing) without.add(character);
        for (let page = 0; page < layout.pages; page++) found.push({ sheet, page, count: layout.pages });
        if (sheet === list[0]) setPages([...found]);
      }
      if (list.length !== 1) setPages(found);
      setMissing(without);
      setCounted(true);
    } catch (error) {
      if (mine === asked) setProblem(String(error));
    }
  }
  const paperText = (): string => {
    const size = paper();
    if (!size) return "";
    const name = paperName(size.width, size.height);
    const text = name ?? m.exportPaperOwn({ width: size.width, height: size.height });
    if (!name) return text;
    return size.width > size.height ? m.exportPaperLandscape({ paper: text }) : m.exportPaperPortrait({ paper: text });
  };
  /** The pages to print; null while the range names none. */
  const printed = createMemo((): SheetPage[] | null => {
    if (!some()) return pages();
    return pagesFrom(range(), pages().length)?.flatMap((n) => pages()[n - 1] ?? []) ?? null;
  });

  const optionsOf = (id: string): FormatOptions => (choices.options[id] ?? {}) as FormatOptions;

  /** The pages the preview goes through: those to print, and while the range names none those
   *  it named before (#811). */
  const previewed = createMemo<{ of: SheetPage[]; shown: SheetPage[] }>(
    (before) => {
      const all = pages();
      const list = format().kind === "print" ? printed() : all;
      return { of: all, shown: list ?? (before.of === all ? before.shown : all) };
    },
    { of: [], shown: [] },
  );

  /** What of the chosen tracks the format can't hold as it is. */
  const [issues, setIssues] = createSignal("");
  let issuesAsked = 0;
  /** The staves chosen for a MusicXML file. */
  const staves = createMemo(() => (optionsOf(format().id).staves as string | undefined) ?? null);
  createEffect(
    on([format, chosen, staves], ([{ id, kind }, list, staves]) => {
      const mine = ++issuesAsked;
      const show = (text: string) => mine === issuesAsked && setIssues(text);
      if (kind !== "notes" || list.length === 0) return show("");
      transport
        .exportIssues(id, list.length === tracks.length ? null : list, staves)
        .then((report) => show(issuesText(report, runningLanguage())))
        .catch(() => show(""));
    }),
  );

  // ---- Doing it -----------------------------------------------------------------------------

  /** Whether there is something to do. While the pages are still counted, printing waits for
   *  them (print()), so that Ctrl+P, Enter works at once. */
  const ready = createMemo(() => {
    if (format().kind === "audio") return true;
    if (chosen().length === 0) return false;
    return format().kind === "notes" || !counted() || (printed()?.length ?? 0) > 0;
  });
  const songName = () => deps.songName().trim() || m.exportAudioDefaultName();
  const remember = () => void transport.setSongData(CHOICES_KEY, unwrap(choices)).catch(() => undefined); // Only for next time.
  const fail = (error: unknown) => setWork({ kind: "failed", message: error instanceof Error ? error.message : String(error) });

  async function print(): Promise<void> {
    await counting;
    const list = printed();
    const size = paper();
    const failed = problem();
    if (failed) throw new Error(failed);
    if (!list || list.length === 0 || !size) return;
    let goOn = true;
    const progress = (ready: number): boolean => {
      if (goOn)
        setWork({
          kind: "running",
          text: ready < list.length ? m.exportPreparing({ page: ready + 1, count: list.length }) : m.exportPrinting(),
          progress: ready < list.length ? ready / list.length : null,
          cancel: () => {
            goOn = false;
            setWork({ kind: "choose" });
          },
        });
      return goOn;
    };
    const done = await printPages(transport, list, size, progress);
    if (done) close();
    else setWork({ kind: "choose" });
  }

  async function save(replace: boolean): Promise<void> {
    let start: ExportStart;
    if (format().kind === "audio") {
      await deps.stopMusic();
      const request = audioRequest(optionsOf("audio"), songName(), { selection, loop });
      start = { state: await transport.exportAudio(request, replace) };
    } else {
      const all = chosen().length === tracks.length;
      start = await transport.exportScore({
        format: format().id,
        files: choices.files,
        tracks: all ? null : chosen(),
        name: songName(),
        replace,
        options: unwrap(optionsOf(format().id)),
      });
    }
    if (start.state === "cancelled") setWork({ kind: "choose" });
    else if (start.state === "exist") setWork({ kind: "exist", files: start.files });
    else await follow();
  }

  /** Shows how the export goes until it is over. */
  async function follow(): Promise<void> {
    for (;;) {
      const status: AudioExportStatus = await transport.exportStatus();
      if (status.state === "running") {
        setWork({
          kind: "running",
          text: m.exportAudioRunning({ percent: Math.floor(status.progress * 100) }),
          progress: status.progress,
          cancel: () => void transport.exportCancel(),
        });
        await new Promise((resolve) => setTimeout(resolve, POLL_MS));
        continue;
      }
      if (status.state === "done") {
        setWork({ kind: "done", files: status.files });
        await transport.deliverExport(status.files);
      } else if (status.state === "exist") setWork({ kind: "exist", files: status.files });
      else if (status.state === "failed") fail(status.error);
      else if (status.state === "songChanged") fail(m.exportAudioSongChanged());
      else setWork({ kind: "choose" });
      return;
    }
  }

  /** How many files the finished export wrote; 0 before. */
  const writtenFiles = () => {
    const now = work();
    return now.kind === "done" ? now.files.length : 0;
  };
  /** What kept a written file or its folder from opening; the window stays as it is. */
  const [notOpened, setNotOpened] = createSignal("");
  function openWritten(what: "file" | "folder"): void {
    setNotOpened("");
    transport.openExport(what).catch((error: unknown) => setNotOpened(m.exportOpenFailed({ message: String(error) })));
  }

  /** From the press until it is over, also before the first progress shows. */
  let busy = false;
  function start(replace = false): void {
    if (work().kind === "running" || (!replace && (work().kind !== "choose" || !ready()))) return;
    if (busy) return;
    busy = true;
    remember();
    (format().kind === "print" ? print() : save(replace)).catch(fail).finally(() => (busy = false));
  }
  let closed = false;
  /** Closes it for good at once: the dialog's own event comes a little later, and a Ctrl+P in
   *  between would find the window still there. */
  function close(): void {
    if (closed) return;
    closed = true;
    remember();
    asked++;
    dialog.close();
    props.closed(focusScore);
  }
  function cancel(): void {
    const now = work();
    if (now.kind === "running") now.cancel();
    else if (now.kind === "exist") setWork({ kind: "choose" });
    else close();
  }
  // What was pressed is gone when the window goes on to something else: the focus stays inside.
  createEffect(
    on(
      () => work().kind,
      (kind) => {
        const target = kind === "choose" || kind === "exist" ? action : dialog.querySelector<HTMLElement>("#export-cancel");
        target?.focus();
      },
      { defer: true },
    ),
  );
  onMount(() => {
    dialog.showModal();
    action.focus();
  });

  // ---- What it looks like -------------------------------------------------------------------

  const choosing = () => work().kind === "choose";
  const setWithout = (without: string[]) => setChoices("without", reconcile(without));
  const toggle = (id: string, on: boolean) => setWithout(on ? choices.without.filter((other) => other !== id) : [...choices.without, id]);
  const note = () => {
    if (!choosing()) return notOpened();
    if (format().kind === "audio") return "";
    if (chosen().length === 0) return m.exportNoTracks();
    if (format().kind === "print") return m.exportNotePrint();
    return out().length > 1 ? m.exportNoteFolder({ count: out().length }) : "";
  };
  const actionText = () => {
    if (work().kind === "exist") return m.exportReplace();
    if (format().kind === "print") return m.exportPrintStart();
    if (format().kind === "audio") return m.exportStart();
    return out().length > 1 ? m.exportSaveMany({ count: out().length, format: format().label() }) : m.exportSaveOne({ format: format().label() });
  };
  const files = (): [Files, string][] =>
    format().kind === "print"
      ? [["one", m.exportPrintsOne()], ["parts", m.exportPrintsParts()], ["both", m.exportPrintsBoth()]]
      : [["one", m.exportFilesOne()], ["parts", m.exportFilesParts()], ["both", m.exportFilesBoth()]];
  function moveFormat(event: KeyboardEvent): void {
    const step = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[event.key];
    if (!step) return;
    event.preventDefault();
    const next = FORMATS[(FORMATS.indexOf(format()) + step + FORMATS.length) % FORMATS.length]!;
    setChoices("format", next.id);
    dialog.querySelector<HTMLElement>(`#export-format-${next.id}`)?.focus();
  }

  return (
    <dialog
      ref={dialog}
      class="export-window"
      aria-labelledby="export-title"
      onCancel={(event) => {
        // Esc while something runs stops that; the window stays.
        event.preventDefault();
        cancel();
      }}
      onClose={close}
      onKeyDown={(event) => {
        // Enter does it from any field; a button keeps its own meaning.
        if (event.key !== "Enter" || (event.target as Element).tagName === "BUTTON") return;
        event.preventDefault();
        start();
      }}
    >
      <div class="export-layout">
        <header>
          <h2 id="export-title">{m.exportTitle()}</h2>
          <select class="export-format-select" aria-label={m.exportFormats()} disabled={!choosing()} onChange={(event) => setChoices("format", event.currentTarget.value)}>
            <For each={FORMATS}>{(entry) => <option value={entry.id} selected={entry === format()}>{entry.experimental ? m.exportExperimentalName({ format: entry.label() }) : entry.label()}</option>}</For>
          </select>
          <button type="button" id="export-close" class="icon-button" aria-label={m.exportClose()} title={m.exportClose()} disabled={work().kind === "running"} onClick={() => close()}>
            <Icon name="x" />
          </button>
        </header>
        <div class="export-body" data-pages={format().pages === true}>
          <div class="export-formats" role="tablist" aria-orientation="vertical" aria-label={m.exportFormats()} onKeyDown={moveFormat}>
            <For each={FORMATS}>
              {(entry, k) => (
                <button
                  type="button"
                  role="tab"
                  id={`export-format-${entry.id}`}
                  classList={{ "export-group": k() > 0 && FORMATS[k() - 1]!.group !== entry.group }}
                  aria-selected={entry === format()}
                  aria-controls="export-options"
                  tabindex={entry === format() ? 0 : -1}
                  disabled={!choosing()}
                  onClick={() => setChoices("format", entry.id)}
                >
                  <Icon name={entry.icon} />
                  <span>
                    {entry.label()}
                    <Show when={entry.experimental}>{" "}<small>{m.exportExperimental()}</small></Show>
                  </span>
                </button>
              )}
            </For>
          </div>
          <div class="export-options" id="export-options" role="tabpanel" aria-label={format().label()}>
            <Show when={choosing()} fallback={<Progress work={work()} />}>
              <Show when={format().kind !== "audio"}>
                <fieldset>
                  <legend>
                    {m.exportTracks()}
                    <Show when={tracks.length > 4}>
                      <span class="export-all">
                        <button type="button" id="export-tracks-all" onClick={() => setWithout([])}>{m.exportTracksAll()}</button>
                        <button type="button" id="export-tracks-none" onClick={() => setWithout(tracks.map((t) => t.id))}>{m.exportTracksNone()}</button>
                      </span>
                    </Show>
                  </legend>
                  <For each={tracks}>
                    {(track) => (
                      <label class="export-choice">
                        <input type="checkbox" name="export-track" checked={!choices.without.includes(track.id)} onChange={(event) => toggle(track.id, event.currentTarget.checked)} />
                        {track.name}
                      </label>
                    )}
                  </For>
                </fieldset>
                <Show when={tracks.length > 1}>
                  <fieldset>
                    <legend>{format().kind === "print" ? m.exportPrints() : m.exportFiles()}</legend>
                    <For each={files()}>
                      {([value, label]) => (
                        <label class="export-choice">
                          <input type="radio" name="export-files" value={value} checked={choices.files === value} disabled={chosen().length < 2} onChange={() => setChoices("files", value)} />
                          {label}
                        </label>
                      )}
                    </For>
                  </fieldset>
                </Show>
              </Show>
              {/* Keyed: another format has other settings, not the ones that are there (#821). */}
              <Show when={format().Options && format()} keyed>
                {({ id, Options: Part }) => {
                  if (!Part) return null;
                  return (
                    <Part
                      value={optionsOf(id)}
                      set={(change) => setChoices("options", id, { ...optionsOf(id), ...change })}
                      selection={selection}
                      loop={loop}
                    />
                  );
                }}
              </Show>
              <Show when={format().pages}>
                <fieldset>
                  <legend>{m.exportPages()}</legend>
                  <Show when={format().kind === "print"}>
                    <label class="export-choice">
                      <input type="radio" name="export-pages" value="all" checked={!some()} onChange={() => setSome(false)} />
                      {counted() ? m.exportPagesAllOf({ count: pages().length }) : m.exportPagesAll()}
                    </label>
                    <div class="export-choice">
                      <label class="export-choice">
                        <input type="radio" name="export-pages" value="some" checked={some()} onChange={() => setSome(true)} />
                        {m.exportPagesSome()}
                      </label>
                      <input
                        type="text"
                        id="export-pages-range"
                        aria-label={m.exportPagesSome()}
                        placeholder={m.exportPagesExample()}
                        value={range()}
                        aria-invalid={some() && range() !== "" && printed() === null}
                        onInput={(event) => {
                          setRange(event.currentTarget.value);
                          setSome(true);
                        }}
                      />
                    </div>
                    <Show when={some() && counted() && printed() === null}>
                      <p class="export-note">{m.exportPagesWrong({ count: pages().length })}</p>
                    </Show>
                  </Show>
                  <div class="export-field">
                    <span>{m.exportPaper()}</span>
                    <span id="export-paper">{paperText()}</span>
                  </div>
                  <button
                    type="button"
                    id="export-page-style"
                    onClick={() => {
                      focusScore = false;
                      close();
                      openPageStyle();
                    }}
                  >
                    {m.exportPageStyle()}
                  </button>
                </fieldset>
              </Show>
              <Show when={format().pages && chosen().length > 0 && missingText(missing(), runningLanguage())}>
                {(text) => <p class="export-note" id="export-missing">{text()}</p>}
              </Show>
              <Show when={issues()}>
                <p class="export-note" id="export-issues">{issues()}</p>
              </Show>
              <Show when={format().note}>{(text) => <p class="export-note">{text()()}</p>}</Show>
            </Show>
          </div>
          <Show when={format().pages}>
            <Preview transport={transport} pages={previewed().shown} several={out().length > 1} error={problem()} />
          </Show>
        </div>
        <footer>
          <p class="export-note" id="export-note">{note()}</p>
          <Show when={work().kind === "failed"}>
            <button type="button" id="export-back" onClick={() => setWork({ kind: "choose" })}>{m.exportBack()}</button>
          </Show>
          <Show when={transport.opensExports && writtenFiles() > 0}>
            <Show when={writtenFiles() === 1}>
              <button type="button" id="export-open-file" onClick={() => openWritten("file")}>{m.exportOpenFile()}</button>
            </Show>
            <button type="button" id="export-open-folder" onClick={() => openWritten("folder")}>{m.exportOpenFolder()}</button>
          </Show>
          <button type="button" id="export-cancel" onClick={cancel}>
            {work().kind === "done" || work().kind === "failed" ? m.exportClose() : m.exportCancel()}
          </button>
          <Show when={choosing() || work().kind === "exist"}>
            <button ref={action} type="button" id="export-start" class="primary" disabled={!ready()} onClick={() => start(work().kind === "exist")}>
              {actionText()}
            </button>
          </Show>
        </footer>
      </div>
    </dialog>
  );
}

/** What runs, how it ended, or what is in the way, in place of the options. */
function Progress(props: { work: Work }): JSX.Element {
  const text = (): string => {
    const { work } = props;
    if (work.kind === "running") return work.text;
    if (work.kind === "done") return m.exportAudioDone({ count: work.files.length });
    if (work.kind === "failed") return m.exportAudioFailed({ message: work.message });
    return files().length === 1 ? m.exportExistsOne() : m.exportExists();
  };
  const files = () => (props.work.kind === "done" || props.work.kind === "exist" ? props.work.files : []);
  return (
    <div class="export-state">
      <p id="export-state" role="status">{text()}</p>
      <Show when={props.work.kind === "running" && props.work}>
        {(work) => (
          // Without a value the bar only says that something goes on.
          <Show when={work().progress !== null} fallback={<progress id="export-progress" />}>
            <progress id="export-progress" max="1" value={work().progress ?? 0} />
          </Show>
        )}
      </Show>
      <ul>
        <For each={files()}>{(file) => <li title={file}>{fileName(file)}</li>}</For>
      </ul>
    </div>
  );
}
