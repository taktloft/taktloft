// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a voice held before it changed (`Document::take_replaced_voices`, #768).

mod common;

use common::*;
use document::{Document, Op};

#[test]
fn a_changed_voice_is_told_once_with_what_it_held_before_the_first_change() {
    let mut document = Document::from_score(fixture()).unwrap();
    let score = document.score().clone();
    document.take_replaced_voices();
    // The second voice of the second bar, which has a first one too.
    let voice = voice_ref(&score, 0, 1, 1);
    let before = beats(&score, 0, 1, 1).to_vec();
    for keep in [1, 0] {
        let beats = before[..keep].to_vec();
        document.apply(Op::SetVoice { voice, beats }).unwrap();
    }
    let replaced = document.take_replaced_voices();
    assert_eq!(
        replaced.into_iter().collect::<Vec<_>>(),
        [((voice.staff, voice.bar, 1), before)]
    );
    assert!(document.take_replaced_voices().is_empty());
}
