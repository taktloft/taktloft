// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The keyboard shortcuts in the settings (issue #96): every command of keymap.json, grouped by
// where it works and searchable by name or key, with its keys. A key is changed by clicking it
// and pressing the new keys (Esc cancels, Backspace or Delete removes the key); + adds another
// key; Reset gives a command its default keys back. A key another command already has is
// shown with that command, and can be taken from it or left. The rules of input.ts hold:
// Ctrl+Alt (AltGr) and Alt with a character are refused, with the reason.

import { createMemo, createSignal, For, type JSX, Show } from "solid-js";
import { m } from "./i18n";
import { keyLabel, recordKey } from "./keys";
import {
  assignKey,
  commandName,
  conflictsOf,
  exportShortcuts,
  importShortcuts,
  isCustomized,
  keysOf,
  resetAllKeys,
  resetKeys,
  setKeys,
  setRecording,
  SHORTCUT_CONTEXTS,
  type ShortcutCommand,
  shortcutCommands,
  shortcutLabels,
} from "./shortcuts";

const CONTEXT_NAMES: Record<string, () => string> = {
  score: () => m.shortcutContextScore(),
  panels: () => m.shortcutContextPanels(),
  trackList: () => m.shortcutContextTrackList(),
  mixer: () => m.shortcutContextMixer(),
  palette: () => m.shortcutContextPalette(),
  drumGrid: () => m.shortcutContextDrumGrid(),
};

/** What is being recorded: a command's key (`replace`), or a key added to it. */
interface Recording {
  id: string;
  replace?: string;
}

/** A key another command has, waiting for the user's answer. */
interface Conflict {
  id: string;
  spec: string;
  replace?: string;
  other: ShortcutCommand;
}

type Status = { text: string; error: boolean } | null;

/** The keyup of a recorded key must not press the button that has the focus by then (Space
 *  presses a button on keyup) nor reach the score. */
function swallowKeyup(event: KeyboardEvent): void {
  const win = event.view ?? window;
  const handler = (up: KeyboardEvent) => {
    if (up.code !== event.code) return;
    up.preventDefault();
    up.stopPropagation();
    win.removeEventListener("keyup", handler, true);
  };
  win.addEventListener("keyup", handler, true);
}

/** The commands with `query` in their name or keys (all without one). */
export function findCommands(query: string): readonly ShortcutCommand[] {
  const q = query.trim().toLowerCase();
  if (!q) return shortcutCommands();
  return shortcutCommands().filter(
    ({ id }) => commandName(id).toLowerCase().includes(q) || keysOf(id).some((k) => keyLabel(k).toLowerCase().includes(q) || k.toLowerCase().includes(q)),
  );
}

