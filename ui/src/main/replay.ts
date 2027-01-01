// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// Undo and redo go to what they changed (#863). A change in the score: the cursor and the
// selection are there already (the engine sends them), and the view scrolls to them. A setting:
// the panel it was changed in comes up with the control in focus. For that this notes, for every
// undo step, which control the user had in hand when it was made; the notes last as long as the
// window.

import { showTrack, goToTrack } from "../app/go-to-track";
import { levelShown, showEditTab } from "../app/edit-tab";
import { settingValue } from "../app/settings";
import type { AppStore } from "../app/store";
import { EditCode, type Update } from "../bridge/protocol";
import type { ReplayInfo } from "../bridge/api";
import { typesText } from "../editor";
import { editorApi } from "../editor-api";
import { m } from "../i18n";
import { resolve } from "../input";
import { popoutCaptureHandlers } from "../popoutkeys";
import type { createDock } from "../shell/dock";
import type { ScoreView } from "../view";
import { busName } from "./busname";
import { canvas } from "./elements";
import { type Box, destination, findOrigin, HEADERS, homeControl, IN_MIXER, inDialog, insertControl, type Origin, originOf } from "./replayplace";
import { createReplayMarks, type ReplayMark } from "./replaytag";

/** As many steps as the document keeps (`MAX_UNDO_STEPS`). */
const MOST_STEPS = 1000;
/** How many frames a panel gets to draw the control. */
const FRAMES = 40;

type Place = Omit<ReplayMark, "tag">;

const frame = () => new Promise<void>((done) => requestAnimationFrame(() => done()));
const isModifier = (event: KeyboardEvent) => ["Control", "Shift", "Alt", "Meta", "AltGraph"].includes(event.key);

