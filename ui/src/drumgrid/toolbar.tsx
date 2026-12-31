// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The toolbar: track choice, step size, Add lane, collapse and expand all, the triplet button
// and the notes.

import { For, Show } from "solid-js";
import { m } from "../i18n";
import { Icon } from "../icon";
import type { Ctx } from "./context";
import { DrumInstrument } from "./instrument";
import { LanePicker } from "./lanepicker";
import { Modes } from "./modes";
import { STEPS, straightOf } from "./model";
import { TripletMenu } from "./tripletmenu";

export function Toolbar(args: { ctx: Ctx }) {
  const {
    dom,
    setStepId,
    grid,
    picking,
    setPicking,
    drumTracks,
    shown,
    choose,
    step,
    layouts,
    groups,
    offers,
    addLane,
    setCollapsed,
    tabStop,
    focusCell,
    targetDivision,
    tripletPressed,
    sessionOnly,
    switchBeats,
    menuAt,
    setMenuAt,
  } = args.ctx;
  return (
    <div class="drumgrid-toolbar">
      <Show when={drumTracks().length > 1}>
        <select
          class="drumgrid-track"
          aria-label={m.drumGridTrack()}
          value={String(shown())}
          onChange={(event) => choose(Number(event.currentTarget.value))}
        >
          <For each={drumTracks()}>{(t) => <option value={String(t.index)}>{t.name}</option>}</For>
        </select>
      </Show>
      <Show when={drumTracks().length === 1}>
        <span class="drumgrid-track-name">
          <Icon name="drum" />
          {drumTracks()[0].name}
        </span>
      </Show>
      <DrumInstrument ctx={args.ctx} />
      <Modes ctx={args.ctx} />
      <button
        type="button"
        class="grid-control"
        title={m.gridSnapHint()}
        aria-pressed={args.ctx.snap()}
        onClick={() => args.ctx.setSnap((v) => !v)}
      >
        Snap
      </button>
      <label class="drumgrid-field">
        {m.gridResolution()}
        <select value={args.ctx.resolution()} onChange={(event) => setStepId(event.currentTarget.value)}>
          <option value="auto" selected={args.ctx.resolution() === "auto"}>
            Auto (1/{args.ctx.automatic()})
          </option>
          <optgroup label={m.gridStraight()}>
            <For each={STEPS.slice(0, 7)}>{(s) => <option value={s.id}>{s.label()}</option>}</For>
          </optgroup>
          <optgroup label={m.gridTriplets()}>
            <For each={STEPS.slice(7)}>{(s) => <option value={s.id}>{s.label()}</option>}</For>
          </optgroup>
        </select>
      </label>
      <button type="button" class="grid-control grid-zoom" title={m.gridZoomHint()} onClick={() => args.ctx.setZoom(1)}>
        {Math.round(args.ctx.zoom() * 100)}%
      </button>
      <Show when={grid() && (offers().kit.length > 0 || offers().more.length > 0 || grid()!.lanes)}>
        <button
          type="button"
          ref={(el) => (dom.addButton = el)}
          class="drumgrid-add"
          title={m.drumGridAddLaneTooltip()}
          aria-haspopup="dialog"
          aria-expanded={picking()}
          onClick={() => setPicking(!picking())}
        >
          <Icon name="plus" />
          {m.drumGridAddLane()}
        </button>
        <Show when={picking()}>
          <LanePicker
            anchor={dom.addButton}
            kit={offers().kit}
            more={offers().more}
            order={groups().map((g) => g.id)}
            canReset={!!grid()?.lanes}
            onPick={addLane}
            onClose={() => {
              setPicking(false);
              dom.addButton.focus();
            }}
          />
        </Show>
      </Show>
      <Show when={groups().length > 0}>
        <button
          type="button"
          class="drumgrid-tool"
          title={m.drumGridCollapseAll()}
          aria-label={m.drumGridCollapseAll()}
          disabled={groups().every((g) => g.collapsed)}
          onClick={() => setCollapsed(groups().map((g) => g.id))}
        >
          <Icon name="chevrons-down-up" />
        </button>
        <button
          type="button"
          class="drumgrid-tool"
          title={m.drumGridExpandAll()}
          aria-label={m.drumGridExpandAll()}
          disabled={groups().every((g) => !g.collapsed)}
          onClick={() => setCollapsed([])}
        >
          <Icon name="chevrons-up-down" />
        </button>
      </Show>
      <Show when={layouts().some((l) => l.beats.length > 0)}>
        <button
          type="button"
          ref={(el) => (dom.tripletButton = el)}
          class="drumgrid-triplet"
          title={m.drumGridTripletTooltip()}
          aria-pressed={tripletPressed()}
          aria-haspopup="menu"
          aria-expanded={menuAt() !== null}
          onClick={() => {
            if (menuAt()) {
              setMenuAt(null);
              return;
            }
            const rect = dom.tripletButton!.getBoundingClientRect();
            setMenuAt({ x: rect.left, y: rect.bottom + 2 });
          }}
        >
          <span class="drumgrid-tri-badge" aria-hidden="true">
            3
          </span>
          {m.drumGridTriplet()}
          <kbd>T</kbd>
        </button>
      </Show>
      <Show when={grid()}>
        <button
          type="button"
          class="grid-control"
          data-velocity-lane
          title={m.drumGridVelocityLaneTooltip()}
          aria-pressed={args.ctx.velocityLane()}
          onClick={() => args.ctx.toggleVelocityLane()}
        >
          {m.drumGridVelocityLane()}
        </button>
      </Show>
      <Show when={menuAt()}>
        {(at) => (
          <TripletMenu
            doc={dom.root.ownerDocument}
            at={at()}
            anchor={dom.tripletButton}
            current={targetDivision()}
            straight={straightOf(step()[1])}
            onPick={(division) => {
              setMenuAt(null);
              const t = tabStop();
              if (t) focusCell(t.lane, t.bar, t.step);
              void switchBeats(division);
            }}
            onClose={() => {
              setMenuAt(null);
              const t = tabStop();
              if (t) focusCell(t.lane, t.bar, t.step);
            }}
          />
        )}
      </Show>
      <span class="drumgrid-hint" title={sessionOnly() ? m.drumGridSessionTriplet() : m.drumGridVelocity()}>
        {sessionOnly() ? m.drumGridSessionTriplet() : "ⓘ"}
      </span>
      <Show when={(grid()?.offGrid ?? 0) > 0}>
        <span class="drumgrid-warning">{m.drumGridOffGrid({ n: grid()!.offGrid })}</span>
      </Show>
    </div>
  );
}
