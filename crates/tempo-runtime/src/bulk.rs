//! Adding the edges of many routes at once, on several threads.

use std::collections::hash_map::Entry;
use std::ops::Range;

use tempo_core::{ActorId, SimDuration};

use crate::Runtime;
use crate::parallel;
use crate::route::{Edge, Edges, EdgesOnto, NumberedEdge};
use crate::shard::{Beyond, Directory, World};
use crate::turns::Place;

impl<M: Clone + Send + 'static, E: Clone + Send + 'static> Runtime<M, E> {
    /// Adds edges to many routes at once, as [`Self::add_route`] does to one, on up to `threads` threads: for large networks.
    /// The senders are numbered as the caller likes: `owner` says who a number below `numbers` is. All receivers must be
    /// on this node. Returns the numbers of the senders that got edges, ascending.
    ///
    /// The same edges give the same routes, however they are divided into parts.
    ///
    /// # Panics
    /// If a receiver isn't on this node, or a sender doesn't exist or is replicated.
    pub fn add_edges(
        &mut self,
        numbers: u32,
        owner: impl Fn(u32) -> ActorId + Sync,
        parts: Vec<EdgesOnto>,
        threads: usize,
    ) -> Vec<u32> {
        // Neighboring numbers form groups, and one thread does all routes of a group. So first each part is put in order by
        // group.
        let shift = numbers.div_ceil(256).next_power_of_two().trailing_zeros().max(8);
        let groups = (numbers as usize).div_ceil(1 << shift);
        let world = &self.world;
        let parts = parallel::map(threads, parts, |(), part| ByGroup::new(&world.dir, part, shift, groups));
        let shards = self.shards.len();
        let made = parallel::map(threads, (0..groups).collect(), |own: &mut MakingRoutes, g| {
            let first = (g as u32) << shift;
            let numbers = first..numbers.min(first.saturating_add(1 << shift));
            own.make(world, &parts, g, numbers, &owner, shards)
        });
        drop(parts);
        let mut slices: Vec<Vec<Vec<(ActorId, Edges)>>> = (0..shards).map(|_| Vec::with_capacity(groups)).collect();
        let mut with_edges = Vec::new();
        for made in made {
            with_edges.extend(made.numbers);
            for (all, own) in slices.iter_mut().zip(made.slices) {
                all.push(own);
            }
            for (owner, shard, beyond) in made.beyond {
                self.note_beyond(owner, shard, &beyond);
            }
        }
        let shards: Vec<_> = self.shards.iter_mut().zip(slices).collect();
        parallel::map(threads, shards, |(), (shard, slices)| {
            let own = &mut shard.routes.slices;
            own.reserve(slices.iter().map(Vec::len).sum());
            for (owner, edges) in slices.into_iter().flatten() {
                match own.entry(owner) {
                    Entry::Vacant(empty) => _ = empty.insert(edges),
                    Entry::Occupied(mut slice) => slice.get_mut().add(edges.iter()),
                }
            }
        });
        with_edges
    }
}

/// The routes of a group.
struct Made {
    /// The numbers of the senders with edges.
    numbers: Vec<u32>,
    /// For each shard its slices.
    slices: Vec<Vec<(ActorId, Edges)>>,
    /// Where they lead beyond their sender's shard, if that is here.
    beyond: Vec<(ActorId, u16, Beyond)>,
}

/// Some edges, those of one group of routes after those of another.
struct ByGroup {
    /// Where each receiver is: on which shard, and where there.
    targets: Vec<(u16, Place)>,
    edges: Vec<NumberedEdge>,
    /// Where each group begins, and the end.
    starts: Vec<u32>,
}

