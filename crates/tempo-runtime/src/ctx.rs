//! The context an actor gets while handling a message.

use std::any::TypeId;

use tempo_core::{ActorId, OrderKey, SeqCounter, SimDuration, SimTime};

use crate::broadcast::{GroupId, SpatialBroadcast, Target};
use crate::cluster::ALL_SHARDS;
use crate::control::TopologyOp;
use crate::shard::{Core, Item, Routes, World, bits};
use crate::{ActorRng, Emitted, Field, RouteId};

/// Per-actor framework state, stored next to the actor.
#[derive(Debug)]
pub(crate) struct ActorMeta {
    pub(crate) seq: SeqCounter,
    pub(crate) rng: ActorRng,
    /// Set by the control plane: emit detailed events for this actor.
    pub(crate) observed: bool,
    /// A handler panicked (with panic isolation on): further messages are dropped.
    pub(crate) failed: bool,
    /// Every node has a copy of this actor: it reaches only its own node (see [`crate::Runtime::spawn_replicated`]).
    pub(crate) replicated: bool,
}

impl ActorMeta {
    pub(crate) fn new(rng: ActorRng, replicated: bool) -> Self {
        Self {
            seq: SeqCounter::new(),
            rng,
            observed: false,
            failed: false,
            replicated,
        }
    }
}

/// A place in the order of events that an actor has reserved for a message to itself ([`Ctx::reserve`]).
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Reserved(pub(crate) OrderKey);

impl Reserved {
    /// The time it is at.
    pub fn at(self) -> SimTime {
        self.0.at
    }
}

/// What an actor can do while handling a message: read the time, send messages, use its random-number stream,
/// read shared fields, and emit events.
pub struct Ctx<'a, M, E> {
    pub(crate) now: SimTime,
    pub(crate) me: ActorId,
    pub(crate) meta: &'a mut ActorMeta,
    pub(crate) core: &'a mut Core<M, E>,
    pub(crate) routes: &'a Routes,
    pub(crate) world: &'a World,
}

