// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The Add Track dialog (#484, part of #481): the General MIDI families (and the drums) on the
// left, their instruments on the right, a search over all names (the SoundFont's variations
// too), the name of the new track, the SoundFont's variation of the instrument or on drums its
// kit, and for guitars and basses that Taktloft's own sound plays, the amp's preset.
//
// The same dialog changes the instrument of a track that exists (#523, "Change instrument…"):
// it starts on the track's own instrument, and choosing one gives the track the instrument's
// staves and strings and keeps its notes (the engine's `track.instrument`), then its sound and
// amp.
//
// A modal <dialog>, like the audio export's: the search has the focus when it opens, the arrow
// keys choose, Enter adds, Esc closes. Every key stays inside it, so typing never reaches the
// score's shortcuts. The new track is one edit of the song (with the bank of its variation); its
// sound and its amp are the player's settings of the song (#382, #482).

import "./addtrack.css";
import { batch, createEffect, createMemo, createSignal, For, on, onMount, Show } from "solid-js";
import { render } from "solid-js/web";
import type { AppStore } from "../../app/store";
import { idText } from "../../bridge/protocol";
import { type Changes, type InstrumentId, ProblemError } from "../../bridge/api";
import type { AmpPreset, InstrumentEntry, SoundFontPreset, SoundKind } from "../../bridge/transport";
import { problemText } from "../../editor";
import { editorApi } from "../../editor-api";
import { m } from "../../i18n";
import { asError } from "../../messagestack";

/** The catalog key of the built-in amp (`player::AMP_KEY`), what `addInsert` takes. */
const AMP_KEY = "builtin:amp";
const AMP_PRESETS: AmpPreset[] = ["clean", "crunch", "high-gain", "bass"];
/** The SoundFont's bank of the drum kits. */
const DRUM_BANK = 128;

/** `"lead-1-square"` as `"Lead1Square"`, the way the catalogue builds its message keys. */
const pascal = (id: string): string => id.split("-").map((w) => w.charAt(0).toUpperCase() + w.slice(1)).join("");
const words = m as unknown as Record<string, (() => string) | undefined>;
const instrumentName = (entry: InstrumentEntry): string => words[`gm${pascal(entry.id)}`]?.() ?? entry.id;
const familyName = (family: string): string => words[`gmFamily${pascal(family)}`]?.() ?? family;
/** The abbreviation a track of the instrument gets by default ("Vln.", "Gtr."; #573). */
const instrumentShort = (entry: InstrumentEntry): string => words[`gmShort${pascal(entry.id)}`]?.() ?? instrumentName(entry);

const ampName = (preset: AmpPreset | "none"): string =>
  ({ clean: m.ampPresetClean(), crunch: m.ampPresetCrunch(), "high-gain": m.ampPresetHighGain(), bass: m.ampPresetBass(), none: m.addTrackNoAmp() })[preset];

/** One row of the instruments list: an instrument, with the SoundFont preset (`preset`: its
 *  bank, on drums its kit) when the row stands for one of its variations (a search found it). */
interface Item {
  entry: InstrumentEntry;
  preset: SoundFontPreset | null;
}

const isDrums = (entry: InstrumentEntry): boolean => entry.family === "drums";
/** What a preset is chosen by: the bank of a variation, the kit (its program) of a drum kit. */
const presetValue = (entry: InstrumentEntry, preset: SoundFontPreset): number => (isDrums(entry) ? preset.program : preset.bank);

/** The SoundFont presets an instrument can have: its program in bank 0 and its variations in
 *  the other banks, or the kits. */
function presetsOf(entry: InstrumentEntry, all: SoundFontPreset[]): SoundFontPreset[] {
  return isDrums(entry)
    ? all.filter((p) => p.bank === DRUM_BANK)
    : all.filter((p) => p.program === entry.program && p.bank < DRUM_BANK);
}

/** What the new track plays by default when it is not the SoundFont: Taktloft Guitar or Taktloft
 *  Bass for guitars and basses, its Rock Kit for drums; null where the SoundFont is the default. */
const defaultSound = (entry: InstrumentEntry): string | null =>
  isDrums(entry) ? m.soundOptKit() : entry.di ? (entry.family === "bass" ? m.soundOptBass() : m.soundOptGuitar()) : null;

