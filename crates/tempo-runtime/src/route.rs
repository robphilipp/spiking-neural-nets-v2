//! Fan-out routes: one send that reaches many actors, each after its own delay.

use std::sync::Arc;

use tempo_core::{ActorId, SimDuration};

use crate::EdgeIdx;
use crate::turns::{Place, fetch_ahead};

/// One connection in a route.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct RouteEdge {
    /// The receiving actor.
    pub target: ActorId,
    /// Delay from the send time to delivery, e.g. axon propagation delay.
    pub delay: SimDuration,
    /// The receiver's index for this connection, passed to its `on_route_message`.
    pub edge: EdgeIdx,
}

/// Edges of many routes at once, all to the same few actors (see [`crate::Runtime::add_edges`]).
#[derive(Clone, Debug, Default)]
pub struct EdgesOnto {
    /// The receiving actors, on this node.
    pub targets: Vec<ActorId>,
    /// The edges, in any order.
    pub edges: Vec<NumberedEdge>,
}

/// One of [`EdgesOnto`]. A large network has billions of them while it is built, so they are small.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct NumberedEdge {
    /// The sending actor, as numbered by whoever adds the edges.
    pub from: u32,
    /// The receiving actor: its place in [`EdgesOnto::targets`].
    pub target: u32,
    /// The receiver's index for this connection.
    pub edge: EdgeIdx,
    /// Delay from the send time to delivery, in ns.
    pub delay_ns: u32,
}

/// Optional random variation added to every edge delay (intentional timing noise): see [`crate::Runtime::set_jitter`].
///
/// The variation is a deterministic function of `(seed, sender, sequence number, target, the target's edge index)`,
/// so it is reproducible and does not depend on where (on which shard or node) the route is expanded. Delays never
/// go below zero.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Jitter {
    /// No variation.
    #[default]
    None,
    /// Uniform in `[-half_width, +half_width]`.
    Uniform {
        /// Half the width of the interval.
        half_width: SimDuration,
    },
    /// Normal with mean 0 and this standard deviation.
    Normal {
        /// Standard deviation.
        sigma: SimDuration,
    },
}

/// The longest delay a route edge can have: 2³² − 1 ns, about 4.29 s.
pub const MAX_ROUTE_DELAY: SimDuration = SimDuration::from_nanos(u32::MAX as u64);

/// A route edge to an actor on this shard.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Edge {
    pub(crate) to: Place,
    pub(crate) edge: EdgeIdx,
    delay_ns: u32,
}

impl Edge {
    /// The edge `e`, whose target is at `to`.
    ///
    /// # Panics
    /// If the delay is longer than [`MAX_ROUTE_DELAY`].
    pub(crate) fn new(e: RouteEdge, to: Place) -> Self {
        let delay_ns = u32::try_from(e.delay.as_nanos()).unwrap_or_else(|_| {
            panic!(
                "route edge to {} has a delay of {}, longer than the longest a route can hold ({MAX_ROUTE_DELAY})",
                e.target, e.delay
            )
        });
        Self {
            to,
            edge: e.edge,
            delay_ns,
        }
    }

    pub(crate) fn from_parts(to: Place, edge: EdgeIdx, delay_ns: u32) -> Self {
        Self { to, edge, delay_ns }
    }

    pub(crate) fn delay(self) -> SimDuration {
        SimDuration::from_nanos(u64::from(self.delay_ns))
    }

    /// The same edge with another delay, if a route can hold it.
    pub(crate) fn with_delay(self, delay: SimDuration) -> Option<Self> {
        let delay_ns = u32::try_from(delay.as_nanos()).ok()?;
        Some(Self { delay_ns, ..self })
    }
}

/// A route's edges to the actors on one shard, those with the shortest delays first. A network has billions of them
/// across a cluster, so they are small: 8 bytes each.
///
/// Sends that are on their way share them. So a change to a route makes a new list, and what was sent before goes on
/// along the old one.
#[derive(Clone, Debug, Default)]
pub(crate) struct Edges {
    /// For each edge where its target is, and in one number its index there (the lower `bits`) and how much longer it
    /// takes than the edge before, in ns. If that is too much for the bits left, all of it is in a pair before, to
    /// [`NOWHERE`].
    pairs: Arc<[[u32; 2]]>,
    bits: u32,
    len: u32,
    /// The shortest and the longest delay in ns.
    delays: [u32; 2],
}

