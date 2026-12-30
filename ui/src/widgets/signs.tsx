// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

// The signs on the Edit panel's tiles (#205): characters of the music font (Bravura, SMuFL), the
// short words a score itself uses ("P.M."), and small drawings for what the font has no character
// for. All of them are vectors, so they are sharp at every interface size. Each is as wide as its
// ink and shrinks when its tile is narrower. Drawn only: the tile has the name.

import { createMemo, createSignal, type JSX, Show } from "solid-js";
import type { ClefJson } from "../bridge/api";

const MUSIC = "100px Bravura";
const WORDS = '600 100px "Noto Sans", Inter, system-ui, sans-serif';

const [fontsReady, setFontsReady] = createSignal(false);
let fontsAsked = false;
/** The ink can only be measured once the font is there. */
function askForFonts(): void {
  if (fontsAsked) return;
  fontsAsked = true;
  void Promise.allSettled([document.fonts.load(MUSIC, "\uE050"), document.fonts.load(WORDS, "P")]).then(() => setFontsReady(true));
}

let canvas: CanvasRenderingContext2D | null = null;
const boxes = new Map<string, readonly [x: number, y: number, width: number, height: number]>();

/** The ink of `text` at 100 px, with a little room around it. */
function inkBox(text: string, font: string) {
  const key = `${font}|${text}`;
  let box = boxes.get(key);
  if (!box) {
    canvas ??= document.createElement("canvas").getContext("2d");
    if (!canvas) return [0, -100, 100, 100] as const;
    canvas.font = font;
    const ink = canvas.measureText(text);
    box = [
      -ink.actualBoundingBoxLeft - 3,
      -ink.actualBoundingBoxAscent - 3,
      ink.actualBoundingBoxRight + ink.actualBoundingBoxLeft + 6,
      ink.actualBoundingBoxAscent + ink.actualBoundingBoxDescent + 6,
    ];
    boxes.set(key, box);
  }
  return box;
}

/** `text` at `size` px, centred on its ink rather than on its line of text. */
function Ink(props: { text: string; font: string; size: number }): JSX.Element {
  askForFonts();
  const box = createMemo(() => (fontsReady() ? inkBox(props.text, props.font) : null));
  return (
    <Show when={box()}>
      {(b) => (
        <svg class="sign" viewBox={b().join(" ")} width={(b()[2] * props.size) / 100} height={(b()[3] * props.size) / 100} aria-hidden="true">
          <text fill="currentColor" style={{ font: props.font }}>
            {props.text}
          </text>
        </svg>
      )}
    </Show>
  );
}

const glyph = (text: string, size: number) => () => <Ink text={text} font={MUSIC} size={size} />;
const word = (text: string, size = 11.5, slant = "italic ") => () => <Ink text={text} font={slant + WORDS} size={size} />;

/** A drawing of lines, 24 × 18. */
const lines = (children: () => JSX.Element, width = 24) => () => (
  <svg class="sign" viewBox={`0 0 ${width} 18`} width={width} height="18" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" aria-hidden="true">
    {children()}
  </svg>
);
const path = (d: string, width?: number) => lines(() => <path d={d} />, width);
/** Letters in a drawing. */
const Small = (props: { text: string; x: number; y: number; size: number }) => (
  <text x={props.x} y={props.y} text-anchor="middle" fill="currentColor" stroke="none" style={{ font: `600 ${props.size}px "Noto Sans", Inter, system-ui, sans-serif` }}>
    {props.text}
  </text>
);

/** The bracket of a tuplet with its number. */
const tuplet = (n: number) =>
  lines(() => (
    <>
      <path d="M2 12V7h5M22 12V7h-5" />
      <Small text={String(n)} x={12} y={11} size={11} />
    </>
  ));

const SCRAPE = "M3 4l3 3-3 1 4 2-2 2 5 1-1 2 5 0M12 6l9 7M17 13h4v-4";