/** The instrument catalogue never changes while the app runs: the first dialog asks for it,
 *  the next ones have it at once. */
let loaded: Promise<InstrumentEntry[]> | null = null;
function catalogue(app: AppStore): Promise<InstrumentEntry[]> {
  loaded ??= app.transport.instruments().catch((error) => {
    loaded = null;
    throw error;
  });
  return loaded;
}

/** The track a dialog changes the instrument of (#523): its place in the song, its ID, and
 *  the short name it has now. */
export interface ChangeTarget {
  index: number;
  id: string;
  shortName: string;
}

/** Where the new track goes (#575): above or below the track `id`, which is track `index` now.
 *  Without it the track is added at the end. */
export interface AddPlace {
  id: string;
  index: number;
  place: "above" | "below";
}

/** The catalogue entry a track has now: its program, or the drum kit. */
function entryOf(list: InstrumentEntry[], track: { instrument: number; program: number }): InstrumentEntry | undefined {
  return list.find((e) => (track.instrument === 1 ? isDrums(e) : !isDrums(e) && e.program === track.program));
}

/** The sound a track of `entry` plays when nothing else is asked for. */
const defaultKind = (entry: InstrumentEntry): SoundKind => (isDrums(entry) ? "kit" : entry.di ? "guitar" : "soundfont");

