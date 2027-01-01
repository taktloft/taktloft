// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The drum grid (issues #311, #317): a drum track's whole song as a timeline, one lane per
// sound, one cell per step, with a ruler of bar and beat numbers on top. It reads the grid from
// the engine and writes one hit at a time through the same API; the score follows through the
// update that comes back. Lanes: the ones saved with the track in the song (reordered by
// dragging their names, or Alt+Up/Down), else the standard kit in the order of a drum set
// (two crashes, ride and its bell, hi-hat, three toms, snare, kick; each in its plain sound); then every sound with a hit
// that isn't among them. A sound the track's kit lacks is added to the kit with its first hit.
//
// Groups (issue #338, variant A of its mock-ups in docs/design/issues/338): every lane belongs
// to the group of its drum or cymbal (the engine says which), shown under the group's header,
// indented. The header's row is a band across the timeline in the group's colour, with the
// group's name in every bar; a collapsed group shows a read-only mark in its band at every
// step where one of its sounds has a hit. Groups stand in the order of their first saved lane,
// else in the order of a drum set; they move by dragging the header (or Alt+Up/Down on it),
// lanes only within their group. Which groups are collapsed is saved with the lanes.
// Wheel: over the bars along the song, over the names through the lanes; Shift inverts it
// (#695). Ctrl: zoom. Alt: velocity.
//
// Triplet beats (issue #338, point 8; the mock-ups' "triplet" pages): a beat (a quarter note)
// is divided in 3 or 6 cells instead of the straight ones, keeping its width, so beats stay
// aligned with the ruler. The engine says what each beat's notes are; a beat switched to a
// triplet that is still empty is kept here, for the session (a dashed bracket). The step size
// 1/12 or 1/24 shows every beat without straight notes as a triplet. Switching a beat moves its
// hits to the nearest new cell (the engine refuses where two would meet). A tile covers a span
// of time: each hit retains its position, even when diamonds overlap. Clearing
// it clears them all.
//
// The grid and the score share the cursor: a line in the grid shows where the score's cursor
// is (and the grid scrolls to it), a click on a cell or the ruler puts the score's cursor on
// the beat there. During playback the grid shows the playhead and keeps it in view.
//
// Only the bars in view (and one either side) are made, so long songs stay light. The cells
// are buttons with one tab stop (the arrows move between them): keyboard focus, screen reader
// names and hover come free. Not visible by default: it comes up when the cursor goes onto a
// drum staff for the first time (main.ts), from the View menu and with Ctrl+Shift+D. Which
// drum track it shows: the only one, or with several the one chosen in the drop-down; the
// drop-down follows the cursor onto another drum track, and choosing moves the cursor (and the
// score) to that track in the current bar.


import "./drumgrid.css";
import { Show } from "solid-js";
import { m } from "../i18n";
import type { PanelDefinition, PanelProps } from "../shell/registry";
import { HEAD, ROW, RULER, STEP_W } from "./model";
import { add, type Ctx } from "./context";
import { Toolbar } from "./toolbar";
import { Heads } from "./heads";
import { Bars } from "./bars";
import { Bands, Overlays } from "./bands";
import { SelectionBar } from "./selectionbar";
import { VelocityLane } from "./velocitylane";
import { createState } from "./state";
import { createTiles } from "./tiles";
import { createCursor } from "./cursor";
import { createLoading } from "./loading";
import { createLanes } from "./lanes";
import { createArrange } from "./arrange";
import { createDrag } from "./drag";
import { createArea } from "./area";
import { createWriting } from "./writing";
import { createSelection } from "./selection";
import { createMoving } from "./moving";
import { createPointer } from "./pointer";
import { createShaping } from "./shaping";
import { createTriplets } from "./triplets";
import { createKeys } from "./keys";
import { createCanvas } from "./canvas";

export { setDrumGridApi } from "./api";

function DrumGridPanel(props: PanelProps) {
  // Each part is made with everything the parts before it made (see context.ts).
  const c0 = createState(props);
  const c1 = add(c0, createTiles);
  const c2 = add(c1, createCursor);
  const c3 = add(c2, createLoading);
  const c4 = add(c3, createLanes);
  const c5 = add(c4, createArrange);
  const c6 = add(c5, createDrag);
  const c7 = add(add(c6, createArea), createWriting);
  const c8 = add(c7, createSelection);
  const c9 = add(c8, createMoving);
  const c10 = add(c9, createPointer);
  const c11 = add(c10, createShaping);
  const c12 = add(c11, createTriplets);
  const c13 = add(c12, createKeys);
  const c14 = add(c13, createCanvas);
  const ctx: Ctx = c14;
  const {
    dom, grid, drumTracks, track, geometry, rowsHeight, onPress, flush, onKeyDown, onContextMenu, color,
  } = ctx;

  return (
    <div class="drumgrid" data-mode={ctx.mode()} data-narrow={ctx.viewWidth() < 1000} ref={(el) => (dom.root = el)} on:keydown={onKeyDown} style={{ "--lane-color": color() }}>
      <Toolbar ctx={ctx} />
      <Show when={drumTracks().length === 0}>
        <p class="drumgrid-empty">{m.drumGridEmpty()}</p>
      </Show>
      <div class="drumgrid-scroll" tabIndex={-1} ref={(el) => (dom.scroller = el)} hidden={!(track() && grid())}>
        <Show when={track() && grid()}>
          {(_) => (
            <div
              class="drumgrid-canvas"
              data-grab={ctx.grab()}
              onPointerDown={onPress}
              onPointerOver={ctx.onOver}
              onPointerLeave={ctx.onOver}
              onFocusOut={flush}
              onContextMenu={onContextMenu}
              role="group"
              aria-label={m.drumGridTitle()}
              style={{
                "--head": `${HEAD}px`,
                "--row": `${ROW}px`,
                "--ruler": `${RULER}px`,
                "--step": `${STEP_W}px`,
                width: `${HEAD + geometry().width + 16}px`,
                height: `${RULER + rowsHeight() + 2}px`,
              }}
            >
              <Heads ctx={ctx} />
              <Bars ctx={ctx} />
              <Bands ctx={ctx} />
              <Overlays ctx={ctx} />
            </div>
          )}
        </Show>
      </div>
      <Show when={ctx.velocityLane() && track() && grid()}>
        <VelocityLane ctx={ctx} />
      </Show>
      <SelectionBar ctx={ctx} />
    </div>
  );
}

export const drumGridPanel: PanelDefinition = {
  id: "drumgrid",
  shortTitle: () => m.panelDrumGridShort(),
  title: () => m.panelDrumGrid(),
  // Tabbed with the mixer along the bottom. Hidden until a drum staff is chosen (or the View
  // menu, or Ctrl+Shift+D, asks for it).
  defaultEdge: "bottom",
  order: 20,
  defaultSize: 300,
  minimumSize: 160,
  defaultVisible: false,
  shortcut: "drumGrid",
  component: DrumGridPanel,
};

