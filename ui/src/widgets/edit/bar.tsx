// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The bar's fields: time and key signature, tempo, text, section, repeats, marks and triplet feel.

import { createSignal, For, Show } from "solid-js";
import type { AppStore } from "../../app/store";
import { type BarJson, type ClefJson, type ClefName, JUMP_NAMES, type JumpName, MAX_REPEAT, type SimileName, TARGET_NAMES, type TargetName, type TripletFeel } from "../../bridge/api";
import { m } from "../../i18n";
import { FeelMark } from "./feelmark";
import { Check, keepTyped, Row, SelectField, TextField, Toggles } from "./fields";
import { change, useInspection } from "./inspection";
import { barNumber } from "../../barnumbers";

const KEYS: Array<[string, string]> = Array.from({ length: 15 }, (_, k): [string, string] => {
  const accidentals = k - 7;
  const names = ["C♭", "G♭", "D♭", "A♭", "E♭", "B♭", "F", "C", "G", "D", "A", "E", "B", "F♯", "C♯"];
  return [String(accidentals), `${names[k]} (${accidentals > 0 ? `${accidentals}♯` : accidentals < 0 ? `${-accidentals}♭` : "0"})`];
});

/** The time signatures offered as presets beside the fields. */
const SIGNATURES: Array<[number, number]> = [
  [2, 4],
  [3, 4],
  [4, 4],
  [5, 4],
  [6, 4],
  [3, 8],
  [6, 8],
  [7, 8],
  [9, 8],
  [12, 8],
];

const FEELS: TripletFeel[] = ["none", "triplet8th", "triplet16th", "dotted8th", "dotted16th", "scottish8th", "scottish16th"];

/** The simile signs (#179) and their glyphs in the music font. */
const SIMILES: Array<{ name: SimileName; glyph: string }> = [
  { name: "single", glyph: "\uE500" },
  { name: "double", glyph: "\uE501" },
];

