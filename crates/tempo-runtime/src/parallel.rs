//! Work shared out among threads: for building large networks. (Running them is up to the shards.)

use std::panic::resume_unwind;
use std::sync::{Mutex, PoisonError};

/// How many threads this machine runs at once.
pub fn cores() -> usize {
    std::thread::available_parallelism().map_or(1, usize::from)
}

/// What `each` makes of every item, in the items' order. Up to `threads` threads take the items one after another, so the
/// order in which they are done differs from run to run. Each thread passes its own `S`, to use memory again.
///
/// # Panics
/// If `each` does.
pub fn map<S: Default, T: Send, R: Send>(
    threads: usize,
    items: Vec<T>,
    each: impl Fn(&mut S, T) -> R + Sync,
) -> Vec<R> {
    let threads = threads.min(items.len());
    if threads <= 1 {
        let mut own = S::default();
        return items.into_iter().map(|item| each(&mut own, item)).collect();
    }
    let total = items.len();
    let items = Mutex::new(items.into_iter().enumerate());
    let work = || {
        let (mut own, mut done) = (S::default(), Vec::new());
        loop {
            let next = items.lock().unwrap_or_else(PoisonError::into_inner).next();
            let Some((i, item)) = next else { return done };
            done.push((i, each(&mut own, item)));
        }
    };
    let mut results: Vec<Option<R>> = Vec::new();
    results.resize_with(total, || None);
    std::thread::scope(|scope| {
        let others: Vec<_> = (1..threads).map(|_| scope.spawn(work)).collect();
        let mut done = work();
        for other in others {
            done.extend(other.join().unwrap_or_else(|panic| resume_unwind(panic)));
        }
        for (i, result) in done {
            results[i] = Some(result);
        }
    });
    results.into_iter().flatten().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_come_in_order_whatever_the_number_of_threads() {
        let expected: Vec<u64> = (0..1_000).map(|i| i * i).collect();
        for threads in [0, 1, 3, 2_000] {
            let squares = map(threads, (0..1_000).collect(), |seen: &mut u64, i: u64| {
                *seen += 1;
                assert!(*seen <= 1_000);
                i * i
            });
            assert_eq!(squares, expected);
        }
        assert_eq!(map(4, Vec::<u8>::new(), |(), x| x), []);
        assert!(cores() > 0);
    }

    #[test]
    #[should_panic(expected = "number 700")]
    fn a_panic_is_passed_on() {
        map(4, (0..1_000).collect(), |(), i: u32| assert!(i != 700, "number {i}"));
    }
}
