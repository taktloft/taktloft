// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { controllerFor } from "../widgets/sound";
import { createEffect, on, createContext, createMemo, createSignal, For, Show, useContext } from "solid-js";
import type { AppStore } from "../app/store";
import { channelColor, stripStyle, type StripStyle } from "../channelcolors";
import { editorApi } from "../editor-api";
import { dbText } from "../tracks";
import { VOLUME_MIN } from "../levels";
import { m } from "../i18n";

export const BUS = 1_000_000;
export const MAIN = BUS - 1;
export interface Bus {
  port?: { track: number; pair: number; label: string };
  solo?: boolean;
  fx?: boolean;
  id: number;
  name: string;
  db: number;
  pan: number;
  mute: boolean;
}
interface Link {
  from: number;
  to: number;
  key: number | null;
  db: number;
  group: boolean;
  pre?: boolean;
}
export interface DrumFader {
  mono?: boolean;
  color?: string;
  track: number;
  key: number;
  db: number;
  mute: boolean;
  solo: boolean;
}
interface Routes {
  drums?: DrumFader[];
  styles?: StripStyle[];
  inputs?: { id: number; db: number; invert: boolean }[];
  buses: Bus[];
  sends: Link[];
}

export function createRouting(app: AppStore) {
  const data = createMemo<Routes>(() => JSON.parse(app.inserts.state().routing || '{"buses":[],"sends":[]}'));
  const [picked, select] = createSignal<number[]>();
  const [menu, open] = createSignal<{ source: number; group: boolean; empty?: boolean; x: number; y: number }>();
  let anchor: number | undefined;
  const edit = (update: (r: Routes) => void) => app.inserts.editRouting(update);
  function drum(track: number, key: number) {
    return (
      data().drums?.find((d) => d.track === track && d.key === key) ?? { track, key, db: 0, mute: false, solo: false }
    );
  }
  function changeDrum(track: number, key: number, patch: Partial<DrumFader>) {
    return edit((r) => {
      const drums = (r.drums ??= []);
      const at = drums.findIndex((d) => d.track === track && d.key === key);
      const d = { ...(at < 0 ? { track, key, db: 0, mute: false, solo: false } : drums[at]), ...patch };
      if (at >= 0) drums.splice(at, 1);
      if (d.db || d.mute || d.solo || d.color || d.mono != null) drums.push(d);
    });
  }
  function changeBus(id: number, patch: Partial<Bus>) {
    edit((r) => {
      const b = r.buses.find((b) => b.id === id);
      if (b) Object.assign(b, patch);
    });
  }
  const input = (id: number | null) =>
    data().inputs?.find((v) => v.id === (id ?? MAIN)) ?? { id: id ?? MAIN, db: 0, invert: false };
  function setInput(channel: number | null, change: { db?: number; toggle?: boolean }) {
    const id = channel ?? MAIN;
    return edit((r) => {
      const current = r.inputs?.find((v) => v.id === id);
      const db = change.db ?? current?.db ?? 0;
      const invert = change.toggle ? !current?.invert : (current?.invert ?? false);
      r.inputs = (r.inputs ?? []).filter((v) => v.id !== id);
      if (db !== 0 || invert) r.inputs.push({ id, db, invert });
    });
  }
  const outputs = (id: number) =>
    data()
      .buses.filter((b) => b.port?.track === id)
      .sort((a, b) => a.port!.pair - b.port!.pair);
  const sounds = controllerFor(app);
  createEffect(
    on(
      () => [
        app.state.song.fileName,
        app.state.song.title,
        app.state.song.tracks.map((t) => t.name).join(),
        app.inserts.state().tracks.length,
      ],
      () => void sounds.refresh(),
    ),
  );
  const drums = (id: number) => app.state.song.tracks[id]?.instrument === 1 && !sounds.state().tracks[id]?.plugin;
  const foldable = (id: number) => drums(id) || data().buses.some((b) => b.id === id && !b.port && !b.fx);
  const folded = (id: number) => stripStyle(app, id)?.collapsed ?? drums(id);
  function hidden(id: number) {
    const seen = new Set<number>();
    while (!seen.has(id)) {
      seen.add(id);
      const dest = links(id).find((s) => s.group)?.to;
      if (dest === undefined) return false;
      if (folded(dest)) return true;
      id = dest;
    }
    return false;
  }
  async function style(ids: number[], patch: Partial<StripStyle>) {
    if ("color" in patch && ids.some((id) => id < MAIN)) {
      const ov = await app.transport.overview();
      for (const id of ids.filter((i) => i < MAIN)) {
        const track = ov.tracks[id]?.id;
        if (track)
          await editorApi().set({
            track: {
              track,
              color: patch.color ?? ["#6f9fea", "#3fb8b0", "#e0a040", "#ad8cf0", "#ee7fa6", "#8fc35a"][id % 6],
            },
          });
      }
      ids = ids.filter((id) => id >= MAIN);
      if (!ids.length) return;
    }
    return edit((r) => {
      const styles = (r.styles ??= []);
      for (const id of ids) {
        const s = styles.find((v) => v.id === id);
        if (s) Object.assign(s, patch);
        else styles.push({ id, ...patch });
      }
    });
  }
  const fold = (id: number) => style([id], { collapsed: !folded(id) });
  const [drag, setDrag] = createSignal<{
    id: number;
    index: number;
    track: number | null;
    name: string;
    source: string;
  }>();
  const [target, setTarget] = createSignal<{ track: number | null; slot: number }>();
  const parent = (id: number) => links(id).find((s) => s.group)?.to;
  const port = (id: number) => data().buses.find((b) => b.id === id)?.port;
  const drumPort = (id: number) => {
    const p = port(id);
    return p && p.pair >= 128 ? p : undefined;
  };
  const [active, setActive] = createSignal<number[]>([]);
  createEffect(
    on(
      () =>
        [
          app.state.song.fileName,
          app.state.song.title,
          sounds
            .state()
            .tracks.map((t) => t.plugin?.key)
            .join(),
        ].join("|"),
      () => setActive([]),
    ),
  );
  createEffect(() => {
    const meters = app.state.meters?.buses;
    const ids = data()
      .buses.filter((b) => b.port && b.port.pair < 128 && Math.max(...(meters?.[b.id - BUS] ?? [0])) > 1e-6)
      .map((b) => b.id);
    if (ids.length) setActive((prev) => (ids.every((i) => prev.includes(i)) ? prev : [...new Set([...prev, ...ids])]));
  });
  const instrument = (id: number) => sounds.state().tracks[id]?.plugin;
  const visible = (b: Bus) => {
    const p = b.port;
    if (!p) return true;
    if (p.pair >= 128) return !instrument(p.track) && !folded(p.track);
    return !!(
      stripStyle(app, p.track)?.allOutputs ||
      active().includes(b.id) ||
      b.db ||
      b.pan ||
      b.mute ||
      b.solo ||
      list(b.id).length ||
      data().sends.some((s) => s.from === b.id || s.to === b.id)
    );
  };
  const sources = createMemo(
    () => {
      const out: number[] = [],
        seen = new Set<number>();
      const all = [
        ...app.state.mixer.tracks.map((_, i) => i),
        ...data()
          .buses.filter(visible)
          .map((b) => b.id),
      ];
      const order = (id: number) => stripStyle(app, id)?.rank ?? all.indexOf(id);
      const visit = (id: number) => {
        if (seen.has(id) || hidden(id)) return;
        seen.add(id);
        if (!folded(id))
          all
            .filter((i) => parent(i) === id)
            .sort((a, b) => order(a) - order(b))
            .forEach(visit);
        out.push(id);
      };
      all
        .filter((i) => parent(i) === undefined)
        .sort((a, b) => order(a) - order(b))
        .forEach(visit);
      return out;
    },
    [],
    { equals: (a, b) => a.join() === b.join() },
  );
  function reorder(id: number, to: number, after: boolean) {
    const a = sources().filter((v) => v !== id);
    a.splice(a.indexOf(to) + Number(after), 0, id);
    void edit((r) => {
      const styles = (r.styles ??= []);
      a.forEach((v, rank) => {
        if (v < MAIN) return;
        const s = styles.find((x) => x.id === v);
        if (s) s.rank = rank;
        else styles.push({ id: v, rank });
      });
    });
  }
  const name = (id: number) =>
    id === MAIN
      ? m.mixMasterStrip()
      : (data().buses.find((b) => b.id === id)?.name ?? app.state.song.tracks[id]?.name ?? String(id + 1));
  function links(id: number) {
    return data().sends.filter((s) => s.from === id);
  }
  function list(id: number) {
    return app.inserts.of(id === MAIN ? null : id);
  }
  const label = (s: Link) =>
    s.key === null ? name(s.to) : name(s.to) + " · " + (list(s.to).find((i) => i.id === s.key)?.name ?? "SC");
  // The score supplies the initial highlight. An explicit empty selection is valid.
  const group = createMemo(() => {
    const order = sources();
    const ids = picked();
    const focus = app.state.selection.track;
    if (ids === undefined) return focus !== null && order.includes(focus) ? [focus] : [];
    return ids.filter((id) => order.includes(id));
  });
  createEffect(
    on(
      () => app.state.selection.track,
      () => {
        anchor = undefined;
        select(undefined);
      },
      { defer: true },
    ),
  );
  const masterSelected = () => picked()?.includes(MAIN) ?? false;
  let base: number[] = [];
  function single(id: number) {
    anchor = id;
    base = [id];
    select(base);
  }
  function pick(e: MouseEvent, id: number) {
    const toggle = e.ctrlKey || e.metaKey;
    if (!toggle && !e.shiftKey) {
      single(id);
      return;
    }
    const existing = group();
    const start = anchor ?? existing.at(-1);
    if (e.shiftKey && start !== undefined) {
      const order = sources();
      const a = order.indexOf(start),
        b = order.indexOf(id);
      if (a !== -1 && b !== -1) {
        anchor = start;
        const range = order.slice(Math.min(a, b), Math.max(a, b) + 1);
        select([...new Set([...(toggle ? existing : base.filter((i) => order.includes(i))), ...range])]);
        return;
      }
    }
    if (!toggle) return single(id);
    base = existing.includes(id) ? existing.filter((i) => i !== id) : [...existing, id];
    anchor = base.at(-1);
    select(base);
  }
  function show(e: MouseEvent, source: number, grouped = false) {
    e.preventDefault();
    if (grouped && !group().includes(source)) single(source);
    open({ source, group: grouped, x: e.clientX, y: e.clientY });
  }
  function blocked(from: number, to: number) {
    const stack = [to],
      seen = new Set<number>();
    while (stack.length) {
      const node = stack.pop()!;
      if (node === from) return true;
      if (seen.has(node)) continue;
      seen.add(node);
      for (const a of links(node)) stack.push(a.to);
    }
    return false;
  }
  function output(src: number, to: number) {
    edit((r) => {
      r.sends = r.sends.filter((a) => a.from !== src || (!a.group && (a.to !== to || a.key !== null)));
      if (to !== MAIN) r.sends.push({ from: src, to, key: null, db: 0, group: true });
    });
  }
  function link(to: number, key: number | null, output: boolean) {
    const from = menu()!.source;
    const ids = menu()!.group ? group() : [from];
    edit((r) => {
      for (const src of ids) {
        if (output) {
          r.sends = r.sends.filter((a) => a.from !== src || (!a.group && (a.to !== to || a.key !== null)));
        } else if (r.sends.some((a) => a.from === src && a.to === to && a.key === key)) {
          continue;
        }
        if (to !== MAIN || key !== null) r.sends.push({ from: src, to, key, db: 0, group: output });
      }
    });
    open(undefined);
  }
  function togglePre(send: Link) {
    edit((r) => {
      const current = r.sends.find((s) => !s.group && s.from === send.from && s.to === send.to && s.key === send.key);
      if (current) current.pre = !current.pre;
    });
  }
  const free = () => Array.from({ length: 16 }, (_, i) => BUS + i).find((i) => !data().buses.some((b) => b.id === i));
  function add(text: string, output: boolean) {
    const id = free();
    if (id === undefined) return;
    const ids = menu()!.empty ? [] : menu()!.group ? group() : [menu()!.source];
    edit((r) => {
      let number = 1;
      const prefix = output ? "Bus " : "FX ";
      while (r.buses.some((b) => b.name === prefix + number)) number++;
      r.buses.push({ id, fx: !output, name: text.trim() || prefix + number, db: 0, pan: 0, mute: false });
      for (const from of ids) {
        if (output) r.sends = r.sends.filter((a) => a.from !== from || !a.group);
        r.sends.push({ from, to: id, key: null, db: 0, group: output });
      }
    });
    open(undefined);
  }
  return {
    app,
    data,
    drum,
    changeDrum,
    sources,
    sounds,
    instrument,
    port,
    drumPort,
    parent,
    reorder,
    drag,
    setDrag,
    target,
    setTarget,
    outputs,
    foldable,
    folded,
    fold,
    hidden,
    style,
    drums,
    input,
    setInput,
    blocked,
    output,
    group,
    edit,
    changeBus,
    menu,
    open,
    name,
    list,
    links,
    label,
    pick,
    masterSelected,
    selectMaster: () => single(MAIN),
    show,
    link,
    togglePre,
    add,
    free,
  };
}
export const RoutingContext = createContext<ReturnType<typeof createRouting>>();
export const routing = () => useContext(RoutingContext)!;

