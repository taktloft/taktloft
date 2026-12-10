// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The logo (#496): a guitar pick with a treble clef cut out of it, the clef drawn much larger
// than the pick so only its curl and stem fit. One colour, so it follows the accent colour like
// the rest of the app. This file is the one source of its shape: the start page and the
// favicon draw it from here, and `ui/scripts/logo.mjs` writes the icon files from it.
//
// The clef is Bravura's G clef (U+E050, SIL OFL 1.1, crates/layout/fonts/Bravura-OFL.txt) in
// font units (y up), placed with CLEF_TRANSFORM in the pick's 64 x 64 box.

/** The pick's outline, in a 64 x 64 box. */
export const PICK_PATH = "M32 61C24 53 5 34 5 19C5 9 14 4 32 4C50 4 59 9 59 19C59 34 40 53 32 61Z";

/** Bravura's G clef, in font units. */
export const CLEF_PATH =
  "M376 415C374 427 376 428 382 434C398 449 419 470 438 491C522 583 572 702 572 815C572 902 548 988 507 1048C492 1070 466 1098 455 1098C441 1098 410 1072 390 1050C316 968 292 843 292 739C292 681 299 616 306 575C308 563 309 561 297 551C233 498 164 437 112 373C43 287 0 194 0 87C0 -87 119 -252 364 -252C387 -252 413 -250 433 -246C444 -244 446 -243 448 -255C460 -322 475 -409 475 -456C475 -604 375 -622 316 -622C262 -622 236 -606 236 -593C236 -586 245 -583 268 -576C299 -567 335 -540 335 -482C335 -427 300 -380 239 -380C172 -380 132 -433 132 -495C132 -560 171 -658 322 -658C389 -658 519 -628 519 -458C519 -401 501 -306 490 -244C488 -232 489 -233 503 -227C604 -187 671 -102 671 11C671 139 577 252 430 252C404 252 404 252 401 270ZM470 943C503 943 530 916 530 861C530 792 497 728 419 650C403 634 379 611 356 591C349 585 345 586 343 599C339 625 337 659 337 691C337 847 409 943 470 943ZM361 262C364 243 364 244 346 238C258 208 201 129 201 44C201 -46 248 -110 316 -133C324 -136 336 -139 343 -139C351 -139 355 -134 355 -128C355 -121 347 -118 340 -115C298 -97 268 -54 268 -8C268 49 307 92 368 109C384 113 386 112 388 101L438 -197C440 -208 439 -208 424 -211C408 -214 388 -216 368 -216C193 -216 80 -119 80 20C80 79 90 158 173 252C233 319 279 356 326 394C336 402 338 401 340 390ZM430 103C428 115 429 118 441 117C522 110 589 42 589 -46C589 -109 551 -160 495 -188C483 -194 481 -194 479 -182Z";

/** Places the clef in the pick's box: about 1.5 times the pick's height, so it runs off the edges. */
export const CLEF_TRANSFORM = "translate(5 44) scale(0.085 -0.085)";

/**
 * Where the pick sits in the app icon's 64 x 64 tile: 72% of the tile's height (the pick fills
 * 57 of its box's 64 units), centred across and 3% of the tile lower than centred, because the
 * pick's wide top makes it look high when its box is centred (owner's choice, 2026-12-10).
 */
const PICK_SCALE = 0.72 / (57 / 64);
const PICK_X = (64 - 64 * PICK_SCALE) / 2;
const PICK_Y = PICK_X + 0.03 * 64;
export const PICK_IN_TILE = `translate(${round(PICK_X)} ${round(PICK_Y)}) scale(${round(PICK_SCALE)})`;

/** The tile's corner radius, in the 64 x 64 box. */
export const TILE_RADIUS = 14.4;

function round(n: number): number {
  return Math.round(n * 1000) / 1000;
}

/**
 * The app icon, as SVG markup in a 64 x 64 box: the pick in `pick` colour on a rounded tile in
 * `tile` colour (the accent and the text colour on it; any CSS colour, `var(--primary)` too).
 * `id` names the mask; it must be unique in the document the markup goes into.
 */
export function logoSvg(tile: string, pick: string, id: string): string {
  return (
    `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">` +
    `<mask id="${id}"><path d="${PICK_PATH}" fill="#fff"/>` +
    `<path transform="${CLEF_TRANSFORM}" d="${CLEF_PATH}" fill="#000"/></mask>` +
    `<rect width="64" height="64" rx="${TILE_RADIUS}" style="fill:${tile}"/>` +
    `<g transform="${PICK_IN_TILE}"><rect width="64" height="64" mask="url(#${id})" style="fill:${pick}"/></g></svg>`
  );
}