impl<M, E> Ctx<'_, M, E> {
    /// This actor's ID.
    pub fn me(&self) -> ActorId {
        self.me
    }

    /// The current simulation time: the delivery time of the message being handled.
    pub fn now(&self) -> SimTime {
        self.now
    }

    /// `true` if this actor is being observed (see [`crate::Control::observe`]). Use it to decide whether to emit
    /// detailed events, such as every membrane-potential update.
    pub fn is_observed(&self) -> bool {
        self.meta.observed
    }

    /// Sends `msg` to `to`, delivered at the current time (after this handler returns).
    ///
    /// A message to an actor on another shard needs at least the runtime's lookahead as delay; shorter ones are
    /// delivered slightly late and counted in [`crate::Stats::lookahead_violations`].
    pub fn send(&mut self, to: ActorId, msg: M) {
        self.send_at(to, self.now, msg);
    }

    /// Sends `msg` to `to`, delivered `delay` from now.
    pub fn send_after(&mut self, to: ActorId, delay: SimDuration, msg: M) {
        self.send_at(to, self.now + delay, msg);
    }

    /// Sends `msg` to `to`, delivered at `at`.
    ///
    /// # Panics
    /// If `at` is earlier than [`Self::now`].
    pub fn send_at(&mut self, to: ActorId, at: SimTime, msg: M) {
        assert!(at >= self.now, "cannot send into the past: {at} < {}", self.now);
        let mut key = self.next_key(at);
        if (self.meta.replicated || !self.world.node_delay.is_zero())
            && self.world.dir.home(to).is_some_and(|(node, _)| node != self.core.node)
        {
            if self.meta.replicated {
                return; // (The copy on the target's node sends it, with the same key.)
            }
            key.at = key.at.max(self.now + self.world.node_delay);
        }
        if to == self.me && self.core.to_self.limit.is_some_and(|limit| key < limit) {
            self.core.to_self.add(key, msg); // (within its turn)
            return;
        }
        self.core.send(self.world, key, Item::Message { dst: to, msg });
    }

    /// Sends `msg` to this actor after `delay`, e.g. for a timer (see [`crate::Timer`]).
    pub fn schedule_self(&mut self, delay: SimDuration, msg: M) {
        self.send_after(self.me, delay, msg);
    }

    /// Reserves the place in the order of events that a message to this actor itself would have, `delay` from now,
    /// without sending it. An actor that replaces its timer many times within a turn then sends itself only the last one
    /// ([`Self::send_reserved`]).
    pub fn reserve(&mut self, delay: SimDuration) -> Reserved {
        Reserved(self.next_key(self.now + delay))
    }

    /// Sends `msg` to this actor, at a place it has reserved.
    ///
    /// # Panics
    /// If that is earlier than [`Self::now`].
    pub fn send_reserved(&mut self, reserved: Reserved, msg: M) {
        let key = reserved.0;
        assert!(
            key.at >= self.now,
            "cannot send into the past: {} < {}",
            key.at,
            self.now
        );
        if self.core.to_self.limit.is_some_and(|limit| key < limit) {
            self.core.to_self.add(key, msg);
        } else {
            self.core.send(self.world, key, Item::Message { dst: self.me, msg });
        }
    }

    /// Sends `msg` to this actor after `delay`, apart from its other messages: it isn't counted among them. For wake-ups
    /// that only running event by event needs, so that the others (and [`crate::Jitter`]) are the same either way.
    /// Give each a new `number`.
    pub fn schedule_self_apart(&mut self, delay: SimDuration, number: u32, msg: M) {
        let key = OrderKey {
            at: self.now + delay,
            src: self.me,
            seq: 1 << 63 | u64::from(number),
            sub: 0,
        };
        self.core.send(self.world, key, Item::Message { dst: self.me, msg });
    }

    /// The actor's random-number stream, seeded from the runtime seed and the actor's ID. Use `rand::RngExt` for
    /// convenience methods such as `random::<f64>()`.
    pub fn rng(&mut self) -> &mut ActorRng {
        &mut self.meta.rng
    }

    /// This shard's copy of field `F` (see [`crate::Field`]), or `None` if no such field was added.
    pub fn field<F: Field>(&self) -> Option<&F> {
        let index = self.world.field_types.iter().position(|t| *t == TypeId::of::<F>())?;
        self.core.fields[index].as_any().downcast_ref()
    }

    /// This shard's copy of field `F` together with the actor's random stream, for handlers that need both at
    /// once (the borrow checker won't allow [`Self::field`] and [`Self::rng`] together).
    pub fn field_and_rng<F: Field>(&mut self) -> (Option<&F>, &mut ActorRng) {
        let field = self
            .world
            .field_types
            .iter()
            .position(|t| *t == TypeId::of::<F>())
            .and_then(|index| self.core.fields[index].as_any().downcast_ref());
        (field, &mut self.meta.rng)
    }

    /// Broadcasts an update to field `F` on every shard, applied `delay` from now. With several shards, `delay`
    /// should be at least the lookahead.
    ///
    /// # Panics
    /// If no field of type `F` was added to the runtime.
    pub fn update_field<F: Field>(&mut self, delay: SimDuration, update: F::Update) {
        let field = self
            .world
            .field_types
            .iter()
            .position(|t| *t == TypeId::of::<F>())
            .unwrap_or_else(|| panic!("no field of type {}", std::any::type_name::<F>()));
        let key = self.next_key(self.now + delay);
        self.send_everywhere(key, || Item::Field {
            field: field as u16,
            update: Box::new(update.clone()),
        });
    }

    /// Adds an edge to, or prunes an edge from, a route (for example structural plasticity). The change is made on
    /// the route owner's shard, at the next window boundary (running by actor, at the next round's at the latest).
    pub fn change_route(&mut self, route: RouteId, op: TopologyOp) {
        let key = self.next_key(self.now);
        if self.meta.replicated && self.world.dir.route_shard(route).is_none() {
            return; // the copy on the route's node changes it
        }
        self.core.send(
            self.world,
            key,
            Item::Topology {
                route,
                op: Box::new(op),
            },
        );
    }

    /// Queues an event on every shard of every node (or of this one, for an actor with a copy on each).
    fn send_everywhere(&mut self, key: OrderKey, make: impl FnMut() -> Item<M>) {
        if self.meta.replicated {
            self.core.send_to_all_shards(self.world, key, make);
        } else {
            let earliest_away = self.now + self.world.node_delay;
            self.core.send_everywhere(self.world, key, earliest_away, make);
        }
    }

    fn next_key(&mut self, at: SimTime) -> OrderKey {
        OrderKey {
            at,
            src: self.me,
            seq: self.meta.seq.next_seq(),
            sub: 0,
        }
    }
}

