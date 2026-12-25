// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tuplets inside others (#181). A note has the product of its ratios (`time-modification`);
//! which they are, only the brackets say that begin and end at the notes.

use model::{Ratio, Tuplet};
use timing::Rational;

use crate::xml::{Node, child, children, number, text};

/// The most of a number in a product of ratios.
const MAX: u32 = 64 * 64;

/// The brackets that are open in a voice, the outermost first: their numbers, and the ratios as
/// far as they are known.
#[derive(Clone, Debug, Default)]
pub(crate) struct Brackets(Vec<(u8, Option<Ratio>)>);

/// A ratio that both numbers have room for, as it is or reduced.
fn ratio(actual: u32, normal: u32) -> Option<Ratio> {
    let small = |n: i64| u8::try_from(n).ok().filter(|n| (1..=64).contains(n));
    let whole = Rational::new(actual.into(), normal.into());
    let pair = small(actual.into()).zip(small(normal.into()));
    let pair = pair.or_else(|| small(whole.num()).zip(small(whole.den())));
    pair.map(|(actual, normal)| Ratio::new(actual, normal))
}

fn factor(ratio: Ratio) -> Rational {
    Rational::new(ratio.actual.into(), ratio.normal.into())
}

impl Brackets {
    /// The tuplet of the next note of the voice.
    pub fn note(&mut self, node: Node) -> Option<Tuplet> {
        let signs = |kind: &'static str| {
            let signs = children(node, "notations").flat_map(|n| children(n, "tuplet"));
            signs.filter(move |s| s.attribute("type") == Some(kind))
        };
        let numbered = |sign: Node| -> u8 {
            let number = sign.attribute("number").and_then(|n| n.parse().ok());
            number.unwrap_or(1)
        };
        let mut starts: Vec<_> = signs("start").map(|s| (numbered(s), bracket(s))).collect();
        starts.sort_by_key(|s| s.0);
        for (number, ratio) in starts {
            self.0.retain(|open| open.0 != number);
            self.0.push((number, ratio));
        }
        let tuplet = self.tuplet(node);
        for sign in signs("stop") {
            let number = numbered(sign);
            self.0.retain(|open| open.0 != number);
        }
        tuplet
    }

    fn tuplet(&mut self, node: Node) -> Option<Tuplet> {
        let (actual, normal) = modification(node)?;
        let all = ratio(actual, normal);
        let plain = merged(node);
        match self.0.as_mut_slice() {
            // The notes that are only in the outer one say what it is, if it doesn't.
            [(_, outer)] => {
                *outer = outer.or(all);
                plain
            }
            [(_, Some(outer)), (_, inner)] => {
                let rest = Rational::new(actual.into(), normal.into())
                    * Rational::new(outer.normal.into(), outer.actual.into());
                let left = u32::try_from(rest.num())
                    .ok()
                    .zip(u32::try_from(rest.den()).ok());
                let left = left.and_then(|(a, n)| ratio(a, n));
                // Its own numbers, if they are right: 6:4 is more than 3:2.
                let own = inner.filter(|i| factor(*i) == rest).or(left);
                match own.filter(|i| i.actual != i.normal) {
                    Some(own) => Some(Tuplet::new(own.actual, own.normal).inside(*outer)),
                    None => plain,
                }
            }
            _ => plain,
        }
    }
}

/// All the ratios of a note as one product.
fn modification(node: Node) -> Option<(u32, u32)> {
    let modification = child(node, "time-modification")?;
    let of = |name| number::<u32>(modification, name).filter(|n| (1..=MAX).contains(n));
    of("actual-notes").zip(of("normal-notes"))
}

/// The tuplet of a note that is in no bracket: a grace note's.
pub(crate) fn merged(node: Node) -> Option<Tuplet> {
    let (actual, normal) = modification(node)?;
    let all = ratio(actual, normal).filter(|r| r.actual != r.normal)?;
    Some(Tuplet::new(all.actual, all.normal))
}

/// The ratio a bracket names.
fn bracket(sign: Node) -> Option<Ratio> {
    let notes = |name| -> Option<u32> { text(child(sign, name)?, "tuplet-number").parse().ok() };
    let (actual, normal) = (notes("tuplet-actual")?, notes("tuplet-normal")?);
    let real = |n: &u32| (1..=MAX).contains(n);
    ratio(Some(actual).filter(real)?, Some(normal).filter(real)?)
}
