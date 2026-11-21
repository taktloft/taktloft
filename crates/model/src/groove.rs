// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Swing and groove templates of a section (plan §5.5 complaint 12, §12.2).
//!
//! A [`Groove`] belongs to a [`crate::Section`] and applies to every track of its bars. It
//! replaces the Guitar Pro triplet feel of those bars for playback. Playback applies the swing
//! first and then the template; the metronome stays straight.
//!
//! **Swing** is defined like a drum machine's swing: the grid is eighths or sixteenths, notes
//! come in pairs of grid steps, and the swing amount is where the second note of a pair falls
//! within the pair, as a fraction of it. 50 % is straight, 2/3 (66.7 %) is the triplet feel
//! (long-short as 2:1), 75 % is dotted (3:1). The amount is an exact fraction between 1/2 and
//! 3/4; the editor offers per-mille steps ([`Groove::swing_from_permille`]).
//!
//! **Templates** are small tables over one grid cycle (a beat or a bar): for every grid step a
//! timing offset (a share of the step; positive is later) and a velocity factor (percent of the
//! written velocity). The values are our own, chosen by ear to sound like the named feel; they
//! are no copy of any product's groove data. A note between two steps is moved by the offsets
//! interpolated between them, so notes off the grid keep their order and length; the velocity
//! factor applies to notes that start exactly on a step. The template's `amount` scales both
//! the offsets and the distance of the velocity factors from 100 %.

use timing::Rational;

/// The notes the swing pairs up.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum SwingGrid {
    /// Pairs of eighths (a quarter note holds a pair).
    #[default]
    Eighth,
    /// Pairs of sixteenths (an eighth note holds a pair).
    Sixteenth,
}

impl SwingGrid {
    /// Length of one pair, in whole notes.
    pub fn pair(self) -> Rational {
        match self {
            SwingGrid::Eighth => Rational::new(1, 4),
            SwingGrid::Sixteenth => Rational::new(1, 8),
        }
    }
}

/// A built-in groove template. The order is the stored index (+1) and must not change.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GrooveTemplate {
    /// Everything a little late, off-beats later: sixteenths over a beat.
    LaidBack,
    /// Everything a little ahead, off-beats most: sixteenths over a beat.
    Pushed,
    /// Accents on the first and third sixteenth of each beat, ghosted second and fourth, slight
    /// swing.
    Funk16ths,
    /// Sixteenth swing around 58 % with a soft off-beat velocity shape.
    HipHop,
    /// Triplet shuffle of the eighths with a strong-weak pulse.
    Shuffle,
    /// Gentle eighth pulse over a bar with a rocking accent and a slightly late off-beat.
    BossaNova,
    /// Reggae "one drop": the third beat leans, the off-beat chops are strong.
    ReggaeOneDrop,
    /// Rock backbeat: accents on beats 2 and 4 of a 4/4 bar.
    Backbeat,
}

/// One grid step of a template.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct TemplateStep {
    /// Timing offset, in percent of a grid step; positive is later.
    pub offset: i8,
    /// Velocity, in percent of the written one.
    pub velocity: u8,
}

const fn s(offset: i8, velocity: u8) -> TemplateStep {
    TemplateStep { offset, velocity }
}

/// A template's table: one cycle of `steps`, each `step` long (whole notes), the cycle starting
/// at the bar start and repeating until the bar ends.
#[derive(Clone, Copy, Debug)]
pub struct TemplateTable {
    pub step: Rational,
    pub steps: &'static [TemplateStep],
}

impl TemplateTable {
    /// The cycle length, in whole notes.
    pub fn cycle(&self) -> Rational {
        self.step * Rational::integer(self.steps.len() as i64)
    }
}

impl GrooveTemplate {
    pub const ALL: [GrooveTemplate; 8] = [
        GrooveTemplate::LaidBack,
        GrooveTemplate::Pushed,
        GrooveTemplate::Funk16ths,
        GrooveTemplate::HipHop,
        GrooveTemplate::Shuffle,
        GrooveTemplate::BossaNova,
        GrooveTemplate::ReggaeOneDrop,
        GrooveTemplate::Backbeat,
    ];

