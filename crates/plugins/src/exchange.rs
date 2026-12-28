// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! The arithmetic behind the shared memory of isolated plugins ([`crate::isolated`], Windows),
//! without any of its `unsafe`, so that every platform's tests and Kani check it: data larger
//! than the shared page goes through it in parts, and every packet's separate outputs have a
//! place of their own.
#![cfg_attr(not(windows), allow(dead_code))]

/// What one exchange with the worker is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// A part of a request, with more to come.
    Part,
    /// The request itself, with its data or the last part of it.
    Request,
    /// The next part of an answer.
    More,
}

/// Sends a request with `bytes` in parts of at most `size` and collects the answer.
/// `exchange` does one step: it returns the worker's answer and whether there is more of it.
pub fn call<E>(
    bytes: &[u8],
    size: usize,
    mut exchange: impl FnMut(Step, &[u8]) -> Result<(Vec<u8>, bool), E>,
) -> Result<Vec<u8>, E> {
    let mut rest = bytes;
    while rest.len() > size {
        let (part, after) = rest.split_at(size);
        exchange(Step::Part, part)?;
        rest = after;
    }
    let (mut answer, mut more) = exchange(Step::Request, rest)?;
    while more {
        let (part, after) = exchange(Step::More, &[])?;
        answer.extend_from_slice(&part);
        more = after;
    }
    Ok(answer)
}

/// The worker's side: the request that is coming in, and the answer that is going out.
#[derive(Default)]
pub struct Parts {
    request: Vec<u8>,
    answer: Vec<u8>,
}

impl Parts {
    /// A [`Step::Part`] has come.
    pub fn add(&mut self, part: &[u8]) {
        self.request.extend_from_slice(part);
    }

    /// The whole request, now that its last part has come.
    pub fn request(&mut self, last: Vec<u8>) -> Vec<u8> {
        if self.request.is_empty() {
            return last;
        }
        let mut all = std::mem::take(&mut self.request);
        all.extend_from_slice(&last);
        all
    }

    /// Answers with `data`: returns what goes at once and whether there is more.
    pub fn answer(&mut self, data: Vec<u8>, size: usize) -> (Vec<u8>, bool) {
        self.answer = data;
        self.more(size)
    }

    /// The next part of the answer, and whether there is more.
    pub fn more(&mut self, size: usize) -> (Vec<u8>, bool) {
        let rest = self.answer.split_off(self.answer.len().min(size));
        let part = std::mem::replace(&mut self.answer, rest);
        (part, !self.answer.is_empty())
    }
}

/// Packets on their way at once.
pub const COUNT: usize = 128;
/// The most separate outputs a plugin can have.
pub const MAX_PAIRS: usize = 63;

/// Where the blocks of packet `seq` start among the `COUNT * pairs` blocks of a plugin with
/// `pairs` separate outputs.
pub fn first_block(seq: u32, pairs: usize) -> usize {
    seq as usize % COUNT * pairs
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_of_any_size_goes_both_ways_in_parts() {
        const SIZE: usize = 8;
        for len in [0_usize, 1, 7, 8, 9, 16, 17, 40] {
            let data: Vec<u8> = (0..len as u8).collect();
            let mut worker = Parts::default();
            let mut steps = Vec::new();
            // A worker that answers with what it got, back to front.
            let mut turned = |bytes: &[u8]| {
                call(bytes, SIZE, |step, part| {
                    assert!(part.len() <= SIZE);
                    steps.push(step);
                    let answer = match step {
                        Step::Part => {
                            worker.add(part);
                            (Vec::new(), false)
                        }
                        Step::Request => {
                            let mut all = worker.request(part.to_vec());
                            all.reverse();
                            worker.answer(all, SIZE)
                        }
                        Step::More => worker.more(SIZE),
                    };
                    assert!(answer.0.len() <= SIZE);
                    Ok::<_, ()>(answer)
                })
                .unwrap()
            };
            let back = turned(&data);
            assert!(back.iter().rev().eq(&data), "{len}");
            // The next request starts afresh.
            assert_eq!(turned(&[1, 2]), [2, 1]);
            let of = |s| steps.iter().filter(|x| **x == s).count();
            let extra = len.div_ceil(SIZE).max(1) - 1;
            assert_eq!((of(Step::Part), of(Step::Request)), (extra, 2), "{len}");
            assert_eq!(of(Step::More), extra, "{len}");
        }
    }

    #[test]
    fn a_failed_part_ends_the_call() {
        let mut calls = 0;
        let result = call(&[0; 20], 8, |_, _| {
            calls += 1;
            Err::<(Vec<u8>, bool), _>("gone")
        });
        assert_eq!((result, calls), (Err("gone"), 1));
    }
}

/// Kani proof harness (#631): `cargo kani -p plugins`.
#[cfg(kani)]
mod proofs {
    use super::*;

    /// The blocks of a packet lie inside the mapping, and no two packets that can be on their
    /// way at once share one.
    #[kani::proof]
    fn kani_packets_have_blocks_of_their_own() {
        let pairs: usize = kani::any_where(|&p| 0 < p && p <= MAX_PAIRS);
        let (a, b): (u32, u32) = (kani::any(), kani::any());
        let (first, other) = (first_block(a, pairs), first_block(b, pairs));
        assert!(first + pairs <= COUNT * pairs);
        if a as usize % COUNT != b as usize % COUNT {
            assert!(first + pairs <= other || other + pairs <= first);
        }
    }
}
