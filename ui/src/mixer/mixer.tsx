// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The mixer panel (#695): one strip per channel with the master pinned on the right. A panel
// that is tall enough shows full strips; otherwise the strips are compact and the picked
// channel's blocks are in a column beside them (view.ts; the buttons are in the panel header,
// header.tsx). A taller panel gives longer faders.

import "./mixer.css";
import { For, onCleanup, onMount, Show } from "solid-js";
import { m } from "../i18n";
import { Icon } from "../icon";
import type { PanelDefinition, PanelProps } from "../shell/registry";
import { createFollowed } from "../widgets/automated";
import { ChannelColumn } from "./column";
import { DrumStrips } from "./drums";
import { MixerHead } from "./header";
import { MAIN } from "./routes";
import { createRouting, RoutingContext } from "./routing";
import { RoutingMenu } from "./routingmenu";
import { Strip } from "./strip";
import { createMixerView, fullHeight } from "./view";

/** The names of the blocks, once, at the left of the full strips (each strip has them for screen
 * readers). */
function Rail() {
  return (
    <div class="strip-rail" aria-hidden="true">
      <span class="input-stage">{m.mixInput()}</span>
      <span class="insert-names">{m.mixInserts()}</span>
      <span class="send-names">{m.mixSends()}</span>
      <span class="route-output">{m.mixBusOutput()}</span>
      <span>{m.mixPanKnob()}</span>
    </div>
  );
}

