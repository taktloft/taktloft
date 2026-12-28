// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The presets in Page and style (#787): the menu of the button that names the page and style in
// use, and the row at the bottom of the panel that asks for a new preset's name.

import "./presets.css";
import { type Accessor, createEffect, createSignal, type JSX, on, onMount } from "solid-js";
import type { AppStore } from "../app/store";
import { loadPresets, type NamedStyle, PRESET_NAME_MAX, presetId, sameName, type StylePreset, storePresets, styleInUse, withoutPreset, withPreset } from "../app/stylepresets";
import { STYLE_DEFAULTS, type StylesheetJson } from "../bridge/api";
import { m } from "../i18n";
import { asDone, asError } from "../messagestack";
import type { MenuEntry } from "../widgets/popupmenu";

/** The page and style each open song was last known to have, by the song's id. */
const lastOf = new Map<string, string>();

export interface Presets {
  /** The name on the button. */
  title: Accessor<string>;
  /** Whether the song is exactly the page and style with this id. */
  isIn: (id: string) => boolean;
  /** Sets the song to a page and style and remembers which it was. */
  use: (named: NamedStyle) => Promise<void>;
  /** The song has been made the user's default. */
  isMine: () => void;
  entries: () => MenuEntry[];
  /** The row that asks for a name is shown. */
  naming: Accessor<boolean>;
  /** What the row starts with. */
  suggestion: () => string;
  has: (name: string) => boolean;
  save: (name: string) => Promise<void>;
  cancel: () => void;
}

export function createPresets(props: {
  app: AppStore;
  /** The id of the song in front. */
  song: () => string | null;
  /** What the panel shows, and what the song was last known to have. */
  style: Accessor<StylesheetJson | null>;
  known: Accessor<StylesheetJson | null | undefined>;
  /** The user's default, if there is one. */
  mine: () => StylesheetJson | null;
  /** The song's page and style right now. */
  fresh: () => Promise<StylesheetJson | null>;
  apply: (style: StylesheetJson) => Promise<void>;
}): Presets {
  const { app } = props;
  const [presets, setPresets] = createSignal(loadPresets());
  const [naming, setNaming] = createSignal(false);
  const [remembered, setRemembered] = createSignal(0);
  const named = (): NamedStyle[] => {
    const mine = props.mine();
    return [...presets().map(({ name, style }) => ({ id: presetId(name), style })), ...(mine ? [{ id: "mine", style: mine }] : []), { id: "factory", style: STYLE_DEFAULTS }];
  };
  const inUse = (style: StylesheetJson | null | undefined) => {
    remembered();
    return style ? styleInUse(style, named(), lastOf.get(props.song() ?? "")) : null;
  };
  const remember = (id: string): void => {
    lastOf.set(props.song() ?? "", id);
    setRemembered((n) => n + 1);
  };
  // What a song has when the panel gets to know it is what later changes start from. At the start
  // of the program its style can be known before the song is. When another song comes to the front,
  // its style is known only later: until then it is still the other song's.
  createEffect(
    on([props.known, props.song], ([style, song], before) => {
      if (song === null || (before && before[0] === style && before[1] !== null)) return;
      const found = inUse(style);
      if (found && !found.changed) lastOf.set(song, found.id);
    }),
  );

  const nameOf = (id: string): string =>
    id === "mine" ? m.styleMyDefault() : id === "factory" ? m.styleFactory() : (presets().find((p) => presetId(p.name) === id)?.name ?? "");
  const title = (): string => {
    const found = inUse(props.style());
    if (!found) return m.styleOwn();
    return found.changed ? m.stylePresetChanged({ name: nameOf(found.id) }) : nameOf(found.id);
  };
  const isIn = (id: string): boolean => {
    const found = inUse(props.style());
    return found?.id === id && !found.changed;
  };
  const use = async (target: NamedStyle): Promise<void> => {
    await props.apply(target.style);
    remember(target.id);
  };

  /** Stores the list `change` makes; it is read again first, another window may have changed it. */
  const store = (change: (presets: StylePreset[]) => StylePreset[]): boolean => {
    const next = change(loadPresets());
    if (!storePresets(next)) {
      app.actions.showMessage(m.stylePresetNotSaved(), asError);
      return false;
    }
    setPresets(next);
    return true;
  };
  const save = async (name: string): Promise<void> => {
    const style = await props.fresh();
    if (!style || !store((all) => withPreset(all, { name, style }))) return;
    remember(presetId(name.trim()));
    setNaming(false);
    app.actions.showMessage(m.stylePresetSaved({ name: name.trim() }), asDone);
  };
  const remove = (preset: StylePreset): void => {
    if (!store((all) => withoutPreset(all, preset.name))) return;
    app.actions.showMessage(m.stylePresetDeleted({ name: preset.name }), {
      ...asDone,
      sticky: false,
      ms: 10000,
      action: { label: m.stylePresetUndelete(), run: () => void store((all) => (all.some((p) => sameName(p.name, preset.name)) ? all : withPreset(all, preset))) },
    });
  };

  const entries = (): MenuEntry[] => [
    ...(presets().length > 0 ? [{ heading: m.stylePresets() }] : []),
    ...presets().map((preset) => ({
      id: presetId(preset.name),
      label: preset.name,
      checked: isIn(presetId(preset.name)),
      run: () => void use({ id: presetId(preset.name), style: preset.style }),
      remove: { label: m.stylePresetDelete({ name: preset.name }), run: () => remove(preset) },
    })),
    { id: "save-preset", label: m.stylePresetSave(), run: () => setNaming(true) },
  ];

  return {
    title,
    isIn,
    use,
    isMine: () => remember("mine"),
    entries,
    naming,
    suggestion: () => {
      const id = inUse(props.style())?.id;
      return id?.startsWith("preset:") ? nameOf(id) : "";
    },
    has: (name) => presets().some((p) => sameName(p.name, name)),
    save,
    cancel: () => setNaming(false),
  };
}

/** The row that asks for a preset's name. A name that is taken is asked about before it is
 *  replaced. */
export function PresetName(props: { presets: Presets; done: () => void }): JSX.Element {
  let input!: HTMLInputElement;
  const [name, setName] = createSignal(props.presets.suggestion());
  const [taken, setTaken] = createSignal(false);
  const cancel = () => {
    props.presets.cancel();
    props.done();
  };
  const save = async () => {
    if (name().trim() === "") return;
    if (!taken() && props.presets.has(name())) {
      setTaken(true);
      return;
    }
    await props.presets.save(name());
    props.done();
  };
  onMount(() => {
    input.focus();
    input.select();
  });
  return (
    <form
      class="style-name"
      onSubmit={(event) => {
        event.preventDefault();
        void save();
      }}
      onKeyDown={(event) => {
        if (event.key !== "Escape") return;
        event.preventDefault();
        event.stopPropagation();
        cancel();
      }}
    >
      <label>
        <span role="status">{taken() ? m.stylePresetTaken() : m.stylePresetName()}</span>
        <input
          ref={input}
          type="text"
          id="style-preset-name"
          maxlength={PRESET_NAME_MAX}
          autocomplete="off"
          aria-label={m.stylePresetName()}
          value={name()}
          onInput={(event) => {
            setName(event.currentTarget.value);
            setTaken(false);
          }}
        />
      </label>
      <button type="submit" id="style-preset-save" disabled={name().trim() === ""}>
        {taken() ? m.stylePresetReplace() : m.stylePresetSaveNow()}
      </button>
      <button type="button" id="style-preset-cancel" onClick={cancel}>
        {m.stylePresetCancel()}
      </button>
    </form>
  );
}
