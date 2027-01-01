// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

use model::NotePitch;

use crate::protocol::{
    COMMAND_BYTES, Command, CommandKind, FLAG_CAN_UNDO, FLAG_OFFSETS, FLAG_RESET, VERSION,
    decode_command, encode_command,
};
use crate::{Engine, Error};

fn u32_at(message: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes(message[offset..offset + 4].try_into().unwrap())
}

/// The first note of the first beat of the first guitar's bar `bar`, as a fret command.
fn first_note_command(engine: &Engine, bar: usize, fret: u8) -> Command {
    let score = engine.document().score();
    let staff = &score.tracks[0].staves[0];
    let beat = &staff.bars[bar].voices[0].beats[0];
    let note = &beat.notes[0];
    let NotePitch::Fretted { string, .. } = note.pitch else {
        panic!("the demo's first track is a guitar");
    };
    Command {
        kind: CommandKind::SetFret,
        voice: 0,
        string,
        fret,
        staff: staff.id,
        bar: score.master_bars[bar].id,
        beat: beat.id,
        note: Some(note.id),
    }
}

#[test]
fn engine_can_move_to_another_thread() {
    fn is_send<T: Send>() {}
    is_send::<Engine>();
}

#[test]
fn a_view_starts_with_the_system_and_the_first_columns() {
    let mut engine = Engine::demo();
    let message = engine.view(200.0, crate::ViewMode::Horizontal);
    assert_eq!(&message[0..4], b"TKLU");
    assert_eq!(u32_at(&message, 4), VERSION);
    let flags = u32_at(&message, 8);
    assert_eq!(
        flags & (FLAG_RESET | FLAG_OFFSETS),
        FLAG_RESET | FLAG_OFFSETS
    );
    assert_eq!(message.len() % 4, 0);
    let laid_out = (0..engine.layout().column_count())
        .filter(|&i| engine.layout().column(i).is_some())
        .count();
    assert!(laid_out >= 4 && laid_out < engine.layout().column_count());
    let offsets = engine.layout().offsets();
    assert!(offsets[laid_out] >= 200.0);
}

#[test]
fn a_view_the_ui_kept_goes_on_without_a_reset() {
    let mut engine = Engine::demo();
    let first = engine.view(200.0, crate::ViewMode::Horizontal);
    let generation = u32_at(&first, 12);
    let _ = engine.columns(0..engine.layout().column_count());

    // The same view, also at another width: no reset, no columns, the same generation.
    for width in [200.0, 350.0] {
        let message = engine.resume(generation, width, crate::ViewMode::Horizontal);
        assert_eq!(
            u32_at(&message, 8) & (FLAG_RESET | FLAG_OFFSETS),
            FLAG_OFFSETS
        );
        assert_eq!(u32_at(&message, 12), generation);
    }

    // Another generation, mode or page width: a new view.
    let stale = engine.resume(generation + 1000, 200.0, crate::ViewMode::Horizontal);
    assert!(u32_at(&stale, 8) & FLAG_RESET != 0);
    let generation = u32_at(&stale, 12);
    let page = engine.resume(generation, 80.0, crate::ViewMode::Page);
    assert!(u32_at(&page, 8) & FLAG_RESET != 0);
    let generation = u32_at(&page, 12);
    let same = engine.resume(generation, 80.0, crate::ViewMode::Page);
    assert_eq!(u32_at(&same, 8) & FLAG_RESET, 0);
    let wider = engine.resume(generation, 90.0, crate::ViewMode::Page);
    assert!(u32_at(&wider, 8) & FLAG_RESET != 0);
    // Nothing kept (generation 0): a new view.
    assert!(u32_at(&engine.resume(0, 90.0, crate::ViewMode::Page), 8) & FLAG_RESET != 0);
}

#[test]
fn changing_a_fret_lays_out_its_bar_again_and_undo_takes_it_back() {
    let mut engine = Engine::demo();
    engine.view(100.0, crate::ViewMode::Horizontal);
    let command = first_note_command(&engine, 2, 9);
    let message = engine.edit(&encode_command(&command)).unwrap();
    assert!(u32_at(&message, 8) & FLAG_CAN_UNDO != 0);
    let note = &engine.document().score().tracks[0].staves[0].bars[2].voices[0].beats[0].notes[0];
    assert_eq!(
        note.pitch,
        NotePitch::Fretted {
            string: command.string,
            fret: 9
        }
    );
    let column = engine
        .layout()
        .column(2)
        .expect("the edited column is laid out");
    assert!(
        column
            .notes
            .iter()
            .any(|n| n.note == note.id && n.fret == 9)
    );

    let undo = Command {
        kind: CommandKind::Undo,
        ..command
    };
    engine.edit(&encode_command(&undo)).unwrap();
    let note = &engine.document().score().tracks[0].staves[0].bars[2].voices[0].beats[0].notes[0];
    assert_ne!(
        note.pitch,
        NotePitch::Fretted {
            string: command.string,
            fret: 9
        }
    );
}

