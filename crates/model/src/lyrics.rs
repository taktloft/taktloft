// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Lyrics: syllables on beats, and the rules that cut a text into syllables.
//!
//! A beat carries one syllable per lyric line ([`crate::Beat::lyrics`]). A syllable that ends
//! in `-` continues its word on the next sung beat; `_` alone extends the previous syllable
//! (a melisma). The splitting follows Guitar Pro's text format as alphaTab reads it
//! (`Lyrics.ts`, 2026-11-12): spaces and line breaks end a syllable, a `-` ends it and stays
//! on it, `+` stands for a space inside a syllable, `[...]` is a comment, and trailing `_`
//! are cut off (`You___` is `You`).

use crate::{Beat, Staff};

/// The most lyric lines a beat can carry (Guitar Pro has five).
pub const MAX_LYRIC_LINES: usize = 5;

/// Cuts a text into syllables, one per sung beat.
pub fn split_lyrics(text: &str) -> Vec<String> {
    #[derive(PartialEq)]
    enum State {
        /// Skipping white space; `after_dash` says a space is part of the dash just read.
        Gap,
        Begin,
        Text,
        Comment,
        Dash,
    }
    let chars: Vec<char> = text.chars().collect();
    let mut chunks = Vec::new();
    let mut state = State::Begin;
    let mut after_dash = false;
    let mut start = 0;
    let mut p = 0;
    let add = |chunks: &mut Vec<String>, from: usize, to: usize| {
        let chunk: String = chars[from..to].iter().collect();
        let chunk = chunk.replace('+', " ");
        chunks.push(chunk.trim_end_matches('_').to_string());
    };
    while p < chars.len() {
        let c = chars[p];
        match state {
            State::Gap => match c {
                '\n' | '\r' | '\t' => {}
                ' ' if after_dash => {}
                _ => {
                    after_dash = false;
                    state = State::Begin;
                    continue;
                }
            },
            State::Begin => {
                if c == '[' {
                    state = State::Comment;
                } else if matches!(c, '\n' | '\r' | '\t') {
                    // (alphaTab makes an empty syllable of a line break after a comment.)
                } else {
                    start = p;
                    state = State::Text;
                    continue;
                }
            }
            State::Comment => {
                if c == ']' {
                    state = State::Begin;
                }
            }
            State::Text => match c {
                '-' => state = State::Dash,
                '\r' | '\n' | ' ' => {
                    add(&mut chunks, start, p);
                    state = State::Gap;
                }
                _ => {}
            },
            State::Dash => {
                if c != '-' {
                    add(&mut chunks, start, p);
                    after_dash = true;
                    state = State::Gap;
                    continue;
                }
            }
        }
        p += 1;
    }
    // A text that ends in a word or in a dash still has its last syllable.
    if matches!(state, State::Text | State::Dash) && p != start {
        add(&mut chunks, start, p);
    }
    chunks
}

/// The syllable of a lyric line, empty when the beat has none there.
pub fn lyric_line(lyrics: &[String], line: usize) -> &str {
    lyrics.get(line).map_or("", String::as_str)
}

/// Sets the syllable of a lyric line. Trailing empty lines are dropped, so a beat without
/// lyrics has an empty list. Lines past [`MAX_LYRIC_LINES`] are ignored.
pub fn set_lyric_line(lyrics: &mut Vec<String>, line: usize, syllable: &str) {
    if line >= MAX_LYRIC_LINES {
        return;
    }
    if lyrics.len() <= line {
        if syllable.is_empty() {
            return;
        }
        lyrics.resize(line + 1, String::new());
    }
    lyrics[line] = syllable.to_string();
    while lyrics.last().is_some_and(String::is_empty) {
        lyrics.pop();
    }
}

impl Beat {
    /// Whether a syllable can be sung on this beat: it has a note that is struck (not a rest,
    /// a grace beat or one that only holds a tie).
    pub fn is_sung(&self) -> bool {
        self.grace.is_none() && self.notes.iter().any(|note| !note.tied)
    }
}

/// Puts the syllables of `text` on the sung beats of the staff's first voice, from the first
/// beat of `start_bar` on, onto lyric line `line`. What doesn't fit on the song is dropped.
pub fn apply_lyrics_text(staff: &mut Staff, line: usize, start_bar: usize, text: &str) {
    let mut chunks = split_lyrics(text).into_iter();
    for bar in staff.bars.iter_mut().skip(start_bar) {
        let Some(voice) = bar
            .voices
            .iter_mut()
            .min_by_key(|voice| voice.slot)
            .filter(|voice| voice.slot == 0)
        else {
            continue;
        };
        for beat in voice.beats.iter_mut().filter(|beat| beat.is_sung()) {
            match chunks.next() {
                Some(chunk) => set_lyric_line(&mut beat.lyrics, line, &chunk),
                None => return,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn split(text: &str) -> Vec<String> {
        split_lyrics(text)
    }

    #[test]
    fn spaces_dashes_plus_comments_and_extenders() {
        assert_eq!(split("Hel-lo wor-ld"), ["Hel-", "lo", "wor-", "ld"]);
        assert_eq!(split("a\nb\r\nc"), ["a", "b", "c"]);
        // As in alphaTab, a second space makes an empty syllable: a beat left blank.
        assert_eq!(split("a  b"), ["a", "", "b"]);
        assert_eq!(split("Hel- lo"), ["Hel-", "lo"]);
        assert_eq!(split("[Verse 1]\nHi+you"), ["Hi you"]);
        assert_eq!(split("You___ are"), ["You", "are"]);
        assert_eq!(split("a _ b"), ["a", "", "b"]);
        assert_eq!(split("end-"), ["end-"]);
        assert_eq!(split("dou--ble"), ["dou--", "ble"]);
        assert!(split("").is_empty());
        assert!(split("[only a comment]").is_empty());
    }

    #[test]
    fn lines_are_padded_and_trimmed() {
        let mut lyrics = Vec::new();
        set_lyric_line(&mut lyrics, 2, "la");
        assert_eq!(lyrics, ["", "", "la"]);
        assert_eq!(lyric_line(&lyrics, 2), "la");
        assert_eq!(lyric_line(&lyrics, 4), "");
        set_lyric_line(&mut lyrics, 0, "x");
        set_lyric_line(&mut lyrics, 2, "");
        assert_eq!(lyrics, ["x"]);
        set_lyric_line(&mut lyrics, 0, "");
        assert!(lyrics.is_empty());
        set_lyric_line(&mut lyrics, 7, "no");
        assert!(lyrics.is_empty());
    }
}