    /// The name used in the editor's JSON.
    pub fn key(self) -> &'static str {
        match self {
            GrooveTemplate::LaidBack => "laidBack",
            GrooveTemplate::Pushed => "pushed",
            GrooveTemplate::Funk16ths => "funk16ths",
            GrooveTemplate::HipHop => "hipHop",
            GrooveTemplate::Shuffle => "shuffle",
            GrooveTemplate::BossaNova => "bossaNova",
            GrooveTemplate::ReggaeOneDrop => "reggaeOneDrop",
            GrooveTemplate::Backbeat => "backbeat",
        }
    }

    pub fn from_key(key: &str) -> Option<GrooveTemplate> {
        GrooveTemplate::ALL.into_iter().find(|t| t.key() == key)
    }

    pub fn table(self) -> TemplateTable {
        let (sixteenth, eighth) = (Rational::new(1, 16), Rational::new(1, 8));
        // Sixteenths over one beat.
        static LAID_BACK: [TemplateStep; 4] = [s(8, 100), s(16, 92), s(10, 97), s(20, 90)];
        static PUSHED: [TemplateStep; 4] = [s(-8, 103), s(-14, 97), s(-10, 100), s(-16, 97)];
        static FUNK: [TemplateStep; 4] = [s(0, 112), s(12, 62), s(0, 100), s(12, 66)];
        static HIP_HOP: [TemplateStep; 4] = [s(0, 108), s(16, 70), s(0, 92), s(16, 76)];
        // Eighths over one beat.
        static SHUFFLE: [TemplateStep; 2] = [s(0, 100), s(33, 76)];
        // Eighths over one 4/4 bar.
        static BOSSA: [TemplateStep; 8] = [
            s(0, 100),
            s(6, 68),
            s(0, 88),
            s(8, 76),
            s(0, 96),
            s(6, 68),
            s(0, 88),
            s(8, 76),
        ];
        static REGGAE: [TemplateStep; 8] = [
            s(6, 62),
            s(10, 100),
            s(6, 72),
            s(10, 100),
            s(4, 118),
            s(10, 100),
            s(6, 72),
            s(10, 100),
        ];
        static BACKBEAT: [TemplateStep; 8] = [
            s(0, 100),
            s(0, 78),
            s(0, 112),
            s(0, 78),
            s(0, 100),
            s(0, 78),
            s(0, 112),
            s(0, 78),
        ];
        let (step, steps): (_, &'static [TemplateStep]) = match self {
            GrooveTemplate::LaidBack => (sixteenth, &LAID_BACK),
            GrooveTemplate::Pushed => (sixteenth, &PUSHED),
            GrooveTemplate::Funk16ths => (sixteenth, &FUNK),
            GrooveTemplate::HipHop => (sixteenth, &HIP_HOP),
            GrooveTemplate::Shuffle => (eighth, &SHUFFLE),
            GrooveTemplate::BossaNova => (eighth, &BOSSA),
            GrooveTemplate::ReggaeOneDrop => (eighth, &REGGAE),
            GrooveTemplate::Backbeat => (eighth, &BACKBEAT),
        };
        TemplateTable { step, steps }
    }
}

/// The swing and template of a section.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Groove {
    pub grid: SwingGrid,
    /// Where the second note of a pair falls within the pair: 1/2 (straight) to 3/4 (dotted).
    pub swing: Rational,
    pub template: Option<GrooveTemplate>,
    /// How much of the template applies, in percent (0 to 100).
    pub amount: u8,
}

impl Default for Groove {
    /// Straight, no template: plays like no groove at all.
    fn default() -> Groove {
        Groove {
            grid: SwingGrid::Eighth,
            swing: Groove::straight(),
            template: None,
            amount: 100,
        }
    }
}

impl Groove {
    /// Swing of 50 %: both notes of a pair equally long.
    pub fn straight() -> Rational {
        Rational::new(1, 2)
    }

    /// Swing of 66.7 %: the triplet feel.
    pub fn triplet() -> Rational {
        Rational::new(2, 3)
    }

    /// Swing of 75 %: the dotted feel.
    pub fn dotted() -> Rational {
        Rational::new(3, 4)
    }

    /// Whether `swing` is in the supported range (1/2 to 3/4) and `amount` at most 100.
    pub fn is_valid(&self) -> bool {
        self.swing >= Groove::straight() && self.swing <= Groove::dotted() && self.amount <= 100
    }

    /// The swing as per mille (500 to 750), rounded; the triplet (666.67) is 667.
    pub fn swing_permille(&self) -> u16 {
        let n = self.swing.num() * 2000 + self.swing.den();
        (n / (2 * self.swing.den())) as u16
    }

    /// The swing for a per-mille value, clamped to 500..=750. 666 and 667 are the triplet
    /// (exactly 2/3); the others are exact thousandths.
    pub fn swing_from_permille(permille: u16) -> Rational {
        match permille.clamp(500, 750) {
            666 | 667 => Groove::triplet(),
            p => Rational::new(i64::from(p), 1000),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permille_round_trips_and_snaps_the_triplet() {
        for p in 500..=750u16 {
            let g = Groove {
                swing: Groove::swing_from_permille(p),
                ..Groove::default()
            };
            assert!(g.is_valid());
            let back = g.swing_permille();
            assert_eq!(
                back,
                if p == 666 { 667 } else { p },
                "per mille {p} came back as {back}"
            );
        }
        assert_eq!(Groove::swing_from_permille(667), Rational::new(2, 3));
        assert_eq!(Groove::swing_from_permille(100), Rational::new(1, 2));
        assert_eq!(Groove::swing_from_permille(900), Rational::new(3, 4));
    }

    #[test]
    fn templates_have_keys_and_sane_tables() {
        for t in GrooveTemplate::ALL {
            assert_eq!(GrooveTemplate::from_key(t.key()), Some(t));
            let table = t.table();
            assert!(!table.steps.is_empty());
            // Neighbouring offsets differ by less than half a step, so notes never swap.
            let n = table.steps.len();
            for i in 0..n {
                let d = table.steps[(i + 1) % n].offset - table.steps[i].offset;
                assert!(d.abs() < 50, "{t:?} step {i}");
            }
        }
    }
}
