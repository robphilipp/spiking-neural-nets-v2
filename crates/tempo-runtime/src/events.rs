//! Domain-event output: what actors report with [`crate::Ctx::emit`].
//!
//! Each shard can, independently: keep events in memory (read with `Runtime::take_events`), pass each one to a
//! callback, and hand them in batches to live subscribers ([`crate::EventStream`]). The Arrow file
//! writer belongs to the neuron crates, since it needs the domain's event schema; it plugs in as a subscriber.

use std::sync::Arc;
use std::time::{Duration, Instant};

use tempo_core::{ActorId, SimDuration, SimTime};

use crate::subscribe::Subscribers;

/// An event emitted by an actor, stamped with when and by whom.
#[derive(Clone, Debug, PartialEq)]
pub struct Emitted<E> {
    /// Simulation time of the emitting handler.
    pub at: SimTime,
    /// The emitting actor.
    pub src: ActorId,
    /// The event.
    pub event: E,
}

/// Callback that receives each emitted event. With several shards it is called from several threads at once.
pub type EventCallback<E> = Arc<dyn Fn(Emitted<E>) + Send + Sync>;

/// Events wait at most this long for more to come before they are handed over (which wakes a thread: with windows of a few
/// dozen microseconds, that would take longer than many a window).
const LONGEST_WAIT: Duration = Duration::from_millis(1);
/// So many are handed over at once.
const MANY: usize = 4096;

/// One shard's event outputs.
pub(crate) struct EventOut<E> {
    pub(crate) buffer: Option<Vec<Emitted<E>>>,
    pub(crate) callback: Option<EventCallback<E>>,
    pending: Vec<Emitted<E>>,
    /// Of what time the oldest of them is.
    oldest: SimTime,
    /// When events were last handed over.
    handed_over: Instant,
    subscribers: Arc<Subscribers<E>>,
}

impl<E: Clone> EventOut<E> {
    pub(crate) fn new(subscribers: Arc<Subscribers<E>>) -> Self {
        Self {
            buffer: None,
            callback: None,
            pending: Vec::new(),
            oldest: SimTime::MAX,
            handed_over: Instant::now(),
            subscribers,
        }
    }

    pub(crate) fn emit(&mut self, event: Emitted<E>) {
        if let Some(callback) = &self.callback {
            callback(event.clone());
        }
        let live = self.subscribers.active();
        if live {
            self.oldest = self.oldest.min(event.at);
        }
        match (&mut self.buffer, live) {
            (Some(buffer), true) => {
                buffer.push(event.clone());
                self.pending.push(event);
            }
            (Some(buffer), false) => buffer.push(event),
            (None, true) => self.pending.push(event),
            (None, false) => {}
        }
    }

    /// Whether there are events that haven't been handed over.
    pub(crate) fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    /// Before a window that ends at `end`: hands over the events of those before it if they are many, if it is time to, or if
    /// they would span more than `longest` with the window's own. See [`Self::flush`].
    pub(crate) fn flush_if_due(&mut self, by_actor: bool, end: SimTime, longest: SimDuration) {
        if self.has_pending()
            && (self.pending.len() >= MANY
                || end.saturating_duration_since(self.oldest) > longest
                || self.handed_over.elapsed() >= LONGEST_WAIT)
        {
            self.flush(by_actor);
        }
    }

    /// Hands the events to the subscribers: `by_actor` if they were emitted actor by actor, to be put in order.
    pub(crate) fn flush(&mut self, by_actor: bool) {
        if !self.pending.is_empty() {
            if by_actor {
                self.pending.sort_by_key(|e| (e.at, e.src));
            }
            self.subscribers.publish(std::mem::take(&mut self.pending));
            self.handed_over = Instant::now();
            self.oldest = SimTime::MAX;
        }
    }
}