impl<M, E: Clone> Ctx<'_, M, E> {
    /// Emits a domain event (a spike, a weight change, …) to the runtime's event outputs. Never blocks.
    pub fn emit(&mut self, event: E) {
        if self.meta.replicated && self.core.node != 0 {
            return; // the first node's copy emits it
        }
        self.core.events.emit(Emitted {
            at: self.now,
            src: self.me,
            event,
        });
    }
}

impl<M: Clone, E> Ctx<'_, M, E> {
    /// Sends `msg` along every edge of `route`, each delivered after that edge's delay from now.
    ///
    /// # Panics
    /// If the route doesn't exist or isn't owned by this actor.
    pub fn fanout(&mut self, route: RouteId, msg: M) {
        self.fanout_at(route, self.now, msg);
    }

    /// Sends `msg` along every edge of `route`, each delivered at `base` plus that edge's delay. Useful when the
    /// send itself is delayed, e.g. by a neuron's rise time.
    ///
    /// A route's edges live with their targets: the edges to actors on this shard are delivered from here, and every
    /// other shard (or node) holding some of the route's edges gets the message once and delivers them there. The
    /// events are the same either way: each is keyed by this send and the receiver's edge index.
    ///
    /// # Panics
    /// If `base` is earlier than [`Self::now`], or the route doesn't exist or isn't owned by this actor.
    pub fn fanout_at(&mut self, route: RouteId, base: SimTime, msg: M) {
        assert!(base >= self.now, "cannot send into the past: {base} < {}", self.now);
        let seq = self.meta.seq.next_seq();
        let world = self.world;
        let home = world
            .dir
            .routes
            .get(route.0 as usize)
            .unwrap_or_else(|| panic!("unknown route {route:?}"));
        assert_eq!(
            home.owner, self.me,
            "{route:?} belongs to {}, not {}",
            home.owner, self.me
        );
        let shard = self.core.shard;
        // This shard's slice.
        if let Some(edges) = self.routes.get(&route) {
            self.core
                .spread(world, edges, home.jitter, (self.me, seq), base, SimTime::ZERO, &msg);
        }
        // Every other shard and node with a slice: once each, timed by the route's shortest edge to one of them (the
        // slices' events are all at or after it; arriving no earlier than needed leaves other nodes slack).
        let others = world.reach.slices(route) & !(1 << shard);
        let nodes = world.reach.nodes(route);
        if others | nodes == 0 {
            return;
        }
        let me = self.me;
        let key = |shortest: SimDuration, earliest: SimTime| OrderKey {
            at: (base + shortest.saturating_sub(home.jitter.max_reduction())).max(earliest),
            src: me,
            seq,
            sub: 0,
        };
        let here = key(world.reach.elsewhere(route), self.core.window_end);
        let away = key(world.reach.away(route), self.core.epoch_end);
        for to in bits(others) {
            self.core.send_to_shard(
                world,
                to as u16,
                here,
                Item::Fanout {
                    route,
                    base,
                    msg: msg.clone(),
                },
            );
        }
        for node in bits(nodes) {
            self.core.send_to_node(
                node,
                ALL_SHARDS,
                away,
                Item::Fanout {
                    route,
                    base,
                    msg: msg.clone(),
                },
            );
        }
    }

    /// Sends `msg` to every member of `group` (see [`crate::Runtime::add_group`]), delivered `delay` from now.
    /// One message goes to each shard and is expanded there.
    pub fn multicast(&mut self, group: GroupId, delay: SimDuration, msg: M) {
        self.broadcast(Target::Group(group), self.now + delay, msg);
    }

    /// Sends `msg` to every actor with a position (see [`crate::Runtime::set_position`]) within the region, each
    /// after `base_delay + distance / speed`.
    pub fn broadcast_spatial(&mut self, region: SpatialBroadcast, msg: M) {
        self.broadcast(Target::Region(region), self.now + region.base_delay, msg);
    }

    fn broadcast(&mut self, target: Target, at: SimTime, msg: M) {
        let key = self.next_key(at);
        self.send_everywhere(key, || Item::Broadcast {
            target: Box::new(target),
            msg: msg.clone(),
        });
    }
}

impl<M, E> std::fmt::Debug for Ctx<'_, M, E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Ctx")
            .field("now", &self.now)
            .field("me", &self.me)
            .finish_non_exhaustive()
    }
}