const SIGNS = {
  whole: glyph("\uE1D2", 24),
  half: glyph("\uE1D3", 22),
  quarter: glyph("\uE1D5", 22),
  eighth: glyph("\uE1D7", 22),
  sixteenth: glyph("\uE1D9", 22),
  thirtySecond: glyph("\uE1DB", 20),
  sixtyFourth: glyph("\uE1DD", 17),
  rest: glyph("\uE4E5", 22),
  dot: glyph("\uE1E7", 44),
  doubleDot: glyph("\uE1E7\uE1E7", 38),
  tie: path("M3 7c5 7 13 7 18 0"),
  triplet: tuplet(3),
  quintuplet: tuplet(5),
  sextuplet: tuplet(6),
  septuplet: tuplet(7),
  anyTuplet: lines(
    () => (
      <>
        <path d="M2 12V7h3M26 12V7h-3" />
        <Small text="7:4" x={14} y={11} size={10} />
      </>
    ),
    28,
  ),
  nestedTuplet: lines(
    () => (
      <>
        <path d="M2 7V3h8M26 7V3h-8M7 16v-4h4M21 16v-4h-4" />
        <Small text="5" x={14} y={6.5} size={8} />
        <Small text="3" x={14} y={15.5} size={8} />
      </>
    ),
    28,
  ),
  slash: glyph("\uE101", 24),

  palmMute: word("P.M."),
  hammerPull: lines(() => (
    <>
      <path d="M3 15c5-7 13-7 18 0" />
      <Small text="H" x={12} y={7} size={9} />
    </>
  )),
  slide: path("M4 14 20 4"),
  bend: lines(() => (
    <>
      <path d="M4 16c8 0 11-4 11-11M12 8l3-4 3 4" />
      <Small text="1" x={21} y={10} size={9} />
    </>
  )),
  vibrato: glyph("\uEAB2\uEAB2", 46),
  letRing: word("let ring", 10),
  dead: glyph("\uE0A9", 34),
  ghost: word("(g)", 13, ""),
  grace: glyph("\uE560", 26),
  harmonic: glyph("\uE0DB", 32),
  pinchHarmonic: word("P.H."),
  tap: word("T"),
  tremolo: glyph("\uE222", 22),
  fadeIn: lines(() => <path d="M2 9l20-5v10z" fill="currentColor" />),
  fadeOut: lines(() => <path d="M2 4l20 5-20 5z" fill="currentColor" />),
  volumeSwell: lines(() => <path d="M1 9l11-5 11 5-11 5z" fill="currentColor" />),
  whammy: path("M3 4h4l5 10 5-10h4"),
  legatoSlide: path("M5 16 19 9M4 7c5-6 11-6 16-1"),
  release: path("M3 4c9 0 13 4 13 11M13 12l3 4 3-4"),
  preBend: lines(() => (
    <>
      <path d="M9 16V4M6 7l3-4 3 4" />
      <Small text="1" x={17} y={10} size={9} />
    </>
  )),
  wideVibrato: glyph("\uEAB3\uEAB3", 40),
  artificialHarmonic: word("A.H."),
  legatoSlur: lines(
    () => (
      <>
        <path d="M2 13c7-10 17-10 24 0" />
        <path d="M4 16h.01M14 16h.01M24 16h.01" stroke-width="2.4" />
      </>
    ),
    28,
  ),
  ringBreak: lines(() => (
    <>
      <path d="M2 9h12" stroke-dasharray="3 3" />
      <path d="M17 4v10" />
    </>
  )),
  pedal: path("M2 4v9h20V4"),
  pedalDown: path("M4 4v9h18"),
  pedalChange: path("M2 13h6l4-8 4 8h6"),
  pedalUp: path("M2 13h18V4"),
  finger1: glyph("\uED11", 42),
  finger2: glyph("\uED12", 42),
  finger3: glyph("\uED13", 42),
  finger4: glyph("\uED14", 42),
  finger5: glyph("\uED15", 42),
  whammyDip: path("M3 4h6l3 8 3-8h6"),
  whammyQuarter: lines(() => (
    <>
      <path d="M2 5h4l3 6 3-6h2" />
      <Small text="¼" x={20} y={10} size={10} />
    </>
  )),
  barVibrato: path("M3 3h4l5 6 5-6h4M4 14q2-3 4 0t4 0t4 0t4 0"),
  barVibratoWide: path("M3 2h4l5 5 5-5h4M3 14q3-7 6 0t6 0t6 0"),
  scrapeDown: path(SCRAPE),
  scrapeUp: lines(() => (
    <g transform="matrix(1 0 0 -1 0 18)">
      <path d={SCRAPE} />
    </g>
  )),
  golpeFinger: glyph("\uE842", 40),
  golpeThumb: lines(() => (
    <>
      <rect x="6" y="3" width="12" height="12" />
      <Small text="p" x={12} y={12} size={9} />
    </>
  )),

  strokeDown: glyph("\uE610", 28),
  strokeUp: glyph("\uE612", 28),
  brushDown: path("M12 2v14M8 12l4 4 4-4"),
  brushUp: path("M12 16V2M8 6l4-4 4 4"),
  arpeggioDown: path("M12 1c-4 2 4 3 0 5s4 3 0 5v4M9 13l3 3 3-3"),
  arpeggioUp: path("M12 17c-4-2 4-3 0-5s4-3 0-5V3M9 5l3-3 3 3"),
  rasgueado: word("rasg."),

  accent: glyph("\uE4A0", 32),
  staccato: glyph("\uE4A2", 48),
  crescendo: path("M22 4 2 9l20 5"),
  decrescendo: path("M2 4l20 5-20 5"),
  fermata: glyph("\uE4C0", 24),
  octaveUp: glyph("\uE511", 22),
  trill: glyph("\uE566", 22),
  heavyAccent: glyph("\uE4AC", 30),
  tenuto: glyph("\uE4A4", 26),
  fermataShort: glyph("\uE4C4", 24),
  fermataLong: glyph("\uE4C6", 24),
  octaveDown: glyph("\uE51C", 22),
  twoOctavesUp: glyph("\uE515", 22),
  twoOctavesDown: glyph("\uE51D", 20),

  ppp: glyph("\uE52A", 20),
  pp: glyph("\uE52B", 20),
  p: glyph("\uE520", 20),
  mp: glyph("\uE52C", 20),
  mf: glyph("\uE52D", 20),
  f: glyph("\uE522", 20),
  ff: glyph("\uE52F", 20),
  fff: glyph("\uE530", 20),

  repeatStart: glyph("\uE040", 19),
  repeatEnd: glyph("\uE041", 19),
  simile: glyph("\uE500", 24),
  doubleSimile: glyph("\uE501", 24),
  doubleBar: glyph("\uE031", 19),
  segno: glyph("\uE047", 18),
  segnoSegno: glyph("\uE047\uE047", 15),
  coda: glyph("\uE048", 17),
  doubleCoda: glyph("\uE048\uE048", 14),
  dalSegno: word("D.S."),
  dalSegnoSegno: word("D.S.S.", 10),
  daCapo: word("D.C."),
  fine: word("Fine"),
  toCoda: word("To", 10),
} as const;

