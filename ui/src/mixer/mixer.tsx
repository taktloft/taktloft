// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The mixer panel: a console of channel strips, one per track, with the master strip pinned
// on the right. Like a real desk, a taller panel gives longer faders. The level meters appear
// once the engine reports levels (`app.state.meters`). Controls whose lane has points show the
// lane's value (`automated.ts`) with an "A" marker; the control itself sets the trim.

import "./mixer.css";
import { For, Show, onMount, onCleanup } from "solid-js";
import { m } from "../i18n";
import type { PanelDefinition, PanelProps } from "../shell/registry";
import { createMixerSections } from "./sections";
import { createFollowed } from "./automated";
import { MAIN, createRouting, RoutingContext, RoutingMenu } from "./routing";
import { DrumStrips } from "./drums";
import { ChannelStrip, MasterStrip, BusStrip } from "./strip";

function MixerPanel(props: PanelProps) {
  const app = props.app;
  const c = createRouting(app);
  const followed = createFollowed(app);
  const sections = createMixerSections();
  let panel!: HTMLDivElement;
  // Select in capture so the strip also responds when a control consumes the event.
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
      const el = strip(e);
      if ((e.target as Element).closest("dialog,.insert-popover,.route-error")) return;
      if (!el) {
        const master = (e.target as Element).closest(".master-strip");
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
      if (e.key === "Escape" && c.menu()) {
        e.preventDefault();
        e.stopPropagation();
        c.open(undefined);
      }
    };
    function scrollStrips(e: Event) {
      const strip = e.target as HTMLElement;
      if (!strip.classList.contains("strip-body")) return;
      for (const other of panel.querySelectorAll<HTMLElement>(".strip-body")) {
        if (Math.abs(other.scrollTop - strip.scrollTop) > 1) other.scrollTop = strip.scrollTop;
      }
    }
    panel.addEventListener("scroll", scrollStrips, true);
    panel.ownerDocument.addEventListener("keydown", escape, true);
    const events = ["pointerdown", "mousedown", "click", "dblclick"] as const;
    for (const type of events) panel.addEventListener(type, select, true);
    panel.addEventListener("contextmenu", context, true);
    onCleanup(() => {
      for (const type of events) panel.removeEventListener(type, select, true);
      panel.removeEventListener("contextmenu", context, true);
      panel.removeEventListener("scroll", scrollStrips, true);
      panel.ownerDocument.removeEventListener("keydown", escape, true);
    });
  });
  // Every insert rack is as tall as the one with the most inserts, so that the knobs, buttons
  // and faders of all strips stay in line (#561).
  const rackRows = () =>
    Math.max(
      2,
      Math.min(app.inserts.state().max, app.inserts.of(null).length + 1),
      ...c.data().buses.map((b) => Math.min(app.inserts.state().max, app.inserts.of(b.id).length + 1)),
      ...app.state.mixer.tracks.map((_, track) =>
        Math.min(app.inserts.state().max, app.inserts.of(track).length + 1 + Number(!!c.instrument(track))),
      ),
    );
  return (
    <RoutingContext.Provider value={c}>
      <div
        ref={panel}
        class="console"
        data-hidden={sections.hidden()}
        style={{
          "--rack-rows": rackRows(),
          "--send-rows": Math.max(
            1,
            ...c.data().sends.map((s) => c.links(s.from).filter((link) => !link.group).length),
          ),
        }}
        onKeyDown={(event) => {
          // Escape from a button or knob leaves the panel; the fields handle their own.
          if (event.key === "Escape" && (event.target as Element).tagName !== "INPUT") {
            event.preventDefault();
            app.actions.focusScore();
          }
        }}
      >
        <sections.Toolbar />
        <div class="strips" role="group" aria-label={m.panelMixer()}>
          <For each={c.sources()}>
            {(id) =>
              id < MAIN ? (
                <>
                  <ChannelStrip track={id} app={app} followed={followed} />
                  <Show when={c.drums(id) && (!c.folded(id) || c.hasDrums(id))}>
                    <DrumStrips track={id} />
                  </Show>
                </>
              ) : (
                <BusStrip id={id} app={app} followed={followed} />
              )
            }
          </For>
        </div>
        <MasterStrip app={app} followed={followed} />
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
              <button aria-label={m.mixDismiss()} onClick={app.inserts.dismiss}>
                ×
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
  defaultSize: 660,
  minimumSize: 180,
  defaultVisible: true,
  shortcut: "panelMixer",
  component: MixerPanel,
};
