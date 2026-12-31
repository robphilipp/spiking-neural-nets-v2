//! Adding the edges of many routes at once, on several threads.

use std::ops::Range;

use tempo_core::{ActorId, SimDuration};

use crate::Runtime;
use crate::parallel;
use crate::route::{Edge, EdgesOnto, NumberedEdge, Pair};
use crate::shard::{Beyond, Directory, World};
use crate::slices::NewSlices;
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
        let parts = (parts.into_iter())
            .map(|part| (Onto::Actors(part.targets), part.edges))
            .collect();
        self.add_edges_onto(numbers, owner, parts, threads)
    }

    /// Likewise, for edges whose targets are given in one way or another.
    pub(crate) fn add_edges_onto(
        &mut self,
        numbers: u32,
        owner: impl Fn(u32) -> ActorId + Sync,
        parts: Vec<(Onto<ActorId>, Vec<NumberedEdge>)>,
        threads: usize,
    ) -> Vec<u32> {
        // Neighboring numbers form groups, and one thread does all routes of a group. So first each part is put in order by
        // group.
        let groups = Groups::new(numbers, &parts, threads);
        let world = &self.world;
        let parts = parallel::map(threads, parts, |(), part| ByGroup::new(&world.dir, part, &groups));
        let shards = self.shards.len();
        let each = (0..).zip(groups.numbers.iter().cloned()).collect();
        let made = parallel::map(threads, each, |own: &mut MakingRoutes, (g, numbers)| {
            own.make(world, &parts, g, numbers, &owner, shards)
        });
        drop(parts);
        let mut slices: Vec<Vec<NewSlices>> = (0..shards).map(|_| Vec::with_capacity(groups.numbers.len())).collect();
        let mut with_edges = Vec::new();
        for made in made {
            with_edges.extend(made.numbers);
            for (all, own) in slices.iter_mut().zip(made.slices) {
                all.extend((!own.is_empty()).then_some(own));
            }
            for (owner, shard, beyond) in made.beyond {
                self.note_beyond(owner, shard, &beyond);
            }
        }
        let shards: Vec<_> = self.shards.iter_mut().zip(slices).collect();
        parallel::map(threads, shards, |(), (shard, slices)| {
            shard.routes.slices.add_all(slices)
        });
        with_edges
    }
}

/// What the targets of some edges ([`NumberedEdge::target`]) stand for.
pub(crate) enum Onto<T> {
    /// Places in this list.
    Actors(Vec<T>),
    /// Where they are on this shard ([`Place::raw`]).
    Places(u16),
}

/// The numbers in groups, each with about as many edges as the others. (On a node of a large cluster, only a few of all numbers
/// have edges, and those are close together.)
struct Groups {
    /// The numbers are first divided evenly, into ranges of 2 to this power.
    shift: u32,
    /// By range: the group it's in. (Any, if it has no edges.)
    of: Vec<u32>,
    /// By group: from its first number to its last.
    numbers: Vec<Range<u32>>,
}

impl Groups {
    fn new<T: Sync>(numbers: u32, parts: &[(T, Vec<NumberedEdge>)], threads: usize) -> Self {
        /// Even ranges, at most.
        const RANGES: u32 = 1 << 16;
        /// Groups, about.
        const GROUPS: u64 = 256;
        let shift = numbers.div_ceil(RANGES).next_power_of_two().trailing_zeros().max(8);
        let ranges = (numbers as usize).div_ceil(1 << shift);
        // How many edges each range has.
        let some: Vec<&[_]> = parts.chunks(parts.len().div_ceil(threads.max(1)).max(1)).collect();
        let counted = parallel::map(threads, some, |(), parts| {
            let mut counts = vec![0u64; ranges];
            for e in parts.iter().flat_map(|(_, edges)| edges) {
                counts[(e.from >> shift) as usize] += 1;
            }
            counts
        });
        let count = |range: usize| counted.iter().map(|counts| counts[range]).sum::<u64>();
        let all: u64 = counted.iter().flatten().sum();
        let (enough, longest) = (all.div_ceil(GROUPS), ranges.div_ceil(GROUPS as usize) as u32);
        let mut groups = Self {
            shift,
            of: Vec::with_capacity(ranges),
            numbers: Vec::new(),
        };
        // (The first range of the group that is being put together, and its edges so far.)
        let mut open: Option<(u32, u64)> = None;
        for range in 0..ranges {
            let (edges, range) = (count(range), range as u32);
            if let Some((first, sum)) = open
                && (sum >= enough || range - first >= longest)
            {
                open = None;
            }
            if edges > 0 {
                let last = range << shift;
                let last = numbers.min(last.saturating_add(1 << shift));
                match &mut open {
                    Some((_, sum)) => {
                        *sum += edges;
                        groups.numbers.last_mut().expect("one is open").end = last;
                    }
                    None => {
                        open = Some((range, edges));
                        groups.numbers.push(range << shift..last);
                    }
                }
            }
            groups.of.push((groups.numbers.len() as u32).saturating_sub(1));
        }
        groups
    }
}

/// The routes of a group.
struct Made {
    /// The numbers of the senders with edges.
    numbers: Vec<u32>,
    /// For each shard its slices.
    slices: Vec<NewSlices>,
    /// Where they lead beyond their sender's shard, if that is here.
    beyond: Vec<(ActorId, u16, Beyond)>,
}

/// Some edges, those of one group of routes after those of another.
struct ByGroup {
    /// Where each receiver is: on which shard, and where there.
    targets: Onto<(u16, Place)>,
    edges: Vec<NumberedEdge>,
    /// Where each group begins, and the end.
    starts: Vec<u32>,
}

impl ByGroup {
    fn new(dir: &Directory, (targets, unordered): (Onto<ActorId>, Vec<NumberedEdge>), by: &Groups) -> Self {
        let place = |id| {
            let slot = dir.locate(id).expect("the receivers of edges are on this node");
            (slot.shard, Place::new(slot.store, slot.index))
        };
        let targets = match targets {
            Onto::Actors(ids) => Onto::Actors(ids.into_iter().map(place).collect()),
            Onto::Places(shard) => Onto::Places(shard),
        };
        let groups = by.numbers.len();
        let group = |e: &NumberedEdge| by.of[(e.from >> by.shift) as usize] as usize;
        let mut starts = vec![0u32; groups + 1];
        for e in &unordered {
            starts[group(e) + 1] += 1;
        }
        for g in 0..groups {
            starts[g + 1] += starts[g];
        }
        let mut next = starts.clone();
        let mut edges = vec![NumberedEdge::default(); unordered.len()];
        for e in &unordered {
            let next = &mut next[group(e)];
            edges[*next as usize] = *e;
            *next += 1;
        }
        Self { targets, edges, starts }
    }

    /// Where the target of one of its edges is.
    #[inline(always)]
    fn target(&self, e: &NumberedEdge) -> (u16, Place) {
        match &self.targets {
            Onto::Actors(places) => places[e.target as usize],
            Onto::Places(shard) => (*shard, Place::from_raw(e.target)),
        }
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
    pairs: Vec<Pair>,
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
                part.edges[own].iter().map(|e| (e, part.target(e)))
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
            slices: (0..shards).map(|_| NewSlices::default()).collect(),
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
                made.slices[usize::from(shard)].add(owner, slice, &mut self.pairs);
            }
            if beyond.shards != 0 {
                made.beyond.push((owner, owner_shard, beyond));
            }
        }
        made
    }
}
