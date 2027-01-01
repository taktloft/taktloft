// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The inserts of a channel, on a full strip (small rows with a lamp) and in the column (`wide`).

import { createSignal, For, Show } from "solid-js";
import type { AppStore } from "../app/store";
import { m } from "../i18n";
import { Icon } from "../icon";
import { AmpPanel } from "./amppanel";
import { InsertPopover } from "./insertpopover";
import { MAIN } from "./routes";
import { routing } from "./routing";

/** A row of the list with its gap (layout px): where a dragged insert's line goes. */
const ROW = 25;

/**
 * The inserts of one channel: a row per insert in processing order and one to add another (the
 * plugin search, in a popover). A row's lamp bypasses the plugin, its name shows the plugin's
 * window (the amp's: its settings beside the rack), × removes it. Drag a row or press
 * Alt+Up/Down on its name to reorder. "⋯" loads or saves the chain.
 */
export function InsertRack(props: { app: AppStore; track: number | null; label: string; wide?: boolean }) {
  const [anchor, setAnchor] = createSignal<HTMLElement | null>(null);
  const [picking, setPicking] = createSignal(false);
  const c = routing();
  const instrument = () => (props.track === null ? undefined : c.instrument(props.track));
  const target = () => (c.target()?.track === props.track ? c.target()?.slot : undefined);
  const clear = () => {
    c.setDrag(undefined);
    c.setTarget(undefined);
  };
  const dragOver = (e: DragEvent) => {
    const d = c.drag();
    if (!d || !e.dataTransfer) return;
    const copy = d.track !== props.track;
    if (copy && full()) return;
    e.preventDefault();
    e.dataTransfer.dropEffect = copy ? "copy" : "move";
    const rows = [...rack.querySelectorAll(".rack-effect")];
    const slot = rows.filter((el) => {
      const box = el.getBoundingClientRect();
      return e.clientY > box.top + box.height / 2;
    }).length;
    if (slot !== target()) c.setTarget({ track: props.track, slot });
  };
  const drop = (e: DragEvent) => {
    const d = c.drag(),
      at = target();
    if (!d || at === undefined) return;
    e.preventDefault();
    e.stopPropagation();
    clear();
    if (d.track !== props.track) void ctl.change(d.id, { action: "copy", track: props.track, to: at });
    else {
      const to = at - Number(at > d.index);
      if (to !== d.index) void ctl.change(d.id, { action: "move", to });
    }
  };
  // The amp whose settings are open, and the button they belong to.
  const [ampOpen, setAmpOpen] = createSignal<{ id: number; anchor: HTMLElement } | null>(null);
  let rack!: HTMLDivElement;
  const ctl = props.app.inserts;
  const list = () => ctl.of(props.track);
  const full = () => list().length >= ctl.state().max;

  function open(element: HTMLElement, pick: boolean): void {
    void ctl.refresh();
    setPicking(pick);
    setAnchor(element);
  }
  function close(): void {
    const element = anchor();
    setAnchor(null);
    const target = element?.isConnected
      ? element
      : element?.closest(".insert-rack")?.querySelector<HTMLElement>(".rack-add");
    target?.focus();
  }
  function showAmp(id: number, anchor: HTMLElement): void {
    setAnchor(null);
    setAmpOpen(ampOpen()?.id === id ? null : { id, anchor });
  }
  function closeAmp(): void {
    const open = ampOpen();
    setAmpOpen(null);
    const index = list().findIndex((i) => i.id === open?.id);
    (
      rack.querySelectorAll<HTMLElement>(".rack-effect .rack-name")[index] ??
      rack.querySelector<HTMLElement>(".rack-add")
    )?.focus();
  }

  /** "⋯": in the column beside the title, on a strip (which has none) beside the "+". */
  const more = () => (
    <button
      type="button"
      class="rack-more"
      title={m.mixInsertsAll()}
      aria-label={m.mixInsertsAll()}
      aria-expanded={anchor() !== null && !picking()}
      onClick={(event) => open(event.currentTarget, false)}
    >
      <Icon name="ellipsis" />
    </button>
  );

  return (
    <>
      <div
        ref={rack}
        data-rack={props.track ?? MAIN}
        data-flow="inserts"
        onDragOver={dragOver}
        onDrop={drop}
        onDragLeave={(e) => {
          if (!rack.contains(e.relatedTarget as Node | null) && target() !== undefined) c.setTarget(undefined);
        }}
        class="mix-block insert-rack"
        role="group"
        aria-label={m.mixInsertsOf({ track: props.label })}
      >
        <div class="block-head">
          <h3>{m.mixInserts()}</h3>
          <Show when={props.wide}>{more()}</Show>
        </div>
        <ul class="rack-list">
          <Show when={instrument()}>
            {(plugin) => (
              <li class="rack-slot rack-instrument">
                <button
                  class="rack-name"
                  title={plugin().name}
                  aria-pressed={plugin().editorOpen}
                  disabled={!plugin().editor}
                  onClick={() => void c.sounds.editor(props.track!, !plugin().editorOpen)}
                >
                  <Icon name="music" />
                  <span>{plugin().name}</span>
                </button>
                <button
                  type="button"
                  class="rack-remove"
                  aria-label={m.insertRemoveNamed({ name: plugin().name })}
                  title={m.insertRemove()}
                  onClick={() =>
                    void c.sounds.set(
                      props.track!,
                      c.sounds.state().tracks[props.track!]?.options.find((o) => o !== "plugin") ?? "soundfont",
                    )
                  }
                >
                  <Icon name="x" />
                </button>
              </li>
            )}
          </Show>
          <Show when={target() !== undefined && c.drag()}>
            {(d) => (
              <li class="rack-destination" style={{ top: ((target() ?? 0) + Number(!!instrument())) * ROW + "px" }}>
                <span>
                  {d().track === props.track ? m.mixDragMove() : m.mixDragCopy()} · #
                  {(target() ?? 0) +
                    1 +
                    Number(!!instrument()) -
                    Number(d().track === props.track && (target() ?? 0) > d().index)}
                </span>
              </li>
            )}
          </Show>
          <For each={list()}>
            {(insert, index) => (
              <li
                class="rack-slot rack-effect"
                data-insert={insert.id}
                classList={{ bypassed: insert.bypass, "rack-origin": c.drag()?.id === insert.id }}
                draggable={!insert.crashed}
                onDragStart={(e) => {
                  if (!e.dataTransfer) return;
                  e.dataTransfer.effectAllowed = "copyMove";
                  e.dataTransfer.setData("text/x-taktloft-insert", String(insert.id));
                  c.setDrag({
                    id: insert.id,
                    track: props.track,
                    index: index(),
                    name: insert.name,
                    source: props.label,
                  });
                }}
                onDragEnd={clear}
              >
                <Show when={props.wide}>
                  <span class="grip">
                    <Icon name="grip-vertical" />
                  </span>
                </Show>
                <button
                  type="button"
                  class="rack-power"
                  disabled={insert.crashed}
                  aria-pressed={!insert.bypass}
                  aria-label={m.mixInsertPower({ name: insert.name })}
                  title={
                    insert.bypass ? m.mixInsertBypassed({ name: insert.name }) : m.mixInsertOn({ name: insert.name })
                  }
                  onClick={() => void ctl.change(insert.id, { action: "bypass", on: !insert.bypass })}
                >
                  <Show when={props.wide} fallback={<i class="lamp" />}>
                    <Icon name="power" />
                  </Show>
                </button>
                <button
                  type="button"
                  class="rack-name"
                  aria-pressed={insert.amp ? ampOpen()?.id === insert.id : insert.editorOpen}
                  aria-label={m.mixInsertSlot({ number: index() + 1, name: insert.name })}
                  aria-keyshortcuts="Alt+ArrowUp Alt+ArrowDown"
                  onKeyDown={(e) => {
                    if (!e.altKey || (e.key !== "ArrowUp" && e.key !== "ArrowDown")) return;
                    e.stopPropagation();
                    e.preventDefault();
                    const to = index() + (e.key === "ArrowUp" ? -1 : 1);
                    if (to < 0 || to >= list().length) return;
                    void ctl.change(insert.id, { action: "move", to }).then(() => {
                      const at = list().findIndex((v) => v.id === insert.id);
                      rack.querySelectorAll<HTMLElement>(".rack-effect .rack-name")[at]?.focus();
                    });
                  }}
                  title={
                    insert.crashed
                      ? m.pluginStopped({ name: insert.name })
                      : [
                          insert.amp || insert.editor
                            ? m.mixInsertOpen({ name: insert.name })
                            : `${insert.name}: ${m.insertNoEditor()}`,
                          insert.latency > 0 ? m.insertLatency({ frames: insert.latency }) : "",
                        ]
                          .filter(Boolean)
                          .join("\n")
                  }
                  onClick={(event) => {
                    if (insert.amp) showAmp(insert.id, event.currentTarget);
                    else if (insert.editor) void ctl.change(insert.id, { action: "editor", on: !insert.editorOpen });
                  }}
                >
                  <span>
                    {(insert.crashed ? "⚠ " : "") +
                      (insert.format === "VST3" ? insert.name.replace(/^Taktloft /, "") : insert.name)}
                  </span>
                  <Show when={props.wide && (insert.amp || insert.editor)}>
                    <Icon name="chevron-right" />
                  </Show>
                </button>
                <button
                  type="button"
                  class="rack-remove"
                  aria-label={m.insertRemoveNamed({ name: insert.name })}
                  title={m.insertRemove()}
                  onClick={() => void ctl.change(insert.id, { action: "remove" })}
                >
                  <Icon name="x" />
                </button>
              </li>
            )}
          </For>
          <Show when={!props.wide || !full()}>
            <li class="rack-end">
              <Show when={!full()}>
                <button
                  type="button"
                  class="add-row rack-add"
                  disabled={ctl.loading() !== null}
                  title={m.mixInsertAdd()}
                  aria-label={m.mixInsertAdd()}
                  aria-expanded={anchor() !== null && picking()}
                  onClick={(event) => open(event.currentTarget, true)}
                >
                  <Icon name="plus" />
                  <Show when={props.wide}>
                    <span>{m.mixAddInsert()}</span>
                  </Show>
                </button>
              </Show>
              <Show when={!props.wide}>{more()}</Show>
            </li>
          </Show>
        </ul>
        <Show when={ctl.loading(props.track)}>
          {(name) => <p class="rack-status">{m.insertLoading({ name: name() })}</p>}
        </Show>
        <Show when={anchor()}>
          {(element) => (
            <InsertPopover
              ctl={ctl}
              track={props.track}
              label={m.insertsOf({ track: props.label })}
              anchor={element()}
              pick={picking()}
              onClose={close}
            />
          )}
        </Show>
        <Show when={ampOpen()} keyed>
          {(open) => (
            <AmpPanel
              ctl={ctl}
              id={open.id}
              label={m.ampOf({ track: props.label })}
              anchor={open.anchor}
              onClose={closeAmp}
            />
          )}
        </Show>
      </div>
    </>
  );
}
