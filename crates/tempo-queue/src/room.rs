use std::collections::VecDeque;

/// How much space a list needs that is filled and emptied again and again: about what it needed lately. So it keeps its
/// space from one time to the next, but gives it back after a burst.
///
/// (Without it, a list keeps the space of its largest burst for good. When all of a network's neurons get something at
/// once, that is more than the neurons themselves take.)
#[derive(Copy, Clone, Debug, Default)]
pub struct Room {
    /// The most it has held, less a part for each time since.
    lately: usize,
}

impl Room {
    /// Space for so many is always kept.
    pub const ALWAYS: usize = 1 << 14;

    /// Notes that a list with space for `capacity` has held `held` this time, and is empty again. Returns how much space
    /// it is to keep, if it has more than that.
    #[inline]
    pub fn after(&mut self, held: usize, capacity: usize) -> Option<usize> {
        if held == 0 {
            return None;
        }
        // (Lists double, so one that always holds the same has space for up to twice that.)
        let enough = (4 * self.lately).max(Self::ALWAYS);
        self.lately = held.max(self.lately - self.lately / 8);
        (capacity > enough).then_some(enough)
    }

    /// Empties a list.
    #[inline]
    pub fn empty<T>(&mut self, list: &mut Vec<T>) {
        let held = list.len();
        list.clear();
        self.emptied(list, held);
    }

    /// As [`Self::empty`], for a list that is empty already and held `held`.
    #[inline]
    pub fn emptied<T>(&mut self, list: &mut Vec<T>, held: usize) {
        debug_assert!(list.is_empty());
        if let Some(enough) = self.after(held, list.capacity()) {
            list.shrink_to(enough);
        }
    }
}

/// Gives back space of a queue that is hardly ever empty, once it holds far less than it has space for. (So seldom that
/// moving what it holds doesn't matter.)
#[inline]
pub fn trim<T>(queue: &mut VecDeque<T>) {
    if queue.capacity() > Room::ALWAYS && queue.len() < queue.capacity() / 8 {
        queue.shrink_to(queue.capacity() / 4);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_gives_back_the_space_of_a_burst_but_keeps_what_it_needs_all_the_time() {
        let (mut room, mut list) = (Room::default(), Vec::new());
        let mut hold = |n: usize| {
            list.extend(0..n);
            let had = list.capacity();
            room.empty(&mut list);
            (had, list.capacity())
        };
        hold(1_000);
        let (had, has) = hold(1_000_000);
        assert!(had >= 1_000_000 && has <= Room::ALWAYS, "{had} -> {has}");
        // A second time, it is no longer an exception.
        for _ in 0..10 {
            let (had, has) = hold(1_000_000);
            assert_eq!(had, has);
        }
        // And when that is over, it is given back bit by bit.
        for _ in 0..100 {
            hold(1_000);
        }
        assert!(hold(1_000).1 <= Room::ALWAYS);
    }

    #[test]
    fn a_queue_is_trimmed_when_little_is_left() {
        let mut queue: VecDeque<usize> = (0..1_000_000).collect();
        while let Some(i) = queue.pop_front() {
            assert_eq!(i + queue.len(), 999_999);
            trim(&mut queue);
            assert!(queue.capacity() <= (8 * queue.len()).max(Room::ALWAYS).max(4 * 1_048_576 / 4));
        }
        assert!(queue.capacity() <= Room::ALWAYS);
    }
}