export function BarFields(props: { app: AppStore }) {
  const data = useInspection();
  const bar = (): BarJson | null => data()?.bar ?? null;
  const [scope, setScope] = createSignal<"bar" | "untilNextChange">("untilNextChange");
  return (
    <Show when={bar()} fallback={<p class="pending">{m.inspectorNoTarget()}</p>}>
      {(b) => (
        <div class="edit-fields">
          <p class="edit-bar-title">{m.inspectorBarNumber({ n: barNumber(b().index) })}</p>
          <Row label={m.inspectorTimeSignature()}>
            <span class="edit-pair edit-time">
              <input
                type="number"
                min="1"
                max="32"
                ref={(input) => keepTyped(input, () => b().timeSignature[0])}
                aria-label={m.inspectorBeatsPerBar()}
                onChange={(event) =>
                  void change(props.app, { timeSignature: { value: [Number(event.currentTarget.value), b().timeSignature[1]], scope: scope() } })
                }
              />
              <span>/</span>
              <select
                value={String(b().timeSignature[1])}
                aria-label={m.inspectorBeatUnit()}
                onChange={(event) =>
                  void change(props.app, { timeSignature: { value: [b().timeSignature[0], Number(event.currentTarget.value)], scope: scope() } })
                }
              >
                <For each={[1, 2, 4, 8, 16, 32]}>{(d) => <option value={String(d)}>{d}</option>}</For>
              </select>
              <select
                class="edit-presets"
                data-field="time-presets"
                aria-label={m.inspectorTimePresets()}
                title={m.inspectorTimePresets()}
                value=""
                onChange={(event) => {
                  const [numerator, denominator] = event.currentTarget.value.split("/").map(Number);
                  event.currentTarget.value = "";
                  if (numerator) void change(props.app, { timeSignature: { value: [numerator, denominator], scope: scope() } });
                }}
              >
                <option value="">{m.inspectorTimePresets()}</option>
                <For each={SIGNATURES}>{([n, d]) => <option value={`${n}/${d}`}>{`${n}/${d}`}</option>}</For>
              </select>
            </span>
          </Row>
          <Check label={m.barFreeTime()} value={b().freeTime} onCommit={(freeTime) => void change(props.app, { bar: { freeTime } })} />
          <SelectField
            label={m.inspectorKeySignature()}
            value={String(b().keySignature.accidentals)}
            options={KEYS}
            onCommit={(v) =>
              void change(props.app, { keySignature: { value: { accidentals: Number(v), minor: b().keySignature.minor }, scope: scope() } })
            }
          />
          <Check
            label={m.inspectorMinor()}
            value={b().keySignature.minor}
            onCommit={(minor) =>
              void change(props.app, { keySignature: { value: { accidentals: b().keySignature.accidentals, minor }, scope: scope() } })
            }
          />
          <Show when={b().clef}>
            {(clef) => (
              <SelectField
                label={m.barClef()}
                value={clefKey(clef())}
                options={clefOptions(clef()).map((c): [string, string] => [clefKey(c), clefLabel(c)])}
                onCommit={(key) => {
                  const value = clefOptions(clef()).find((c) => clefKey(c) === key);
                  if (value) void change(props.app, { clef: { value, scope: scope() } });
                }}
              />
            )}
          </Show>
          <SelectField
            label={m.inspectorScope()}
            value={scope()}
            options={[
              ["untilNextChange", m.inspectorScopeUntil()],
              ["bar", m.inspectorScopeBar()],
            ]}
            onCommit={(v) => setScope(v as "bar" | "untilNextChange")}
          />
          <Show when={b().index === 0}>
            <Check label={m.barPickup()} title={m.barPickupHint()} value={b().pickup} onCommit={(pickup) => void change(props.app, { bar: { pickup } })} />
          </Show>
          <Row label={m.inspectorTempo()}>
            <span class="edit-pair">
              <input
                type="number"
                min="20"
                max="400"
                ref={(input) => keepTyped(input, () => b().tempo?.beatsPerMinute ?? 120)}
                onChange={(event) =>
                  void change(props.app, {
                    tempo: {
                      beatsPerMinute: Number(event.currentTarget.value),
                      beatUnit: b().tempo?.beatUnit ?? [1, 4],
                      ramp: b().tempo?.ramp ?? false,
                    },
                  })
                }
              />
              <button
                type="button"
                disabled={b().tempoChangeHere === null}
                title={m.inspectorTempoRemove()}
                aria-label={m.inspectorTempoRemove()}
                onClick={() => void change(props.app, { tempo: null })}
              >
                ×
              </button>
            </span>
          </Row>
          <TextField
            label={m.inspectorTempoText()}
            placeholder={m.inspectorTempoTextHint()}
            value={b().tempoChangeHere !== null ? (b().tempo?.text ?? "") : ""}
            onCommit={(text) => {
              // A text at a bar without a tempo change starts one there, at the tempo in force.
              if (text.trim() === "" && b().tempoChangeHere === null) return;
              void change(props.app, {
                tempo: {
                  beatsPerMinute: b().tempo?.beatsPerMinute ?? 120,
                  beatUnit: b().tempo?.beatUnit ?? [1, 4],
                  ramp: b().tempo?.ramp ?? false,
                  text,
                },
              });
            }}
          />
          <Show when={b().text !== null}>
            <TextField label={m.barText()} value={b().text ?? ""} onCommit={(text) => void change(props.app, { bar: { text } })} />
          </Show>
          <TextField
            label={m.inspectorSection()}
            value={b().section?.name ?? ""}
            onCommit={(name) =>
              void change(props.app, { section: name === "" && !b().section?.letter ? null : { letter: b().section?.letter ?? "", name } })
            }
          />
          <TextField
            label={m.inspectorSectionLetter()}
            value={b().section?.letter ?? ""}
            onCommit={(letter) =>
              void change(props.app, { section: letter === "" && !b().section?.name ? null : { letter, name: b().section?.name ?? "" } })
            }
          />
          <Check label={m.inspectorRepeatStart()} value={b().repeatStart} onCommit={(repeatStart) => void change(props.app, { bar: { repeatStart } })} />
          <Check
            label={m.inspectorRepeatEnd()}
            value={b().repeatEnd !== null}
            onCommit={(on) => void change(props.app, { bar: { repeatEnd: on ? 2 : null } })}
          />
          <Show when={b().repeatEnd !== null}>
            <Row label={m.inspectorRepeatCount()}>
              <input
                type="number"
                min="2"
                max={MAX_REPEAT}
                ref={(input) => keepTyped(input, () => b().repeatEnd ?? 2)}
                onChange={(event) => {
                  const times = Math.round(Number(event.currentTarget.value));
                  const clamped = Number.isFinite(times) ? Math.min(MAX_REPEAT, Math.max(2, times)) : 2;
                  event.currentTarget.value = String(clamped);
                  void change(props.app, { bar: { repeatEnd: clamped } });
                }}
              />
            </Row>
          </Show>
          <Toggles
            label={m.inspectorEndings()}
            items={[1, 2, 3, 4, 5, 6, 7, 8].map((pass) => ({
              text: String(pass),
              title: m.inspectorEndingPass({ pass }),
              pressed: (b().alternateEndings & (1 << (pass - 1))) !== 0,
              onToggle: () => void change(props.app, { bar: { alternateEndings: b().alternateEndings ^ (1 << (pass - 1)) } }),
            }))}
          />
          <Toggles
            label={m.barSimile()}
            items={SIMILES.map(({ name, glyph }) => ({
              text: glyph,
              glyph: true,
              title: name === "single" ? m.barSimileSingle() : m.barSimileDouble(),
              pressed: b().simile === name,
              onToggle: () => void change(props.app, { bar: { simile: b().simile === name ? null : name } }),
            }))}
          />
          <Toggles
            label={m.inspectorMarks()}
            items={TARGET_NAMES.map((name) => ({
              text: targetLabel(name),
              title: targetLabel(name),
              pressed: b().targets.includes(name),
              onToggle: () => {
                const now = b().targets;
                void change(props.app, { bar: { targets: now.includes(name) ? now.filter((t) => t !== name) : [...now, name] } });
              },
            }))}
          />
          <SelectField
            label={m.inspectorJump()}
            value={b().jumps[0] ?? "none"}
            options={[["none", m.inspectorNone()], ...JUMP_NAMES.map((j): [string, string] => [j, jumpLabel(j)])]}
            onCommit={(value) => {
              // The first jump is the one shown; others an imported bar may have stay.
              const rest = b().jumps.slice(1).filter((j) => j !== value);
              void change(props.app, { bar: { jumps: value === "none" ? rest : [value as JumpName, ...rest] } });
            }}
          />
          <Check label={m.inspectorDoubleBar()} value={b().doubleBar} onCommit={(doubleBar) => void change(props.app, { bar: { doubleBar } })} />
          <SelectField
            label={m.inspectorTripletFeel()}
            value={b().tripletFeel}
            options={FEELS.map((f): [string, string] => [f, feelLabel(f)])}
            onCommit={(f) => void change(props.app, { bar: { tripletFeel: f as TripletFeel } })}
          />
          <Show when={feelOf(b())} keyed>
            {(feel) => <FeelMark feel={feel} />}
          </Show>
          <Show when={b().groove !== null && b().tripletFeel !== "none"}>
            <p class="pending edit-hint" data-field="groove-overrides">
              {m.inspectorGrooveOverrides({ feel: feelLabel(b().tripletFeel) })}
            </p>
          </Show>
        </div>
      )}
    </Show>
  );
}

