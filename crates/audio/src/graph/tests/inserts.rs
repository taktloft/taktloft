// SPDX-FileCopyrightText: 2026 Andreas Strasser
// SPDX-License-Identifier: GPL-3.0-or-later

use super::*;

fn change(graph: &mut Graph, mut change: InsertChange) -> InsertChange {
    graph.change_inserts(&mut change);
    change
}

fn add(track: usize, index: usize, id: u64) -> InsertChange {
    InsertChange::Add {
        track,
        index,
        insert: Some(Insert::new(id, Box::new(Half))),
    }
}

fn ids(g: &Graph, track: usize) -> Vec<u64> {
    g.slots[track].track.inserts.iter().map(|i| i.id).collect()
}

#[test]
fn inserts_come_and_go_while_the_graph_runs() {
    let mut g = mixed(Arc::new(Mixer::new(3)));
    g.set_playing(true);
    g.start();
    let (mut l, mut r) = (vec![0.0; 64], vec![0.0; 64]);
    g.render(&mut l, &mut r);
    assert_eq!(l[63], 3.0);

    change(&mut g, add(0, 0, 10));
    change(&mut g, add(0, 5, 11));
    change(&mut g, add(MASTER, 0, 12));
    // A track that doesn't exist: the insert stays in the box.
    let refused = change(&mut g, add(9, 0, 13));
    assert!(matches!(
        refused,
        InsertChange::Add {
            insert: Some(_),
            ..
        }
    ));
    assert_eq!(ids(&g, 0), [10, 11]);
    g.render(&mut l, &mut r);
    // Track 0 halved twice, the others at 1, then the master halved.
    assert_eq!(l[63], (0.25 + 2.0) * 0.5);

    change(
        &mut g,
        InsertChange::Move {
            track: 0,
            id: 11,
            to: 0,
        },
    );
    assert_eq!(ids(&g, 0), [11, 10]);
    change(
        &mut g,
        InsertChange::Move {
            track: 0,
            id: 11,
            to: 7,
        },
    );
    assert_eq!(ids(&g, 0), [10, 11]);

    // Bypass is a flag; the insert stays in place.
    g.slots[0].track.inserts[0].bypass.store(true, Relaxed);
    g.render(&mut l, &mut r);
    assert_eq!(l[63], (0.5 + 2.0) * 0.5);

    let gone = change(
        &mut g,
        InsertChange::Remove {
            track: 0,
            id: 10,
            removed: None,
        },
    );
    let InsertChange::Remove {
        removed: Some(insert),
        ..
    } = gone
    else {
        panic!("the insert comes back");
    };
    assert_eq!(insert.id, 10);
    assert_eq!(ids(&g, 0), [11]);
    // Unknown ids change nothing.
    change(
        &mut g,
        InsertChange::Remove {
            track: 0,
            id: 99,
            removed: None,
        },
    );
    assert_eq!(ids(&g, 0), [11]);
}

#[test]
fn a_full_chain_refuses_more_inserts_without_growing() {
    let mut g = mixed(Arc::new(Mixer::new(3)));
    for id in 0..MAX_INSERTS as u64 {
        change(&mut g, add(1, 0, id));
    }
    let capacity = g.slots[1].track.inserts.capacity();
    let refused = change(&mut g, add(1, 0, 100));
    assert!(matches!(
        refused,
        InsertChange::Add {
            insert: Some(_),
            ..
        }
    ));
    assert_eq!(g.slots[1].track.inserts.len(), MAX_INSERTS);
    assert_eq!(g.slots[1].track.inserts.capacity(), capacity);
}

#[test]
fn instruments_can_be_taken_out_and_leave_silence() {
    let mut g = graph();
    let taken = g.take_instruments();
    assert_eq!(taken.len(), 1);
    assert_eq!(taken[0].0, 0);
    assert_eq!(taken[0].1.name(), "gate");
    assert!(g.tracks().all(|t| t.instrument.name() == "silence"));
    // The silent graph still renders.
    g.set_playing(true);
    let (mut l, mut r) = (vec![1.0; 64], vec![1.0; 64]);
    g.render(&mut l, &mut r);
    assert!(l.iter().chain(&r).all(|&x| x == 0.0));
}

#[test]
fn inserts_can_be_taken_out_for_another_graph() {
    let mut g = mixed(Arc::new(Mixer::new(3)));
    for (track, id) in [(0, 1), (2, 2), (MASTER, 3)] {
        change(&mut g, add(track, 0, id));
    }
    let taken: Vec<(usize, u64)> = g
        .take_inserts()
        .into_iter()
        .map(|(t, i)| (t, i.id))
        .collect();
    assert_eq!(taken, [(0, 1), (2, 2), (MASTER, 3)]);
    assert!(g.tracks().all(|t| t.inserts.is_empty()));
}
