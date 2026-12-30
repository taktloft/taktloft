// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stacking the staves: [`Layout::new`].

use super::*;
use crate::column::chords::ChordLook;
use crate::lanes::*;
use crate::line::Line;

/// The grand staves among the drawn staves: a track with several staves, all of them
/// five-line staves of standard notation (a piano). Their bar lines are joined
/// ([`StaffLayout::joined`]); returns the first and the last drawn staff of each, for its
/// brace.
pub(super) fn grand_staves(
    model_staves: &[ModelStaff],
    staves: &mut [StaffLayout],
) -> Vec<(usize, usize)> {
    let mut braces = Vec::new();
    let mut start = 0;
    while start < model_staves.len() {
        let track = model_staves[start].track;
        let end = start
            + model_staves[start..]
                .iter()
                .take_while(|m| m.track == track)
                .count();
        let group = &model_staves[start..end];
        let drawn: Option<Vec<usize>> = group
            .iter()
            .map(|m| match (m.standard, m.tab) {
                (Some(k), None) if staves[k].kind == StaffKind::Standard => Some(k),
                _ => None,
            })
            .collect();
        if let Some(drawn) = drawn.filter(|d| d.len() >= 2) {
            for &k in &drawn[..drawn.len() - 1] {
                staves[k].joined = true;
            }
            braces.push((drawn[0], drawn[drawn.len() - 1]));
        }
        start = end;
    }
    braces
}

/// Whether a tab staff draws its rhythm: `HideTabRhythm` is about a tab under standard
/// notation, `TabStems` about one that stands alone.
pub(crate) fn tab_rhythm(style: &Stylesheet, has_standard: bool) -> bool {
    if has_standard {
        !style.switch(Switch::HideTabRhythm)
    } else {
        style.switch(Switch::TabStems)
    }
}

