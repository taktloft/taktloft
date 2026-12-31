// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

// The triplet menu.

import { m } from "../i18n";
import { PopMenu } from "./popmenu";

/** The choices for the beats the triplet command acts on (issue #338, point 8): eighth
 * triplets (3, also `T`), 16th triplets (6), or straight; the current one checked (none when
 * the beats differ). Opened by the toolbar's "Triplet" and as the grid's context menu. `T` goes
 * back to straight from a triplet. */
export function TripletMenu(props: {
  doc: Document;
  at: { x: number; y: number };
  anchor?: HTMLElement | undefined;
  current: number | null;
  straight: number;
  onPick: (division: number) => void;
  onClose: () => void;
}) {
  const isTriplet = () => props.current === 3 || props.current === 6;
  const item = (division: number, label: string) => ({ id: String(division), label, checked: props.current === division });
  return (
    <PopMenu
      doc={props.doc}
      label={m.drumGridTriplet()}
      at={props.at}
      anchor={props.anchor}
      items={[
        { ...item(3, m.drumGridEighthTriplets()), ...(isTriplet() ? {} : { key: "T" }) },
        item(6, m.drumGridSixteenthTriplets()),
        { ...item(0, m.drumGridStraightBeat({ n: props.straight / 4 })), separated: true, ...(isTriplet() ? { key: "T" } : {}) },
      ]}
      onPick={(id) => props.onPick(Number(id))}
      onClose={props.onClose}
    />
  );
}