/** `only`: the commands the settings' search found, without the editor's own search and buttons. */
export function ShortcutEditor(props: { only?: string }): JSX.Element {
  const [query, setQuery] = createSignal("");
  const [recording, setRecordingState] = createSignal<Recording | null>(null);
  const [conflict, setConflict] = createSignal<Conflict | null>(null);
  const [status, setStatus] = createSignal<Status>(null);
  let root!: HTMLDivElement;
  let importInput!: HTMLInputElement;

  const say = (text: string, error = false) => setStatus({ text, error });
  const keysText = (id: string) => shortcutLabels(id).join(", ") || m.shortcutNone();

  const groups = createMemo(() => {
    const found = findCommands(props.only ?? query());
    return SHORTCUT_CONTEXTS.map((context) => ({ context, commands: found.filter((c) => c.context === context) })).filter((g) => g.commands.length > 0);
  });

  function focusCommand(id: string, selector = ".shortcut-key, .shortcut-add"): void {
    queueMicrotask(() => root.querySelector<HTMLElement>(`[data-command="${id}"] :is(${selector})`)?.focus());
  }

  function start(next: Recording): void {
    setConflict(null);
    setStatus(null);
    setRecordingState(next);
    setRecording(true);
  }

  function stop(): void {
    setRecordingState(null);
    setRecording(false);
  }

  function done(id: string): void {
    say(m.shortcutsSet({ command: commandName(id), keys: keysText(id) }));
    focusCommand(id);
  }

  function take(id: string, spec: string, replace?: string): void {
    if (replace === spec) {
      focusCommand(id);
      return;
    }
    const other = conflictsOf(id, spec)[0];
    if (other && !other.customizable) {
      say(m.shortcutsFixedConflict({ key: keyLabel(spec), command: commandName(other.id) }), true);
      return;
    }
    if (other) {
      stop();
      setConflict({ id, spec, replace, other });
      queueMicrotask(() => root.querySelector<HTMLElement>("#shortcut-reassign")?.focus());
      return;
    }
    stop();
    assignKey(id, spec, replace);
    done(id);
  }

  function recordKeydown(event: KeyboardEvent): void {
    const current = recording();
    if (!current) return;
    event.preventDefault();
    event.stopPropagation();
    const plain = !event.ctrlKey && !event.altKey && !event.shiftKey && !event.metaKey;
    if (event.key === "Escape" && plain) {
      stop();
      setStatus(null);
      focusCommand(current.id);
      return;
    }
    if ((event.key === "Backspace" || event.key === "Delete") && plain) {
      stop();
      if (current.replace !== undefined) {
        setKeys(current.id, keysOf(current.id).filter((k) => k !== current.replace));
        done(current.id);
      } else {
        focusCommand(current.id);
      }
      return;
    }
    const result = recordKey(event);
    if ("pending" in result) return;
    swallowKeyup(event);
    if ("problem" in result) {
      const text = {
        altGr: () => m.shortcutsAltGr(),
        altCharacter: () => m.shortcutsAltCharacter(),
        tab: () => m.shortcutsTab(),
        unknown: () => m.shortcutsUnknown(),
      }[result.problem]();
      say(text, true);
      return;
    }
    take(current.id, result.spec, current.replace);
  }

  /** The button that records: it keeps the focus while recording, and gets every key. */
  const recordProps = (id: string, replace?: string) => ({
    onKeyDown: (event: KeyboardEvent) => recordKeydown(event),
    onBlur: () => {
      const current = recording();
      if (current && current.id === id && current.replace === replace) stop();
    },
  });

  const isRecording = (id: string, replace?: string) => {
    const current = recording();
    return current !== null && current.id === id && current.replace === replace;
  };

  function resolveConflict(reassign: boolean): void {
    const c = conflict();
    if (!c) return;
    setConflict(null);
    if (reassign) {
      assignKey(c.id, c.spec, c.replace);
      done(c.id);
    } else {
      setStatus(null);
      focusCommand(c.id);
    }
  }

  function exportFile(): void {
    const blob = new Blob([exportShortcuts()], { type: "application/json" });
    const link = document.createElement("a");
    link.href = URL.createObjectURL(blob);
    link.download = "taktloft-shortcuts.json";
    link.click();
    setTimeout(() => URL.revokeObjectURL(link.href), 1000);
  }

  async function importFile(file: File): Promise<void> {
    try {
      const count = importShortcuts(await file.text());
      say(m.shortcutsImported({ count }));
    } catch {
      say(m.shortcutsImportFailed(), true);
    }
  }

  return (
    <div class="shortcut-editor" ref={root}>
      <p class="setting-hint">{m.shortcutsHint()}</p>
      <Show when={props.only === undefined}>
        <div class="shortcut-tools">
          <input
            type="search"
            id="shortcut-search"
            data-setting-control="shortcuts"
            placeholder={m.shortcutsSearch()}
            aria-label={m.shortcutsSearch()}
            value={query()}
            onInput={(e) => setQuery(e.currentTarget.value)}
          />
          <button
            type="button"
            id="shortcuts-reset-all"
            onClick={() => {
              stop();
              setConflict(null);
              resetAllKeys();
              say(m.shortcutsResetAllDone());
            }}
          >
            {m.shortcutsResetAll()}
          </button>
          <button type="button" id="shortcuts-export" onClick={exportFile}>
            {m.shortcutsExport()}
          </button>
          <button type="button" id="shortcuts-import" onClick={() => importInput.click()}>
            {m.shortcutsImport()}
          </button>
          <input
            ref={importInput}
            type="file"
            accept=".json,application/json"
            hidden
            onChange={(e) => {
              const file = e.currentTarget.files?.[0];
              e.currentTarget.value = "";
              if (file) void importFile(file);
            }}
          />
        </div>
      </Show>
      <p class="shortcut-status" role="status" aria-live="polite" data-error={String(status()?.error ?? false)}>
        {status()?.text ?? ""}
      </p>
      <Show when={groups().length === 0}>
        <p class="setting-hint">{m.shortcutsNoMatch({ query: query() })}</p>
      </Show>
      <For each={groups()}>
        {(group) => (
          <section class="shortcut-group" data-context={group.context}>
            <h4>{CONTEXT_NAMES[group.context]()}</h4>
            <Show when={!group.commands[0].customizable && group.commands.every((c) => !c.customizable)}>
              <p class="setting-hint">{m.shortcutsFixed()}</p>
            </Show>
            <ul>
              <For each={group.commands}>
                {(command) => (
                  <li class="shortcut-row" data-command={command.id} data-customized={String(isCustomized(command.id))}>
                    <span class="shortcut-name" id={`shortcut-name-${command.id}`}>
                      {commandName(command.id)}
                      <Show when={isCustomized(command.id)}>
                        <span class="shortcut-changed"> · {m.shortcutsCustomized()}</span>
                      </Show>
                    </span>
                    <span class="shortcut-keys" role="group" aria-label={m.shortcutsKeysOf({ command: commandName(command.id) })}>
                      <Show
                        when={command.customizable}
                        fallback={<For each={shortcutLabels(command.id)}>{(label) => (
                              <kbd class="shortcut-fixed" title={m.shortcutsFixed()}>
                                {label}
                              </kbd>
                            )}</For>}
                      >
                        <For each={keysOf(command.id)}>
                          {(spec) => (
                            <button
                              type="button"
                              class="shortcut-key"
                              data-key={spec}
                              data-recording={String(isRecording(command.id, spec))}
                              aria-label={isRecording(command.id, spec) ? m.shortcutsRecording() : m.shortcutsChange({ key: keyLabel(spec), command: commandName(command.id) })}
                              onClick={() => (isRecording(command.id, spec) ? stop() : start({ id: command.id, replace: spec }))}
                              {...recordProps(command.id, spec)}
                            >
                              {isRecording(command.id, spec) ? m.shortcutsRecording() : keyLabel(spec)}
                            </button>
                          )}
                        </For>
                        <button
                          type="button"
                          class="shortcut-add"
                          data-recording={String(isRecording(command.id))}
                          aria-label={isRecording(command.id) ? m.shortcutsRecording() : m.shortcutsAdd({ command: commandName(command.id) })}
                          title={m.shortcutsAdd({ command: commandName(command.id) })}
                          onClick={() => (isRecording(command.id) ? stop() : start({ id: command.id }))}
                          {...recordProps(command.id)}
                        >
                          {isRecording(command.id) ? m.shortcutsRecording() : "+"}
                        </button>
                        <Show when={isCustomized(command.id)}>
                          <button
                            type="button"
                            class="shortcut-reset"
                            aria-label={m.shortcutsReset({ command: commandName(command.id) })}
                            title={m.shortcutsReset({ command: commandName(command.id) })}
                            onClick={() => {
                              stop();
                              resetKeys(command.id);
                              done(command.id);
                            }}
                          >
                            {m.shortcutsResetShort()}
                          </button>
                        </Show>
                      </Show>
                    </span>
                    <Show when={conflict()?.id === command.id}>
                      <div class="shortcut-conflict" role="alert">
                        <p>{m.shortcutsConflict({ key: keyLabel(conflict()!.spec), command: commandName(conflict()!.other.id) })}</p>
                        <button type="button" id="shortcut-reassign" class="primary" onClick={() => resolveConflict(true)}>
                          {m.shortcutsReassign()}
                        </button>
                        <button type="button" id="shortcut-conflict-cancel" onClick={() => resolveConflict(false)}>
                          {m.shortcutsCancel()}
                        </button>
                      </div>
                    </Show>
                  </li>
                )}
              </For>
            </ul>
          </section>
        )}
      </For>
    </div>
  );
}