/// No actor is here.
const NOWHERE: u32 = Place::END.raw();

/// How far a send has got along some [`Edges`].
#[derive(Copy, Clone, Debug)]
pub(crate) struct Passed {
    /// So many pairs.
    pairs: u32,
    /// The delay they have led to.
    delay_ns: u32,
}

impl Edges {
    /// These edges. (Those with the same delay stay in this order.)
    pub(crate) fn new(edges: &[Edge]) -> Self {
        // (The delay and the number in one: sorted faster than edges are.)
        let mut order: Vec<u64> = (edges.iter().enumerate())
            .map(|(i, e)| u64::from(e.delay_ns) << 32 | i as u64)
            .collect();
        order.sort_unstable();
        let edges = order.iter().map(|key| edges[*key as u32 as usize]);
        Self::sorted(edges, &mut Vec::with_capacity(order.len()))
    }

    /// These edges, which come with the shortest delays first. (`pairs` is for using memory again.)
    pub(crate) fn sorted(edges: impl ExactSizeIterator<Item = Edge> + Clone, pairs: &mut Vec<[u32; 2]>) -> Self {
        let len = edges.len() as u32;
        let Some(first) = edges.clone().next() else {
            return Self::default();
        };
        let bits = u32::BITS - edges.clone().fold(0, |all, e| all | e.edge.0).leading_zeros();
        pairs.clear();
        let mut before = first.delay_ns;
        for e in edges {
            let mut more = u64::from(e.delay_ns - before);
            if more << bits > u64::from(u32::MAX) {
                pairs.push([NOWHERE, more as u32]);
                more = 0;
            }
            pairs.push([e.to.raw(), e.edge.0 | (more << bits) as u32]);
            before = e.delay_ns;
        }
        Self {
            pairs: pairs.as_slice().into(),
            bits,
            len,
            delays: [first.delay_ns, before],
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.len as usize
    }

    /// Where every send begins.
    #[inline]
    pub(crate) fn start(&self) -> Passed {
        Passed {
            pairs: 0,
            delay_ns: self.delays[0],
        }
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = Edge> + '_ {
        self.after(self.start())
    }

    /// The edges that haven't been passed.
    #[inline]
    pub(crate) fn after(&self, passed: Passed) -> impl Iterator<Item = Edge> + '_ {
        let mut delay_ns = passed.delay_ns;
        self.pairs[passed.pairs as usize..].iter().filter_map(move |&pair| {
            let edge = self.edge(pair, delay_ns);
            delay_ns = edge.delay_ns;
            (pair[0] != NOWHERE).then_some(edge)
        })
    }

    /// What a pair stands for, after one that has led to a delay of `before` ns.
    #[inline(always)]
    fn edge(&self, [to, more]: [u32; 2], before: u32) -> Edge {
        let bits = if to == NOWHERE { 0 } else { self.bits };
        Edge {
            to: Place::from_raw(to),
            edge: EdgeIdx(more & ((1u64 << bits) - 1) as u32),
            delay_ns: before + (u64::from(more) >> bits) as u32,
        }
    }

    /// Goes on along the edges whose delay is under `before` ns, passing each to `each`. Returns how many those are,
    /// and the delay of the next one after them.
    #[inline(always)]
    pub(crate) fn pass(
        &self,
        passed: &mut Passed,
        before: u64,
        mut each: impl FnMut(Edge),
    ) -> (usize, Option<SimDuration>) {
        let mut number = 0;
        for (i, &pair) in self.pairs[passed.pairs as usize..].iter().enumerate() {
            let edge = self.edge(pair, passed.delay_ns);
            if pair[0] != NOWHERE {
                if u64::from(edge.delay_ns) >= before {
                    passed.pairs += i as u32;
                    return (number, Some(edge.delay()));
                }
                each(edge);
                number += 1;
            }
            passed.delay_ns = edge.delay_ns;
        }
        (number, None)
    }

    /// Fetches the edges after these ahead: the first lines, by which the processor sees that it goes on.
    #[inline]
    pub(crate) fn fetch(&self, passed: Passed) {
        let pairs = &self.pairs[passed.pairs as usize..];
        fetch_ahead(&pairs[..pairs.len().min(16)]);
    }