export function SendRack(props: { id?: number }) {
  const c = routing();
  const links = () => c.links(props.id ?? MAIN).filter((s) => !s.group);
  return (
    <div class="send-rack">
      <Show when={props.id !== undefined}>
        <div class="rack-header">
          <span class="rack-title">{m.mixSends()}</span>
          <button type="button" class="rack-add" aria-label={m.mixSends()} onClick={(e) => c.show(e, props.id!)}>
            +
          </button>
        </div>
        <For each={links()}>
          {(s) => (
            <div class="send-slot">
              <button
                type="button"
                class="send-tap"
                aria-pressed={!!s.pre}
                title={s.pre ? m.mixPre() : m.mixPost()}
                aria-label={c.label(s) + " · " + m.mixPre()}
                onClick={() => c.togglePre(s)}
              >
                {s.pre ? "PRE" : "POST"}
              </button>
              <button type="button" class="send-row" title={c.label(s)} onClick={(e) => c.show(e, s.from)}>
                <span>
                  {s.key !== null ? "SC " : ""}
                  {s.key === null
                    ? c.name(s.to)
                    : c
                        .list(s.to)
                        .find((i) => i.id === s.key)
                        ?.name.replace(/^Taktloft /, "")}
                </span>
                <b>{s.db <= VOLUME_MIN ? "−∞" : s.db.toFixed(1)}</b>
              </button>
            </div>
          )}
        </For>
      </Show>
    </div>
  );
}

