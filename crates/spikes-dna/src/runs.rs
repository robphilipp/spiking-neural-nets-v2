//! Lists of neurons that are mostly ranges: "from `exc` to `inh`" names two populations, whose neurons are numbered one
//! after the other. So a list keeps its runs of consecutive numbers, 8 bytes each, however long they are.

use std::ops::Range;

/// Neurons in order (indices into [`crate::NetworkDescription::neurons`]), possibly with repeats. Two lists with the
/// same neurons in the same order are equal, however they were put together.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub struct NeuronRuns {
    runs: Vec<Run>,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
struct Run {
    /// Its first neuron.
    first: u32,
    /// How many neurons the list has up to the end of this run.
    end: u32,
}

impl NeuronRuns {
    /// No neurons.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a neuron at the end.
    pub fn push(&mut self, neuron: u32) {
        self.push_range(neuron..neuron + 1);
    }

    /// Adds consecutive neurons at the end.
    ///
    /// # Panics
    /// If the list gets longer than 2³² - 1.
    pub fn push_range(&mut self, range: Range<u32>) {
        if range.is_empty() {
            return;
        }
        let len = self.runs.last().map_or(0, |r| r.end);
        let end = len
            .checked_add(range.end - range.start)
            .expect("a list of fewer than 2³² neurons");
        let start = self.runs.len().checked_sub(2).map_or(0, |i| self.runs[i].end);
        match self.runs.last_mut() {
            Some(last) if last.first.checked_add(len - start) == Some(range.start) => last.end = end,
            _ => self.runs.push(Run {
                first: range.start,
                end,
            }),
        }
    }

    /// Adds another list's neurons at the end.
    pub fn append(&mut self, other: &Self) {
        for range in other.ranges() {
            self.push_range(range);
        }
    }

    /// How many (with repeats).
    pub fn len(&self) -> usize {
        self.runs.last().map_or(0, |r| r.end as usize)
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.runs.is_empty()
    }

    /// The runs of consecutive neurons, in order.
    pub fn ranges(&self) -> impl ExactSizeIterator<Item = Range<u32>> + Clone + '_ {
        (0..self.runs.len()).map(|i| {
            let run = self.runs[i];
            run.first..run.first + (run.end - self.start(i))
        })
    }

    /// The neurons, in order.
    pub fn iter(&self) -> impl Iterator<Item = u32> + Clone + '_ {
        self.ranges().flatten()
    }

    /// The `i`-th neuron.
    pub fn get(&self, i: usize) -> Option<u32> {
        let at = self.runs.partition_point(|r| r.end as usize <= i);
        let run = self.runs.get(at)?;
        Some(run.first + (i as u32 - self.start(at)))
    }

    /// Where `neuron` is in the list, which must be ascending ([`Self::ascending`]).
    pub fn position(&self, neuron: u32) -> Option<usize> {
        let at = self.runs.partition_point(|r| r.first <= neuron).checked_sub(1)?;
        let (run, start) = (self.runs[at], self.start(at));
        let i = start + (neuron - run.first);
        (i < run.end).then_some(i as usize)
    }

    /// The same neurons in ascending order, each once.
    pub fn ascending(&self) -> Self {
        let mut ranges: Vec<Range<u32>> = self.ranges().collect();
        ranges.sort_unstable_by_key(|r| (r.start, r.end));
        let mut out = Self::new();
        let mut next = 0;
        for range in ranges {
            out.push_range(range.start.max(next)..range.end);
            next = next.max(range.end);
        }
        out
    }

    /// Those that are in both lists, which must be ascending ([`Self::ascending`]).
    pub fn and(&self, other: &Self) -> Self {
        let mut out = Self::new();
        // (A list may have many more runs than the other: so its next run is searched for, not gone to.)
        let (few, many) = if self.runs.len() <= other.runs.len() {
            (self, other)
        } else {
            (other, self)
        };
        for range in few.ranges() {
            many.add_common(range, &mut out);
        }
        out
    }

    /// Those that are in `some`, too, which must be ascending ([`Self::ascending`]): in the order they have here, with repeats.
    pub fn among(&self, some: &Self) -> Self {
        let mut out = Self::new();
        for range in self.ranges() {
            some.add_common(range, &mut out);
        }
        out
    }

    /// Adds those in `range` that are in this list, which must be ascending, to another.
    fn add_common(&self, range: Range<u32>, to: &mut Self) {
        let mut at = self.runs.partition_point(|r| r.first <= range.start).saturating_sub(1);
        while let Some(run) = self.runs.get(at).filter(|run| run.first < range.end) {
            let end = run.first + (run.end - self.start(at));
            to.push_range(run.first.max(range.start)..end.min(range.end));
            at += 1;
        }
    }

    /// How many neurons come before run `i`.
    fn start(&self, i: usize) -> u32 {
        i.checked_sub(1).map_or(0, |before| self.runs[before].end)
    }
}