#[test]
fn a_fret_on_an_empty_string_adds_a_note() {
    let mut engine = Engine::demo();
    let mut command = first_note_command(&engine, 0, 7);
    command.string = 5;
    command.note = None;
    engine.edit(&encode_command(&command)).unwrap();
    let beat = &engine.document().score().tracks[0].staves[0].bars[0].voices[0].beats[0];
    assert!(
        beat.notes
            .iter()
            .any(|n| n.pitch == NotePitch::Fretted { string: 5, fret: 7 })
    );
}

#[test]
fn commands_round_trip_and_bad_ones_are_refused() {
    let engine = Engine::demo();
    let command = first_note_command(&engine, 1, 12);
    let bytes = encode_command(&command);
    assert_eq!(bytes.len(), COMMAND_BYTES);
    assert_eq!(decode_command(&bytes), Some(command));
    let mut engine = engine;
    assert!(matches!(
        engine.edit(&bytes[..10]),
        Err(Error::InvalidCommand(10))
    ));
}

#[test]
fn the_playhead_moves_right_and_lands_on_beats() {
    let mut engine = Engine::demo();
    let _ = engine.view(400.0, crate::ViewMode::Horizontal);
    let offsets = engine.layout().offsets();
    let mut last = -1.0;
    for bar in 0..4 {
        let length = engine.document().score().master_bars[bar]
            .time_signature
            .bar_length()
            .to_f64();
        for k in 0..=16 {
            let x = engine
                .playhead_x(bar, length * f64::from(k) / 16.0)
                .unwrap();
            assert!(x >= last, "bar {bar}, step {k}: {x} < {last}");
            assert!(x >= offsets[bar] && x <= offsets[bar + 1]);
            last = x;
        }
    }
    // At the first beat's onset the playhead is at that beat.
    let column = engine.layout().column(0).unwrap();
    let first = column.beats.iter().map(|b| b.x).fold(f32::MAX, f32::min);
    assert_eq!(engine.playhead_x(0, 0.0), Some(first));
    assert_eq!(engine.playhead_x(10_000, 0.0), None);
}

/// The automation over the score is drawn from the columns' left edges, and its times stand
/// where the playhead does: also at a system that starts with a new clef, which has it there
/// in full size and not a second time after the bar line.
#[test]
fn automation_and_playhead_share_their_places() {
    use model::{BarClef, Choice, Clef};
    let mut score = crate::demo::score();
    score.stylesheet.set_choice(Choice::ClefChanges, "after");
    for staff in score.tracks.iter_mut().flat_map(|t| &mut t.staves) {
        for (i, bar) in staff.bars.iter_mut().enumerate() {
            let clef = if i % 2 == 0 { Clef::Treble } else { Clef::Bass };
            bar.set_bar_clef(BarClef { clef, octave: None });
        }
    }
    let mut engine = Engine::from_score(score).unwrap();
    for mode in [crate::ViewMode::Page, crate::ViewMode::Horizontal] {
        let _ = engine.view(80.0, mode);
        let bars = 0..engine.document().score().master_bars.len().min(6);
        let grid: Vec<Vec<(f64, f32)>> =
            serde_json::from_str(&engine.automation_grid(bars.start, bars.end)).unwrap();
        let mut moved = false;
        for bar in bars {
            let layout = engine.layout();
            let left = layout.column_offset(bar);
            moved |= left != layout.natural_offset(bar);
            for &(at, x) in &grid[bar] {
                let playhead = engine.playhead_x(bar, at).unwrap();
                assert!(
                    (left + x - playhead).abs() < 1e-3,
                    "{mode:?}, bar {bar}, {at}: {} but {playhead}",
                    left + x
                );
            }
        }
        assert_eq!(moved, mode == crate::ViewMode::Page, "a clef left out");
    }
}