impl ByGroup {
    fn new(dir: &Directory, part: EdgesOnto, shift: u32, groups: usize) -> Self {
        let targets = (part.targets.iter())
            .map(|&id| {
                let slot = dir.locate(id).expect("the receivers of edges are on this node");
                (slot.shard, Place::new(slot.store, slot.index))
            })
            .collect();
        let group = |e: &NumberedEdge| (e.from >> shift) as usize;
        let mut starts = vec![0u32; groups + 1];
        for e in &part.edges {
            starts[group(e) + 1] += 1;
        }
        for g in 0..groups {
            starts[g + 1] += starts[g];
        }
        let mut next = starts.clone();
        let mut edges = vec![NumberedEdge::default(); part.edges.len()];
        for e in &part.edges {
            let next = &mut next[group(e)];
            edges[*next as usize] = *e;
            *next += 1;
        }
        Self { targets, edges, starts }
    }
}

/// An edge of a route whose others are next to it.
#[derive(Copy, Clone, Default)]
struct Loose {
    /// The receiver's shard, and in the lower half the delay in ns.
    order: u64,
    to: Place,
    edge: u32,
}

/// What a thread needs to make the routes of a group, kept for the next.
#[derive(Default)]
struct MakingRoutes {
    /// Where each route's edges begin.
    starts: Vec<usize>,
    edges: Vec<Loose>,
    pairs: Vec<[u32; 2]>,
}

impl MakingRoutes {
    /// Makes the routes of the senders with these numbers, which are group `g` of the parts.
    fn make(
        &mut self,
        world: &World,
        parts: &[ByGroup],
        g: usize,
        numbers: Range<u32>,
        owner: &impl Fn(u32) -> ActorId,
        shards: usize,
    ) -> Made {
        let edges = || {
            parts.iter().flat_map(|part| {
                let own = part.starts[g] as usize..part.starts[g + 1] as usize;
                part.edges[own].iter().map(|e| (e, part.targets[e.target as usize]))
            })
        };
        let place = |e: &NumberedEdge| (e.from - numbers.start) as usize;
        self.starts.clear();
        self.starts.resize(numbers.len() + 1, 0);
        for (e, _) in edges() {
            self.starts[place(e) + 1] += 1;
        }
        for i in 0..numbers.len() {
            self.starts[i + 1] += self.starts[i];
        }
        self.edges.clear();
        self.edges.resize(self.starts[numbers.len()], Loose::default());
        // (Each start moves on to its route's end, which is the next one's start.)
        for (e, (shard, to)) in edges() {
            let next = &mut self.starts[place(e)];
            self.edges[*next] = Loose {
                order: u64::from(shard) << 32 | u64::from(e.delay_ns),
                to,
                edge: e.edge.0,
            };
            *next += 1;
        }
        let me = world.dir.node;
        let mut made = Made {
            numbers: Vec::new(),
            slices: (0..shards).map(|_| Vec::new()).collect(),
            beyond: Vec::new(),
        };
        let mut from = 0;
        for (number, &end) in numbers.zip(&self.starts) {
            let edges = &mut self.edges[from..end];
            from = end;
            if edges.is_empty() {
                continue;
            }
            made.numbers.push(number);
            let owner = owner(number);
            let (owner_node, owner_shard) = world.dir.home(owner).expect("route owner exists");
            assert!(!world.dir.is_replicated(owner), "a replicated actor can't own a route");
            if owner_node != me {
                let least = u32::try_from(world.node_delay.as_nanos()).unwrap_or(u32::MAX);
                for e in &mut *edges {
                    e.order = e.order & !u64::from(u32::MAX) | u64::from((e.order as u32).max(least));
                }
            }
            edges.sort_unstable_by_key(|e| (e.order, e.to, e.edge));
            let mut beyond = Beyond::default();
            for slice in edges.chunk_by(|a, b| a.order >> 32 == b.order >> 32) {
                let shard = (slice[0].order >> 32) as u16;
                if owner_node == me && shard != owner_shard {
                    beyond.add_shard(shard, SimDuration::from_nanos(u64::from(slice[0].order as u32)));
                }
                let slice = (slice.iter()).map(|e| Edge::from_parts(e.to, crate::EdgeIdx(e.edge), e.order as u32));
                made.slices[usize::from(shard)].push((owner, Edges::sorted(slice, &mut self.pairs)));
            }
            if beyond.shards != 0 {
                made.beyond.push((owner, owner_shard, beyond));
            }
        }
        made
    }
}