export function OutputMenu(props: { id?: number }) {
  const c = routing();
  const id = () => props.id ?? MAIN;
  const dest = () => c.links(id()).find((a) => a.group)?.to ?? MAIN;
  return (
    <div class="route-output">
      <Show when={props.id !== undefined} fallback={<span>Main</span>}>
        <select
          aria-label={m.mixBusOutput()}
          title={m.mixBusOutput()}
          onChange={(e) => c.output(id(), +e.currentTarget.value)}
        >
          <Show when={c.drumPort(id())}>
            {(p) => (
              <option value={p().track} selected={dest() === p().track}>
                {c.name(p().track)}
              </option>
            )}
          </Show>
          <option value={MAIN} selected={dest() === MAIN}>
            Main
          </option>
          <For each={c.data().buses.filter((b) => !b.port && (!b.fx || dest() === b.id) && !c.blocked(id(), b.id))}>
            {(b) => (
              <option value={b.id} selected={dest() === b.id}>
                {b.name}
              </option>
            )}
          </For>
        </select>
      </Show>
    </div>
  );
}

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
          const strip = panel?.querySelector(master ? ".master-strip" : `.channel-strip[data-track="${info.source}"]`);
          c.open(undefined);
          queueMicrotask(() => strip?.querySelector<HTMLElement>(selector)?.click());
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
        const current = (s: Link, a: Link) => a.from === s.from && a.to === s.to && a.key === s.key;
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
                  when={single() && c.instrument(info.source) && c.outputs(info.source).some((b) => b.port!.pair < 128)}
                >
                  <button
                    onClick={() => {
                      void c.style([info.source], { allOutputs: !stripStyle(c.app, info.source)?.allOutputs });
                      c.open(undefined);
                    }}
                  >
                    {stripStyle(c.app, info.source)?.allOutputs ? m.mixActiveOutputs() : m.mixAllOutputs()}
                  </button>
                </Show>
                <Show when={single() && c.drumPort(info.source)}>
                  {(p) => (
                    <>
                      <button
                        onClick={() => {
                          c.app.set("requestedDrum", {
                            track: p().track,
                            key: p().pair - 128,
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
                          checked={c.drum(p().track, p().pair - 128).mono ?? [163, 164].includes(p().pair)}
                          onChange={(e) =>
                            void c.changeDrum(p().track, p().pair - 128, { mono: e.currentTarget.checked })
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
                      onChange={(e) => c.style(ids(), { color: e.currentTarget.value })}
                    />
                  </label>
                  <button class="route-default" onClick={() => c.style(ids(), { color: undefined })}>
                    {m.mixClearColor()}
                  </button>
                </div>
                <Show when={ids().some((id) => id < MAIN)}>
                  <button
                    aria-pressed={!!stripStyle(c.app, info.source)?.notes}
                    onClick={() =>
                      c.style(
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
                          if (Number.isFinite(db)) c.setInput(info.source, { db: Math.min(18, Math.max(-18, db)) });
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
                                  if (c.input(id).invert !== value) c.setInput(id, { toggle: true });
                                } else if (id < MAIN) c.app.actions.setMix(id, { [field]: value });
                                else c.changeBus(id, { [field]: value });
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
                    <button onClick={(e) => rack(e, ".db-readout")}>{m.mixFader()}</button>
                    <Show when={!master}>
                      <button onClick={(e) => rack(e, ".pan-readout")}>{m.mixPanKnob()}</button>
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
                              c.changeBus(info.source, { name: e.currentTarget.value.trim() });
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
                        Main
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
                          <option value={MAIN}>Main</option>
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
                              onClick={() => c.togglePre(s)}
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
                                const db = e.currentTarget.valueAsNumber;
                                c.edit((r) => {
                                  const item = r.sends.find((a) => current(s, a));
                                  if (item) item.db = db;
                                });
                              }}
                            />
                            <output>{dbText(s.db)}</output>
                            <button
                              aria-label={m.insertRemove()}
                              onClick={() =>
                                c.edit((r) => {
                                  r.sends = r.sends.filter((a) => !current(s, a));
                                })
                              }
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
