# The tempo runtime

`tempo-runtime` runs millions of small actors in simulated time, in parallel, with results that don't depend on how
many threads run them. This page explains how, from the actor up to the window loop.

## The ideas in one paragraph

An **actor** is a plain struct with a handler. Every message carries the exact **simulation time** it is delivered
at, and messages are handled strictly in `(time, sender, sequence, sub)` order (the `OrderKey`), so actors never see
the wall clock. Actors are grouped into **partitions** (64 by default), and partitions are spread over **shards**,
one thread each. Shards run in parallel through **conservative time windows**: no message between shards can be
shorter than the **lookahead** `L` (the smallest cross-shard delay), so everything in a window `[T, T+L)` can be
processed without hearing from the other shards. At the end of each window the shards meet at a **barrier**,
exchange the messages they made for each other, and agree on the next window. A **clock** decides how far windows
may run: as fast as possible, or paced against the wall clock (speed, pause, step).

## Inside one process

![Inside one runtime process](img/runtime-process.png)

- **No thread, task or mailbox per actor.** Actors live in per-type arenas on their shard; dispatch is one virtual
  call per ID block, then static calls into the actor's handler. Millions of neurons fit in memory.
- **One time-ordered queue per shard** (`tempo-queue`: a hierarchical timing wheel, or a heap). It always yields the
  smallest `OrderKey`.
- **Fields** (neuromodulators, for example) are shard-local copies, updated by timed broadcasts and read lazily by
  actors at their own time and position.

## IDs, partitions and shards: why the shard count doesn't change results