export function installReplays(deps: {
  view: ScoreView;
  app: AppStore;
  dock: ReturnType<typeof createDock>;
  /** Reads the levels, the inserts with the routing, and the sounds again. */
  refreshMixer(): Promise<unknown>;
}) {
  const { view, app, dock } = deps;
  const marks = createReplayMarks();
  const origins = new Map<number, Origin>();
  /** The control the user has in hand: null outside the panels (the toolbar). */
  let inHand: Origin | null = null;
  /** The user's last key outside the dialogs was a shortcut (Ctrl+K). */
  let shortcut = false;
  let latest = 0;
  /** Counts the replays: a slow one gives way to the next. */
  let turn = 0;
  /** The control an undo or redo gave the focus, until the user does something with it. */
  let given: Element | null = null;

  /** A step was made: `origin` is the control it was made with. */
  function made(step: number, origin: Origin | null): void {
    if (step <= latest) return;
    latest = step;
    if (!origin) return;
    origins.set(step, origin);
    for (const old of origins.keys()) {
      if (origins.size <= MOST_STEPS) break;
      origins.delete(old);
    }
  }

  function touch(event: Event): void {
    if (event.type === "keydown") {
      const key = event as KeyboardEvent;
      if (isModifier(key) || ["undo", "redo"].includes(resolve(key)?.kind ?? "")) return;
    }
    given = null;
    // Whatever the user does next: a jump still on its way doesn't take them back.
    turn++;
    const target = event.target as Element | null;
    if (!inDialog(target)) {
      const key = event.type === "keydown" ? (event as KeyboardEvent) : null;
      shortcut = !!key && (key.ctrlKey || key.metaKey || key.altKey);
    }
    // A dialog that a shortcut opened isn't about the control that had the focus.
    else if (shortcut) inHand = null;
    const origin = originOf(target);
    if (origin !== undefined) inHand = origin;
  }

  /** Undo and redo from a slider, checkbox or list, which keep other keys to themselves, and from
   * a text field that got the focus by an undo: the next Ctrl+Z goes on from there. */
  function historyKey(event: KeyboardEvent): void {
    const target = event.target as HTMLElement | null;
    if (!["INPUT", "SELECT", "TEXTAREA"].includes(target?.tagName ?? "") || target?.closest("dialog, .message-stack")) return;
    if (typesText(target) && target !== given) return;
    const kind = resolve(event)?.kind;
    if (kind !== "undo" && kind !== "redo") return;
    event.preventDefault();
    event.stopPropagation();
    void view.history(kind === "undo" ? EditCode.Undo : EditCode.Redo, event.timeStamp);
  }

  function watch(doc: Document): void {
    for (const type of ["pointerdown", "keydown", "input"]) doc.addEventListener(type, touch, true);
  }
  watch(document);
  dock.api.onDidAddPopoutGroup(({ window: popup }) => watch(popup.document));
  window.addEventListener("keydown", historyKey, true);
  popoutCaptureHandlers.push(historyKey);

  const cursorTrack = () => editorApi().cursorAt()?.track ?? null;
  const boxOf = (element: Element): Box => {
    const { left, top, right, bottom } = element.getBoundingClientRect();
    return { left, top, right, bottom };
  };

  /** Shows a setting's panel with the control in focus; null if there is none to show. */
  async function showControl(replay: ReplayInfo, origin: Origin | null, still: () => boolean): Promise<Place | null> {
    const to = destination(replay, origin);
    if (!to) return null;
    const track = replay.track;
    if (to.panel === HEADERS) {
      if (track !== null && !(await showTrack(app, track))) return null;
      if (!still()) return null;
      const staff = view.system?.modelStaves.findIndex((s) => s.track === track) ?? -1;
      if (staff >= 0) view.scrollToStaff(staff);
    } else {
      // The Edit panel shows the track the cursor is on.
      if (to.panel === "inspector" && track !== null && cursorTrack() !== track) await goToTrack(app, track);
      if (!still()) return null;
      if (to.tab) {
        // The panel would follow the cursor to its tab, away from the control.
        levelShown(view.selection?.wholeBars ? "bar" : "note");
        showEditTab(to.tab);
      }
      if (!dock.isVisible(to.panel)) dock.show(to.panel);
    }
    const root = () => (to.panel === HEADERS ? document.querySelector(".track-headers") : dock.elementOf(to.panel));
    let found: HTMLElement | null = null;
    for (let n = 0; n < FRAMES && !found; n++) {
      await frame();
      if (!still()) return null;
      const panel = root();
      if (!panel) continue;
      if (to.origin?.section) {
        const section = panel.querySelector(`details[data-section="${CSS.escape(to.origin.section)}"]`);
        if (section instanceof HTMLElement && !section.hasAttribute("open")) section.setAttribute("open", "");
      }
      found = insertControl(panel, replay) ?? (to.origin ? findOrigin(to.origin, panel) : null);
      // Drawn in another way now (a narrow strip): the control that stands for it.
      if (!found && (!to.origin || n > FRAMES / 2)) found = homeControl(panel, replay);
    }
    const panel = root();
    if (!found) {
      // The track names are switched off: the mixer has the same controls.
      if (to.panel === HEADERS) return showControl(replay, null, still);
      return panel ? { doc: panel.ownerDocument, box: boxOf(panel), ring: true } : null;
    }
    found.scrollIntoView({ block: "nearest", inline: "nearest" });
    // The amp's knobs are open beside it: whoever turns them stays there.
    const knobs = found.ownerDocument.querySelector(".amp-panel");
    const working = knobs?.contains(found.ownerDocument.activeElement) ?? false;
    if (knobs && working && replay.kind === "amp" && found.getAttribute("aria-pressed") === "true") {
      return { doc: found.ownerDocument, box: boxOf(knobs), ring: true };
    }
    found.ownerDocument.defaultView?.focus();
    found.focus({ preventScroll: true });
    given = found;
    await frame();
    // Only the part that shows: a fader can be taller than the mixer.
    const [box, room] = [boxOf(found), boxOf(root() ?? found)];
    const seen = {
      left: Math.max(box.left, room.left),
      top: Math.max(box.top, room.top),
      right: Math.min(box.right, room.right),
      bottom: Math.min(box.bottom, room.bottom),
    };
    return { doc: found.ownerDocument, box: seen.left < seen.right && seen.top < seen.bottom ? seen : box, ring: true };
  }

  /** Shows the place in the score. */
  async function showScore(update: Update, replay: ReplayInfo, origin: Origin | null, still: () => boolean): Promise<Place | null> {
    const track = replay.track;
    if (track !== null && app.state.song.tracks[track]?.shown === false) {
      await showTrack(app, track);
      if (!still()) return null;
      if (update.cursor) view.takeCursor(update.cursor, true);
      if (update.selection) view.takeSelection(update.selection, replay.notes);
    }
    await view.showPlace();
    if (!still()) return null;
    const panel = origin && dock.elementOf(origin.panel);
    const working = panel?.contains(panel.ownerDocument.activeElement) ?? false;
    // In a small window the panel in the sheet can lie over the place.
    const sheet = document.querySelector<HTMLElement>("#panel-sheet:not([hidden])");
    const shown = sheet?.querySelector<HTMLElement>("[data-panel]")?.dataset.panel;
    const at = view.placeBox();
    if (sheet && shown && at && !working && at.bottom > sheet.getBoundingClientRect().top) dock.hide(shown);
    // Whoever works in the panel the change was made in (the drum grid) goes on there.
    if (!working) app.actions.focusScore();
    await frame();
    if (!still()) return null;
    const room = boxOf(canvas);
    // A change of a whole track is at its name, if the names show.
    const header = replay.inScore || track === null ? null : document.querySelector(`.track-header[data-track="${track}"] .track-header-label`);
    const box = header ? boxOf(header) : view.placeBox();
    if (!box) return { doc: document, box: { ...room, right: room.left, bottom: room.top }, ring: false };
    if (header) return { doc: document, box, ring: true };
    const inside = {
      left: Math.max(room.left, Math.min(box.left, room.right)),
      top: Math.max(room.top, Math.min(box.top, room.bottom)),
      right: Math.max(room.left, Math.min(box.right, room.right)),
      bottom: Math.max(room.top, Math.min(box.bottom, room.bottom)),
    };
    return { doc: document, box: inside, around: view.placeOnStaff(), ring: view.selection === null };
  }

  async function show(update: Update, replay: ReplayInfo): Promise<void> {
    const mine = ++turn;
    const still = () => mine === turn;
    marks.clear();
    const origin = origins.get(replay.step) ?? null;
    const before = replay.bus === null ? null : busName(app, replay.bus);
    // Also what went with it, and a track's sound and amp.
    const mixer = IN_MIXER.has(replay.kind) || ["sound", "automation", "instrument", "addTrack", "removeTrack"].includes(replay.kind);
    if (mixer || replay.also > 0) await deps.refreshMixer();
    const place = (await showControl(replay, origin, still)) ?? (still() ? await showScore(update, replay, origin, still) : null);
    if (!place || !still()) return;
    const named = replay.inScore ? undefined : replay.track === null ? undefined : app.state.song.tracks[replay.track]?.name;
    const bus = replay.bus === null ? null : (busName(app, replay.bus) ?? before);
    const track = replay.master ? m.replayMaster() : (bus ?? (named || null));
    const onBack = () => void view.history(replay.undone ? EditCode.Redo : EditCode.Undo, performance.now());
    marks.show({ ...place, tag: settingValue<boolean>("undoMessage") ? { replay, track, onBack } : null });
  }

  view.onUpdate((update) => {
    made(update.step, inHand);
    if (update.replay) void show(update, update.replay);
  });

  return { made, inHand: () => inHand };
}
