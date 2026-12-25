// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! The feel of one bar: the Guitar Pro triplet feel of its master bar, or the swing and groove
//! template of its section (plan §12.2).
//!
//! A section's [`Groove`] replaces the bar's triplet feel. Positions are first swung (the
//! second note of every pair of grid notes moves to the swing amount, [`swing::warp`]) and then
//! the template's timing offset for the written position is added. Template offsets are exact
//! fractions of a grid step, interpolated between steps, so everything stays rational. The
//! velocity factor applies to notes that start exactly on a template step, scaled by the
//! groove's amount. The metronome doesn't use any of this: its clicks stay straight.

use model::{Groove, Score, TripletFeel};
use timing::Rational;

use crate::swing;

/// How the notes of one bar are moved and shaped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BarFeel {
    /// Guitar Pro's triplet feel; unused while there is a groove.
    pub triplet: TripletFeel,
    pub groove: Option<Groove>,
    /// The bar's length in whole notes: a template shifts the bar line as it shifts the bar's
    /// first note, so notes ending on the line stay joined to the next bar.
    pub length: Rational,
    /// Where in the meter the bar starts: a pickup bar has the end of a bar's feel
    /// ([`Score::pickup_gap`]), every other bar starts at 0. `length` counts from 0 as well.
    pub gap: Rational,
}

impl BarFeel {
    /// Straight playing.
    pub fn straight(length: Rational) -> BarFeel {
        BarFeel {
            triplet: TripletFeel::None,
            groove: None,
            length,
            gap: Rational::ZERO,
        }
    }

    /// The feel of the master bar at `bar`: its section's groove if it has one, else its
    /// triplet feel.
    pub fn of(score: &Score, bar: usize, length: Rational) -> BarFeel {
        let gap = score.pickup_gap(bar);
        BarFeel {
            triplet: score
                .master_bars
                .get(bar)
                .map_or(TripletFeel::None, |b| b.triplet_feel),
            groove: score.section_at(bar).and_then(|s| s.groove),
            length: length + gap,
            gap,
        }
    }

    /// Where `offset` (whole notes from the bar start) is played.
    pub fn place(&self, offset: Rational) -> Rational {
        self.place_in_meter(offset + self.gap) - self.gap
    }

    fn place_in_meter(&self, offset: Rational) -> Rational {
        let Some(groove) = &self.groove else {
            return swing::apply(self.triplet, offset);
        };
        let swung = swing::warp(groove.grid.pair(), groove.swing, offset);
        swung + self.shift(groove, offset)
    }

    /// The template's timing offset at a written position, in whole notes.
    fn shift(&self, groove: &Groove, offset: Rational) -> Rational {
        let Some(template) = groove.template.filter(|_| groove.amount > 0) else {
            return Rational::ZERO;
        };
        let table = template.table();
        let steps = table.steps;
        // The bar line gets the shift of the next bar's first step.
        let at = if offset >= self.length {
            Rational::ZERO
        } else {
            offset
        };
        let (index, fraction) = step_position(at, table.step, steps.len());
        let from = Rational::integer(i64::from(steps[index].offset));
        let to = Rational::integer(i64::from(steps[(index + 1) % steps.len()].offset));
        let percent = from + (to - from) * fraction;
        table.step * percent * Rational::new(i64::from(groove.amount), 10_000)
    }

    /// The velocity factor of a note written at `offset`, in percent (100 leaves it as it is).
    pub fn gain(&self, offset: Rational) -> u16 {
        let Some(groove) = &self.groove else {
            return 100;
        };
        let Some(template) = groove.template.filter(|_| groove.amount > 0) else {
            return 100;
        };
        let table = template.table();
        let (index, fraction) = step_position(offset + self.gap, table.step, table.steps.len());
        if !fraction.is_zero() {
            return 100;
        }
        let velocity = i32::from(table.steps[index].velocity);
        let scaled = 10_000 + (velocity - 100) * i32::from(groove.amount);
        // In hundredths of a percent, rounded to the nearest percent.
        (scaled + 50).div_euclid(100).max(0) as u16
    }
}

/// The step of a cycle of `count` steps of length `step` that `offset` falls in, and how far
/// into the step it is (0 to below 1).
fn step_position(offset: Rational, step: Rational, count: usize) -> (usize, Rational) {
    let steps = offset * Rational::new(step.den(), step.num());
    let whole = steps.num().div_euclid(steps.den());
    let index = whole.rem_euclid(count as i64) as usize;
    (index, steps - Rational::integer(whole))
}

#[cfg(test)]
mod tests {
    use model::{GrooveTemplate, SwingGrid};

    use super::*;

    fn feel(groove: Groove) -> BarFeel {
        BarFeel {
            triplet: TripletFeel::Dotted16th,
            groove: Some(groove),
            length: Rational::ONE,
            gap: Rational::ZERO,
        }
    }

    fn swing_only(grid: SwingGrid, swing: Rational) -> BarFeel {
        feel(Groove {
            grid,
            swing,
            template: None,
            amount: 100,
        })
    }

    #[test]
    fn a_pickup_has_the_loudness_of_the_end_of_the_bar() {
        let feel = BarFeel {
            gap: Rational::new(1, 16),
            ..feel(Groove {
                grid: SwingGrid::Eighth,
                swing: Groove::straight(),
                template: Some(GrooveTemplate::Funk16ths),
                amount: 100,
            })
        };
        // The second, third, fourth and first sixteenth of a beat.
        let gains = [0, 1, 2, 3].map(|n| feel.gain(Rational::new(n, 16)));
        assert_eq!(gains, [62, 100, 66, 112]);
    }