impl From<Range<u32>> for NeuronRuns {
    fn from(range: Range<u32>) -> Self {
        let mut out = Self::new();
        out.push_range(range);
        out
    }
}

impl From<Vec<u32>> for NeuronRuns {
    fn from(neurons: Vec<u32>) -> Self {
        neurons.into_iter().collect()
    }
}

impl FromIterator<u32> for NeuronRuns {
    fn from_iter<I: IntoIterator<Item = u32>>(neurons: I) -> Self {
        let mut out = Self::new();
        for neuron in neurons {
            out.push(neuron);
        }
        out.runs.shrink_to_fit();
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(neurons: &[u32]) {
        let runs: NeuronRuns = neurons.iter().copied().collect();
        assert_eq!(runs.iter().collect::<Vec<_>>(), neurons);
        assert_eq!(runs.len(), neurons.len());
        assert_eq!(runs.is_empty(), neurons.is_empty());
        for i in 0..neurons.len() + 2 {
            assert_eq!(runs.get(i), neurons.get(i).copied(), "{i} of {neurons:?}");
        }
        let mut sorted = neurons.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        let ascending = runs.ascending();
        assert_eq!(ascending, sorted.iter().copied().collect(), "{neurons:?}");
        for n in 0..20 {
            assert_eq!(
                ascending.position(n),
                sorted.binary_search(&n).ok(),
                "{n} in {sorted:?}"
            );
        }
    }

    #[test]
    fn a_list_of_runs_is_the_same_as_the_list() {
        for neurons in [
            &[][..],
            &[0],
            &[7],
            &[0, 1, 2, 3],
            &[3, 2, 1, 0],
            &[5, 6, 7, 2, 3, 4],
            &[1, 1, 1],
            &[1, 2, 3, 2, 3, 4],
            &[4, 5, 6, 7, 0, 1, 2, 3],
            &[9, 1, 2, 3, 10, 11, 3, 4, 5, 6, 0],
            &[2, 3, 10, 11, 12, 13, 14, 15, 4, 5, 12],
        ] {
            check(neurons);
        }
    }

    #[test]
    fn ranges_join_up_however_they_are_added() {
        let mut runs = NeuronRuns::from(10..20);
        runs.push_range(20..30);
        runs.push(30);
        runs.push_range(5..5);
        assert_eq!(runs, NeuronRuns::from(10..31));
        assert_eq!(runs.ranges().len(), 1);
        assert_eq!(runs.ranges().next(), Some(10..31));
        // Not the same as the run before the last.
        runs.push_range(0..3);
        runs.push_range(31..33);
        assert_eq!(runs.ranges().collect::<Vec<_>>(), [10..31, 0..3, 31..33]);
        let mut twice = runs.clone();
        twice.append(&runs);
        assert_eq!(twice.len(), 2 * runs.len());
        assert_eq!(twice.ascending().ranges().collect::<Vec<_>>(), [0..3, 10..33]);
    }

    #[test]
    fn what_two_lists_have_in_common() {
        let lists: [&[(u32, u32)]; 5] = [
            &[],
            &[(0, 20)],
            &[(3, 5), (8, 12), (19, 30)],
            &[(1, 4), (5, 9), (11, 12), (25, 26)],
            &[(4, 5)],
        ];
        let lists = lists.map(|ranges| {
            let mut list = NeuronRuns::new();
            ranges.iter().for_each(|&(first, end)| list.push_range(first..end));
            list
        });
        for a in &lists {
            for b in &lists {
                let expected: NeuronRuns = a.iter().filter(|&n| b.position(n).is_some()).collect();
                assert_eq!(a.and(b), expected, "{a:?} and {b:?}");
                assert_eq!(a.among(b), expected, "{a:?} among {b:?}");
            }
        }
    }

    #[test]
    fn those_among_others_keep_their_order_and_repeats() {
        let list: NeuronRuns = vec![9, 1, 2, 3, 10, 11, 3, 4, 5, 6, 0, 3].into();
        let some: NeuronRuns = vec![0, 3, 4, 10, 11, 12].into();
        assert_eq!(list.among(&some), vec![3, 10, 11, 3, 4, 0, 3].into());
        assert!(list.among(&NeuronRuns::new()).is_empty());
    }

    #[test]
    fn a_run_may_end_at_the_last_number() {
        let last = u32::MAX - 1;
        let runs = NeuronRuns::from(last - 2..last);
        assert_eq!(runs.iter().last(), Some(last - 1));
        assert_eq!(runs.position(last - 1), Some(1));
        assert_eq!(runs.position(last), None);
    }
}