#[test]
fn beats_are_found_by_onset_and_onsets_by_beat() {
    let engine = Engine::demo();
    let score = engine.document().score();
    let staff = score
        .tracks
        .iter()
        .flat_map(|t| &t.staves)
        .find(|s| s.regions.is_empty() && s.bars[1].voices[0].beats.len() > 1)
        .expect("a staff with several beats in bar 2");
    let voice = &staff.bars[1].voices[0];
    let mut at = 0.0;
    for beat in &voice.beats {
        assert_eq!(engine.beat_onset(1, beat.id), Some(at));
        // At its onset and just after it, the beat plays.
        assert_eq!(engine.beat_at(1, at, staff.id, voice.slot), Some(beat.id));
        assert_eq!(
            engine.beat_at(1, at + 1e-3, staff.id, voice.slot),
            Some(beat.id)
        );
        at += beat.bar_fill().to_f64();
    }
    // A beat of another bar isn't in this one; an offset past the end is the last beat.
    assert_eq!(engine.beat_onset(0, voice.beats[0].id), None);
    assert_eq!(
        engine.beat_at(1, 100.0, staff.id, voice.slot),
        voice.beats.last().map(|b| b.id)
    );
    assert_eq!(engine.beat_at(10_000, 0.0, staff.id, voice.slot), None);
}

#[test]
fn hidden_tracks_leave_the_layout_but_not_the_document() {
    let mut engine = Engine::demo();
    let tracks = engine.document().score().tracks.len();
    let all = engine.layout().model_staves().len();
    engine.show_tracks(Some(vec![2]));
    let _ = engine.view(200.0, crate::ViewMode::Horizontal);
    let shown: Vec<usize> = engine
        .layout()
        .model_staves()
        .iter()
        .map(|s| s.track)
        .collect();
    assert_eq!(shown, vec![2]);
    assert_eq!(engine.document().score().tracks.len(), tracks);
    // The playhead still finds its beats.
    assert!(engine.playhead_x(0, 0.0).is_some());
    // The update still names every track's staves, so the UI can copy and paste hidden tracks.
    let message = engine.view(200.0, crate::ViewMode::Horizontal);
    for track in &engine.document().score().tracks {
        let staff = track.staves[0].id;
        let mut id = Vec::new();
        id.extend_from_slice(&(staff.origin as u32).to_le_bytes());
        id.extend_from_slice(&((staff.origin >> 32) as u32).to_le_bytes());
        id.extend_from_slice(&staff.counter.to_le_bytes());
        assert!(message.windows(12).any(|w| w == id), "track {}", track.name);
    }
    engine.show_tracks(None);
    assert_eq!(engine.layout().model_staves().len(), all);
}

#[test]
fn opening_a_file_replaces_the_song_and_keeps_counting_views() {
    let mut engine = Engine::demo();
    engine.show_tracks(Some(vec![1]));
    let _ = engine.view(100.0, crate::ViewMode::Horizontal);
    let before = u32_at(&engine.view(100.0, crate::ViewMode::Horizontal), 12);
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../io-gp/tests/alphatab/gp/layout-configuration-multi-track-all.gp"
    );
    engine.open(&std::fs::read(path).unwrap()).unwrap();
    assert_eq!(engine.layout().options().tracks, None, "all tracks shown");
    assert!(!engine.document().can_undo());
    assert!(u32_at(&engine.view(100.0, crate::ViewMode::Horizontal), 12) > before);

    // A file that isn't one changes nothing.
    let title = engine.document().score().meta.title.clone();
    assert!(engine.open(b"not a Guitar Pro file").is_err());
    assert_eq!(engine.document().score().meta.title, title);
}

#[test]
fn the_page_view_cuts_systems_and_edits_break_again_from_their_system() {
    let mut engine = Engine::demo();
    let message = engine.view(80.0, crate::ViewMode::Page);
    assert_eq!(u32_at(&message, 4), VERSION);
    let systems = engine.layout().systems().to_vec();
    assert!(systems.len() > 1, "{} systems", systems.len());
    assert!(systems.iter().all(|s| s.width <= 80.0 + 1e-3));
    // The first systems are shown; their starts come with them.
    assert!(engine.layout().shown_column(0).is_some());
    assert!(engine.layout().start_column(systems[1].first).is_some());
    // The playhead stays inside its system, moving right, with stretched columns.
    let mut last = -1.0;
    for k in 0..=16 {
        let x = engine.playhead_x(0, f64::from(k) / 16.0).unwrap();
        assert!(x >= last && x <= systems[0].width);
        last = x;
    }
    let (_, second) = engine.layout().system_of(systems[1].first).unwrap();
    let x = engine.playhead_x(second.first, 0.0).unwrap();
    assert!(x >= second.start_width && x <= second.width);
    // An edit answers with the offsets and systems, and keeps the page view.
    let command = first_note_command(&engine, 1, 12);
    let message = engine.edit(&encode_command(&command)).unwrap();
    assert!(u32_at(&message, 8) & FLAG_OFFSETS != 0);
    assert!(engine.layout().is_page());
    assert!(engine.layout().shown_column(1).is_some());
    // Back to the horizontal view.
    engine.view(200.0, crate::ViewMode::Horizontal);
    assert!(engine.layout().systems().is_empty());
}