function MixerPanel(props: PanelProps) {
  const app = props.app;
  const c = createRouting(app);
  const followed = createFollowed(app);
  // Every list is as tall as the longest one, so that the blocks, knobs and faders of all strips
  // stay in line (#561). One row more than the inserts and sends there are: the "+".
  const channels = () => [...c.sources(), MAIN];
  const rows = (id: number) => app.inserts.of(id === MAIN ? null : id).length + Number(!!c.instrument(id));
  const insertRows = () => Math.min(app.inserts.state().max + 1, Math.max(...channels().map(rows)) + 1);
  const sendRows = () => Math.max(...channels().map((id) => c.links(id).filter((s) => !s.group).length)) + 1;
  const view = createMixerView(() => fullHeight(insertRows(), sendRows()));
  let panel!: HTMLDivElement;
  // Select in capture so the strip also responds when a control consumes the event.
  c.onReveal(() => {
    if (!view.full()) view.setColumn(true);
  });
  // A channel picked for its column leaves with its track or bus.
  const picked = () => {
    const id = c.focus();
    return id === MAIN || c.sources().includes(id) ? id : (c.sources()[0] ?? MAIN);
  };
  onMount(() => {
    const observer = new ResizeObserver(() => view.setSize({ width: panel.clientWidth, height: panel.clientHeight }));
    observer.observe(panel);
    onCleanup(() => observer.disconnect());
  });
  onMount(() => {
    const strip = (e: MouseEvent) => (e.target as Element).closest<HTMLElement>(".channel-strip[data-track]");
    const modified = (e: MouseEvent) =>
      (e.ctrlKey || e.metaKey || e.shiftKey) && !(e.altKey && (e.target as Element).closest(".mix-toggle.solo"));
    let pending: HTMLElement | null = null;
    let fine: MouseEvent | undefined;
    function select(e: MouseEvent) {
      const el = strip(e);
      if (e.type === "pointerdown") {
        pending = null;
        fine = undefined;
        // Modified drags still allow precise adjustment. Only a click selects a channel.
        if (el && modified(e) && e.button === 0 && (e.target as Element).closest(".knob,.fader-input")) {
          fine = e;
          return;
        }
      }
      if (
        e.button === 0 &&
        !modified(e) &&
        !pending &&
        !fine &&
        (e.type === "pointerdown" || (e.type === "click" && e.detail === 0))
      ) {
        if (el) c.pick(e, Number(el.dataset.track));
        else if ((e.target as Element).closest(".master-strip")) c.selectMaster();
        // Keep normal control behaviour, including dragging and opening the picker.
        return;
      }
      if (fine && el && e.type === "click") {
        e.preventDefault();
        e.stopPropagation();
        if (Math.hypot(e.clientX - fine.clientX, e.clientY - fine.clientY) < 3) c.pick(fine, Number(el.dataset.track));
        fine = undefined;
        return;
      }
      if (!el || e.button !== 0 || (!modified(e) && el !== pending)) return;
      e.preventDefault();
      e.stopPropagation();
      if (e.type === "pointerdown" || (e.type === "click" && !pending)) c.pick(e, Number(el.dataset.track));
      pending = e.type === "click" ? null : el;
    }
    function context(e: MouseEvent) {
      const target = e.target as Element;
      if (target.closest("dialog,.insert-popover,.route-error")) return;
      // The fader and the knobs open their value to type in (mixeditor.tsx).
      if (target.closest(".fader-row .fader-input,.pan-row .knob,.input-row .knob")) return;
      const column = target.closest<HTMLElement>(".channel-column");
      if (column && Number(column.dataset.track) !== MAIN) {
        e.stopPropagation();
        c.show(e, Number(column.dataset.track));
        return;
      }
      const el = strip(e);
      if (!el) {
        const master = (e.target as Element).closest(".master-strip,.channel-column");
        e.preventDefault();
        e.stopPropagation();
        if (master) c.selectMaster();
        c.open({ source: MAIN, empty: !master, group: false, x: e.clientX, y: e.clientY });
        return;
      }
      e.stopPropagation();
      c.show(e, Number(el.dataset.track), true);
    }
    const escape = (e: KeyboardEvent) => {
      if (e.key !== "Escape") return;
      const inColumn = view.covers() && view.column() && !!(e.target as Element).closest?.(".mixer .channel-column");
      if (!c.menu() && !inColumn) return;
      e.preventDefault();
      e.stopPropagation();
      if (c.menu()) c.open(undefined);
      else view.setColumn(false);
    };
    // The focus never goes on behind the column: it closes when the keyboard moves to a strip.
    function uncover(e: FocusEvent) {
      const el = e.target as Element;
      if (view.covers() && view.column() && el.closest(".channel-strip") && el.matches(":focus-visible")) {
        view.setColumn(false);
      }
    }
    function scrollStrips(e: Event) {
      const strip = e.target as HTMLElement;
      if (!strip.classList.contains("strip-body")) return;
      for (const other of panel.querySelectorAll<HTMLElement>(".strip-body")) {
        if (Math.abs(other.scrollTop - strip.scrollTop) > 1) other.scrollTop = strip.scrollTop;
      }
    }
    panel.addEventListener("scroll", scrollStrips, true);
    panel.addEventListener("focusin", uncover);
    panel.ownerDocument.addEventListener("keydown", escape, true);
    const events = ["pointerdown", "mousedown", "click", "dblclick"] as const;
    for (const type of events) panel.addEventListener(type, select, true);
    panel.addEventListener("contextmenu", context, true);
    onCleanup(() => {
      for (const type of events) panel.removeEventListener(type, select, true);
      panel.removeEventListener("contextmenu", context, true);
      panel.removeEventListener("scroll", scrollStrips, true);
      panel.removeEventListener("focusin", uncover);
      panel.ownerDocument.removeEventListener("keydown", escape, true);
    });
  });
  return (
    <RoutingContext.Provider value={c}>
      <div
        ref={panel}
        class="console mixer track-mix"
        data-view={view.full() ? "full" : "compact"}
        data-column={view.column() ? (view.covers() ? "sheet" : "beside") : undefined}
        style={{ "--rack-rows": insertRows(), "--send-rows": sendRows() }}
        onKeyDown={(event) => {
          // Escape from a button or knob leaves the panel; the fields handle their own.
          if (event.key === "Escape" && (event.target as Element).tagName !== "INPUT") {
            event.preventDefault();
            app.actions.focusScore();
          }
        }}
      >
        <MixerHead slot={props.panel.header()} view={view} name={c.name(picked())} />
        <For each={view.column() ? [picked()] : []}>
          {(id) => {
            // Closed, or gone because full strips fit now: the focus goes on to the channel's strip.
            onCleanup(() => {
              const root = panel.getRootNode() as Document;
              if (!root.activeElement?.closest(".channel-column") || !panel.contains(root.activeElement)) return;
              queueMicrotask(() => {
                if (view.column()) return;
                const strip = id === MAIN ? ".master-strip" : `.channel-strip[data-track="${id}"]`;
                panel.querySelector<HTMLElement>(`${strip} .scribble`)?.focus();
              });
            });
            return <ChannelColumn app={app} id={id} followed={followed} onClose={() => view.setColumn(false)} />;
          }}
        </For>
        <Show when={view.full()}>
          <Rail />
        </Show>
        <div class="strips" role="group" aria-label={m.panelMixer()}>
          <For each={c.sources()}>{(id) => <Strip id={id} app={app} followed={followed} full={view.full()} />}</For>
        </div>
        <Strip id={MAIN} app={app} followed={followed} full={view.full()} />
        <For each={app.state.mixer.tracks.map((_, id) => id).filter((id) => c.drums(id))}>
          {(id) => (
            <Show when={!c.folded(id) || c.hasDrums(id)}>
              <DrumStrips track={id} />
            </Show>
          )}
        </For>
        <Show when={c.drag()}>
          {(d) => (
            <div class="rack-journey">
              {d().name} · {d().source}{" "}
              <Show when={c.target()}>
                {(t) => (
                  <>
                    {" "}
                    → {c.name(t().track ?? MAIN)} · #
                    {t().slot +
                      1 +
                      Number(t().track !== null && !!c.instrument(t().track!)) -
                      Number(d().track === t().track && t().slot > d().index)}
                  </>
                )}
              </Show>
            </div>
          )}
        </Show>
        <RoutingMenu />
        <Show when={app.inserts.problem()}>
          {(msg) => (
            <div role="alert" class="route-error">
              {msg()}{" "}
              <button type="button" aria-label={m.mixDismiss()} title={m.mixDismiss()} onClick={app.inserts.dismiss}>
                <Icon name="x" />
              </button>
            </div>
          )}
        </Show>
      </div>
    </RoutingContext.Provider>
  );
}

export const mixerPanel: PanelDefinition = {
  id: "mixer",
  title: () => m.panelMixer(),
  defaultEdge: "bottom",
  // The second tab after the track overview (#350).
  order: 15,
  defaultSize: 300,
  minimumSize: 180,
  defaultVisible: true,
  shortcut: "panelMixer",
  component: MixerPanel,
};
