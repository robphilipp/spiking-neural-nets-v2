//! Dividing a large network by area ([`spikes_dna::Placement::ByArea`]).
//!
//! The neurons are taken in patches: some hundred with consecutive numbers that are close together. So it takes no more than a
//! moment to divide even a billion neurons among the partitions, and a few bytes to know which is where. Every node does it for
//! the whole network, and comes to the same. Then it makes only its own neurons.

use std::ops::Range;

use spikes_dna::{NetworkDescription, NeuronRuns, Neurons, Pattern, Placement};
use tempo_runtime::placement::spatial_partitions_weighted;

/// Partitions are for about so many neurons each.
const NEURONS_IN_A_PARTITION: usize = 16_000;
/// The least number of partitions, and what any other is a multiple of.
pub const LEAST_PARTITIONS: u32 = 64;

/// How many partitions a network is divided into ([`tempo_runtime::RuntimeConfig::partitions`]): a multiple of
/// [`LEAST_PARTITIONS`]. It depends only on the network, as its results do on the partitions.
pub fn partitions(description: &NetworkDescription) -> u32 {
    match description.placement {
        Placement::ByNeuron => LEAST_PARTITIONS,
        Placement::ByArea => {
            let times = (description.neurons.len()).div_ceil(NEURONS_IN_A_PARTITION * LEAST_PARTITIONS as usize);
            LEAST_PARTITIONS * times.max(1) as u32
        }
    }
}

/// Each neuron's expected work, for placement: 1, plus its expected incoming connections (a connection with `within` is
/// counted as if the radius took in every sender).
#[derive(Debug)]
pub(crate) struct Work {
    /// It's the same for all neurons from each of these numbers to the next (the first is 0): so much.
    each: Vec<(u32, u64)>,
}

impl Work {
    pub(crate) fn of(description: &NetworkDescription) -> Self {
        // By how much it changes where.
        let mut changes: Vec<(u32, i64)> = vec![(0, 1)];
        for c in &description.connections {
            let senders = c.from.len() as u64;
            let more = match c.pattern {
                Pattern::AllToAll => senders,
                Pattern::OneToOne => 1,
                Pattern::FanIn(k) => u64::from(k).min(senders),
                Pattern::Random(p) => (p * senders as f64).round() as u64,
            } as i64;
            for range in c.to.ranges() {
                changes.extend([(range.start, more), (range.end, -more)]);
            }
        }
        changes.sort_unstable_by_key(|&(number, _)| number);
        let mut now = 0;
        let each = changes.chunk_by(|a, b| a.0 == b.0).map(|some| {
            now += some.iter().map(|&(_, change)| change).sum::<i64>();
            (some[0].0, now as u64)
        });
        Self { each: each.collect() }
    }

    /// For the neurons with these numbers: how many of them one after the other have the same, and how much.
    fn within(&self, numbers: Range<u32>) -> impl Iterator<Item = (u32, u64)> + '_ {
        let first = self.each.partition_point(|&(number, _)| number <= numbers.start) - 1;
        let ends = self.each[first + 1..].iter().map(|&(number, _)| number);
        let mut from = numbers.start;
        (self.each[first..].iter().zip(ends.chain([u32::MAX])))
            .take_while(move |((start, _), _)| *start < numbers.end)
            .map(move |(&(_, work), end)| {
                let count = end.min(numbers.end) - from;
                from += count;
                (count, work)
            })
    }

    /// For each neuron with one of these numbers.
    pub(crate) fn each(&self, numbers: Range<u32>) -> impl Iterator<Item = u64> + '_ {
        self.within(numbers)
            .flat_map(|(count, work)| std::iter::repeat_n(work, count as usize))
    }

    /// For the neurons with these numbers together.
    fn sum(&self, numbers: Range<u32>) -> u64 {
        self.within(numbers).map(|(count, work)| u64::from(count) * work).sum()
    }
}

/// Which partition each neuron is in.
pub(crate) struct Divided {
    /// Neurons with consecutive numbers in the same partition: their numbers, partition by partition, and in order there.
    runs: Vec<Range<u32>>,
    /// Where each partition's begin, and the end.
    starts: Vec<u32>,
}

impl Divided {
    /// Divides the neurons among the partitions: about the same work for each, and close together.
    pub(crate) fn new(neurons: &Neurons, work: &Work, partitions: u32) -> Self {
        let most = (neurons.len() / partitions as usize / 16).clamp(1, 1024) as u32;
        let (mut firsts, mut middles, mut works) = (Vec::new(), Vec::new(), Vec::new());
        neurons.patches(most, |numbers, middle| {
            firsts.push(numbers.start);
            middles.push(middle);
            works.push(work.sum(numbers));
        });
        let partition_of = spatial_partitions_weighted(&middles, &works, partitions);
        drop((middles, works));
        // Patches one after the other in the same partition are one run.
        let mut ends = firsts[1.min(firsts.len())..]
            .iter()
            .copied()
            .chain([neurons.len() as u32]);
        let mut runs: Vec<(u32, Range<u32>)> = Vec::new();
        for (&first, partition) in firsts.iter().zip(&partition_of) {
            let end = ends.next().expect("as many ends");
            match runs.last_mut() {
                Some((last, run)) if *last == partition.0 => run.end = end,
                _ => runs.push((partition.0, first..end)),
            }
        }
        // (A stable sort: in each partition they stay in order.)
        runs.sort_by_key(|&(partition, _)| partition);
        let starts = (0..=partitions)
            .map(|p| runs.partition_point(|&(partition, _)| partition < p) as u32)
            .collect();
        Self {
            runs: runs.into_iter().map(|(_, run)| run).collect(),
            starts,
        }
    }

