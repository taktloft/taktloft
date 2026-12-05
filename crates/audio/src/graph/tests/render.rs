// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

#[test]
fn renders_notes_through_inserts_and_master_across_blocks() {
    let mut g = graph();
    g.set_playing(true);
    g.start();
    // 2000 frames = 2 s at 1 kHz: the note sounds from 500 to 1500. Longer than
    // MAX_BLOCK, so it is split.
    let mut l = vec![0.0; 2000];
    let mut r = vec![0.0; 2000];
    assert_eq!(g.render(&mut l, &mut r), 0);
    assert_eq!(l[499], 0.0);
    assert_eq!(l[500], 0.25);
    assert_eq!(l[1499], 0.25);
    assert_eq!(l[1500], 0.0);
    assert_eq!(l, r);
}

#[test]
fn pause_releases_notes_and_freezes_the_position() {
    let mut g = graph();
    g.set_playing(true);
    let mut l = vec![0.0; 600];
    let mut r = vec![0.0; 600];
    g.render(&mut l, &mut r);
    assert_eq!(l[599], 0.25);
    g.set_playing(false);
    g.render(&mut l, &mut r);
    assert!(l.iter().all(|&x| x == 0.0));
    // Resuming continues at frame 600, inside the note: the note-on is not repeated, so
    // the gate stays closed until the next pass. That is how a sequencer without
    // chasing behaves; note chasing is the playback compiler's job.
    g.set_playing(true);
    g.render(&mut l, &mut r);
    assert!(l.iter().all(|&x| x == 0.0));
}