function AddTrackDialog(props: { app: AppStore; close: () => void; change?: ChangeTarget; place?: AddPlace }) {
  const app = props.app;
  const change = props.change;
  const old = () => (change ? app.state.song.tracks[change.index] : undefined);
  const [entries, setEntries] = createSignal<InstrumentEntry[]>([]);
  const [presets, setPresets] = createSignal<SoundFontPreset[]>([]);
  const [family, setFamily] = createSignal("guitar");
  const [query, setQuery] = createSignal("");
  const [active, setActive] = createSignal(0);
  // "default" (the DI, the Rock Kit), or "sf:N": the SoundFont's bank or kit N.
  const [variation, setVariation] = createSignal("default");
  const [amp, setAmp] = createSignal<AmpPreset | "none">("clean");
  const [name, setName] = createSignal(old()?.name ?? "");
  const [nameEdited, setNameEdited] = createSignal(false);
  const [shortName, setShortName] = createSignal(change?.shortName ?? "");
  const [shortEdited, setShortEdited] = createSignal(false);
  // The entry the track to change has now; the dialog starts on it.
  const [own, setOwn] = createSignal<InstrumentEntry | undefined>(undefined);
  const [busy, setBusy] = createSignal(false);
  let dialog!: HTMLDialogElement;
  let search!: HTMLInputElement;
  let familyList!: HTMLUListElement;
  let instrumentList!: HTMLUListElement;

  void catalogue(app).then((list) =>
    batch(() => {
      setEntries(list);
      const track = old();
      const mine = track ? entryOf(list, track) : undefined;
      setOwn(mine);
      // A name the user chose stays; a track still named after its instrument is renamed
      // after the one chosen.
      if (mine) setNameEdited(track?.name !== instrumentName(mine));
      // Likewise a short name: the instrument's abbreviation, or the first letters of the name
      // (what tracks had before #573), follows the instrument; anything else was chosen.
      if (mine && change) {
        const own = change.shortName;
        setShortEdited(own !== "" && own !== instrumentShort(mine) && own !== Array.from(track?.name ?? "").slice(0, 4).join(""));
      }
      // A new track is an electric guitar until another is chosen; a track starts on its own.
      const first = mine ?? list.find((e) => e.id === "clean-guitar");
      if (first) setFamily(first.family);
      setActive(Math.max(0, items().findIndex((i) => i.entry.id === first?.id)));
    }),
  );
  if (change) void app.inserts.refresh();
  // The SoundFont may take a while to load; the dialog is usable before.
  void app.transport.soundFontPresets().then((list) => setPresets(list.presets)).catch(() => undefined);

  const families = createMemo(() => {
    const seen: string[] = [];
    for (const entry of entries()) if (!seen.includes(entry.family)) seen.push(entry.family);
    return seen;
  });

  const items = createMemo<Item[]>(() => {
    const wanted = query().toLocaleLowerCase().split(/\s+/).filter(Boolean);
    if (wanted.length === 0) return entries().filter((e) => e.family === family()).map((entry) => ({ entry, preset: null }));
    const matches = (text: string) => wanted.every((w) => text.toLocaleLowerCase().includes(w));
    return entries().flatMap((entry) => {
      const base = `${instrumentName(entry)} ${familyName(entry.family)}`;
      const own = presetsOf(entry, presets());
      // The SoundFont's name for the instrument itself ("Fingered Bass") finds it too.
      const plain = entry.family === "drums" ? [] : own.filter((p) => p.bank === 0);
      const found: Item[] = matches(`${base} ${plain.map((p) => p.name).join(" ")}`) ? [{ entry, preset: null }] : [];
      // The variations, and on drums the kits: their SoundFont names are searched too
      // ("pizzicato", "jazz").
      for (const preset of own) {
        if (plain.includes(preset)) continue;
        if (matches(`${base} ${preset.name}`)) found.push({ entry, preset });
      }
      return found;
    });
  });
  const current = (): Item | undefined => items()[active()];
  const entry = (): InstrumentEntry | undefined => current()?.entry;

  const variations = createMemo(() => {
    const e = entry();
    return e ? presetsOf(e, presets()) : [];
  });
  const options = createMemo<Array<[string, string]>>(() => {
    const e = entry();
    if (!e) return [];
    const first = defaultSound(e);
    return [
      ...(first === null ? [] : ([["default", first]] as Array<[string, string]>)),
      ...variations().map((p): [string, string] => [`sf:${presetValue(e, p)}`, p.name]),
    ];
  });
  /** The SoundFont's bank (a kit on drums) the new track plays, or null for the DI and the Rock Kit. */
  const bank = (): number | null => (variation().startsWith("sf:") ? Number(variation().slice(3)) : null);
  /** A track that has the Taktloft amp keeps it (and its settings): the picker is for a track
   *  that gets one. */
  const hasAmp = () => change !== undefined && app.inserts.of(change.index).some((insert) => insert.amp !== null);
  const showAmp = () => entry()?.amp != null && bank() === null && !hasAmp();

  // A new instrument (or a search hit that is one of its variations) resets what depends on it.
  createEffect(
    on(
      () => `${current()?.entry.id}:${current()?.preset?.bank}:${current()?.preset?.program}`,
      () => {
        const item = current();
        if (!item) return;
        batch(() => {
          // The track to change starts on the variation it plays.
          const bank = old()?.bank ?? 0;
          const current = item.entry.id === own()?.id && !item.preset && bank !== 0;
          setVariation(
            item.preset
              ? `sf:${presetValue(item.entry, item.preset)}`
              : current
                ? `sf:${bank}`
                : defaultSound(item.entry) === null
                  ? "sf:0"
                  : "default",
          );
          setAmp(item.entry.amp ?? "clean");
          if (!nameEdited()) setName(instrumentName(item.entry));
          if (!shortEdited()) setShortName(instrumentShort(item.entry));
        });
      },
    ),
  );
  // The list scrolls to the instrument chosen with the keys.
  createEffect(() => {
    active();
    items();
    queueMicrotask(() => instrumentList?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest" }));
  });
  createEffect(() => {
    family();
    queueMicrotask(() => familyList?.querySelector('[aria-selected="true"]')?.scrollIntoView({ block: "nearest" }));
  });

  function chooseFamily(next: string): void {
    batch(() => {
      setQuery("");
      setFamily(next);
      setActive(0);
    });
  }
  function moveFamily(by: number): void {
    const list = families();
    const at = list.indexOf(family());
    chooseFamily(list[Math.min(Math.max(at + by, 0), list.length - 1)]);
  }
  function moveItem(to: number): void {
    const count = items().length;
    if (count > 0) setActive(Math.min(Math.max(to, 0), count - 1));
  }

  /** Shows what went wrong with an edit of the song; true if it worked. */
  async function edit(changes: Changes): Promise<boolean> {
    try {
      await editorApi().set(changes, true);
      return true;
    } catch (error) {
      app.actions.showMessage(error instanceof ProblemError ? problemText(error.problem, error.detail) : m.error({ message: String(error) }), asError);
      setBusy(false);
      return false;
    }
  }

  async function add(): Promise<void> {
    const item = current();
    if (!item || busy()) return;
    setBusy(true);
    const chosen = bank();
    const count = app.state.song.tracks.length;
    const placed = props.place;
    const addTrack: NonNullable<Changes["addTrack"]> = { instrument: item.entry.id as InstrumentId, name: name().trim() };
    if (shortName().trim() !== "") addTrack.shortName = shortName().trim();
    if (chosen !== null) addTrack.bank = chosen;
    if (placed) addTrack[placed.place === "above" ? "before" : "after"] = placed.id;
    // The track, its sound and its amp are one undo step, as with another instrument below.
    await app.transport.joinMixer(true).catch(() => undefined);
    if (!(await edit({ addTrack }))) {
      await app.transport.joinMixer(false).catch(() => undefined);
      return;
    }
    // The new track is the last one, or where `place` put it. The cursor goes onto it, and the
    // selected track follows; a track that isn't shown can't hold it, so selecting shows it.
    const index = placed ? placed.index + (placed.place === "above" ? 0 : 1) : count;
    const bar = editorApi().cursorAt()?.bar ?? 0;
    if (!editorApi().goTo(index, bar)) app.actions.selectTrack(index);
    try {
      // A guitar, bass or drum track plays Taktloft's own sound until the SoundFont is asked for.
      if (chosen !== null && defaultSound(item.entry) !== null) await app.transport.setSound(index, "soundfont");
      // The amp starts with the chosen preset.
      if (showAmp() && amp() !== "none") await app.inserts.add(index, AMP_KEY, m.ampTitle(), amp() as AmpPreset);
    } catch (error) {
      app.actions.showMessage(m.addTrackFailed({ message: error instanceof Error ? error.message : String(error) }), asError);
    }
    await app.transport.joinMixer(false).catch(() => undefined);
    props.close();
    app.actions.focusScore();
  }

  /** Gives the track the chosen instrument (#523): the notes, staves and strings are one
   *  edit; then its sound and amp follow the instrument. All of it is one undo step: while the
   *  mixer is joined, the sound and the amp go into the step the edit makes. */
  async function changeInstrument(target: ChangeTarget): Promise<void> {
    const item = current();
    if (!item || busy()) return;
    setBusy(true);
    const chosen = bank();
    const track: NonNullable<Changes["track"]> = { track: target.id, instrument: item.entry.id as InstrumentId };
    if (chosen !== null) track.bank = chosen;
    const was = old()?.name ?? "";
    const named = name().trim();
    if (named !== "" && named !== was) track.name = named;
    // The field starts on the track's short name and follows the instrument until it is edited.
    if (shortName().trim() !== target.shortName) track.shortName = shortName().trim();
    // Without the join (the song is gone, say) the sound and amp still change; undo then
    // leaves them as they are.
    await app.transport.joinMixer(true).catch(() => undefined);
    if (!(await edit({ track }))) {
      await app.transport.joinMixer(false).catch(() => undefined);
      return;
    }
    try {
      await app.inserts.refresh();
      const now = (await app.transport.sounds()).tracks[target.index];
      // An instrument plugin the track has stays, with whatever is in its chain.
      if (now && !(now.choice === "plugin" && chosen === null)) {
        const kind: SoundKind = chosen !== null ? "soundfont" : defaultKind(item.entry);
        if (now.choice !== kind) await app.transport.setSound(target.index, kind);
        // The Taktloft amp belongs to the DI: a guitar or bass that plays it gets one if it
        // has none, and a track that doesn't play it loses it.
        const amps = app.inserts.of(target.index).filter((insert) => insert.amp !== null);
        if (kind !== "guitar" || item.entry.amp == null) {
          for (const insert of amps) await app.inserts.change(insert.id, { action: "remove" });
        } else if (amps.length === 0 && amp() !== "none") {
          await app.inserts.add(target.index, AMP_KEY, m.ampTitle(), amp() as AmpPreset);
        }
      }
    } catch (error) {
      app.actions.showMessage(m.changeInstrumentFailed({ message: error instanceof Error ? error.message : String(error) }), asError);
    }
    await app.transport.joinMixer(false).catch(() => undefined);
    props.close();
    app.actions.focusScore();
  }

  async function submit(): Promise<void> {
    // Enter before the catalogue has come (#651): it adds once the list is there, instead of
    // doing nothing.
    if (entries().length === 0) await catalogue(app).catch(() => undefined);
    return change ? changeInstrument(change) : add();
  }

  function keydown(event: KeyboardEvent): void {
    // Nothing typed here is a shortcut of the score or the window.
    event.stopPropagation();
    const target = event.target as HTMLElement;
    const typing = target === search || target === instrumentList;
    const inFamilies = target === familyList;
    const plain = !event.ctrlKey && !event.metaKey && !event.altKey;
    switch (event.key) {
      case "ArrowDown":
      case "ArrowUp":
        if (!plain || !(typing || inFamilies)) return;
        if (inFamilies) moveFamily(event.key === "ArrowDown" ? 1 : -1);
        else moveItem(active() + (event.key === "ArrowDown" ? 1 : -1));
        break;
      case "PageDown":
      case "PageUp":
        if (!plain || !(typing || inFamilies)) return;
        if (inFamilies) moveFamily(event.key === "PageDown" ? 4 : -4);
        else moveItem(active() + (event.key === "PageDown" ? 8 : -8));
        break;
      case "Home":
      case "End":
        if (!plain || !(inFamilies || target === instrumentList)) return;
        if (inFamilies) chooseFamily(families()[event.key === "Home" ? 0 : families().length - 1]);
        else moveItem(event.key === "Home" ? 0 : items().length - 1);
        break;
      case "ArrowRight":
        if (!inFamilies) return;
        instrumentList.focus();
        break;
      case "ArrowLeft":
        if (target !== instrumentList) return;
        familyList.focus();
        break;
      case "Escape":
        // Always closes: a search field would only clear its text first.
        dialog.close();
        break;
      case "Enter":
        // A select or a button keeps its own Enter; anywhere else it adds.
        if (target instanceof HTMLSelectElement || target instanceof HTMLButtonElement) return;
        void submit();
        break;
      default:
        return;
    }
    event.preventDefault();
  }

  onMount(() => {
    dialog.showModal();
    search.focus();
  });

  const instrumentId = (index: number) => `add-track-item-${index}`;
  return (
    <dialog
      ref={dialog}
      class="add-track"
      aria-labelledby="add-track-title"
      onKeyDown={keydown}
      onClose={() => {
        props.close();
        // Closing hands the focus back to what had it; if that was nothing, the score gets it.
        if (document.activeElement === null || document.activeElement === document.body) app.actions.focusScore();
      }}
      onClick={(event) => {
        // A click on the backdrop closes it.
        if (event.target === dialog) dialog.close();
      }}
    >
      <h2 id="add-track-title">{change ? m.changeInstrumentTitle() : m.inspectorAddTrack()}</h2>
      <input
        ref={search}
        id="add-track-search"
        type="search"
        role="combobox"
        aria-expanded="true"
        aria-controls="add-track-instruments"
        aria-activedescendant={items().length > 0 ? instrumentId(active()) : undefined}
        aria-label={m.addTrackSearch()}
        placeholder={m.addTrackSearch()}
        autocomplete="off"
        spellcheck={false}
        value={query()}
        onInput={(event) => {
          setQuery(event.currentTarget.value);
          setActive(0);
        }}
      />
      <div class="add-track-lists">
        <ul
          ref={familyList}
          id="add-track-families"
          class="add-track-list add-track-families"
          role="listbox"
          tabindex="0"
          data-searching={query().trim() !== ""}
          aria-label={m.addTrackFamilies()}
          aria-activedescendant={`add-track-family-${family()}`}
        >
          <For each={families()}>
            {(id) => (
              <li
                id={`add-track-family-${id}`}
                class="add-track-item"
                role="option"
                data-family={id}
                aria-selected={query().trim() === "" && family() === id}
                onClick={() => chooseFamily(id)}
              >
                {familyName(id)}
              </li>
            )}
          </For>
        </ul>
        <ul
          ref={instrumentList}
          id="add-track-instruments"
          class="add-track-list add-track-instruments"
          role="listbox"
          tabindex="0"
          aria-label={m.addTrackInstruments()}
          aria-activedescendant={items().length > 0 ? instrumentId(active()) : undefined}
        >
          <For each={items()}>
            {(item, index) => (
              <li
                id={instrumentId(index())}
                class="add-track-item"
                role="option"
                data-instrument={item.entry.id}
                aria-selected={active() === index()}
                onClick={() => setActive(index())}
                onDblClick={() => void submit()}
              >
                <span>{instrumentName(item.entry)}</span>
                <Show when={item.preset ?? query().trim() !== ""}>
                  <span class="add-track-item-detail">{item.preset ? item.preset.name : familyName(item.entry.family)}</span>
                </Show>
              </li>
            )}
          </For>
          <Show when={items().length === 0 && entries().length > 0}>
            <li class="add-track-none" role="presentation">
              {m.addTrackNone()}
            </li>
          </Show>
        </ul>
      </div>
      <div class="add-track-options">
        <Show when={options().length > 1}>
          <label class="add-track-row">
            <span>{entry() && isDrums(entry()!) ? m.soundPresetKit() : m.soundPresetVariation()}</span>
            <select id="add-track-variation" value={variation()} title={m.soundPresetHint()} onChange={(event) => setVariation(event.currentTarget.value)}>
              <For each={options()}>{([value, label]) => <option value={value} selected={variation() === value}>{label}</option>}</For>
            </select>
          </label>
        </Show>
        <Show when={showAmp()}>
          <label class="add-track-row">
            <span>{m.addTrackAmp()}</span>
            <select id="add-track-amp" value={amp()} onChange={(event) => setAmp(event.currentTarget.value as AmpPreset | "none")}>
              <For each={[...AMP_PRESETS, "none" as const]}>{(preset) => <option value={preset} selected={amp() === preset}>{ampName(preset)}</option>}</For>
            </select>
          </label>
        </Show>
        <label class="add-track-row">
          <span>{m.addTrackName()}</span>
          <input
            id="add-track-name"
            type="text"
            value={name()}
            autocomplete="off"
            onInput={(event) => {
              setName(event.currentTarget.value);
              setNameEdited(true);
            }}
          />
        </label>
        <label class="add-track-row">
          <span>{m.inspectorTrackShortName()}</span>
          <input
            id="add-track-short-name"
            type="text"
            value={shortName()}
            autocomplete="off"
            onInput={(event) => {
              setShortName(event.currentTarget.value);
              setShortEdited(true);
            }}
          />
        </label>
      </div>
      <p class="add-track-help">{change ? m.changeInstrumentHelp() : m.addTrackHelp()}</p>
      <div class="add-track-buttons">
        <button type="button" id="add-track-cancel" onClick={() => dialog.close()}>
          {m.cancel()}
        </button>
        <button type="button" id="add-track-add" class="primary" disabled={busy() || !current()} onClick={() => void submit()}>
          {change ? m.changeInstrumentChange() : m.addTrackAdd()}
        </button>
      </div>
    </dialog>
  );
}

let host: HTMLElement | null = null;

function open(app: AppStore, change?: ChangeTarget, place?: AddPlace): void {
  if (host) return;
  const mount = document.createElement("div");
  mount.id = "add-track-host";
  document.body.append(mount);
  host = mount;
  const dispose = render(
    () => (
      <AddTrackDialog
        app={app}
        change={change}
        place={place}
        close={() => {
          if (host !== mount) return;
          host = null;
          dispose();
          mount.remove();
        }}
      />
    ),
    mount,
  );
}

/** Opens the Add Track dialog (the Edit panel's button, the track overview and the search use
 *  it); with `place`, the track is added above or below another one (#575). */
export function openAddTrack(app: AppStore, place?: AddPlace): void {
  open(app, undefined, place);
}

/** Opens the dialog on the track at the cursor, to give it another instrument (#523). */
export async function openChangeInstrument(app: AppStore): Promise<void> {
  const track = (await editorApi().inspect(true))?.track;
  const first = track?.staves[0]?.id;
  const index = first === undefined ? -1 : app.state.song.tracks.findIndex((t) => t.staves.some((staff) => idText(staff) === first));
  if (!track || index < 0) {
    app.actions.showMessage(m.inspectorNoTarget());
    return;
  }
  open(app, { index, id: track.id, shortName: track.shortName });
}
