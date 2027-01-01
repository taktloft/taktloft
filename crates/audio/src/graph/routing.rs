// SPDX-FileCopyrightText: 2026 Taktloft contributors
// SPDX-License-Identifier: GPL-3.0-or-later

//! Compile the pre/post-fader send graph off the audio thread. Auxiliary inputs
//! are separate from the audible path. Mix buses and detector sums align their
//! incoming paths before processing, then compensate once more at the master.
use super::{Graph, Insert, MASTER, MAX_BLOCK, Ramp, delay::Delay};
use std::sync::atomic::Ordering::Relaxed;
pub const BUS_BASE: usize = 1_000_000;
// Slots 0..16 are group/FX buses. The remaining slots hold instrument returns.
pub const BUS_COUNT: usize = 16 + 128;
pub fn is_bus(id: usize) -> bool {
    (BUS_BASE..BUS_BASE + BUS_COUNT).contains(&id)
}

#[derive(Debug, Clone, Default)]
pub struct Routing {
    pub parameters: Vec<PluginLane>,
    /// Strip, instrument track, additional pair index, solo.
    pub returns: Vec<(usize, usize, usize, bool)>,
    /// Bus index, linear left and right gains.
    pub buses: Vec<(usize, f32, f32)>,
    /// Muting also silences sends tapped before the bus fader.
    pub solo_buses: Vec<usize>,
    pub muted_buses: Vec<usize>,
    /// Signed pre-insert gain (polarity and trim), including MASTER.
    pub inputs: Vec<(usize, f32)>,
    pub sends: Vec<AudioSend>,
}
#[derive(Debug, Clone)]
pub struct AudioSend {
    pub from: usize,
    pub to: usize,
    /// None sums into the destination bus, Some feeds the named detector.
    pub insert: Option<u64>,
    pub gain: f32,
    /// A group output replaces the source's direct path to the master.
    pub group: bool,
    /// After inserts, before volume and pan. Group outputs always follow the fader.
    pub pre: bool,
}
struct Stereo {
    l: Vec<f32>,
    r: Vec<f32>,
}
impl Stereo {
    fn new() -> Self {
        Self {
            l: vec![0.; MAX_BLOCK],
            r: vec![0.; MAX_BLOCK],
        }
    }
    fn clear(&mut self, n: usize) {
        self.l[..n].fill(0.);
        self.r[..n].fill(0.);
    }
    fn add(&mut self, x: &Self, n: usize) {
        for i in 0..n {
            self.l[i] += x.l[i];
            self.r[i] += x.r[i];
        }
    }
}
struct PreFader {
    audio: Stereo,
    latency: u32,
}
impl PreFader {
    fn capture(&mut self, l: &[f32], r: &[f32], gain: f32, latency: u32) {
        self.latency = latency;
        for i in 0..l.len() {
            self.audio.l[i] = l[i] * gain;
            self.audio.r[i] = r[i] * gain;
        }
    }
}
struct Node {
    selected: bool,
    audible: bool,
    pass_only: bool,
    input_gain: f32,
    input_ramp: Ramp,
    pre: Option<PreFader>,
    muted: bool,
    port: Option<(usize, usize, bool)>,
    id: usize,
    out: Stereo,
    latency: u32,
    direct: bool,
    trim: [Ramp; 2],
    target: [f32; 2],
    // Bus output to master, or unsplit kit audio to the drum sum. Every
    // track (including a drum parent) has a separate Slot delay to master.
    delay: Option<Delay>,
}
struct Edge {
    pre: bool,
    src: usize,
    dst: usize,
    insert: Option<u64>,
    gain: f32,
    ramp: Ramp,
    delay: Delay,
}
impl Edge {
    fn tap<'a>(&self, nodes: &'a [Node]) -> (&'a Stereo, u32) {
        let src = &nodes[self.src];
        if self.pre
            && let Some(p) = &src.pre
        {
            (&p.audio, p.latency)
        } else {
            (&src.out, src.latency)
        }
    }
}
struct Detector {
    id: u64,
    delay: Delay,
}
#[derive(Debug, Clone)]
pub struct PluginLane {
    pub track: usize,
    pub insert: Option<u64>,
    pub param: u32,
    pub points: Vec<(f64, f64, u8)>,
}
impl PluginLane {
    pub fn value(&self, t: f64) -> Option<f64> {
        let i = self.points.partition_point(|p| p.0 <= t);
        let &(start, a, shape) = self.points.get(i.saturating_sub(1))?;
        let Some(&(end, b, _)) = self.points.get(i) else {
            return Some(a);
        };
        if i == 0 {
            return Some(a);
        }
        let u = ((t - start) / (end - start)).clamp(0., 1.);
        let k = match shape {
            0 => 0.,
            2 => (4. * u).exp_m1() / 4f64.exp_m1(),
            3 => u * u * (3. - 2. * u),
            _ => u,
        };
        Some(a + (b - a) * k)
    }
}
pub struct RoutePlan {
    pub(super) parameters: Vec<PluginLane>,
    master_gain: f32,
    solo_return: bool,
    nodes: Vec<Node>,
    order: Vec<usize>,
    edges: Vec<Edge>,
    detectors: Vec<Detector>,
    temp: Stereo,
    key: Stereo,
}
impl std::fmt::Debug for RoutePlan {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RoutePlan")
            .field("order", &self.order)
            .finish()
    }
}
impl Routing {
    pub fn compile(&self, tracks: usize) -> Result<Option<Box<RoutePlan>>, &'static str> {
        if self.parameters.is_empty()
            && self.inputs.is_empty()
            && self.buses.is_empty()
            && self.sends.is_empty()
        {
            return Ok(None);
        }
        if self.sends.len() > 256 || self.buses.len() > BUS_COUNT {
            return Err("Too many sends or buses");
        }
        let input = |id| self.inputs.iter().find(|x| x.0 == id).map_or(1., |x| x.1);
        if self.inputs.iter().any(|(_, v)| !v.is_finite()) {
            return Err("Invalid trim");
        }
        let mut nodes = Vec::new();
        let mut push = |id, l, r| {
            nodes.push(Node {
                input_gain: input(id),
                input_ramp: Ramp::at(input(id)),
                selected: self.solo_buses.contains(&id),
                audible: true,
                pass_only: false,
                port: None,
                muted: self.muted_buses.contains(&id),
                pre: None,
                id,
                out: Stereo::new(),
                latency: 0,
                direct: true,
                trim: [Ramp::at(l), Ramp::at(r)],
                target: [l, r],
                delay: is_bus(id).then(Delay::new),
            })
        };
        for i in 0..tracks {
            push(i, 1., 1.);
        }
        for &(id, l, r) in &self.buses {
            if !is_bus(id) || !l.is_finite() || !r.is_finite() {
                return Err("Invalid bus");
            }
            push(id, l, r);
        }
        for &(strip, track, pair, solo) in &self.returns {
            let node = nodes
                .iter_mut()
                .find(|x| x.id == strip)
                .ok_or("Unknown return")?;
            if !is_bus(strip)
                || track >= tracks
                || (63..128).contains(&pair)
                || pair >= 256
                || node.port.is_some()
            {
                return Err("Invalid instrument return");
            }
            node.selected |= solo;
            node.port = Some((track, pair, solo));
        }
        let mut edges = Vec::new();
        let mut detectors: Vec<Detector> = Vec::new();
        for send in &self.sends {
            let src = nodes
                .iter()
                .position(|v| v.id == send.from)
                .ok_or("Unknown source")?;
            let dst = if send.to == MASTER {
                MASTER
            } else {
                nodes
                    .iter()
                    .position(|v| v.id == send.to)
                    .ok_or("Unknown destination")?
            };
            if send.insert.is_none() && nodes.get(dst).is_some_and(|x| x.port.is_some()) {
                return Err("Cannot sum into instrument output");
            }
            // A drum of a kit, or a separate output of an instrument, back into its track.
            let into_parent = nodes[src]
                .port
                .is_some_and(|(t, _, _)| t == send.to && send.group);
            if into_parent && nodes[dst].delay.is_none() {
                nodes[dst].delay = Some(Delay::new());
            }
            if !send.gain.is_finite() || (send.insert.is_none() && !is_bus(send.to) && !into_parent)
            {
                return Err("Invalid send");
            }
            if send.group {
                if !nodes[src].direct || send.insert.is_some() {
                    return Err("Only one group output per channel");
                }
                nodes[src].direct = false;
            }
            if let Some(id) = send.insert
                && !detectors.iter().any(|d| d.id == id)
            {
                detectors.push(Detector {
                    id,
                    delay: Delay::new(),
                });
            }
            if send.pre && !send.group {
                nodes[src].pre.get_or_insert_with(|| PreFader {
                    audio: Stereo::new(),
                    latency: 0,
                });
            }
            edges.push(Edge {
                pre: send.pre && !send.group,
                src,
                dst,
                insert: send.insert,
                gain: send.gain,
                ramp: Ramp::at(send.gain),
                delay: Delay::new(),
            });
        }
        let mut order = Vec::new();
        let mut done = vec![false; nodes.len()];
        while order.len() < nodes.len() {
            let next = (0..nodes.len())
                .find(|&i| !done[i] && edges.iter().all(|e| e.dst != i || done[e.src]))
                .ok_or("Feedback loop")?;
            done[next] = true;
            order.push(next);
        }
        Ok(Some(Box::new(RoutePlan {
            parameters: self.parameters.clone(),
            master_gain: input(MASTER),
            solo_return: !self.solo_buses.is_empty() || self.returns.iter().any(|r| r.3),
            nodes,
            order,
            edges,
            detectors,
            temp: Stereo::new(),
            key: Stereo::new(),
        })))
    }
}
impl RoutePlan {
    pub(super) fn clear(&mut self) {
        for node in &mut self.nodes {
            if let Some(d) = node.delay.as_mut() {
                d.clear();
            }
        }
        for e in &mut self.edges {
            e.delay.clear();
        }
        for d in &mut self.detectors {
            d.delay.clear();
        }
    }
    fn sum(&mut self, dst: usize, id: Option<u64>, n: usize, base: u32) -> u32 {
        let latency = self
            .edges
            .iter()
            .filter(|e| e.dst == dst && e.insert == id)
            .fold(base, |v, e| v.max(e.tap(&self.nodes).1));
        self.key.clear(n);
        for e in self
            .edges
            .iter_mut()
            .filter(|e| e.dst == dst && e.insert == id)
        {
            let (src, source_latency) = e.tap(&self.nodes);
            self.temp.l[..n].copy_from_slice(&src.l[..n]);
            self.temp.r[..n].copy_from_slice(&src.r[..n]);
            e.delay.align(
                &mut self.temp.l[..n],
                &mut self.temp.r[..n],
                latency - source_latency,
            );
            e.ramp
                .scale_stereo(&mut self.temp.l[..n], &mut self.temp.r[..n], e.gain);
            self.key.add(&self.temp, n);
        }
        latency
    }
    fn chain(
        &mut self,
        idx: usize,
        chain: &mut [Insert],
        l: &mut [f32],
        r: &mut [f32],
        mut latency: u32,
    ) -> u32 {
        for fx in chain {
            if fx.bypass.load(Relaxed) {
                fx.processor.idle();
                continue;
            }
            if let Some(d) = self.detectors.iter().position(|d| d.id == fx.id) {
                let next = self.sum(idx, Some(fx.id), l.len(), latency);
                self.detectors[d].delay.align(l, r, next - latency);
                latency = next;
                fx.processor
                    .sidechain(&self.key.l[..l.len()], &self.key.r[..l.len()]);
            }
            fx.processor.process(&[], l, r);
            latency = latency.saturating_add(fx.processor.latency_frames().unwrap_or(fx.latency));
        }
        latency
    }
    pub(super) fn mix(&mut self, g: &mut Graph, l: &mut [f32], r: &mut [f32], solo: bool) {
        let n = l.len();
        let position = g
            .automation
            .transport(g.position, g.playing)
            .map(|t| g.automation.score_position(t));
        let isolate = solo || self.solo_return;
        // Walk towards sources once, then towards destinations. Never walk
        // upstream again from a parent opened only to pass a soloed child.
        for node in &mut self.nodes {
            node.pass_only = false;
            node.audible =
                !isolate || node.selected || (!is_bus(node.id) && g.mixer.audible(node.id, true));
        }
        if isolate {
            for &i in self.order.iter().rev() {
                if self.nodes[i].audible {
                    for e in &self.edges {
                        if e.dst == i && e.insert.is_none() {
                            self.nodes[e.src].audible = true;
                        }
                    }
                }
            }
            for node in &mut self.nodes {
                node.pass_only = !node.audible;
            }
            for &i in &self.order {
                if self.nodes[i].audible {
                    for e in &self.edges {
                        if e.src == i && e.dst != MASTER && e.insert.is_none() {
                            self.nodes[e.dst].audible = true;
                        }
                    }
                }
            }
        }
        for j in 0..self.order.len() {
            let i = self.order[j];
            let id = self.nodes[i].id;
            if is_bus(id) {
                // The worker pool has already rendered the single instrument instance.
                // Its extra pairs branch before any inserts on the main pair.
                // The track's mute covers every strip its instrument plays on, with what they
                // send elsewhere: only the strips' own way into the track passes its fader.
                let audible = self.nodes[i].audible
                    && !self.nodes[i].port.is_some_and(|(t, p, _)| {
                        !g.mixer.audible(t, false)
                            || (p >= 128 && g.slots[t].track.instrument.drum_levels().is_none())
                    });
                let input = if let Some((track, pair, _)) = self.nodes[i].port {
                    let instrument = &g.slots[track].track.instrument;

                    if let Some((a, b)) = instrument
                        .output(pair)
                        .filter(|(a, b)| a.len() >= n && b.len() >= n)
                    {
                        l.copy_from_slice(&a[..n]);
                        r.copy_from_slice(&b[..n]);
                    } else {
                        l.fill(0.);
                        r.fill(0.);
                    }
                    instrument.latency_frames().unwrap_or(0)
                } else {
                    let input = self.sum(i, None, n, 0);
                    l.copy_from_slice(&self.key.l[..n]);
                    r.copy_from_slice(&self.key.r[..n]);
                    input
                };
                let node = &mut self.nodes[i];
                node.input_ramp.scale_stereo(l, r, node.input_gain);
                let latency = self.chain(i, &mut g.buses[id - BUS_BASE], l, r, input);
                let bus = &mut self.nodes[i];
                if let Some(pre) = &mut bus.pre {
                    pre.capture(l, r, if audible && !bus.muted { 1. } else { 0. }, latency);
                }
                bus.latency = latency;
                bus.out.clear(n);
                let mut target = bus.target;
                if let Some((track, pair, _)) = bus.port
                    && pair >= 128
                {
                    if let Some(t) = position
                        && let Some(pan) = self
                            .parameters
                            .iter()
                            .find(|p| p.track == id && p.insert.is_none())
                            .and_then(|p| p.value(t))
                    {
                        let gain = ((target[0] * target[0] + target[1] * target[1]) * 0.5).sqrt();
                        let (l, r) = crate::pan_gains((pan * 2. - 1.) as f32);
                        target = [gain * l, gain * r];
                    }
                    if let Some(gains) = &g.levels.drums[track] {
                        target[0] *= gains[pair - 128];
                        target[1] *= gains[pair - 128];
                    }
                    let level = ((target[0] * target[0] + target[1] * target[1]) * 0.5).sqrt();
                    g.slots[track].drum_room[pair - 128] = if audible { level } else { 0. };
                }
                let x = bus.trim[0].add_peak(
                    &mut bus.out.l[..n],
                    l,
                    if audible { target[0] } else { 0. },
                );
                let y = bus.trim[1].add_peak(
                    &mut bus.out.r[..n],
                    r,
                    if audible { target[1] } else { 0. },
                );
                g.mixer.note_bus(id - BUS_BASE, [x, y], n);
            } else {
                let slot = &mut g.slots[i];
                let (a, b) = (&mut slot.left[..n], &mut slot.right[..n]);
                // Out of the node while `sum` reads the others.
                if let Some(mut delay) = self.nodes[i].delay.take() {
                    // A parent opened solely for a soloed child must not pass
                    // unassigned kit pieces on its own instrument pair.
                    if self.nodes[i].pass_only {
                        a.fill(0.);
                        b.fill(0.);
                    }
                    let latency = self.sum(i, None, n, slot.latency);
                    delay.align(a, b, latency - slot.latency);
                    self.nodes[i].delay = Some(delay);
                    for j in 0..n {
                        a[j] += self.key.l[j];
                        b[j] += self.key.r[j];
                    }
                    slot.latency = latency;
                }
                if slot.defer {
                    slot.input_ramp.scale_stereo(a, b, slot.input_gain);
                    slot.latency = self.chain(i, &mut slot.track.inserts, a, b, slot.latency);
                }
                let isolated = !self.nodes[i].audible;
                let (x, y) = if isolated {
                    (0., 0.)
                } else {
                    Graph::automated_targets(&g.mixer, &g.levels, i, false)
                };
                let node = &mut self.nodes[i];
                if let Some(pre) = &mut node.pre {
                    let gain = if !isolated && g.mixer.audible(i, false) {
                        slot.track.gain
                    } else {
                        0.
                    };
                    pre.capture(a, b, gain, slot.latency);
                }
                node.latency = slot.latency;
                node.out.clear(n);
                let lp = slot
                    .ramp_left
                    .add_peak(&mut node.out.l[..n], a, x * slot.track.gain);
                let rp = slot
                    .ramp_right
                    .add_peak(&mut node.out.r[..n], b, y * slot.track.gain);
                if i < g.mixer.len() {
                    g.mixer.track_levels(i, [lp, rp], n);
                }
            }
        }
        l.fill(0.);
        r.fill(0.);
        let max = self.nodes.iter().map(|x| x.latency).max().unwrap_or(0);
        for node in &mut self.nodes {
            // Never write the summed drums back into their own input delay.
            let d = match &mut node.delay {
                Some(delay) if is_bus(node.id) => delay,
                _ => &mut g.slots[node.id].delay,
            };
            d.align(
                &mut node.out.l[..n],
                &mut node.out.r[..n],
                max - node.latency,
            );
            // Post-fader master keys read aligned buffers. Pre-fader taps retain their own latency.
            node.latency = max;
            if g.stems && !is_bus(node.id) {
                let slot = &mut g.slots[node.id];
                slot.stem_left[..n].copy_from_slice(&node.out.l[..n]);
                slot.stem_right[..n].copy_from_slice(&node.out.r[..n]);
            }
            if node.direct {
                for i in 0..n {
                    l[i] += node.out.l[i];
                    r[i] += node.out.r[i];
                }
            }
        }
        g.master_input.scale_stereo(l, r, self.master_gain);
        let end = self.chain(MASTER, &mut g.master, l, r, max);
        g.delays = [max, end];
    }
}
impl Graph {
    pub fn set_routes(&mut self, mut new: Option<Box<RoutePlan>>) -> Option<Box<RoutePlan>> {
        if new
            .as_ref()
            .is_some_and(|p| p.nodes.iter().filter(|n| !is_bus(n.id)).count() != self.slots.len())
        {
            return new;
        }
        if let (Some(old), Some(plan)) = (&mut self.routes, &mut new) {
            for bus in &mut plan.nodes {
                if let Some(prev) = old.nodes.iter_mut().find(|x| x.id == bus.id) {
                    bus.trim = prev.trim;
                    if self.started {
                        bus.input_ramp = prev.input_ramp;
                    }
                    // Preserve history only when both plans need this delay.
                    // Adding/removing a drum group must keep the new topology.
                    if let (Some(next), Some(old)) = (&mut bus.delay, &mut prev.delay) {
                        std::mem::swap(next, old);
                    }
                }
            }
            for e in &mut plan.edges {
                if let Some(p) = old.edges.iter_mut().find(|p| {
                    old.nodes[p.src].id == plan.nodes[e.src].id
                        && p.insert == e.insert
                        && old.nodes.get(p.dst).map(|d| d.id) == plan.nodes.get(e.dst).map(|d| d.id)
                }) {
                    e.ramp = p.ramp;
                    std::mem::swap(&mut e.delay, &mut p.delay);
                }
            }
            for d in &mut plan.detectors {
                if let Some(p) = old.detectors.iter_mut().find(|x| x.id == d.id) {
                    std::mem::swap(&mut d.delay, &mut p.delay);
                }
            }
        }
        for (i, s) in self.slots.iter_mut().enumerate() {
            s.input_gain = new.as_ref().map_or(1., |p| p.nodes[i].input_gain);
            if !self.started {
                s.input_ramp = Ramp::at(s.input_gain);
            }
            let mut mask = 0u128;
            if let Some(plan) = &new {
                for node in &plan.nodes {
                    if let Some((track, pair, _)) = node.port
                        && track == i
                        && pair >= 128
                    {
                        mask |= 1u128 << (pair - 128);
                    }
                }
            }
            s.drum_mask = mask;
            for (k, room) in s.drum_room.iter_mut().enumerate() {
                if mask & (1u128 << k) == 0 {
                    *room = 1.;
                }
            }
            s.track.instrument.split_drums(mask);
            s.defer = new
                .as_ref()
                .is_some_and(|p| p.edges.iter().any(|e| e.dst == i));
        }
        if !self.started {
            self.master_input = Ramp::at(new.as_ref().map_or(1., |p| p.master_gain));
        }
        std::mem::replace(&mut self.routes, new)
    }
    pub fn load_bus(&mut self, id: usize, mut chain: Vec<Insert>) {
        if is_bus(id) {
            super::reserve_chain(&mut chain);
            self.buses[id - BUS_BASE] = chain;
        }
    }
}
