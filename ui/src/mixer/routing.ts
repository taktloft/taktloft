// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

import { controllerFor } from "../widgets/sound";
import { createContext, createEffect, createMemo, createSignal, on, useContext } from "solid-js";
import type { AppStore } from "../app/store";
import { stripStyle, type StripStyle } from "../channelcolors";
import { editorApi } from "../editor-api";
import { m } from "../i18n";
import { BUS, type Bus, DRUM_PAIR, type DrumFader, type Link, MAIN, type Routes } from "./routes";

export function createRouting(app: AppStore) {
  const data = createMemo<Routes>(() => JSON.parse(app.inserts.state().routing || '{"buses":[],"sends":[]}'));
  const [picked, select] = createSignal<number[]>();
  const [menu, open] = createSignal<{ source: number; group: boolean; empty?: boolean; x: number; y: number }>();
  let anchor: number | undefined;
  /** Queues a change; what fails shows in the panel's problem bar. */
  const edit = (update: (r: Routes) => void): void => void app.inserts.editRouting(update);
  function drum(track: number, key: number) {
    return (
      data().drums?.find((d) => d.track === track && d.key === key) ?? { track, key, db: 0, mute: false, solo: false }
    );
  }
  function changeDrum(track: number, key: number, patch: Partial<DrumFader>) {
    edit((r) => {
      const drums = (r.drums ??= []);
      const at = drums.findIndex((d) => d.track === track && d.key === key);
      const old = at < 0 ? undefined : drums.splice(at, 1)[0];
      const d = { ...(old ?? { track, key, db: 0, mute: false, solo: false }), ...patch };
      if (d.db || d.mute || d.solo || d.color || d.mono != null) drums.push(d);
    });
  }
  function changeBus(id: number, patch: Partial<Bus>): Promise<void> {
    return app.inserts.editRouting<Routes>((r) => {
      const b = r.buses.find((b) => b.id === id);
      if (b) Object.assign(b, patch);
    });
  }
  /** The bus's fader or pan moves: heard at once, one undo step when it rests. */
  const moveBus = (id: number, field: "db" | "pan", value: number): Promise<void> =>
    app.inserts.moveRouting<Routes>(`bus/${id}/${field}`, (r) => {
      const b = r.buses.find((b) => b.id === id);
      if (b) b[field] = value;
    });
  const input = (id: number | null) =>
    data().inputs?.find((v) => v.id === (id ?? MAIN)) ?? { id: id ?? MAIN, db: 0, invert: false };
  function changeInput(r: Routes, id: number, change: { db?: number; invert?: boolean }): void {
    const next = { id, db: 0, invert: false, ...r.inputs?.find((v) => v.id === id), ...change };
    r.inputs = (r.inputs ?? []).filter((v) => v.id !== id);
    if (next.db !== 0 || next.invert) r.inputs.push(next);
  }
  /** The trim of a channel's input moves (null: the master's). */
  const trim = (channel: number | null, db: number): Promise<void> =>
    app.inserts.moveRouting<Routes>(`input/${channel ?? MAIN}/db`, (r) => changeInput(r, channel ?? MAIN, { db }));
  /** Inverts the polarity of the channels' inputs, or sets it right again: one change. */
  const invert = (ids: number[], on: boolean): Promise<void> =>
    app.inserts.editRouting<Routes>((r) => ids.forEach((id) => changeInput(r, id, { invert: on })));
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
  const separate = (id: number) => !!instrument(id) && !!stripStyle(app, id)?.allOutputs;
  const foldable = (id: number) => drums(id) || separate(id) || data().buses.some((b) => b.id === id && !b.port && !b.fx);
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
    edit((r) => {
      const styles = (r.styles ??= []);
      for (const id of ids) {
        const s = styles.find((v) => v.id === id);
        if (s) Object.assign(s, patch);
        else styles.push({ id, ...patch });
      }
    });
  }
  const fold = (id: number) => void style([id], { collapsed: !folded(id) });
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
  /** The kit on `track` has strips for its drums already. */
  const hasDrums = (track: number) =>
    data().buses.some((b) => b.port?.track === track && b.port.pair >= DRUM_PAIR);
  const drumPort = (id: number) => {
    const p = port(id);
    return p && p.pair >= DRUM_PAIR ? p : undefined;
  };
  const instrument = (id: number) => sounds.state().tracks[id]?.plugin;
  /** The drums of each kit, in the drum grid's order: `drums.tsx` reads them from the same rows
   * (`drumRows`), so the drum bus always shows the grid's lanes (#695). */
  const [drumLanes, setDrumLanes] = createSignal<Record<number, number[]>>({});
  const laneRank = (b: Bus) => (b.port ? (drumLanes()[b.port.track]?.indexOf(b.port.pair) ?? 0) : -1);
  const visible = (b: Bus) => {
    const p = b.port;
    if (!p) return true;
    if (p.pair >= DRUM_PAIR) return !instrument(p.track) && !folded(p.track) && laneRank(b) >= 0;
    // Only separate outputs that are switched on sound (`Console::unused_output` in the player).
    return !!instrument(p.track) && !!stripStyle(app, p.track)?.allOutputs;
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
      const lanes = new Map(data().buses.flatMap((b) => ((b.port?.pair ?? 0) >= DRUM_PAIR ? [[b.id, laneRank(b)]] : [])));
      const order = (id: number) => lanes.get(id) ?? stripStyle(app, id)?.rank ?? all.indexOf(id);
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
    edit((r) => {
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
  /** The channel the column shows: the last one picked, else the score's track. */
  const focus = () => (masterSelected() ? MAIN : (group().at(-1) ?? 0));
  /** Makes `id`'s blocks reachable when its strip is compact (the panel opens the column). */
  let revealer: ((id: number) => void) | undefined;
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
  function changeSend(send: Link, change: (sends: Link[], at: number) => void) {
    edit((r) => {
      const at = r.sends.findIndex((s) => !s.group && s.from === send.from && s.to === send.to && s.key === send.key);
      if (at >= 0) change(r.sends, at);
    });
  }
  const setSend = (send: Link, patch: { db?: number; pre?: boolean }) =>
    changeSend(send, (sends, at) => sends[at] && Object.assign(sends[at], patch));
  const removeSend = (send: Link) => changeSend(send, (sends, at) => void sends.splice(at, 1));
  /** A place for a new bus: after the others, as the song keeps them in this order. */
  const free = () => {
    const used = data().buses.map((b) => b.id);
    const places = Array.from({ length: 16 }, (_, i) => BUS + i).filter((id) => !used.includes(id));
    const last = Math.max(BUS - 1, ...used.filter((id) => id < BUS + 16));
    return places.find((id) => id > last) ?? places[0];
  };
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
    setDrumLanes,
    hasDrums,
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
    trim,
    invert,
    blocked,
    output,
    group,
    edit,
    changeBus,
    moveBus,
    menu,
    open,
    name,
    list,
    links,
    label,
    pick,
    masterSelected,
    focus,
    reveal: (id: number) => {
      if (id === MAIN) single(MAIN);
      else if (!group().includes(id)) single(id);
      revealer?.(id);
    },
    onReveal: (show: (id: number) => void) => (revealer = show),
    selectMaster: () => single(MAIN),
    show,
    link,
    setSend,
    removeSend,
    add,
    free,
  };
}
export const RoutingContext = createContext<ReturnType<typeof createRouting>>();
export const routing = () => useContext(RoutingContext)!;