![Why the shard count doesn't change results](img/runtime-partitions.png)

An actor's ID depends only on its partition and the order it was spawned in, never on the shard count. Its random
stream is seeded from the run's seed and its ID. Event order is `(time, sender, sequence, sub)`, which doesn't
mention shards. So the same network gives the same results on 1 shard or 16. Contiguous ranges of
spatially-ordered partitions keep most connections inside a shard, and make the cross-shard ones the long, slow
ones, which raises the lookahead.

## Where a message goes

![Where a message goes](img/message-routing.png)

Fan-out **routes** (one spike to all of a neuron's targets, each with its own delay), **broadcasts** (to a group or
a region of space) and **field updates** are sent as one message per shard (or per node) and expanded where they
arrive, so reaching a million actors costs a handful of messages.

## One window, step by step

Every shard runs the same loop (`Shard::work`). The barrier reduces two values across shards (the earliest pending
event and the proposed lookahead), and the last shard to arrive turns them into the next window's **decision**.
Everyone gets the same decision, so the shards agree on window boundaries even when the decision depends on the
wall clock.

![One window, step by step](img/runtime-window.png)

Unpaced (as fast as possible), idle stretches are skipped: the next window starts at the next pending event. Paced,
windows follow the clock through idle stretches, so input injected meanwhile is handled promptly.

A stop takes effect at the barrier. If it comes while the shards wait for the clock, the first one that knows whether it
goes through the window decides that for all, so they have all come to the same time when the run goes on.

## Event by event, or by actor

Within its window a shard can handle events in either of two ways, with the same results:

- **Event by event** (the default): it takes the next event out of its queue and calls the receiver's handler, over and
  over. In a large network, events that follow each other are for different neurons, so nearly every one has to wait for
  that neuron's memory.
- **By actor** (`RuntimeConfig::by_actor`, which Spikes sessions use; `turns.rs`): the window is cut into **rounds** no
  longer than the shortest delay of anything between two actors. What one actor does in a round can't reach another
  before the next, so the order in which *different* actors go doesn't matter. Each gets one **turn** with all its events
  of the round, in the order of their `OrderKey`s (`Actor::on_turn`). Its memory is fetched once per turn, ahead of time.
  A neuron goes through a turn's signals in a row (`Model::on_signals`), which is most of all work in a large network.

By actor, most events never enter the queue: they wait in a **calendar**, lists by the stretch of time they arrive in,
which are sorted by actor when their time comes. A message sent along a route is one entry there, not one for each
receiver: a route's connections are sorted by their delays, so the message goes along them as time passes. Until the
last one has it, it holds on to the route as it was when the message was sent. What concerns no single actor
(broadcasts, field updates, changes to routes) still waits in the queue. A change to what actors share cuts its round
in two at exactly its place in the order.

An actor that does things by itself, such as a neuron that draws its own random input, says when it next might
(`Actor::restless`) instead of sending itself a message for each.

With a shortest delay under 20 µs a round holds too few events to be worth it, and the shard goes event by event.
Snapshots are the same either way: a run can be saved by one and go on by the other.

## In steps

`Runtime::run_in_steps` hands whole stores of actors to a **stepper** (`steps.rs`), which computes them together, in equal
steps of time, in place of turns. Unlike the two ways above, this changes results: what arrives within a step counts as of
its beginning. All windows and rounds are whole steps then, and rounds are no longer than the shortest delay, as before.
At the beginning of a round the stepper gets what the calendar has for its actors, unsorted, as a list per step. It
emits events and sends messages like an actor does.

A stepper may keep the actors' states in its own form while a run goes. It gives them back when the run stops, and before a
command such as a changed parameter or a snapshot. When somebody looks at an actor, the stepper brings that one up to date
and goes on. Messages sent from outside don't disturb it. Actors that aren't the stepper's take their turns as before. On a
cluster, all nodes must have the same steps: their windows are then whole steps, too.

## The clock

![The clock](img/runtime-clock.png)

Running, the clock maps wall time to simulated time: `horizon(w) = anchor_sim + (w − anchor_wall) / time_factor`.
The horizon is the latest simulated time shards may reach, so it limits how far they run. It never sets the time an
actor sees, which always comes from its message. The leader shard compares the time each window was due with when it
started. If it falls behind by more than a threshold, it publishes `CannotKeepUp`, and `CaughtUp` once it recovers.

Stop is not a clock state: `stop()` bumps a stop epoch, and a run taken with an earlier stop token ends at its next
barrier. The clock itself keeps its mapping. That's why Spikes measures "behind the clock" only while a run goes
([spikes-on-tempo.md](spikes-on-tempo.md)).

## Events for subscribers

Each shard collects what its actors emit and hands it to the subscribers in batches: when a millisecond of real time has
passed, when there are 4,096 events, before a batch would span more than `max_window`, before the shard waits for the clock
or other nodes, and at the end of a run. (To hand something over wakes a thread, which takes longer than a short window.)

## Control and subscriptions: touching a running simulation without stopping it

![Touching a running simulation without stopping it](img/runtime-control.png)

## Code map

| Concern | Where |
| --- | --- |
| Time, IDs, order keys | `crates/tempo-core/src/{time,id,envelope}.rs` |
| Queues | `crates/tempo-queue/src/{wheel,heap}.rs` |
| Window loop, send paths, outboxes | `crates/tempo-runtime/src/shard.rs` |
| Running by actor: rounds, turns, the calendar | `crates/tempo-runtime/src/turns.rs`, `run_rounds` in `shard.rs` |
| Actors computed together, in steps | `crates/tempo-runtime/src/steps.rs` |
| Barrier and decision | `crates/tempo-runtime/src/barrier.rs`, `decide` in `shard.rs` |
| Partitions and placement | `crates/tempo-runtime/src/placement.rs` |
| Clock | `crates/tempo-runtime/src/clock.rs` |
| Control plane, subscriptions, system events | `crates/tempo-runtime/src/{control,subscribe,system}.rs` |
| Going through all actors of a type between events | `crates/tempo-runtime/src/visit.rs` |
| Routes, broadcasts, fields | `crates/tempo-runtime/src/{route,broadcast,field}.rs` |