export type SignName = keyof typeof SIGNS;

export function Sign(props: { name: SignName }): JSX.Element {
  return <>{SIGNS[props.name]()}</>;
}

// ---- The bar's signatures as they stand on the staff --------------------------------------

/** Five lines with music on them. In staff spaces from the top line down; a character of the font
 *  is 4 of them high. */
function Staff(props: { width: number; above?: number; below?: number; children: JSX.Element }): JSX.Element {
  const [above, below] = [props.above ?? 2.6, props.below ?? 6.6];
  return (
    <svg class="sign-staff" viewBox={`${-props.width / 2} ${-above} ${props.width} ${above + below}`} aria-hidden="true">
      <path d={[0, 1, 2, 3, 4].map((y) => `M-40 ${y}H40`).join("")} stroke="var(--border-strong)" stroke-width="0.14" />
      {props.children}
    </svg>
  );
}

const Mark = (props: { text: string; x?: number; y: number }) => (
  <text x={props.x ?? 0} y={props.y} text-anchor="middle" fill="currentColor" style={{ font: "4px Bravura" }}>
    {props.text}
  </text>
);

const digits = (n: number): string => [...String(n)].map((d) => String.fromCharCode(0xe080 + Number(d))).join("");

export function TimeSign(props: { time: readonly [number, number] }): JSX.Element {
  return (
    <Staff width={16}>
      <Mark text={digits(props.time[0])} y={1} />
      <Mark text={digits(props.time[1])} y={3} />
    </Staff>
  );
}

/** The lines and spaces of the accidentals in a treble clef, in half spaces from the top line. */
const SHARPS = [0, 3, -1, 2, 5, 1, 4];
const FLATS = [4, 1, 5, 2, 6, 3, 7];

export function KeySign(props: { accidentals: number }): JSX.Element {
  const marks = () => (props.accidentals > 0 ? SHARPS : FLATS).slice(0, Math.abs(props.accidentals));
  return (
    <Staff width={16}>
      {marks().map((at, k, all) => (
        <Mark text={props.accidentals > 0 ? "\uE262" : "\uE260"} x={(k - (all.length - 1) / 2) * 1.15} y={at / 2} />
      ))}
    </Staff>
  );
}

/** Each clef by how many octaves away it is read (from two below to two above), and its line. */
const CLEF_SIGNS: Record<ClefJson["name"], { signs: string[]; line: number }> = {
  treble: { signs: ["\uE051", "\uE052", "\uE050", "\uE053", "\uE054"], line: 3 },
  bass: { signs: ["\uE063", "\uE064", "\uE062", "\uE065", "\uE066"], line: 1 },
  alto: { signs: ["\uE05C"], line: 2 },
  tenor: { signs: ["\uE05C"], line: 1 },
  neutral: { signs: ["\uE069"], line: 2 },
};

/** `listed`: narrower, with room for an 8 or 15 on both sides, so that all clefs are of one size. */
export function ClefSign(props: { clef: ClefJson; listed?: boolean }): JSX.Element {
  const clef = () => CLEF_SIGNS[props.clef.name];
  const sign = () => clef().signs[Math.max(0, Math.min(4, props.clef.octaves + 2))] ?? clef().signs[0] ?? "";
  return (
    <Staff width={props.listed ? 10 : 16} above={props.listed ? 3.6 : undefined} below={props.listed ? 7.6 : undefined}>
      <Mark text={sign()} y={clef().line} />
    </Staff>
  );
}

