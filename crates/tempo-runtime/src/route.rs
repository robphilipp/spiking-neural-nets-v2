//! Fan-out routes: one send that reaches many actors, each after its own delay.

use tempo_core::{ActorId, SimDuration};

use crate::EdgeIdx;
use crate::turns::Place;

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

/// Optional random variation added to every edge delay of a route (intentional timing noise).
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

    pub(crate) fn delay(self) -> SimDuration {
        SimDuration::from_nanos(u64::from(self.delay_ns))
    }
}

/// A route's edges to the actors on one shard, in the order they were added. A network has billions of them across a
/// cluster, so they are small: 8 bytes each if they all have the same delay, otherwise 12.
#[derive(Clone, Debug, Default)]
pub(crate) struct Edges {
    /// For each edge where its target is, its index there and, unless `same`, its delay in ns.
    words: Vec<u32>,
    /// The delay of all of them in ns (0 if there are none).
    same: Option<u32>,
}

impl Edges {
    fn stride(&self) -> usize {
        if self.same.is_some() || self.words.is_empty() {
            2
        } else {
            3
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.words.len() / self.stride()
    }

    /// The edges as (target, its index there) with the delay they share, if they do.
    #[inline(always)]
    pub(crate) fn alike(&self) -> Option<(SimDuration, impl ExactSizeIterator<Item = (Place, EdgeIdx)> + '_)> {
        let delay = SimDuration::from_nanos(u64::from(self.same?));
        let edges = self
            .words
            .chunks_exact(2)
            .map(|w| (Place::from_raw(w[0]), EdgeIdx(w[1])));
        Some((delay, edges))
    }

    #[inline]
    pub(crate) fn iter(&self) -> impl ExactSizeIterator<Item = Edge> + '_ {
        let same = self.same;
        self.words.chunks_exact(self.stride()).map(move |w| Edge {
            to: Place::from_raw(w[0]),
            edge: EdgeIdx(w[1]),
            delay_ns: same.unwrap_or_else(|| w[2]),
        })
    }

    /// The shortest and the longest delay, if there are any edges.
    pub(crate) fn delays(&self) -> Option<(SimDuration, SimDuration)> {
        let ns = |ns: u32| SimDuration::from_nanos(u64::from(ns));
        match self.same {
            Some(same) => Some((ns(same), ns(same))),
            None => {
                let all = || self.words.chunks_exact(3).map(|w| w[2]);
                Some((ns(all().min()?), ns(all().max()?)))
            }
        }
    }

    pub(crate) fn push(&mut self, e: Edge) {
        if self.words.is_empty() {
            self.same = Some(e.delay_ns);
        } else if self.same.is_some_and(|same| same != e.delay_ns) {
            let edges: Vec<Edge> = self.iter().collect();
            self.words = Vec::with_capacity(3 * (edges.len() + 1));
            self.same = None;
            for e in edges {
                self.words.extend([e.to.raw(), e.edge.0, e.delay_ns]);
            }
        }
        self.words.extend([e.to.raw(), e.edge.0]);
        if self.same.is_none() {
            self.words.push(e.delay_ns);
        }
    }

    /// Removes the edge to `to` with this index there. Returns whether there was one.
    pub(crate) fn remove(&mut self, to: Place, edge: EdgeIdx) -> bool {
        let stride = self.stride();
        let Some(i) = self.iter().position(|e| (e.to, e.edge) == (to, edge)) else {
            return false;
        };
        self.words.drain(i * stride..(i + 1) * stride);
        if self.words.is_empty() {
            self.same = None;
        }
        true
    }

    pub(crate) fn shrink_to_fit(&mut self) {
        self.words.shrink_to_fit();
    }

    pub(crate) fn memory_bytes(&self) -> usize {
        self.words.capacity() * size_of::<u32>()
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
        all.iter().for_each(|&e| edges.push(e));
        assert_eq!((edges.words.len(), edges.delays()), (10, Some((ns(70), ns(70)))));
        assert_eq!(edges.iter().collect::<Vec<_>>(), all);
        assert!(edges.alike().is_some());
        // One with another delay: from then on, each keeps its own.
        all.push(edge(5, u64::from(u32::MAX)));
        edges.push(all[5]);
        assert_eq!((edges.len(), edges.words.len()), (6, 18));
        assert_eq!(edges.delays(), Some((ns(70), MAX_ROUTE_DELAY)));
        assert!(edges.alike().is_none());
        assert_eq!(edges.iter().collect::<Vec<_>>(), all);
        assert!(!edges.remove(Place::new(3, 2), EdgeIdx(103)));
        assert!(edges.remove(Place::new(3, 2), EdgeIdx(102)));
        all.remove(2);
        assert_eq!(edges.iter().collect::<Vec<_>>(), all);
        for e in all {
            assert!(edges.remove(e.to, e.edge));
        }
        assert_eq!((edges.len(), edges.delays()), (0, None));
        edges.push(edge(1, 5));
        assert_eq!(edges.delays(), Some((ns(5), ns(5))));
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
