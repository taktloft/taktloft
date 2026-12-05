// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// Dragging lanes and groups by their names, and moving them and the focus between the names with
// the keyboard.

import { createSignal } from "solid-js";
import type { DrumGroupId } from "../bridge/api";
import { GROUP_ROW, type Group, LANE_DROP_W, type Lane, ROW, RULER } from "./model";
import type { StatePart } from "./state";
import type { LanesPart } from "./lanes";
import type { ArrangePart } from "./arrange";

export function createDrag(ctx: StatePart & LanesPart & ArrangePart) {
  const { dom, viewWidth, groups, laneTops, rowsHeight, moveLane, moveGroup, toggleGroup } = ctx;

  /** While a group or lane is dragged: what, where it would go (an index between the groups, or
   * between its group's lanes), and the lane row a lane is over outside its group (it can't go
   * there: a note says so). */
  const [drag, setDrag] = createSignal<{ key: string; group: DrumGroupId; lane: boolean; to: number | null; blocked: number | null } | null>(null);
  /** Set when a drag ended: the click that follows doesn't fold the header. */
  let draggedHeader = false;
  /** The y (px from the canvas's top) of a point on screen. */
  function canvasY(clientY: number): number {
    const canvas = dom.root.querySelector<HTMLElement>(".drumgrid-canvas");
    if (!canvas) return 0;
    const box = canvas.getBoundingClientRect();
    const zoom = box.height / canvas.offsetHeight || 1;
    return (clientY - box.top) / zoom;
  }
  function dropGroup(y: number): number {
    const list = groups();
    const found = list.findIndex((g) => y - RULER < g.top + g.height / 2);
    return found < 0 ? list.length : found;
  }
  function startDrag(event: PointerEvent, key: string, group: DrumGroupId, lane: boolean): void {
    if (event.button !== 0) return;
    const startY = event.clientY;
    let moved = false;
    const move = (e: PointerEvent) => {
      if (!moved && Math.abs(e.clientY - startY) < 4) return;
      moved = true;
      const y = canvasY(e.clientY);
      if (!lane) {
        setDrag({ key, group, lane, to: dropGroup(y), blocked: null });
        return;
      }
      const g = groups().find((x) => x.id === group)!;
      const first = RULER + g.top + GROUP_ROW;
      const end = first + g.lanes.length * ROW;
      if (y >= first - ROW / 2 && y <= end + ROW / 2) {
        setDrag({ key, group, lane, to: Math.max(0, Math.min(g.lanes.length, Math.round((y - first) / ROW))), blocked: null });
      } else {
        // Over another group: the row under the pointer says it can't go there.
        const rows = laneTops();
        let row = rows.findIndex((top) => y - RULER >= top && y - RULER < top + ROW);
        if (row < 0) row = rows.findIndex((top) => top > y - RULER);
        setDrag({ key, group, lane, to: null, blocked: row < 0 ? null : row });
      }
    };
    const end = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", end);
      window.removeEventListener("pointercancel", end);
      const d = drag();
      setDrag(null);
      if (moved) {
        draggedHeader = true;
        setTimeout(() => (draggedHeader = false), 0);
      }
      if (moved && d && d.to !== null) {
        if (d.lane) moveLane(d.key, d.to);
        else moveGroup(d.group, d.to);
      }
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", end);
    window.addEventListener("pointercancel", end);
  }
  /** Where the line that shows a drop goes: its top (px from the canvas) and width. */
  const dropLine = () => {
    const d = drag();
    if (!d || d.to === null) return null;
    if (!d.lane) {
      const list = groups();
      const top = d.to < list.length ? list[d.to].top : rowsHeight();
      return { top: RULER + top, width: viewWidth(), lane: false };
    }
    const g = groups().find((x) => x.id === d.group);
    if (!g) return null;
    return { top: RULER + g.top + GROUP_ROW + d.to * ROW, width: LANE_DROP_W, lane: true };
  };

  /** Moves the focus in the name column: to the header of a group or the name of a lane. */
  function focusName(selector: string): void {
    // At once if it is there, else once the grid has the new order.
    const find = () => dom.root.querySelector<HTMLElement>(selector);
    const now = find();
    if (now) now.focus();
    const later = () => {
      const el = find();
      if (el && el !== dom.root.ownerDocument.activeElement) el.focus();
    };
    setTimeout(later, 150);
    setTimeout(later, 400);
  }
  /** The headers and lane names of the name column, top to bottom. */
  const nameStops = () => [...dom.root.querySelectorAll<HTMLElement>(".drumgrid-group-toggle, .drumgrid-lane-name")];
  /** Up and Down in the name column: the previous or next header or lane name. */
  function stepName(from: HTMLElement, by: number): void {
    const stops = nameStops();
    stops[stops.indexOf(from) + by]?.focus();
  }
  function onGroupKey(event: KeyboardEvent, g: Group): void {
    const selector = `.drumgrid-group[data-group="${g.id}"] .drumgrid-group-toggle`;
    if (event.altKey && (event.key === "ArrowUp" || event.key === "ArrowDown")) {
      const index = groups().findIndex((x) => x.id === g.id);
      const up = event.key === "ArrowUp";
      if (!(up && index === 0) && !(!up && index === groups().length - 1)) {
        moveGroup(g.id, up ? index - 1 : index + 2);
        focusName(selector);
      }
    } else if (event.altKey || event.ctrlKey || event.metaKey) return;
    // Enter here, not as the button's click (Space plays and stops everywhere, #112).
    else if (event.key === "Enter") toggleGroup(g.id);
    else if (event.key === "ArrowLeft") {
      if (!g.collapsed) toggleGroup(g.id, true);
    } else if (event.key === "ArrowRight") {
      if (g.collapsed) toggleGroup(g.id, false);
      else dom.root.querySelector<HTMLElement>(`.drumgrid-head[data-lane="${g.lanes[0]?.key}"] .drumgrid-lane-name`)?.focus();
    } else if (event.key === "ArrowUp" || event.key === "ArrowDown") stepName(event.currentTarget as HTMLElement, event.key === "ArrowUp" ? -1 : 1);
    else return;
    event.preventDefault();
    event.stopPropagation();
  }
  function onLaneNameKey(event: KeyboardEvent, lane: Lane): void {
    const g = groups().find((x) => x.id === lane.group);
    if (!g) return;
    const row = g.lanes.findIndex((l) => l.key === lane.key);
    if (event.altKey && (event.key === "ArrowUp" || event.key === "ArrowDown")) {
      // Within its group: Alt+Up/Down stops at the group's edge.
      const up = event.key === "ArrowUp";
      if (!(up && row === 0) && !(!up && row === g.lanes.length - 1)) {
        moveLane(lane.key, up ? row - 1 : row + 2);
        focusName(`.drumgrid-head[data-lane="${lane.key}"] .drumgrid-lane-name`);
      }
    } else if (event.altKey || event.ctrlKey || event.metaKey) return;
    else if (event.key === "ArrowLeft") dom.root.querySelector<HTMLElement>(`.drumgrid-group[data-group="${g.id}"] .drumgrid-group-toggle`)?.focus();
    else if (event.key === "ArrowUp" || event.key === "ArrowDown") stepName(event.currentTarget as HTMLElement, event.key === "ArrowUp" ? -1 : 1);
    else return;
    event.preventDefault();
    event.stopPropagation();
  }

  /** Whether a drag of a group header just ended (the click that follows doesn't fold the group). */
  const headerDragged = () => draggedHeader;

  return { drag, startDrag, dropLine, onGroupKey, onLaneNameKey, headerDragged };
}

export type DragPart = ReturnType<typeof createDrag>;
