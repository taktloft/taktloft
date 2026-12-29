// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which channel a note is written on. A pitch bend bends everything on its channel, so a bent
//! note that sounds together with others of its track gets a channel of its own, as long as
//! there are enough: like Guitar Pro's second channel per track.

use crate::smf::DRUM_CHANNEL;

/// The channels a melodic track can use on one port.
const MELODIC: usize = 15;

/// The channels of one track.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Channels {
    /// The port, for more tracks than one port has channels for.
    pub port: u8,
    pub main: u8,
    /// For bent notes.
    pub extra: Vec<u8>,
}

/// Shares the channels out: one for each melodic track (`bends` says whether it has bent notes
/// among others), and what is left over to those with bends, in turns. Drums (`None`) are on
/// channel 10.
pub(crate) fn share_out(tracks: &[Option<bool>]) -> Vec<Channels> {
    let mut found: Vec<Channels> = Vec::with_capacity(tracks.len());
    let melodic = tracks.iter().flatten().count();
    let channel = |index: usize| {
        let channel = (index % MELODIC) as u8;
        channel + u8::from(channel >= DRUM_CHANNEL)
    };
    let mut next = 0;
    for track in tracks {
        found.push(match track {
            None => Channels {
                main: DRUM_CHANNEL,
                ..Channels::default()
            },
            Some(_) => {
                next += 1;
                Channels {
                    port: ((next - 1) / MELODIC) as u8,
                    main: channel(next - 1),
                    extra: Vec::new(),
                }
            }
        });
    }
    let bent = tracks.iter().filter(|t| **t == Some(true)).count();
    if melodic < MELODIC && bent > 0 {
        let bent = found
            .iter_mut()
            .zip(tracks)
            .filter(|(_, track)| **track == Some(true));
        let mut bent: Vec<&mut Channels> = bent.map(|(channels, _)| channels).collect();
        let count = bent.len();
        for index in melodic..MELODIC {
            if let Some(channels) = bent.get_mut((index - melodic) % count) {
                channels.extra.push(channel(index));
            }
        }
    }
    found
}

/// A note to place: its time in ticks, and which curve bends it, if one does.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Sounding {
    pub start: u64,
    pub end: u64,
    /// Notes with equal curves that start together can share a channel.
    pub curve: Option<usize>,
}

/// For each note, whether it is bent while another note of the track sounds without the same
/// bend. `notes` are in the order of their starts.
pub(crate) fn needs_own(notes: &[Sounding]) -> Vec<bool> {
    let together = |a: &Sounding, b: &Sounding| a.start == b.start && a.curve == b.curve;
    let mut needs = vec![false; notes.len()];
    let mut active: Vec<(usize, Sounding)> = Vec::new();
    for (index, note) in notes.iter().enumerate() {
        active.retain(|(_, other)| other.end > note.start);
        for (other_index, other) in &active {
            if together(note, other) {
                continue;
            }
            for (i, n) in [(index, note), (*other_index, other)] {
                if n.curve.is_some()
                    && let Some(need) = needs.get_mut(i)
                {
                    *need = true;
                }
            }
        }
        active.push((index, *note));
    }
    needs
}

/// The channel of every note: the track's own, or for the bent notes that need it one of the
/// extra channels on which nothing else sounds; without a free one the one that is free first.
pub(crate) fn place(notes: &[Sounding], channels: &Channels) -> Vec<u8> {
    // Per extra channel: until when it is taken, and by what.
    let mut taken: Vec<(u8, u64, Option<Sounding>)> =
        channels.extra.iter().map(|&c| (c, 0, None)).collect();
    notes
        .iter()
        .zip(needs_own(notes))
        .map(|(note, own)| {
            if !own {
                return channels.main;
            }
            let shared = taken.iter().position(|(_, _, by)| {
                by.is_some_and(|by| by.start == note.start && by.curve == note.curve)
            });
            let first_free = || {
                let free = taken.iter().enumerate().min_by_key(|(_, t)| {
                    // The first channel that is free, else the one free soonest.
                    t.1.max(note.start)
                });
                free.map(|(i, _)| i)
            };
            let Some(slot) = shared.or_else(first_free).and_then(|i| taken.get_mut(i)) else {
                return channels.main;
            };
            slot.1 = slot.1.max(note.end);
            slot.2 = Some(*note);
            slot.0
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_track_has_a_channel_and_the_rest_is_for_bends() {
        let found = share_out(&[Some(true), None, Some(false), Some(true)]);
        let mains: Vec<u8> = found.iter().map(|c| c.main).collect();
        assert_eq!(mains, [0, 9, 1, 2]);
        assert_eq!(found[0].extra, [3, 5, 7, 10, 12, 14]);
        assert_eq!(found[3].extra, [4, 6, 8, 11, 13, 15]);
        assert!(found[1].extra.is_empty() && found[2].extra.is_empty());
        let many = share_out(&[Some(true); 17]);
        assert_eq!((many[14].port, many[14].main), (0, 15));
        assert_eq!((many[15].port, many[15].main), (1, 0));
        assert!(many.iter().all(|c| c.extra.is_empty()));
    }

    #[test]
    fn a_bent_note_among_others_gets_its_own_channel() {
        let note = |start, end, curve| Sounding { start, end, curve };
        let channels = Channels {
            port: 0,
            main: 0,
            extra: vec![4, 5],
        };
        // Alone; with a held note; two different bends at once; the same bend twice.
        assert_eq!(
            place(&[note(0, 9, Some(1)), note(9, 20, None)], &channels),
            [0, 0]
        );
        assert_eq!(
            place(&[note(0, 9, None), note(5, 8, Some(1))], &channels),
            [0, 4]
        );
        let two = [note(0, 9, Some(1)), note(0, 9, Some(2)), note(9, 12, None)];
        assert_eq!(place(&two, &channels), [4, 5, 0]);
        let same = [note(0, 9, Some(1)), note(0, 9, Some(1)), note(3, 4, None)];
        assert_eq!(place(&same, &channels), [4, 4, 0]);
        let none = Channels::default();
        assert_eq!(place(&two, &none), [0, 0, 0]);
    }
}