/** The clefs offered (#177); a bar with another one (say, an alto clef with an 8 below) shows that
 *  one too. */
const CLEFS: ClefJson[] = [
  ...[0, -1, 1, -2, 2].map((octaves): ClefJson => ({ name: "treble", octaves })),
  ...[0, -1, 1, -2, 2].map((octaves): ClefJson => ({ name: "bass", octaves })),
  { name: "alto", octaves: 0 },
  { name: "tenor", octaves: 0 },
];

const clefKey = (clef: ClefJson): string => `${clef.name} ${clef.octaves}`;

const clefOptions = (now: ClefJson): ClefJson[] => (CLEFS.some((c) => clefKey(c) === clefKey(now)) ? CLEFS : [now, ...CLEFS]);

const clefLabel = ({ name, octaves }: ClefJson): string => {
  const names: Record<ClefName, () => string> = {
    treble: m.clefTreble,
    bass: m.clefBass,
    alto: m.clefAlto,
    tenor: m.clefTenor,
    neutral: m.clefNeutral,
  };
  const clef = names[name]();
  // Beyond two octaves the 15 is still what is drawn.
  const sign = Math.abs(octaves) === 1 ? 8 : 15;
  if (octaves === 0) return clef;
  return octaves < 0 ? m.clefSignBelow({ clef, sign }) : m.clefSignAbove({ clef, sign });
};

/** The feel whose mark is shown: none for an even one. */
const feelOf = (bar: BarJson) => (bar.tripletFeel === "none" ? null : bar.tripletFeel);

const targetLabel = (t: TargetName): string =>
  ({
    segno: m.markSegno(),
    segnoSegno: m.markSegnoSegno(),
    coda: m.markCoda(),
    doubleCoda: m.markDoubleCoda(),
    fine: m.markFine(),
  })[t];

const jumpLabel = (j: JumpName): string =>
  ({
    daCapo: m.jumpDaCapo(),
    daCapoAlFine: m.jumpDaCapoAlFine(),
    daCapoAlCoda: m.jumpDaCapoAlCoda(),
    daCapoAlDoubleCoda: m.jumpDaCapoAlDoubleCoda(),
    dalSegno: m.jumpDalSegno(),
    dalSegnoAlFine: m.jumpDalSegnoAlFine(),
    dalSegnoAlCoda: m.jumpDalSegnoAlCoda(),
    dalSegnoAlDoubleCoda: m.jumpDalSegnoAlDoubleCoda(),
    dalSegnoSegno: m.jumpDalSegnoSegno(),
    dalSegnoSegnoAlFine: m.jumpDalSegnoSegnoAlFine(),
    dalSegnoSegnoAlCoda: m.jumpDalSegnoSegnoAlCoda(),
    dalSegnoSegnoAlDoubleCoda: m.jumpDalSegnoSegnoAlDoubleCoda(),
    daCoda: m.jumpDaCoda(),
    daDoubleCoda: m.jumpDaDoubleCoda(),
  })[j];

const feelLabel = (f: TripletFeel): string =>
  ({
    none: m.inspectorNone(),
    triplet8th: m.inspectorFeelTriplet8th(),
    triplet16th: m.inspectorFeelTriplet16th(),
    dotted8th: m.inspectorFeelDotted8th(),
    dotted16th: m.inspectorFeelDotted16th(),
    scottish8th: m.inspectorFeelScottish8th(),
    scottish16th: m.inspectorFeelScottish16th(),
  })[f];