impl Layout {
    /// Stacks the staves of `score`; lays out no columns yet.
    pub fn new(score: &Score, options: Options) -> Layout {
        let mut model_staves = Vec::new();
        let mut staves = Vec::new();
        let mut lanes = Vec::new();
        // The top of what the first staff needs above it.
        let mut first_edge = None;
        let mut y = 0.0;
        // How far the notes of the first staff reach above it.
        let mut first_reach = 0.0f32;
        let shape = SystemShape::of(score, &options);
        let style = &score.stylesheet;
        let chord_look = ChordLook::above(style);
        let lyric_line = LYRIC_LINE * style.text_size(TextStyle::Lyrics);
        for (track_index, track) in score.tracks.iter().enumerate() {
            if !options.shows_track(track_index, score.tracks.len()) {
                continue;
            }
            let kind = track.instrument.kind;
            let track_top = y;
            for (staff_index, staff) in track.staves.iter().enumerate() {
                let model = model_staves.len() as u16;
                let mut entry = ModelStaff {
                    track: track_index,
                    staff: staff_index,
                    id: staff.id,
                    kind,
                    standard: None,
                    tab: None,
                    slash: None,
                    has_regions: !staff.regions.is_empty(),
                    octave_up: track.instrument.written_octave_up(),
                    has_pedal: track.instrument.has_pedal(),
                };
                let fretted = kind == InstrumentKind::Fretted && !staff.tuning.is_empty();
                // The track's choice of notation (issue #141); only fretted staves have tab.
                let shown = track.notation.shown(fretted);
                let (show_standard, show_tab) = (shown.standard, shown.tab);
                // One staff of slashes for a grand staff, above it.
                let show_slash = shown.slash && (staff_index == 0 || !show_standard);
                let uses = Uses::of(staff, style);
                // The chords of the first staff go above the system's lanes; those of the
                // others get room above their own top staff, inside its band.
                let mut chord_lanes = Lanes::default();
                let chord_kinds = shape.chord_kinds(model.into());
                if chord_kinds != 0 && model != 0 {
                    let (_, _, top) = stack_chords(chord_kinds, &chord_look, 0.0);
                    let (name, diagram, _) = stack_chords(chord_kinds, &chord_look, y - top);
                    chord_lanes.chord_name = name;
                    chord_lanes.chord_diagram = diagram;
                    y -= top;
                }
                // The free text goes above all that; `y` is the top of its staff from here on.
                let mut text = None;
                if uses.text {
                    first_edge.get_or_insert(y);
                    text = Some(y + FREE_TEXT_BASELINE);
                    y += FREE_TEXT_LANE;
                }
                // The fermatas are right above the staff's own marks.
                let mut fermata = None;
                if shape.fermatas {
                    first_edge.get_or_insert(y);
                    fermata = Some(y + FERMATA_BASELINE);
                    y += FERMATA_LANE;
                }
                if show_slash {
                    first_edge.get_or_insert(y);
                    let alone = !show_standard && !show_tab;
                    let mut staff_lanes = Lanes::default();
                    if alone {
                        let edge;
                        (staff_lanes, edge) = uses.stack(0.0);
                        y -= edge;
                        staff_lanes.shift(y);
                    }
                    let top = y + ABOVE_SLASH;
                    staff_lanes.text = text.take();
                    staff_lanes.fermata = fermata.take();
                    staff_lanes.chord_name = chord_lanes.chord_name.take();
                    staff_lanes.chord_diagram = chord_lanes.chord_diagram.take();
                    entry.slash = Some(staves.len());
                    staves.push(StaffLayout {
                        kind: StaffKind::Slash,
                        model,
                        top,
                        lines: 5,
                        line_spacing: 1.0,
                        joined: false,
                    });
                    y = top + 4.0 + BELOW_SLASH;
                    if alone && uses.dynamics {
                        staff_lanes.dynamics = Some(y + DYNAMICS_TAB_BASELINE);
                        y += DYNAMICS_TAB_LANE;
                    }
                    if alone && uses.lyric_lines > 0 {
                        staff_lanes.lyrics = Some(y + LYRIC_BASELINE);
                        staff_lanes.lyric_lines = uses.lyric_lines;
                        y += f32::from(uses.lyric_lines) * lyric_line;
                    }
                    lanes.push(staff_lanes);
                }
                let octaves = show_standard && kind != InstrumentKind::Drums;
                let mut octave_above = None;
                if uses.octave_above && octaves {
                    first_edge.get_or_insert(y);
                    octave_above = Some(y + OCTAVE_BASELINE);
                    y += OCTAVE_LANE;
                }
                if show_standard {
                    // The skyline: how far the song's notes reach beyond the lines.
                    let (reach_above, reach_below) = if kind == InstrumentKind::Drums {
                        (0.0, 0.0)
                    } else {
                        notation::pitch_reach(
                            all_bars(staff),
                            &staff.tuning,
                            staff.capo_fret,
                            entry.octave_up,
                        )
                    };
                    let above = if kind == InstrumentKind::Drums {
                        ABOVE_PERCUSSION
                    } else {
                        ABOVE_STANDARD.max(reach_above + REACH_MARGIN)
                    };
                    let mut below = BELOW_STANDARD.max(reach_below + REACH_MARGIN);
                    // The octave signs below the staff, and what comes after them.
                    let mut under = (reach_below + REACH_MARGIN).max(DYNAMICS_CLEAR);
                    let octave_below = (uses.octave_below && octaves).then(|| {
                        let baseline = under + OCTAVE_BASELINE;
                        under += OCTAVE_LANE;
                        below = below.max(under);
                        baseline
                    });
                    // Dynamics right under the notes, inside the room below the staff when
                    // it is enough.
                    let dynamics = uses.dynamics.then(|| {
                        let baseline = under + DYNAMICS_BASELINE;
                        below = below.max(baseline + DYNAMICS_DESCENT);
                        baseline
                    });
                    if staves.is_empty() {
                        first_reach = reach_above;
                    }
                    // Without tab, the techniques go above the five-line staff.
                    let (staff_lanes, height) = if show_tab {
                        (Lanes::default(), 0.0)
                    } else {
                        let (lanes, edge) = uses.stack(0.0);
                        (lanes, -edge)
                    };
                    let top = y + above + height;
                    let mut staff_lanes = staff_lanes;
                    staff_lanes.shift(top - above);
                    staff_lanes.text = text.take();
                    staff_lanes.fermata = fermata.take();
                    staff_lanes.chord_name = chord_lanes.chord_name.take();
                    staff_lanes.chord_diagram = chord_lanes.chord_diagram.take();
                    // Lyrics go below the standard notation when it is shown (below the
                    // tab it would be too far from the notes), else below the tab.
                    staff_lanes.octave_above = octave_above;
                    staff_lanes.octave_below = octave_below.map(|baseline| top + 4.0 + baseline);
                    staff_lanes.dynamics = dynamics.map(|baseline| top + 4.0 + baseline);
                    let lyrics_room = f32::from(uses.lyric_lines) * lyric_line;
                    if uses.lyric_lines > 0 {
                        staff_lanes.lyrics = Some(top + 4.0 + below + LYRIC_BASELINE);
                        staff_lanes.lyric_lines = uses.lyric_lines;
                    }
                    entry.standard = Some(staves.len());
                    staves.push(StaffLayout {
                        kind: if kind == InstrumentKind::Drums {
                            StaffKind::Percussion
                        } else {
                            StaffKind::Standard
                        },
                        model,
                        top,
                        lines: 5,
                        line_spacing: 1.0,
                        joined: false,
                    });
                    lanes.push(staff_lanes);
                    first_edge.get_or_insert(y);
                    y = top + 4.0 + below + lyrics_room;
                }
                if show_tab {
                    let lines = staff.tuning.len().min(12) as u8;
                    let top = y + ABOVE_TAB + uses.height();
                    let (staff_lanes, _) = uses.stack(top - ABOVE_TAB);
                    entry.tab = Some(staves.len());
                    let tab = StaffLayout {
                        kind: StaffKind::Tab,
                        model,
                        top,
                        lines,
                        line_spacing: TAB_LINE_SPACING,
                        joined: false,
                    };
                    first_edge.get_or_insert(y);
                    let rhythm = tab_rhythm(style, entry.standard.is_some());
                    y = tab.bottom() + if rhythm { BELOW_TAB } else { BELOW_TAB_PLAIN };
                    let mut staff_lanes = staff_lanes;
                    staff_lanes.text = text.take();
                    staff_lanes.fermata = fermata.take();
                    staff_lanes.chord_name = chord_lanes.chord_name.take();
                    staff_lanes.chord_diagram = chord_lanes.chord_diagram.take();
                    if entry.standard.is_none() && uses.dynamics {
                        staff_lanes.dynamics = Some(y + DYNAMICS_TAB_BASELINE);
                        y += DYNAMICS_TAB_LANE;
                    }
                    if !show_standard && uses.lyric_lines > 0 {
                        staff_lanes.lyrics = Some(y + LYRIC_BASELINE);
                        staff_lanes.lyric_lines = uses.lyric_lines;
                        y += f32::from(uses.lyric_lines) * lyric_line;
                    }
                    staves.push(tab);
                    lanes.push(staff_lanes);
                }
                model_staves.push(entry);
            }
            let pedal = track.instrument.has_pedal()
                && track
                    .staves
                    .iter()
                    .any(|staff| Uses::of(staff, style).pedal);
            if pedal && let Some(lowest) = lanes.last_mut() {
                lowest.pedal = Some(y + PEDAL_BASELINE);
                y += PEDAL_LANE;
            }
            y += BETWEEN_TRACKS;
            // Room for the controls beside the track's name (#571).
            y = y.max(track_top + f32::from(options.track_room));
        }
        let braces = grand_staves(&model_staves, &mut staves);

        // Lanes above the first staff, stacked upwards from what it needs itself; then
        // everything moves down to make room for them.
        let mut system = SystemLanes {
            fermatas: shape.fermatas,
            ..SystemLanes::default()
        };
        let first_top = staves.first().map_or(0.0, |s| s.top);
        let first_lanes = lanes.first().copied().unwrap_or_default();
        // The bar number sits just above the staff, or above its lanes.
        let mut edge = if first_lanes.techniques() == Lanes::default() {
            first_top - first_reach.max(0.0) - 0.5
        } else {
            first_edge.unwrap_or(0.0)
        };
        system.bar_number = edge - 1.1;
        edge -= 2.0;
        let (chord_name, chord_diagram, chords_edge) =
            stack_chords(shape.chord_kinds(0), &chord_look, edge);
        system.chord_name = chord_name;
        system.chord_diagram = chord_diagram;
        edge = chords_edge;
        if shape.volta {
            edge -= VOLTA_LANE;
            system.volta = Some(edge + 0.5);
        }
        if shape.direction_rows > 0 {
            system.direction_rows = shape.direction_rows;
            let height = DIRECTION_LANE + f32::from(system.direction_rows - 1) * DIRECTION_ROW;
            edge -= height;
            system.direction = Some(edge + height - 0.5);
        }
        if shape.tempo {
            let height = TEMPO_LANE + if shape.feel { FEEL_ROOM } else { 0.0 };
            edge -= height;
            system.tempo = Some(edge + height - 0.5);
            system.feel = shape.feel;
        }
        if shape.section {
            edge -= SECTION_LANE;
            system.section = Some(edge + SECTION_LANE - 0.5);
        }
        let shift = (0.6 - edge).max(TOP_MARGIN);
        for staff in &mut staves {
            staff.top += shift;
        }
        for lane in &mut lanes {
            lane.shift(shift);
        }
        system.bar_number += shift;
        for value in [
            &mut system.volta,
            &mut system.direction,
            &mut system.section,
            &mut system.tempo,
            &mut system.chord_name,
            &mut system.chord_diagram,
        ]
        .into_iter()
        .flatten()
        {
            *value += shift;
        }

        let starts = score.master_bar_starts();
        let master_index = score
            .master_bars
            .iter()
            .enumerate()
            .map(|(index, bar)| (bar.id, index))
            .collect();
        let mut local_bars = HashMap::new();
        for staff in score.tracks.iter().flat_map(|track| &track.staves) {
            for region in &staff.regions {
                let (Some(first), Some(last)) = (
                    score.master_bar_index(region.first_bar),
                    score.master_bar_index(region.last_bar),
                ) else {
                    continue;
                };
                for bar in &region.bars {
                    local_bars.insert(bar.id, first..last.max(first) + 1);
                }
            }
        }
        let line = Line::new(&staves, y + shift, score.master_bars.len());
        Layout {
            options,
            style: score.stylesheet.clone(),
            model_staves,
            staves,
            lanes,
            system,
            chords: shape.chords,
            braces,
            height: y + shift,
            starts,
            tempo_bars: tempo_bars(score),
            master_index,
            local_bars,
            columns: vec![None; score.master_bars.len()],
            break_rules: Vec::new(),
            line,
            indents: [0.0; 2],
            page: None,
            shown: vec![None; score.master_bars.len()],
            starts_cache: vec![None; score.master_bars.len()],
        }
    }
}
