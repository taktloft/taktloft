// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The drum kit: click a drum or a cymbal; the chips above choose which of its sounds.

import { createMemo, createSignal, For, Show } from "solid-js";
import { m } from "../i18n";
import { MenuButton, type MenuItem } from "../widgets/popupmenu";
import { KIT_HEIGHT, KIT_WIDTH, otherSounds, type Pad, PADS, usualSound } from "./kit";
import { roomFor, type Shown } from "./model";
import type { Size } from "./parts";
import type { InstrumentState } from "./state";

/** The smallest the kit is drawn; below it the panel scrolls. */
const SMALLEST = 0.62;

export function createKit(state: InstrumentState) {
  const [current, setCurrent] = createSignal<Pad | undefined>(PADS.find((p) => p.id === "hihat"));
  const [chosen, setChosen] = createSignal<Record<string, number>>({});
  const kit = createMemo(() => new Set((state.data()?.pieces ?? []).map((p) => p.midi)));
  const others = createMemo(() => otherSounds(state.data()?.pieces ?? []));
  const hitOn = (sounds: ReadonlyArray<{ midi: number }>): Shown | undefined => {
    const hits = state.shown().filter((s) => sounds.some((sound) => sound.midi === s.note.midi));
    return hits.find((s) => s.own) ?? hits[0];
  };
  /** What a click on the pad enters. */
  const next = (pad: Pad) => chosen()[pad.id] ?? usualSound(pad, kit());

  function hit(sounds: ReadonlyArray<{ midi: number }>, midi: number): void {
    if (!state.canEnter()) return;
    const there = hitOn(sounds);
    void (there && !there.beat.repeated ? state.remove(there) : state.enter(midi));
    state.backToScore();
  }
  function clickPad(pad: Pad): void {
    if (!state.canEnter()) return;
    setCurrent(pad);
    hit(pad.sounds, next(pad));
  }
  /** A chip: the pad's hit gets this sound, and so do the next ones. */
  function choose(pad: Pad, midi: number): void {
    setChosen((all) => ({ ...all, [pad.id]: midi }));
    const there = hitOn(pad.sounds);
    if (there && !there.beat.repeated && there.note.midi !== midi && state.canEnter()) void state.change(there, midi);
    state.backToScore();
  }
  return { current, kit, others, hitOn, next, hit, clickPad, choose };
}

export type Kit = ReturnType<typeof createKit>;

/** The sounds of the kit that no pad has, for a menu: an imported kit can have forty. */
export function otherEntries(state: InstrumentState, kit: Kit): MenuItem[] {
  return kit.others().map((sound) => ({
    id: `sound-${sound.midi}`,
    label: sound.name,
    checked: kit.hitOn([sound]) !== undefined,
    disabled: !state.canEnter(),
    run: () => kit.hit([sound], sound.midi),
  }));
}

export function KitChips(props: { state: InstrumentState; kit: Kit }) {
  const { kit } = props;
  return (
    <span class="instrument-chips">
      <Show when={kit.current()}>
        {(pad) => (
          <span class="instrument-chip-group" role="radiogroup" aria-label={m.kitSounds({ pad: pad().name() })}>
            <span class="instrument-chip-label">{pad().name()}:</span>
            <For each={pad().sounds}>
              {(sound) => (
                <button type="button" role="radio" data-midi={sound.midi} aria-checked={(kit.hitOn(pad().sounds)?.note.midi ?? kit.next(pad())) === sound.midi} onClick={() => kit.choose(pad(), sound.midi)}>
                  {sound.name()}
                </button>
              )}
            </For>
          </span>
        )}
      </Show>
      <For each={kit.others().filter((sound) => kit.hitOn([sound]))}>
        {(sound) => (
          <button type="button" data-midi={sound.midi} aria-pressed="true" disabled={!props.state.canEnter()} onClick={() => kit.hit([sound], sound.midi)}>
            {sound.name}
          </button>
        )}
      </For>
      <Show when={kit.others().length > 0}>
        <MenuButton id="instrument-others" title={m.kitOthers()} label={m.kitOthers()} entries={() => otherEntries(props.state, kit)} overlay>
          {m.kitMore()}
        </MenuButton>
      </Show>
    </span>
  );
}

export function KitView(props: { state: InstrumentState; kit: Kit; size: Size }) {
  const { state, kit } = props;
  const scale = createMemo(() => {
    const room = roomFor(props.size, { width: KIT_WIDTH * SMALLEST, height: KIT_HEIGHT * SMALLEST });
    return Math.max(SMALLEST, Math.min(room.width / KIT_WIDTH, room.height / KIT_HEIGHT));
  });
  return (
    <svg class="instrument-kit" role="img" aria-label={props.size.label} width={KIT_WIDTH * scale()} height={KIT_HEIGHT * scale()} viewBox={`0 0 ${KIT_WIDTH} ${KIT_HEIGHT}`} data-enter={state.canEnter()}>
      <For each={PADS}>
        {(pad) => {
          const hit = createMemo(() => kit.hitOn(pad.sounds));
          const lines = () => {
            // A sound that isn't the drum's usual one is named below the drum.
            const midi = hit()?.note.midi ?? kit.next(pad);
            const sound = midi === usualSound(pad, kit.kit()) ? undefined : pad.sounds.find((s) => s.midi === midi)?.name();
            const words = pad.r < 36 && !sound ? pad.name().split(" ") : [pad.name()];
            return [...words.map((text) => ({ text, sound: false })), ...(sound ? [{ text: sound, sound: true }] : [])];
          };
          return (
            <g class="pad" data-pad={pad.id} data-kind={hit() ? (hit()?.own ? "own" : "other") : undefined} data-cymbal={pad.cymbal} onClick={() => kit.clickPad(pad)}>
              <circle class="skin" cx={pad.x} cy={pad.y} r={pad.r} />
              <Show when={pad.cymbal}>
                <circle class="ring" cx={pad.x} cy={pad.y} r={pad.r * 0.62} />
              </Show>
              <For each={lines()}>
                {(line, i) => (
                  <text x={pad.x} y={pad.y + 4 + (i() - (lines().length - 1) / 2) * 13} style={{ "font-size": `${line.sound ? 10 : 12}px` }}>
                    {line.text}
                  </text>
                )}
              </For>
            </g>
          );
        }}
      </For>
    </svg>
  );
}
