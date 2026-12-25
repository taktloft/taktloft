// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The ▾ at the end of a group of tiles (#205): it opens every sign of the group with its name, in
// the same order as the tiles, the rare ones that have no tile below a line. A click on one gives
// it to the selection (or takes it away) and closes the box. The ▾ itself says when a rare one
// is on, so nothing the notes have goes unseen.

import { createSignal, For, type JSX, Show } from "solid-js";
import { m } from "../i18n";
import { useInspection } from "./edit/inspection";
import { type Item, itemShortcut, itemState, pressItem } from "./edit-tiles";
import { PaletteButton, TileFace, Toolbar } from "./palette";
import { Popover } from "./popover";

const WIDTH = 400;

const nameOf = (item: Item): string => (item.name ?? item.label)();

function Named(props: { item: Item; onPress: () => void }): JSX.Element {
  const data = useInspection();
  const state = () => itemState(props.item, data());
  const title = () => {
    const key = itemShortcut(props.item);
    return key ? `${props.item.label()} (${key})` : props.item.label();
  };
  return (
    <button
      type="button"
      class="sign-named"
      tabindex="-1"
      title={title()}
      aria-pressed={props.item.state ? (state() ?? false) : undefined}
      onClick={() => props.onPress()}
    >
      <TileFace sign={props.item.sign} text={props.item.text} icon={props.item.icon} />
      <span>{nameOf(props.item)}</span>
    </button>
  );
}

/** `used`: the signs that have tiles; `rare`: the others. */
export function MoreTile(props: { group: string; used?: Item[]; rare: Item[] }): JSX.Element {
  const data = useInspection();
  const [open, setOpen] = createSignal(false);
  let button!: HTMLButtonElement;
  const on = () => props.rare.filter((item) => (itemState(item, data()) ?? false) !== false);
  const close = (refocus: boolean) => {
    setOpen(false);
    if (refocus) button.focus({ preventScroll: true });
  };
  // Closed first: what the sign opens (the ratio of a tuplet) takes the focus.
  const press = (item: Item) => {
    close(true);
    pressItem(item, data());
  };
  const list = (items: Item[]) => <For each={items}>{(item) => <Named item={item} onPress={() => press(item)} />}</For>;
  return (
    <>
      <PaletteButton
        ref={(element) => (button = element)}
        label={() =>
          on().length > 0 ? m.signsAllOn({ group: props.group, names: on().map(nameOf).join(", ") }) : m.signsAll({ group: props.group })
        }
        text={() => "▾"}
        expanded={open}
        hint={() => on().length > 0}
        onPress={() => setOpen(!open())}
      />
      <Show when={open()}>
        <Popover anchor={button} label={props.group} width={WIDTH} place="beside" onClose={close}>
          <div class="sign-names">
            <Toolbar label={props.group}>
              {list(props.used ?? [])}
              <Show when={props.used?.length}>
                <hr />
              </Show>
              {list(props.rare)}
            </Toolbar>
          </div>
        </Popover>
      </Show>
    </>
  );
}
