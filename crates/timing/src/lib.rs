// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact musical time (plan §10).
//!
//! Durations and positions are measured in **whole notes** as exact fractions: a quarter note
//! is 1/4, an eighth-note triplet 1/12, a 7/8 bar 7/8. Fractions keep tuplets and bar sums
//! exact; ticks (e.g. 960 per quarter) only appear when exporting MIDI or Guitar Pro files.
//!
//! The tempo map and repeat unrolling live in `crates/playback`, which needs the score model.

use std::cmp::Ordering;
use std::fmt;
use std::iter::Sum;
use std::ops::{Add, AddAssign, Mul, Sub};

/// An exact fraction, always stored in lowest terms with a positive denominator, so two
/// equal values are also equal field by field.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Rational {
    num: i64,
    den: i64,
}

impl Rational {
    pub const ZERO: Rational = Rational { num: 0, den: 1 };
    pub const ONE: Rational = Rational { num: 1, den: 1 };

    /// Creates `num / den` in lowest terms.
    ///
    /// # Panics
    /// If `den` is zero.
    pub fn new(num: i64, den: i64) -> Rational {
        assert!(den != 0, "Rational with denominator 0");
        let sign = if den < 0 { -1 } else { 1 };
        let g = gcd(num, den);
        Rational {
            num: sign * num / g,
            den: sign * den / g,
        }
    }

    pub fn integer(n: i64) -> Rational {
        Rational { num: n, den: 1 }
    }

    pub fn num(self) -> i64 {
        self.num
    }

    pub fn den(self) -> i64 {
        self.den
    }

    pub fn is_zero(self) -> bool {
        self.num == 0
    }

    /// The value as a float, for display and statistics only. Never compute with it.
    pub fn to_f64(self) -> f64 {
        self.num as f64 / self.den as f64
    }
}

/// Greatest common divisor of the absolute values; `gcd(0, 0)` is 1 so it is always safe to
/// divide by.
fn gcd(a: i64, b: i64) -> i64 {
    let (mut a, mut b) = (a.abs(), b.abs());
    while b != 0 {
        (a, b) = (b, a % b);
    }
    if a == 0 { 1 } else { a }
}

impl Add for Rational {
    type Output = Rational;
    fn add(self, other: Rational) -> Rational {
        // Use the least common multiple of the denominators so the intermediate values stay
        // small; musical denominators are small (powers of two times tuplet numbers).
        let g = gcd(self.den, other.den);
        let lcm = self.den / g * other.den;
        Rational::new(
            self.num * (lcm / self.den) + other.num * (lcm / other.den),
            lcm,
        )
    }
}

impl Sub for Rational {
    type Output = Rational;
    fn sub(self, other: Rational) -> Rational {
        self + Rational {
            num: -other.num,
            den: other.den,
        }
    }
}

impl Mul for Rational {
    type Output = Rational;
    fn mul(self, other: Rational) -> Rational {
        // Cross-reduce first to keep the products small.
        let g1 = gcd(self.num, other.den);
        let g2 = gcd(other.num, self.den);
        Rational::new(
            (self.num / g1) * (other.num / g2),
            (self.den / g2) * (other.den / g1),
        )
    }
}

impl AddAssign for Rational {
    fn add_assign(&mut self, other: Rational) {
        *self = *self + other;
    }
}

impl Sum for Rational {
    fn sum<I: Iterator<Item = Rational>>(iter: I) -> Rational {
        iter.fold(Rational::ZERO, |acc, x| acc + x)
    }
}

impl Ord for Rational {
    fn cmp(&self, other: &Rational) -> Ordering {
        // Denominators are positive, so cross-multiplying keeps the order. i128 rules out
        // overflow.
        (self.num as i128 * other.den as i128).cmp(&(other.num as i128 * self.den as i128))
    }
}

impl PartialOrd for Rational {
    fn partial_cmp(&self, other: &Rational) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl fmt::Display for Rational {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.den == 1 {
            write!(f, "{}", self.num)
        } else {
            write!(f, "{}/{}", self.num, self.den)
        }
    }
}

/// A time signature such as 7/8. The length of a bar is `numerator / denominator` whole
/// notes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn bar_length(self) -> Rational {
        Rational::new(i64::from(self.numerator), i64::from(self.denominator))
    }
}

impl fmt::Display for TimeSignature {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.numerator, self.denominator)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_reduces_and_normalizes_sign() {
        assert_eq!(Rational::new(2, 4), Rational::new(1, 2));
        assert_eq!(Rational::new(3, -6), Rational::new(-1, 2));
        assert_eq!(Rational::new(-3, -6), Rational::new(1, 2));
        assert_eq!(Rational::new(0, 5), Rational::ZERO);
        assert_eq!(Rational::new(6, 3).den(), 1);
    }

    #[test]
    #[should_panic]
    fn zero_denominator_panics() {
        let _ = Rational::new(1, 0);
    }

    #[test]
    fn arithmetic() {
        let quarter = Rational::new(1, 4);
        let triplet_eighth = Rational::new(1, 12);
        assert_eq!(triplet_eighth + triplet_eighth + triplet_eighth, quarter);
        assert_eq!(quarter - triplet_eighth, Rational::new(1, 6));
        assert_eq!(quarter * Rational::new(3, 2), Rational::new(3, 8));
        let mut sum = Rational::ZERO;
        sum += quarter;
        sum += quarter;
        assert_eq!(sum, Rational::new(1, 2));
        let total: Rational = [quarter; 4].into_iter().sum();
        assert_eq!(total, Rational::ONE);
    }

    #[test]
    fn ordering() {
        assert!(Rational::new(1, 3) < Rational::new(1, 2));
        assert!(Rational::new(-1, 2) < Rational::ZERO);
        assert_eq!(
            Rational::new(7, 8).max(Rational::new(3, 4)),
            Rational::new(7, 8)
        );
    }

    #[test]
    fn display() {
        assert_eq!(Rational::new(6, 8).to_string(), "3/4");
        assert_eq!(Rational::integer(2).to_string(), "2");
    }

    #[test]
    fn bar_length() {
        let seven_eight = TimeSignature {
            numerator: 7,
            denominator: 8,
        };
        assert_eq!(seven_eight.bar_length(), Rational::new(7, 8));
        assert_eq!(seven_eight.to_string(), "7/8");
    }
}