    /// The shortest and the longest delay, if there are any edges.
    pub(crate) fn delays(&self) -> Option<(SimDuration, SimDuration)> {
        let [shortest, longest] = self.delays.map(|ns| SimDuration::from_nanos(u64::from(ns)));
        (self.len > 0).then_some((shortest, longest))
    }

    pub(crate) fn add(&mut self, more: impl IntoIterator<Item = Edge>) {
        *self = Self::new(&self.iter().chain(more).collect::<Vec<_>>());
    }

    /// Removes the edge to `to` with this index there. Returns whether there was one.
    pub(crate) fn remove(&mut self, to: Place, edge: EdgeIdx) -> bool {
        let mut edges: Vec<Edge> = self.iter().collect();
        let Some(i) = edges.iter().position(|e| (e.to, e.edge) == (to, edge)) else {
            return false;
        };
        edges.remove(i);
        *self = Self::new(&edges);
        true
    }

    pub(crate) fn memory_bytes(&self) -> usize {
        size_of_val(&*self.pairs)
    }
}

impl Jitter {
    /// How much the jitter can shorten a delay, for computing the lookahead. Normal jitter is unbounded, so this
    /// uses 5σ; the rare larger reductions are counted as lookahead violations.
    pub(crate) fn max_reduction(self) -> SimDuration {
        match self {
            Self::None => SimDuration::ZERO,
            Self::Uniform { half_width } => half_width,
            Self::Normal { sigma } => sigma.saturating_mul(5),
        }
    }