/// What the player's routing no longer has goes from the song, except what names a track that was
/// removed: undoing that brings it back (#922).
#[test]
fn the_song_keeps_the_routing_of_a_removed_track() {
    let mut engine = Engine::demo();
    let ids: Vec<_> = (engine.document().score().tracks.iter())
        .map(|t| t.id)
        .collect();
    let key = |id| format!("send/t:{id}/b:0/-/db");
    let routing = |entries: &[(String, &str)]| model::Mixer {
        routing: (entries.iter())
            .map(|(k, v)| (k.clone(), v.to_string()))
            .collect(),
        ..model::Mixer::default()
    };
    let output = format!("bus/p:{}:3/name", ids[0]);
    let both = routing(&[
        ("bus/b:0/name".into(), "\"FX\""),
        (output.clone(), "\"Out\""),
        (key(ids[0]), "-1.0"),
        (key(ids[1]), "-2.0"),
    ]);
    assert!(engine.set_song_state(&both, Vec::new(), false).unwrap());
    assert!(!engine.set_song_state(&both, Vec::new(), false).unwrap());
    let remove = document::Op::RemoveTrack { track: ids[0] };
    engine.document.apply(remove).unwrap();
    let left = routing(&[("bus/b:0/name".into(), "\"Hall\"")]);
    assert!(engine.set_song_state(&left, Vec::new(), false).unwrap());
    let mixer = &engine.document().score().mixer;
    assert_eq!(mixer.route("bus/b:0/name"), Some("\"Hall\""));
    assert_eq!(mixer.route(&key(ids[0])), Some("-1.0"));
    assert_eq!(mixer.route(&output), Some("\"Out\""));
    assert_eq!(mixer.route(&key(ids[1])), None);
}

/// Turning an amp's knob is one undo step; undo by the edit command takes back only the
/// amp's settings and says that the mixer changed, for the host to tell the player (#382).
#[test]
fn an_amp_setting_is_one_undo_step() {
    let mut engine = Engine::demo();
    let track = engine.document().score().tracks[0].id;
    let amp = |gain: f32| model::AmpSpec {
        preset: "crunch".into(),
        gain,
        volume_db: 0.0,
        bass: 5.0,
        middle: 6.0,
        treble: 6.0,
    };
    let mixer = model::Mixer {
        chains: vec![(
            Some(track),
            vec![model::InsertSpec {
                id: 0,
                plugin_key: "builtin:amp".into(),
                name: "Taktloft Amp".into(),
                bypass: false,
                state: None,
                amp: Some(amp(6.0)),
            }],
        )],
        ..model::Mixer::default()
    };
    engine.set_song_state(&mixer, Vec::new(), false).unwrap();
    assert!(
        engine.take_mixer_changed().is_none(),
        "the player wrote it, nothing to hand back"
    );
    assert!(engine.set_amp(Some(track), 0, amp(8.0)).unwrap());
    assert!(
        !engine.set_amp(Some(track), 0, amp(8.0)).unwrap(),
        "no change, no step"
    );
    assert!(
        !engine.set_amp(Some(track), 1, amp(8.0)).unwrap(),
        "no such amp"
    );
    let chain = |e: &Engine| e.document().score().mixer.chain(Some(track))[0].amp.clone();
    assert_eq!(chain(&engine), Some(amp(8.0)));
    let undo = Command {
        kind: CommandKind::Undo,
        ..first_note_command(&engine, 0, 7)
    };
    engine.edit(&encode_command(&undo)).unwrap();
    assert_eq!(chain(&engine), Some(amp(6.0)));
    let changes = engine.take_mixer_changed().unwrap();
    assert!(changes.sounds.is_empty());
    assert!(changes.chains.iter().all(|c| *c == Some(track)) && !changes.chains.is_empty());
    let redo = Command {
        kind: CommandKind::Redo,
        ..undo
    };
    engine.edit(&encode_command(&redo)).unwrap();
    assert_eq!(chain(&engine), Some(amp(8.0)));
}