    #[test]
    fn fifty_percent_is_the_identity() {
        let f = swing_only(SwingGrid::Eighth, Groove::straight());
        for n in 0..32 {
            let x = Rational::new(n, 32);
            assert_eq!(f.place(x), x);
        }
        assert_eq!(f.gain(Rational::new(1, 8)), 100);
    }

    #[test]
    fn two_thirds_is_the_triplet_feel_and_three_quarters_the_dotted_one() {
        for (grid, feel_8, feel_16) in [
            (
                SwingGrid::Eighth,
                TripletFeel::Triplet8th,
                TripletFeel::Dotted8th,
            ),
            (
                SwingGrid::Sixteenth,
                TripletFeel::Triplet16th,
                TripletFeel::Dotted16th,
            ),
        ] {
            let triplet = swing_only(grid, Groove::triplet());
            let dotted = swing_only(grid, Groove::dotted());
            for n in 0..64 {
                let x = Rational::new(n, 64);
                assert_eq!(triplet.place(x), swing::apply(feel_8, x), "{x}");
                assert_eq!(dotted.place(x), swing::apply(feel_16, x), "{x}");
            }
        }
        // 58 %: the off-beat eighth of a beat lands at 0.58 of the quarter.
        let mpc = swing_only(SwingGrid::Eighth, Rational::new(58, 100));
        assert_eq!(mpc.place(Rational::new(1, 8)), Rational::new(58, 400));
    }

    #[test]
    fn a_groove_replaces_the_bars_triplet_feel() {
        let straight = BarFeel {
            triplet: TripletFeel::Triplet8th,
            groove: Some(Groove::default()),
            length: Rational::ONE,
            gap: Rational::ZERO,
        };
        assert_eq!(straight.place(Rational::new(1, 8)), Rational::new(1, 8));
        let plain = BarFeel {
            groove: None,
            ..straight
        };
        assert_eq!(plain.place(Rational::new(1, 8)), Rational::new(1, 6));
    }

    #[test]
    fn a_template_moves_and_accents_its_steps() {
        let f = feel(Groove {
            template: Some(GrooveTemplate::HipHop),
            ..Groove::default()
        });
        let sixteenth = Rational::new(1, 16);
        // Step 1 is 16 % of a sixteenth late and softer; step 0 stays and is louder.
        assert_eq!(f.place(Rational::ZERO), Rational::ZERO);
        assert_eq!(
            f.place(sixteenth),
            sixteenth + sixteenth * Rational::new(16, 100)
        );
        assert_eq!(f.gain(Rational::ZERO), 108);
        assert_eq!(f.gain(sixteenth), 70);
        // The cycle is one beat: the next beat repeats it.
        assert_eq!(f.gain(Rational::new(1, 4) + sixteenth), 70);
        // Between steps the offset is interpolated: halfway from +16 % to 0 %.
        let between = sixteenth + sixteenth * Rational::new(1, 2);
        assert_eq!(
            f.place(between),
            between + sixteenth * Rational::new(8, 100)
        );
        // Off the grid keeps the velocity.
        assert_eq!(f.gain(between), 100);
    }

    #[test]
    fn the_amount_scales_timing_and_velocity() {
        let at = |amount| {
            feel(Groove {
                template: Some(GrooveTemplate::HipHop),
                amount,
                ..Groove::default()
            })
        };
        let sixteenth = Rational::new(1, 16);
        assert_eq!(at(0).place(sixteenth), sixteenth);
        assert_eq!(at(0).gain(sixteenth), 100);
        assert_eq!(
            at(50).place(sixteenth),
            sixteenth + sixteenth * Rational::new(8, 100)
        );
        assert_eq!(at(50).gain(sixteenth), 85);
        assert_eq!(at(100).gain(sixteenth), 70);
    }

    #[test]
    fn the_bar_line_follows_the_templates_shift() {
        // Laid back shifts the first step; a note ending on the bar line ends where the next
        // bar's first note starts.
        let f = BarFeel {
            length: Rational::new(3, 4),
            ..feel(Groove {
                template: Some(GrooveTemplate::LaidBack),
                ..Groove::default()
            })
        };
        assert_eq!(
            f.place(Rational::new(3, 4)),
            f.place(Rational::ZERO) + Rational::new(3, 4)
        );
    }

    #[test]
    fn notes_never_swap_places_under_any_swing_and_template() {
        let swings = [
            Groove::straight(),
            Groove::swing_from_permille(580),
            Groove::triplet(),
            Groove::dotted(),
        ];
        for template in std::iter::once(None).chain(GrooveTemplate::ALL.map(Some)) {
            for grid in [SwingGrid::Eighth, SwingGrid::Sixteenth] {
                for swing in swings {
                    for amount in [0, 50, 100] {
                        let f = feel(Groove {
                            grid,
                            swing,
                            template,
                            amount,
                        });
                        let mut last = None;
                        // Every 128th of a whole note across two bars.
                        for n in 0..=256 {
                            let x = Rational::new(n, 128);
                            let here = f.place(x);
                            if let Some(before) = last {
                                assert!(
                                    here > before,
                                    "{template:?} {grid:?} {swing} {amount} at {x}"
                                );
                            }
                            last = Some(here);
                        }
                    }
                }
            }
        }
    }
}