    /// The numbers of a partition's neurons, ascending.
    pub(crate) fn within(&self, partition: u32) -> &[Range<u32>] {
        let p = partition as usize;
        &self.runs[self.starts[p] as usize..self.starts[p + 1] as usize]
    }

    /// The numbers of the neurons in all these partitions.
    pub(crate) fn among(&self, partitions: Range<u32>) -> NeuronRuns {
        let mut all: Vec<&Range<u32>> = partitions.flat_map(|p| self.within(p)).collect();
        all.sort_unstable_by_key(|run| run.start);
        let mut out = NeuronRuns::new();
        all.into_iter().for_each(|run| out.push_range(run.clone()));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NET: &str = "(placement=by_area,
        neurons=[(name=one, position=[0, 0, 0]), (name=two, position=[500, 500, 0])],
        populations=[
            (name=sheet, count=30000, random=(box=(corner=[0, 0, 0], size=[1000, 1000, 10]))),
            (name=grid, grid=(spacing=[10, 10, 10], shape=[100, 100, 1])),
            (name=line, count=5000, line=(from=[0, 0, 0], to=[1000, 1000, 0])),
            (name=ball, count=2000, random=(ball=(center=[500, 500, 0], radius=100)))],
        sets=[(name=some, members=[one, sheet-7, sheet-8, sheet-9, grid-17, ball])],
        connections=[
            (from=sheet, to=[sheet, line], pattern=fan_in, count=100, weight=1),
            (from=[grid, grid-3], to=some, pattern=all_to_all, weight=1),
            (from=line, to=line, pattern=one_to_one, weight=1),
            (from=ball, to=[two, grid], pattern=random, probability=0.02, weight=1)])";

    #[test]
    fn work_is_a_neuron_and_its_connections() {
        let d = spikes_dna::parse(NET).unwrap();
        let work = Work::of(&d);
        let mut expected = vec![1; d.neurons.len()];
        for (c, each) in d.connections.iter().zip([100, 10_001, 1, 40]) {
            c.to.iter().for_each(|i| expected[i as usize] += each);
        }
        let n = expected.len() as u32;
        assert!(work.each(0..n).eq(expected.iter().copied()));
        for range in [0..0, 0..1, 5..9, 9..12, 2..30_002, 40_000..n, 17..n] {
            let some = &expected[range.start as usize..range.end as usize];
            assert!(work.each(range.clone()).eq(some.iter().copied()), "{range:?}");
            assert_eq!(work.sum(range), some.iter().sum::<u64>());
        }
    }

    #[test]
    fn every_neuron_is_in_one_partition_with_its_neighbors() {
        let d = spikes_dna::parse(NET).unwrap();
        let (n, work) = (d.neurons.len(), Work::of(&d));
        for partitions in [64, 640] {
            let divided = Divided::new(&d.neurons, &work, partitions);
            let mut of = vec![None; n];
            let each: Vec<u64> = work.each(0..n as u32).collect();
            let share = each.iter().sum::<u64>() / u64::from(partitions);
            for p in 0..partitions {
                let mut last = 0;
                let mut own = 0;
                for run in divided.within(p) {
                    assert!(run.start >= last && !run.is_empty());
                    last = run.end;
                    for i in run.clone() {
                        assert_eq!(of[i as usize].replace(p), None);
                        own += each[i as usize];
                    }
                }
                // (Some neurons have 10,000 connections.)
                assert!(
                    own.abs_diff(share) < 2 * share / 10 + 11_000,
                    "{own} instead of {share}"
                );
            }
            assert!(of.iter().all(Option::is_some));
            // One machine's part of three: exactly those of its partitions.
            let (from, to) = (partitions / 3, 2 * partitions / 3);
            let own = divided.among(from..to);
            assert!(
                own.iter()
                    .eq((0..n as u32).filter(|&i| (from..to).contains(&of[i as usize].unwrap())))
            );
        }
    }

    #[test]
    fn a_larger_network_has_more_partitions() {
        let of = |placement: &str, count: &str| {
            let text = format!(
                "(placement={placement}, populations=[(name=a, count={count}, line=(from=[0, 0, 0], to=[9, 9, 9]))])"
            );
            partitions(&spikes_dna::parse(&text).unwrap())
        };
        assert_eq!(of("by_neuron", "1e7"), 64);
        assert_eq!(of("by_area", "10"), 64);
        assert_eq!(of("by_area", "1024000"), 64);
        assert_eq!(of("by_area", "1024001"), 128);
        assert_eq!(of("by_area", "1e9"), 62_528);
    }
}
