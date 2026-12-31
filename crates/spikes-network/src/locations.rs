//! Where neurons are, at hand while connections are made: each is looked up once for every connection from or onto it.

use std::borrow::Cow;

use spikes_dna::{NeuronRuns, Neurons, Shape, Whereabouts};
use tempo_runtime::parallel;

use crate::ids::RunIndex;

/// Where a network's neurons are: all of them or, of a large network, some, and the others worked out when asked for.
pub(crate) struct Locations<'a> {
    neurons: &'a Neurons,
    shape: Option<&'a Shape>,
    /// Which neurons are at hand, if not all: runs of those that are and those that aren't, and where in `places` each begins
    /// ([`Self::ELSEWHERE`]: it isn't at hand).
    some: Option<(RunIndex, Vec<u32>)>,
    places: Cow<'a, [[f64; 3]]>,
    /// Where each is along the network's shape, if it has one.
    whereabouts: Vec<Whereabouts>,
}

/// So many are worked out at a time.
const AT_A_TIME: usize = 10_000;

impl<'a> Locations<'a> {
    const ELSEWHERE: u32 = u32::MAX;

    /// With all neurons at hand.
    pub(crate) fn all(neurons: &'a Neurons, shape: Option<&'a Shape>, threads: usize) -> Self {
        let places = neurons.locations();
        Self {
            neurons,
            shape,
            some: None,
            whereabouts: whereabouts(shape, &places, threads),
            places,
        }
    }

    /// With these neurons (ascending) at hand.
    pub(crate) fn some(neurons: &'a Neurons, shape: Option<&'a Shape>, some: &NeuronRuns, threads: usize) -> Self {
        let (mut firsts, mut starts, mut next, mut count) = (Vec::new(), Vec::new(), 0, 0);
        let mut parts = Vec::new();
        for run in some.ranges() {
            if run.start > next || firsts.is_empty() && run.start > 0 {
                firsts.push(next);
                starts.push(Self::ELSEWHERE);
            }
            firsts.push(run.start);
            starts.push(count);
            count += run.len() as u32;
            next = run.end;
            parts.extend((run.clone().step_by(AT_A_TIME)).map(|first| first..run.end.min(first + AT_A_TIME as u32)));
        }
        let end = neurons.len() as u32;
        if next < end || firsts.is_empty() {
            firsts.push(next);
            starts.push(Self::ELSEWHERE);
        }
        let place = |(): &mut (), some: std::ops::Range<u32>| some.map(|i| neurons.place(i)).collect::<Vec<_>>();
        let places = parallel::map(threads, parts, place).concat();
        Self {
            neurons,
            shape,
            some: Some((RunIndex::new(firsts, end), starts)),
            whereabouts: whereabouts(shape, &places, threads),
            places: places.into(),
        }
    }

    /// All of them, in order, if they are at hand.
    pub(crate) fn places(&self) -> &[[f64; 3]] {
        assert!(self.some.is_none(), "all are at hand");
        &self.places
    }

    /// Whether the network has a shape, so that some connections aren't straight.
    pub(crate) fn is_bent(&self) -> bool {
        self.shape.is_some()
    }

    /// Where neuron `i` is among those at hand, if it is.
    #[inline]
    fn at_hand(&self, i: u32) -> Option<usize> {
        let Some((runs, starts)) = &self.some else {
            return Some(i as usize);
        };
        let (run, further) = runs.of(i);
        let start = starts[run];
        (start != Self::ELSEWHERE).then(|| (start + further) as usize)
    }

    /// Where neuron `i` is, µm.
    #[inline]
    pub(crate) fn of(&self, i: u32) -> [f64; 3] {
        match self.at_hand(i) {
            Some(at) => self.places[at],
            None => self.neurons.place(i),
        }
    }

    /// How long a connection between two neurons is, µm: straight, or the shortest way inside the network's shape.
    #[inline]
    pub(crate) fn between(&self, a: u32, b: u32) -> f64 {
        if let Some(shape) = self.shape {
            let end = |i: u32| match self.at_hand(i) {
                Some(at) => (self.places[at], self.whereabouts[at]),
                None => {
                    let place = self.neurons.place(i);
                    (place, shape.whereabouts(place))
                }
            };
            return shape.length_um(end(a), end(b));
        }
        let (a, b) = (self.of(a), self.of(b));
        (a.iter().zip(&b)).map(|(x, y)| (x - y).powi(2)).sum::<f64>().sqrt()
    }
}

fn whereabouts(shape: Option<&Shape>, places: &[[f64; 3]], threads: usize) -> Vec<Whereabouts> {
    let Some(shape) = shape else {
        return Vec::new();
    };
    let each = |(): &mut (), some: &[[f64; 3]]| some.iter().map(|&p| shape.whereabouts(p)).collect::<Vec<_>>();
    parallel::map(threads, places.chunks(AT_A_TIME).collect(), each).concat()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_neuron_is_where_it_is_whether_at_hand_or_not() {
        let text = "(placement=by_area, shape=(tube=(points=[[-10, 0, 0], [500, 0, 0], [900, 600, 0]], radius=500)),
            neurons=[(name=one, position=[1, 2, 3])], populations=[
            (name=sheet, count=30000, random=(box=(corner=[0, 0, 0], size=[300, 300, 10]))),
            (name=line, count=50, line=(from=[0, 0, 0], to=[400, 100, 0]))])";
        let bent = spikes_dna::parse(text).unwrap();
        let mut straight = bent.clone();
        straight.shape = None;
        for d in [&straight, &bent] {
            let all = Locations::all(&d.neurons, d.shape.as_ref(), 2);
            let n = d.neurons.len() as u32;
            let some: [&[(u32, u32)]; 5] = [
                &[],
                &[(0, n)],
                &[(0, 1)],
                &[(5, 25_000)],
                &[(0, 3), (7, 8), (9, 20_000), (30_000, n)],
            ];
            for some in some {
                let mut runs = NeuronRuns::new();
                some.iter().for_each(|&(first, end)| runs.push_range(first..end));
                let some = Locations::some(&d.neurons, d.shape.as_ref(), &runs, 2);
                for i in 0..n {
                    assert_eq!(some.of(i), d.neurons.place(i));
                }
                for (a, b) in (0..n).step_by(97).zip((0..n).rev().step_by(101)) {
                    assert_eq!(some.between(a, b), all.between(a, b));
                }
            }
        }
    }
}
