// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Changing the lanes: saving them with the track, adding, removing and moving lanes and groups,
// collapsing.

import { type DrumGroupId, ProblemError } from "../bridge/api";
import { problemText } from "../editor";
import { api } from "./api";
import { type Group, RESET, groupRank } from "./model";
import type { StatePart } from "./state";
import type { LoadingPart } from "./loading";
import type { LanesPart } from "./lanes";
import { asWarning } from "../messagestack";

export function createArrange(ctx: StatePart & LoadingPart & LanesPart) {
  const {
    props, track, reload, groupOf, setPendingCollapsed, collapsedIds, groups, allLanes, cancelLater,
  } = ctx;

  /** Saves the lanes with the track, in the song (one undo step), with the groups collapsed
   * (unchanged if not given); null: back to the standard. */
  async function saveLanes(keys: string[] | null, collapsed?: DrumGroupId[]): Promise<void> {
    const id = track()?.id;
    if (!api || !id) return;
    const drumLanes = keys?.map((k) => (k.startsWith("p") ? { piece: Number(k.slice(1)) } : { midi: Number(k.slice(1)) }));
    if (collapsed) setPendingCollapsed(collapsed);
    pendingSaves++;
    // One save after the other, so quick folds land in the song in their order.
    const run = saving.then(async () => {
      try {
        await api!.set({ track: { track: id, drumLanes: drumLanes ?? null, ...(keys && collapsed ? { drumCollapsed: collapsed } : {}) } });
        cancelLater();
        if (pendingSaves === 1) await reload();
      } catch (error) {
        if (error instanceof ProblemError) props.app.actions.showMessage(problemText(error.problem, error.detail), asWarning);
      } finally {
        if (--pendingSaves === 0) setPendingCollapsed(null);
      }
    });
    saving = run;
    await run;
  }
  let saving: Promise<void> = Promise.resolve();
  let pendingSaves = 0;
  const currentKeys = () => allLanes().map((l) => l.key);
  const keysOf = (list: Group[]) => list.flatMap((g) => g.lanes.map((l) => l.key));
  /** Adds a lane at the end of its group, and shows the group: where a drum set has it, if it
   * isn't shown; unfolded, if it is collapsed. */
  function addLane(key: string): void {
    if (key === RESET) {
      void saveLanes(null);
      return;
    }
    if (!key) return;
    const group = groupOf(key);
    const keys = currentKeys().filter((k) => k !== key);
    const inGroup = keys.map((k, i) => [k, i] as const).filter(([k]) => groupOf(k) === group);
    let at: number;
    if (inGroup.length > 0) at = inGroup[inGroup.length - 1][1] + 1;
    else {
      const later = keys.findIndex((k) => groupRank(groupOf(k)) > groupRank(group));
      at = later < 0 ? keys.length : later;
    }
    keys.splice(at, 0, key);
    void saveLanes(keys, [...collapsedIds()].filter((g) => g !== group));
  }
  function removeLane(key: string): void {
    void saveLanes(currentKeys().filter((k) => k !== key));
  }
  /** Moves lane `key` to position `to` of its group's lanes (in the order before the move). */
  function moveLane(key: string, to: number): void {
    const list = groups().map((g) => ({ ...g, lanes: [...g.lanes] }));
    const group = list.find((g) => g.lanes.some((l) => l.key === key));
    if (!group) return;
    const from = group.lanes.findIndex((l) => l.key === key);
    if (to < 0 || to > group.lanes.length || to === from || to === from + 1) return;
    const [lane] = group.lanes.splice(from, 1);
    group.lanes.splice(to > from ? to - 1 : to, 0, lane);
    void saveLanes(keysOf(list));
  }
  /** Moves group `id` (with its lanes) to position `to` of the groups (in the order before). */
  function moveGroup(id: DrumGroupId, to: number): void {
    const list = [...groups()];
    const from = list.findIndex((g) => g.id === id);
    if (from < 0 || to < 0 || to > list.length || to === from || to === from + 1) return;
    const [group] = list.splice(from, 1);
    list.splice(to > from ? to - 1 : to, 0, group);
    void saveLanes(keysOf(list));
  }
  /** Folds or unfolds groups; saved with the lanes (one undo step). */
  function setCollapsed(ids: DrumGroupId[]): void {
    void saveLanes(currentKeys(), ids);
  }
  function toggleGroup(id: DrumGroupId, collapse = !collapsedIds().has(id)): void {
    if (collapse === collapsedIds().has(id)) return;
    const ids = [...collapsedIds()].filter((g) => g !== id);
    setCollapsed(collapse ? [...ids, id] : ids);
  }

  return { addLane, removeLane, moveLane, moveGroup, setCollapsed, toggleGroup };
}

export type ArrangePart = ReturnType<typeof createArrange>;
