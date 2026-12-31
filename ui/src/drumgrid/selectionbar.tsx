// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The bar of the selection (issue #888): the level of its hits, fill, shape and repeat. Compact
// (menus for fill and shape) in a narrow or low panel.

import { For, type JSX, Show } from "solid-js";
import { DYNAMIC_NAMES } from "../bridge/api";
import { m } from "../i18n";
import { Icon } from "../icon";
import type { Ctx } from "./context";
import { HEAD } from "./model";
import { PopMenu } from "./popmenu";
import type { Shape } from "./shapes";

const FILLS: Array<{ every: number; label: () => string; short: () => string }> = [
  { every: 1, label: () => m.drumGridFillAll(), short: () => m.drumGridFillAllShort() },
  { every: 2, label: () => m.drumGridFillEverySecond(), short: () => m.drumGridFillSecond() },
  { every: 3, label: () => m.drumGridFillEveryThird(), short: () => m.drumGridFillThird() },
  { every: 4, label: () => m.drumGridFillEveryFourth(), short: () => m.drumGridFillFourth() },
];
const SHAPES: Array<{ id: Shape; label: () => string; sign: () => JSX.Element }> = [
  { id: "up", label: () => m.drumGridRampUp(), sign: () => <span class="drumgrid-ramp" /> },
  { id: "down", label: () => m.drumGridRampDown(), sign: () => <span class="drumgrid-ramp down" /> },
  { id: "beats", label: () => m.drumGridAccentBeats(), sign: () => m.drumGridAccentBeatsShort() },
  { id: "vary", label: () => m.drumGridVary(), sign: () => m.drumGridVaryShort() },
];

export function SelectionBar(args: { ctx: Ctx }) {
  const {
    dom, place, dragging, viewHeight, selectionBox, scrollX, setSelection, selectedHits, commonLevel, chooseLevel, louderSelected,
    fillSelected, shape, repeatOnce, barMenu, setBarMenu, focusBack,
  } = args.ctx;
  let bar!: HTMLDivElement;
  const kind = () => place()?.kind;
  const compact = () => kind() !== "float" && (kind() === "top" || args.ctx.viewWidth() < 1000);
  const none = () => selectedHits().length === 0;
  const fill = (every: number) => fillSelected({ shiftKey: false, altKey: false }, every);
  /** Over the grid: under the selection's left edge, as far left as it needs to be in view. */
  const style = () => {
    const p = place();
    if (p?.kind !== "float") return {};
    // Read again when the view changes: a toolbar that wraps moves the grid.
    void viewHeight();
    return { top: `${dom.scroller.offsetTop + p.top}px`, "--left": `${Math.max(HEAD + 4, (selectionBox()?.left ?? 0) - scrollX())}px` };
  };
  const opener = (which: "fill" | "shape") => bar.querySelector(`[data-menu="${which}"]`) ?? bar;
  const button = (which: "fill" | "shape", label: string) => (
    <button
      type="button" class="grid-control" data-menu={which} aria-haspopup="menu" aria-expanded={barMenu() === which}
      disabled={which === "shape" && none()} onClick={() => setBarMenu(barMenu() === which ? null : which)}
    >
      {label} ▾
    </button>
  );
  const levels = () => (
    <div class="drumgrid-segments drumgrid-levels" role="group" aria-label={m.drumGridSelectionLevel()}>
      <For each={DYNAMIC_NAMES}>
        {(d, k) => (
          <button type="button" data-level={d} aria-pressed={commonLevel() === d} title={`${m.drumGridLevelHint({ level: d })} (${k() + 1})`} onClick={() => chooseLevel(d)}>
            {d}
          </button>
        )}
      </For>
    </div>
  );
  const menuAt = (which: "fill" | "shape") => {
    const rect = opener(which).getBoundingClientRect();
    return { x: rect.left, y: rect.bottom + 2 };
  };
  return (
    <Show when={kind()}>
      <div
        ref={bar}
        class="drumgrid-selection-bar"
        role="toolbar"
        aria-label={m.drumGridSelection()}
        data-place={kind()}
        hidden={kind() === "float" && dragging()}
        style={style()}
        // The focus stays on the tile, so the keys go on from there.
        onMouseDown={(event) => {
          event.preventDefault();
          if (!dom.root.contains(dom.root.ownerDocument.activeElement)) focusBack();
        }}
      >
        <div class="drumgrid-selection-tools">
          <Show
            when={compact()}
            fallback={
              <>
                {levels()}
                <span class="drumgrid-bar-group" role="group" aria-label={m.drumGridFill()} data-menu="fill">
                  {m.drumGridFill()}
                  <For each={FILLS}>
                    {(f) => (
                      <button type="button" class="grid-control" data-fill={f.every} title={`${f.label()} (${f.every === 1 ? "Enter" : `F ${f.every}`})`} aria-label={f.label()} onClick={() => fill(f.every)}>
                        {f.short()}
                      </button>
                    )}
                  </For>
                </span>
                <span class="drumgrid-bar-group" role="group" aria-label={m.drumGridShape()} data-menu="shape">
                  {m.drumGridShape()}
                  <For each={SHAPES}>
                    {(s, k) => (
                      <button type="button" class="grid-control" data-shape={s.id} title={`${s.label()} (D ${k() + 1})`} aria-label={s.label()} disabled={none()} onClick={() => shape(s.id)}>
                        {s.sign()}
                      </button>
                    )}
                  </For>
                </span>
              </>
            }
          >
            <div class="drumgrid-segments drumgrid-louder">
              <button type="button" aria-label={m.drumGridSofter()} title={`${m.drumGridSofter()} (Page down)`} disabled={none()} onClick={() => louderSelected(-1)}>−</button>
              <span aria-label={m.drumGridSelectionLevel()}>{none() ? "–" : (commonLevel() ?? m.drumGridMixed())}</span>
              <button type="button" aria-label={m.drumGridLouder()} title={`${m.drumGridLouder()} (Page up)`} disabled={none()} onClick={() => louderSelected(1)}>+</button>
            </div>
            {button("fill", m.drumGridFill())}
            {button("shape", m.drumGridShape())}
          </Show>
          <button type="button" class="grid-control" data-repeat title={`${m.drumGridRepeatHint()} (Ctrl+D)`} disabled={none()} onClick={() => repeatOnce()}>
            {m.drumGridRepeat()}
          </button>
          <Show when={kind() === "top"}>
            <button
              type="button" class="drumgrid-tool" aria-label={m.drumGridEndSelection()} title={`${m.drumGridEndSelection()} (Esc)`}
              onClick={() => {
                setSelection(null);
                focusBack();
              }}
            >
              <Icon name="x" />
            </button>
          </Show>
        </div>
      </div>
      <Show when={barMenu()} keyed>
        {(which) => (
          <PopMenu
            doc={dom.root.ownerDocument}
            label={which === "fill" ? m.drumGridFill() : m.drumGridShape()}
            at={menuAt(which)}
            anchor={compact() ? opener(which) : undefined}
            items={
              which === "fill"
                ? FILLS.map((f) => ({ id: String(f.every), label: f.label(), key: String(f.every) }))
                : SHAPES.map((s, k) => ({ id: s.id, label: s.label(), key: String(k + 1) }))
            }
            onPick={(id) => {
              setBarMenu(null);
              focusBack();
              if (which === "fill") fill(Number(id));
              else shape(id as Shape);
            }}
            onClose={(outside) => {
              setBarMenu(null);
              if (!outside) focusBack();
            }}
          />
        )}
      </Show>
    </Show>
  );
}
