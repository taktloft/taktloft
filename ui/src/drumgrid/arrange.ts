// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Changing the lanes: saving them with the track, adding, removing and moving lanes and groups,
// collapsing. As with the hits, a change is a plan, worked out from the lanes the song has when it
// is written, not from those shown (#904).

import { type DrumGrid, type DrumGroupId, ProblemError } from "../bridge/api";
import { problemText } from "../editor";
import { changeSong } from "../editor-api";
import { api } from "./api";
import { type Group, RESET, groupRank } from "./model";
import type { StatePart } from "./state";
import type { LoadingPart } from "./loading";
import type { LanesPart } from "./lanes";
import { asWarning } from "../messagestack";

/** The lanes a change leaves (null: the standard ones) and the groups collapsed then. */
interface Setup {
  keys: string[] | null;
  collapsed: DrumGroupId[];
}
/** Works a change out from the grid as it is when it is asked, with these groups collapsed; null:
 * not possible there. */
type SetupPlan = (collapsed: DrumGroupId[]) => Setup | null;

export function createArrange(ctx: StatePart & LoadingPart & LanesPart) {
  const {
    props, grid, track, reload, read, workedOut, groupOf, midiOf, setPendingCollapsed, collapsedIds, groups, allLanes, cancelLater,
  } = ctx;

  const currentKeys = () => allLanes().map((l) => l.key);
  const keysOf = (list: Group[]) => list.flatMap((g) => g.lanes.map((l) => l.key));
  /** A lane's sound, to find its lane again: an undo can change the kit's piece numbers. */
  const soundOf = (key: string) => ({ midi: midiOf(key), name: key.startsWith("p") ? grid()?.pieces[Number(key.slice(1))]?.name : undefined });
  type Sound = ReturnType<typeof soundOf>;
  function keyOf({ midi, name }: Sound): string {
    const pieces = (grid()?.pieces ?? []).filter((p) => p.midi === midi);
    const piece = pieces.find((p) => p.name === name) ?? pieces[0];
    return piece ? `p${piece.index}` : `m${midi}`;
  }

  /** What `plan` writes to the song as `now` is; null if that changes nothing. */
  function setupIn(now: DrumGrid, plan: SetupPlan): Setup | null {
    return workedOut(now, () => {
      const setup = plan([...now.collapsed]);
      const same = (a: readonly string[], b: readonly string[]) => a.length === b.length && a.every((x, k) => x === b[k]);
      if (!setup || (same(setup.collapsed, now.collapsed) && (setup.keys ? same(setup.keys, currentKeys()) : now.lanes === null))) return null;
      return setup;
    });
  }
  let pendingSaves = 0;
  let newest = 0;
  /** Saves the lanes with the track, in the song (one undo step), with the groups collapsed. A
   * fold shows at once. */
  async function save(plan: SetupPlan): Promise<void> {
    const id = track()?.id;
    if (!api || !id) return;
    const mine = ++newest;
    // Not over what a later change shows by now.
    const show = (setup: Setup | null) => {
      if (setup && mine === newest) setPendingCollapsed(setup.collapsed);
    };
    show(plan([...collapsedIds()]));
    pendingSaves++;
    try {
      await changeSong(api, () => read(id), (now) => {
        const setup = setupIn(now, plan);
        show(setup);
        if (!setup) return null;
        const drumLanes = setup.keys?.map((k) => (k.startsWith("p") ? { piece: Number(k.slice(1)) } : { midi: Number(k.slice(1)) })) ?? null;
        return { set: { track: { track: id, drumLanes, ...(drumLanes ? { drumCollapsed: setup.collapsed } : {}) } }, revision: now.revision };
      });
      cancelLater();
      if (pendingSaves === 1) await reload();
    } catch (error) {
      if (error instanceof ProblemError) props.app.actions.showMessage(problemText(error.problem, error.detail), asWarning);
    } finally {
      if (--pendingSaves === 0) setPendingCollapsed(null);
    }
  }

  /** Adds a lane at the end of its group, and shows the group: where a drum set has it, if it
   * isn't shown; unfolded, if it is collapsed. */
  function addLane(picked: string): void {
    if (picked === RESET) {
      void save((collapsed) => ({ keys: null, collapsed }));
      return;
    }
    if (!picked) return;
    const sound = soundOf(picked);
    void save((collapsed) => {
      const key = keyOf(sound);
      const group = groupOf(key);
      const keys = currentKeys().filter((k) => k !== key);
      const last = keys.map(groupOf).lastIndexOf(group);
      let at = last + 1;
      if (last < 0) {
        const later = keys.findIndex((k) => groupRank(groupOf(k)) > groupRank(group));
        at = later < 0 ? keys.length : later;
      }
      keys.splice(at, 0, key);
      return { keys, collapsed: collapsed.filter((g) => g !== group) };
    });
  }
  function removeLane(key: string): void {
    const sound = soundOf(key);
    void save((collapsed) => {
      // One that has hits in the song stays.
      const gone = allLanes().find((l) => l.key === keyOf(sound));
      return gone?.removable ? { keys: currentKeys().filter((k) => k !== gone.key), collapsed } : null;
    });
  }
  /** `list` with the item at `from` moved in front of the one at `to`; null: it is there. */
  function moved<T>(list: readonly T[], from: number, to: number): T[] | null {
    if (from < 0 || to < 0 || to > list.length || to === from || to === from + 1) return null;
    const out = [...list];
    out.splice(to > from ? to - 1 : to, 0, ...out.splice(from, 1));
    return out;
  }
  /** Moves lane `key` within its group: in front of the lane shown at `to` (the end: after the
   * last), or by one, up (-1) or down (1). */
  function moveLane(key: string, where: { to: number } | { by: -1 | 1 }): void {
    const sound = soundOf(key);
    const lanesNow = () => groups().find((g) => g.lanes.some((l) => l.key === keyOf(sound)))?.lanes ?? [];
    const from = lanesNow().findIndex((l) => l.key === key);
    // Dropped where it was.
    if ("to" in where && !moved(lanesNow(), from, where.to)) return;
    const next = "to" in where ? lanesNow()[where.to] : undefined;
    const before = next && soundOf(next.key);
    void save((collapsed) => {
      const list = lanesNow();
      const at = list.findIndex((l) => l.key === keyOf(sound));
      const found = before ? list.findIndex((l) => l.key === keyOf(before)) : -1;
      const lanes = moved(list, at, "by" in where ? (where.by < 0 ? at - 1 : at + 2) : found < 0 ? list.length : found);
      return lanes && { keys: keysOf(groups().map((g) => (g.lanes === list ? { ...g, lanes } : g))), collapsed };
    });
  }
  /** Moves group `id` (with its lanes) in front of the group shown at `to`, or by one. */
  function moveGroup(id: DrumGroupId, where: { to: number } | { by: -1 | 1 }): void {
    const indexOf = (group: DrumGroupId | undefined) => groups().findIndex((g) => g.id === group);
    if ("to" in where && !moved(groups(), indexOf(id), where.to)) return;
    const before = "to" in where ? groups()[where.to]?.id : undefined;
    void save((collapsed) => {
      const at = indexOf(id);
      const found = indexOf(before);
      const list = moved(groups(), at, "by" in where ? (where.by < 0 ? at - 1 : at + 2) : found < 0 ? groups().length : found);
      return list && { keys: keysOf(list), collapsed };
    });
  }
  /** Folds or unfolds every group; saved with the lanes (one undo step). */
  function collapseAll(collapse: boolean): void {
    void save(() => ({ keys: currentKeys(), collapsed: collapse ? groups().map((g) => g.id) : [] }));
  }
  /** Folds or unfolds a group: without `collapse` the other way than it is. */
  function toggleGroup(id: DrumGroupId, collapse?: boolean): void {
    void save((collapsed) => {
      if (collapse === collapsed.includes(id)) return null;
      const ids = collapsed.filter((g) => g !== id);
      return { keys: currentKeys(), collapsed: ids.length < collapsed.length ? ids : [...ids, id] };
    });
  }

  return { addLane, removeLane, moveLane, moveGroup, collapseAll, toggleGroup };
}

export type ArrangePart = ReturnType<typeof createArrange>;