    /// Applies the jitter to `delay` for the edge to `target` (its edge index `edge`) of message `(src, seq)`.
    pub(crate) fn apply(
        self,
        delay: SimDuration,
        seed: u64,
        src: ActorId,
        seq: u64,
        target: ActorId,
        edge: u32,
    ) -> SimDuration {
        let at = Edgewise {
            seed,
            src,
            seq,
            target,
            edge,
        };
        let offset_ns = match self {
            Self::None => return delay,
            Self::Uniform { half_width } => {
                let u = unit_f64(at.mix(0));
                (2.0 * u - 1.0) * half_width.as_nanos() as f64
            }
            Self::Normal { sigma } => {
                // Box–Muller transform from two independent uniforms; 1 - u keeps the log argument in (0, 1].
                let u1 = 1.0 - unit_f64(at.mix(1));
                let u2 = unit_f64(at.mix(2));
                let z = (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos();
                z * sigma.as_nanos() as f64
            }
        };
        let ns = (delay.as_nanos() as f64 + offset_ns).round().max(0.0);
        SimDuration::from_nanos(ns as u64)
    }
}

/// SplitMix64 finalizer: a fast, well-mixed hash of a `u64`.
pub(crate) fn splitmix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// What one edge's jitter depends on.
struct Edgewise {
    seed: u64,
    src: ActorId,
    seq: u64,
    target: ActorId,
    edge: u32,
}

impl Edgewise {
    fn mix(&self, stream: u64) -> u64 {
        let h = splitmix(self.seed ^ splitmix(self.src.raw()));
        let h = splitmix(h ^ self.seq);
        let h = splitmix(h ^ self.target.raw());
        splitmix(h ^ (u64::from(self.edge) << 2 | stream))
    }
}

/// A uniform value in `[0, 1)` from 53 random bits.
fn unit_f64(bits: u64) -> f64 {
    (bits >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_are_small_and_come_back_as_they_were() {
        let edge = |i: u32, delay: u64| {
            let e = RouteEdge {
                target: ActorId::from_raw(0),
                delay: SimDuration::from_nanos(delay),
                edge: EdgeIdx(100 + i),
            };
            Edge::new(e, Place::new(3, i))
        };
        let ns = SimDuration::from_nanos;
        let mut edges = Edges::default();
        assert_eq!((edges.len(), edges.delays(), edges.iter().count()), (0, None, 0));
        let mut all: Vec<Edge> = (0..5).map(|i| edge(i, 70)).collect();
        edges.add(all.iter().copied());
        assert_eq!((edges.len(), edges.memory_bytes()), (5, 40));
        assert_eq!(edges.delays(), Some((ns(70), ns(70))));
        assert_eq!(edges.iter().collect::<Vec<_>>(), all);
        // Others with other delays: the shortest first. (Those with an index up to 107 leave 25 bits for the delay.)
        let sent = edges.clone();
        edges.add([edge(5, u64::from(u32::MAX)), edge(6, 40), edge(7, 70 + (1 << 25) - 1)]);
        all.insert(0, edge(6, 40));
        all.extend([edge(7, 70 + (1 << 25) - 1), edge(5, u64::from(u32::MAX))]);
        assert_eq!((edges.len(), edges.memory_bytes(), sent.len()), (8, 72, 5));
        assert_eq!(edges.delays(), Some((ns(40), MAX_ROUTE_DELAY)));
        assert_eq!(edges.iter().collect::<Vec<_>>(), all);
        assert!(!edges.remove(Place::new(3, 2), EdgeIdx(103)));
        assert!(edges.remove(Place::new(3, 2), EdgeIdx(102)));
        all.remove(3);
        assert_eq!(edges.iter().collect::<Vec<_>>(), all);
        for e in all {
            assert!(edges.remove(e.to, e.edge));
        }
        assert_eq!((edges.len(), edges.delays()), (0, None));
        edges.add([edge(1, 5)]);
        assert_eq!(edges.delays(), Some((ns(5), ns(5))));
    }

    #[test]
    fn edges_are_passed_a_piece_at_a_time() {
        // Of each index the bits it needs are kept: none, a few, all.
        for index in [0, 1, 1_000, u32::MAX] {
            let delays = [7, 7, 8, 5_000, 5_000_000, 3_000_000_000, u32::MAX];
            let all: Vec<Edge> = (delays.iter().enumerate())
                .map(|(i, &delay_ns)| Edge {
                    to: Place::new(1, i as u32),
                    edge: EdgeIdx(index),
                    delay_ns,
                })
                .collect();
            let edges = Edges::new(&all);
            assert_eq!(edges.iter().collect::<Vec<_>>(), all);
            let (mut passed, mut seen) = (edges.start(), Vec::new());
            for before in [0, 7, 8, 9, 10, 5_000_000, 5_000_001, 4_000_000_000, 1 << 32] {
                let (number, next) = edges.pass(&mut passed, before, |e| seen.push(e));
                let so_far = all.iter().filter(|e| u64::from(e.delay_ns) < before).count();
                assert_eq!(seen, all[..so_far]);
                assert_eq!(next, all.get(so_far).map(|e| e.delay()));
                assert!(number <= so_far);
                if next.is_some() {
                    assert_eq!(edges.after(passed).collect::<Vec<_>>(), all[so_far..]);
                }
            }
        }
    }

    #[test]
    fn jitter_is_deterministic_and_never_negative() {
        let j = Jitter::Normal {
            sigma: SimDuration::from_micros(50),
        };
        let d = SimDuration::from_micros(20);
        let a: Vec<_> = (0..1000)
            .map(|i| j.apply(d, 7, ActorId::from_raw(3), i, ActorId::from_raw(4), 0))
            .collect();
        let b: Vec<_> = (0..1000)
            .map(|i| j.apply(d, 7, ActorId::from_raw(3), i, ActorId::from_raw(4), 0))
            .collect();
        assert_eq!(a, b);
        assert!(
            a.contains(&SimDuration::ZERO),
            "large sigma should clamp some delays to zero"
        );
    }

    #[test]
    fn normal_jitter_has_the_requested_spread() {
        let sigma_ns = 1_000.0;
        let j = Jitter::Normal {
            sigma: SimDuration::from_nanos(sigma_ns as u64),
        };
        let base = SimDuration::from_millis(1);
        let n = 20_000;
        let samples: Vec<f64> = (0..n)
            .map(|i| {
                j.apply(base, 1, ActorId::from_raw(0), i, ActorId::from_raw(5), 0)
                    .as_nanos() as f64
                    - base.as_nanos() as f64
            })
            .collect();
        let mean = samples.iter().sum::<f64>() / n as f64;
        let sd = (samples.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / n as f64).sqrt();
        assert!(mean.abs() < 30.0, "mean {mean}");
        assert!((sd - sigma_ns).abs() < 30.0, "sd {sd}");
    }

    #[test]
    fn uniform_jitter_stays_in_bounds() {
        let half = SimDuration::from_micros(5);
        let j = Jitter::Uniform { half_width: half };
        let base = SimDuration::from_micros(100);
        for i in 0..5_000 {
            let d = j.apply(base, 9, ActorId::from_raw(1), i, ActorId::from_raw(6), 3);
            assert!(d >= base - half && d <= base + half);
        }
    }
}
