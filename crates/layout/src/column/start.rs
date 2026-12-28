// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a system shows before its first column (clefs, key signature, opening bar line).

use super::*;

/// What a system shows before its first column when that is not the first of the song: the
/// system's opening bar line, the clefs, and the key signature in force (the one of the
/// previous bar; a change at this very bar is drawn by the column itself). Also the volta
/// bracket if an ending continues from the previous system. No hit-test data.
pub(crate) fn lay_out_start(cx: &Context, index: usize) -> Column {
    let serif = cx.layout.style().choice(Choice::Font) == "serif";
    with_typeface(serif, || start_of_system(cx, index))
}

fn start_of_system(cx: &Context, index: usize) -> Column {
    let starts = cx.layout.starts();
    let mut builder = Builder {
        cx,
        index,
        t0: starts[index],
        t1: starts[index + 1],
        t_end: starts[index + 1],
        bars: Vec::new(),
        slots: Vec::new(),
        events: Vec::new(),
        heads: Vec::new(),
        frets: Vec::new(),
        shapes: Vec::new(),
        tails: Vec::new(),
        grace_shapes: Vec::new(),
        groups: Vec::new(),
        display: DisplayList::default(),
        runs: Vec::new(),
        begins_system: false,
    };
    builder.collect_bars();
    builder.collect_slots();
    let key = start_key(cx.score, index);
    let header = Header {
        clef_x: START_CLEF_X,
        key_x: START_CLEF_X + CLEF_WIDTH,
        time_x: 0.0,
        repeat_x: None,
        width: start_width(key),
        show_clef: true,
        key,
        time: None,
        free: false,
    };
    let layout = cx.layout;
    for (k, staff) in layout.staves.iter().copied().enumerate() {
        builder.row(k, Row::Notes);
        builder.draw_clef_and_key(staff, &header);
        let bottom = layout.bar_line_bottom(k);
        builder.bar_line(k, THIN_BAR / 2.0, bottom, THIN_BAR, color::BAR_LINE);
    }
    builder.draw_braces();
    builder.draw_continued_octave_signs(header.width);
    // An ending that began in an earlier system goes on above the clef and key.
    let master = &cx.score.master_bars;
    if let Some(y) = layout.system_lanes().volta
        && master[index].alternate_endings != 0
        && index
            .checked_sub(1)
            .is_some_and(|p| master[p].alternate_endings == master[index].alternate_endings)
    {
        builder.row(0, Row::Volta);
        builder
            .display
            .line(0.0, y, header.width, y, form::VOLTA_LINE, color::INK);
    }
    Column {
        width: header.width,
        fixed: header.width,
        ..builder.finish()
    }
}

/// The key signature drawn at the start of a system that begins with master bar `index`.
fn start_key(score: &Score, index: usize) -> Option<KeySignature> {
    let key = score.master_bars[index.checked_sub(1)?].key_signature;
    (key.accidentals != 0).then_some(key)
}

fn start_width(key: Option<KeySignature>) -> f32 {
    START_CLEF_X + CLEF_WIDTH + key.map_or(0.0, key_signature_width) + 0.4
}

/// How wide the start of a system with master bar `index` first is ([`lay_out_start`]).
pub(crate) fn start_width_of(score: &Score, index: usize) -> f32 {
    start_width(start_key(score, index))
}
