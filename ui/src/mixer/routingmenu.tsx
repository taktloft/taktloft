// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The menu of a channel, of the selected channels or of the empty console (a right-click, a
// send, "+ Bus"): new buses and FX channels, the output, sends, sidechains, colours.

import { For, Show } from "solid-js";
import { channelColor, stripStyle } from "../channelcolors";
import { m } from "../i18n";
import { VOLUME_MIN } from "../levels";
import { dbText } from "../tracks";
import { DRUM_PAIR, MAIN } from "./routes";
import { routing } from "./routing";

export function RoutingMenu() {
  const c = routing();
  return (
    <Show when={c.menu()} keyed>
      {(info) => {
        const ids = () => (info.group ? c.group() : [info.source]);
        const single = () => ids().length === 1;
        const master = info.source === MAIN && !info.empty;
        const rack = (e: MouseEvent, selector: string) => {
          const panel = (e.currentTarget as HTMLElement).closest(".console");
          c.open(undefined);
          c.reveal(info.source);
          queueMicrotask(() => panel?.querySelector<HTMLElement>(`[data-rack="${info.source}"] ${selector}`)?.click());
        };
        /** Types an exact volume or pan: on the channel's strip, or in its column where no strip is. */
        const type = (e: MouseEvent, selector: string) => {
          const panel = (e.currentTarget as HTMLElement).closest(".console");
          const strip = info.source === MAIN ? ".master-strip" : `.channel-strip[data-track="${info.source}"]`;
          const field = () =>
            panel?.querySelector<HTMLElement>(`${strip} ${selector}`) ??
            panel?.querySelector<HTMLElement>(`.channel-column ${selector}`);
          c.open(undefined);
          queueMicrotask(() => field()?.click());
        };
        const bus = () => c.data().buses.find((b) => b.id === info.source);
        const destinations = () =>
          c
            .data()
            .buses.filter(
              (b) => !b.port && !(info.group ? c.group() : [info.source]).some((id) => c.blocked(id, b.id)),
            );
        const returns = () => destinations().filter((b) => b.fx);
        const targets = () =>
          [...c.app.state.song.tracks.map((_, i) => i), ...c.data().buses.map((b) => b.id), MAIN].filter(
            (i) => !c.blocked(info.source, i),
          );
        const fx = () =>
          targets().flatMap((id) =>
            c
              .list(id)
              .filter(
                (e) => e.sidechain && !e.crashed && !c.links(info.source).some((s) => s.key === e.id && s.to === id),
              )
              .map((e) => ({ id, key: e.id, name: c.name(id) + " · " + e.name + " #" + (c.list(id).indexOf(e) + 1) })),
          );
        let input!: HTMLInputElement;
        return (
          <dialog
            class="route-menu"
            ref={(el) =>
              queueMicrotask(() => {
                if (!el.isConnected) return;
                el.showModal();
                const bounds = el.getBoundingClientRect(),
                  win = el.ownerDocument.defaultView!;
                const scale = bounds.width / el.offsetWidth || 1;
                el.style.left = Math.max(6, Math.min(info.x, win.innerWidth - bounds.width - 8)) / scale + "px";
                el.style.top = Math.max(6, Math.min(info.y, win.innerHeight - bounds.height - 8)) / scale + "px";
              })
            }
            onCancel={() => c.open(undefined)}
            onKeyDown={(e) => e.stopPropagation()}
            onClick={(e) => {
              if (e.target === e.currentTarget) c.open(undefined);
            }}
          >
            <div>
              <header>
                <strong>
                  {info.empty
                    ? m.mixCreateBus()
                    : info.group && !single()
                      ? m.mixRouteSelected() + " (" + c.group().length + ")"
                      : c.name(info.source)}
                </strong>
                <button aria-label={m.mixDismiss()} onClick={() => c.open(undefined)}>
                  ×
                </button>
              </header>
              <Show when={!master}>
                <input
                  aria-label={m.mixBusName()}
                  ref={input}
                  placeholder={m.mixBusName()}
                  maxLength={32}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") c.add(input.value, info.group || !!info.empty);
                  }}
                />
                <div class="route-actions">
                  <button class="route-action" disabled={!c.free()} onClick={() => c.add(input.value, true)}>
                    {info.empty ? m.mixEmptyBus() : m.mixGroupBus()}
                  </button>
                  <button class="route-action" disabled={!c.free()} onClick={() => c.add(input.value, false)}>
                    {info.empty ? m.mixEmptyFx() : m.mixNewSend()}
                  </button>
                </div>
              </Show>
              <Show when={!info.empty}>
                <Show
                  when={single() && c.instrument(info.source) && c.outputs(info.source).some((b) => b.port!.pair < DRUM_PAIR)}
                >
                  <button
                    onClick={() => {
                      void c.style([info.source], { allOutputs: !stripStyle(c.app, info.source)?.allOutputs });
                      c.open(undefined);
                    }}
                  >
                    {stripStyle(c.app, info.source)?.allOutputs ? m.mixOutputsOff() : m.mixOutputsOn()}
                  </button>
                </Show>
                <Show when={single() && c.drumPort(info.source)}>
                  {(p) => (
                    <>
                      <button
                        onClick={() => {
                          c.app.set("requestedDrum", {
                            track: p().track,
                            key: p().pair - DRUM_PAIR,
                            label: c.name(info.source),
                          });
                          c.open(undefined);
                          c.app.actions.showAutomation();
                        }}
                      >
                        {m.mixDrumAuto()}
                      </button>
                      <label>
                        <input
                          type="checkbox"
                          checked={c.drum(p().track, p().pair - DRUM_PAIR).mono ?? [163, 164].includes(p().pair)}
                          onChange={(e) =>
                            c.changeDrum(p().track, p().pair - DRUM_PAIR, { mono: e.currentTarget.checked })
                          }
                        />
                        Mono
                      </label>
                    </>
                  )}
                </Show>
                <Show when={single() && c.foldable(info.source)}>
                  <button
                    class="route-fold"
                    onClick={() => {
                      c.fold(info.source);
                      c.open(undefined);
                    }}
                  >
                    {c.folded(info.source) ? m.mixExpand() : m.mixFold()}
                  </button>
                </Show>
                <div class="route-line route-color">
                  <label>
                    {m.mixChannelColor()}
                    <input
                      type="color"
                      value={channelColor(c.app, info.source)}
                      onChange={(e) => void c.style(ids(), { color: e.currentTarget.value })}
                    />
                  </label>
                  <button class="route-default" onClick={() => void c.style(ids(), { color: undefined })}>
                    {m.mixClearColor()}
                  </button>
                </div>
                <Show when={ids().some((id) => id < MAIN)}>
                  <button
                    aria-pressed={!!stripStyle(c.app, info.source)?.notes}
                    onClick={() =>
                      void c.style(
                        ids().filter((id) => id < MAIN),
                        { notes: !stripStyle(c.app, info.source)?.notes },
                      )
                    }
                  >
                    {m.mixNoteColor()}
                  </button>
                </Show>
                <div class="route-actions">
                  <Show when={single()}>
                    <label class="route-trim">
                      {m.mixTrim()}{" "}
                      <input
                        type="number"
                        min="-18"
                        max="18"
                        step="0.1"
                        value={c.input(info.source).db}
                        onChange={(e) => {
                          const db = e.currentTarget.valueAsNumber;
                          if (Number.isFinite(db)) void c.setInput(info.source, { db: Math.min(18, Math.max(-18, db)) });
                        }}
                      />
                    </label>
                    <button title={m.mixInsertAdd()} onClick={(e) => rack(e, ".rack-add")}>
                      ＋ {m.mixInserts()}
                    </button>
                    <button title={m.mixInsertsAll()} onClick={(e) => rack(e, ".rack-more")}>
                      {m.mixInserts()} ⋯
                    </button>
                  </Show>
                  <For each={["invert", "mute", "solo"] as const}>
                    {(field, i) => {
                      const valid = () =>
                        ids().filter(
                          (id) => field === "invert" || id < MAIN || !!c.data().buses.find((b) => b.id === id),
                        );
                      const active = () =>
                        valid().every((id) =>
                          field === "invert"
                            ? c.input(id).invert
                            : id < MAIN
                              ? c.app.state.mixer.tracks[id]?.[field]
                              : c.data().buses.find((b) => b.id === id)?.[field],
                        );
                      return (
                        <Show when={valid().length}>
                          <button
                            aria-pressed={field === "solo" ? valid().every((id) => !!c.app.solo(id)) : active()}
                            onClick={(e) => {
                              if (field === "solo" && e.altKey) {
                                void c.app.soloOnly(info.source);
                                c.open(undefined);
                                return;
                              }
                              const value = !active();
                              for (const id of valid()) {
                                if (field === "invert") {
                                  if (c.input(id).invert !== value) void c.setInput(id, { toggle: true });
                                } else if (id < MAIN) c.app.actions.setMix(id, { [field]: value });
                                else void c.changeBus(id, { [field]: value });
                              }
                              c.open(undefined);
                            }}
                          >
                            {[m.mixPhase(), m.mixMute(), m.mixSolo()][i()]}
                          </button>
                        </Show>
                      );
                    }}
                  </For>
                  <Show when={single()}>
                    <button onClick={(e) => type(e, ".db-readout")}>{m.mixFader()}</button>
                    <Show when={!master}>
                      <button onClick={(e) => type(e, ".pan-readout")}>{m.mixPanKnob()}</button>
                    </Show>
                  </Show>
                </div>
                <Show when={!master}>
                  <Show when={(!info.group || c.group().length === 1) && bus()}>
                    {(b) => (
                      <div class="route-line">
                        <input
                          aria-label={b().port ? m.mixOutputName() : m.mixBusName()}
                          maxLength={32}
                          value={b().name}
                          onKeyDown={(e) => {
                            if (e.key === "Enter") e.currentTarget.blur();
                          }}
                          onChange={(e) => {
                            if (e.currentTarget.value.trim())
                              void c.changeBus(info.source, { name: e.currentTarget.value.trim() });
                          }}
                        />
                        <Show when={!b().port}>
                          <button
                            disabled={c.list(info.source).length > 0}
                            title={c.list(info.source).length ? m.mixBusEmpty() : m.mixBusRemove()}
                            onClick={() => {
                              c.edit((r) => {
                                r.inputs = r.inputs?.filter((i) => i.id !== info.source);
                                r.buses = r.buses.filter((b) => b.id !== info.source);
                                r.sends = r.sends.filter((s) => s.from !== info.source && s.to !== info.source);
                              });
                              c.open(undefined);
                            }}
                          >
                            {m.mixBusRemove()}
                          </button>
                        </Show>
                      </div>
                    )}
                  </Show>
                  <Show when={info.group}>
                    <h4>{m.mixBusOutput()}</h4>
                    <div class="route-targets">
                      <button type="button" onClick={() => c.link(MAIN, null, true)}>
                        {m.mixMasterStrip()}
                      </button>
                      <For each={destinations().filter((b) => !b.fx)}>
                        {(b) => (
                          <button type="button" title={b.name} onClick={() => c.link(b.id, null, true)}>
                            {b.name}
                          </button>
                        )}
                      </For>
                    </div>
                    <Show when={returns().length}>
                      <h4>{m.mixFxTargets()}</h4>
                      <div class="route-targets">
                        <For each={returns()}>
                          {(b) => (
                            <button type="button" title={b.name} onClick={() => c.link(b.id, null, false)}>
                              {b.name}
                            </button>
                          )}
                        </For>
                      </div>
                    </Show>
                  </Show>
                  <Show when={single()}>
                    <Show when={!info.group}>
                      <label>
                        {m.mixBusOutput()}
                        <select
                          value={c.links(info.source).find((a) => a.group)?.to ?? MAIN}
                          onChange={(e) => c.link(Number(e.currentTarget.value), null, true)}
                        >
                          <option value={MAIN}>{m.mixMasterStrip()}</option>
                          <For each={c.data().buses.filter((b) => !b.port && !b.fx && !c.blocked(info.source, b.id))}>
                            {(b) => <option value={b.id}>{b.name}</option>}
                          </For>
                        </select>
                      </label>
                    </Show>
                    <h4>{m.mixSends()}</h4>
                    <For each={c.links(info.source).filter((a) => !a.group)}>
                      {(s) => (
                        <div class="route-level">
                          <div class="route-line">
                            <span>{c.label(s)}</span>
                            <button
                              type="button"
                              class="route-tap"
                              aria-pressed={!!s.pre}
                              onClick={() => c.setSend(s, { pre: !s.pre })}
                            >
                              {s.pre ? m.mixPre() : m.mixPost()}
                            </button>
                          </div>
                          <div class="route-line">
                            <input
                              type="range"
                              min={VOLUME_MIN}
                              max="10"
                              step="0.5"
                              value={s.db}
                              aria-label={c.label(s)}
                              onInput={(e) => {
                                e.currentTarget.nextElementSibling!.textContent = dbText(Number(e.currentTarget.value));
                              }}
                              onChange={(e) => {
                                c.setSend(s, { db: e.currentTarget.valueAsNumber });
                              }}
                            />
                            <output>{dbText(s.db)}</output>
                            <button
                              aria-label={m.insertRemove()}
                              onClick={() => c.removeSend(s)}
                            >
                              ×
                            </button>
                          </div>
                        </div>
                      )}
                    </For>
                    <label>
                      {m.mixBusTargets()}
                      <select
                        onChange={(e) => {
                          if (e.currentTarget.value) c.link(+e.currentTarget.value, null, false);
                        }}
                      >
                        <option value="">＋ {m.mixSends()}</option>
                        <For
                          each={c
                            .data()
                            .buses.filter(
                              (b) =>
                                !b.port &&
                                !c.blocked(info.source, b.id) &&
                                !c.links(info.source).some((a) => a.to === b.id && a.key === null),
                            )}
                        >
                          {(b) => <option value={b.id}>{b.name}</option>}
                        </For>
                      </select>
                    </label>
                    <label>
                      {m.mixSideTargets()}
                      <select
                        disabled={!fx().length}
                        onChange={(e) => {
                          const f = fx().find((f) => f.key === +e.currentTarget.value);
                          if (f) c.link(f.id, f.key, false);
                        }}
                      >
                        <option value="">＋ Sidechain</option>
                        <For each={fx()}>{(f) => <option value={f.key}>{f.name}</option>}</For>
                      </select>
                    </label>
                  </Show>
                </Show>
              </Show>
            </div>
          </dialog>
        );
      }}
    </Show>
  );
}
