//! A description's neurons, compactly: neurons listed one by one (`neurons`) as they are, and each population
//! (`populations`) as one template and its neurons' positions: a formula, if possible, or 24 bytes a neuron. A copy of [`Neurons`] shares them, so whatever needs the neurons' names or places keeps one.
//!
//! Neurons are numbered densely: listed ones first, in file order, then each population's in turn. A population's
//! neurons are named `<population>-<i>`, unless they were named one by one.

use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::Range;
use std::sync::Arc;

use spikes_model::{NeuronParams, Receptor};

use crate::places::{Corners, Places};
use crate::{NeuronDescription, NeuronRuns, Span, StableHash};

/// The neurons of a network (see the module documentation).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Neurons {
    listed: Arc<Vec<NeuronDescription>>,
    populations: Arc<Vec<PopulationNeurons>>,
    len: usize,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct PopulationNeurons {
    name: String,
    /// Everything but the name and position (its `id` and `location_um` are unused).
    template: NeuronDescription,
    /// The number of its first neuron.
    first: usize,
    places: Places,
    /// The neurons' names, when named one by one (else `<name>-<i>`).
    #[serde(default)]
    names: Option<Vec<String>>,
}

/// One neuron, as a view into [`Neurons`].
#[derive(Copy, Clone, Debug)]
pub struct NeuronView<'a> {
    template: &'a NeuronDescription,
    /// For a population's neuron: the population's name and its index in it, and its own name if it has one.
    member: Option<(&'a str, u32)>,
    own_name: Option<&'a str>,
    location: [f64; 3],
}

/// A population's neurons, as one.
#[derive(Copy, Clone, Debug)]
pub struct PopulationView<'a> {
    pub name: &'a str,
    /// The number of its first neuron, and how many it has.
    pub first: u32,
    pub count: u32,
    /// Everything but their names and positions (its own are unused).
    pub template: &'a NeuronDescription,
    /// Their names, when named one by one (else `<name>-<i>`).
    pub names: Option<&'a [String]>,
    /// Where they are.
    pub places: &'a Places,
}

impl PopulationNeurons {
    fn numbers(&self) -> Range<u32> {
        self.first as u32..(self.first + self.places.len()) as u32
    }
}

impl<'a> NeuronView<'a> {
    /// Its name (`nid`, or `<population>-<i>`).
    pub fn id(&self) -> Cow<'a, str> {
        match (self.own_name, self.member) {
            (Some(name), _) => Cow::Borrowed(name),
            (None, Some((population, i))) => Cow::Owned(format!("{population}-{i}")),
            (None, None) => Cow::Borrowed(&self.template.id),
        }
    }
    /// Soma position in µm.
    pub fn location_um(&self) -> [f64; 3] {
        self.location
    }
    /// The node it's pinned to, if any.
    pub fn node(&self) -> Option<&'a str> {
        self.template.node.as_deref()
    }
    /// Default sign of its outgoing connections.
    pub fn inhibitory(&self) -> bool {
        self.template.inhibitory
    }
    /// Dynamics parameters.
    pub fn params(&self) -> &'a NeuronParams {
        &self.template.params
    }
    /// Axon conduction speed in m/s.
    pub fn conduction_m_per_s(&self) -> f64 {
        self.template.conduction_m_per_s
    }
    /// Neuromodulator receptors.
    pub fn receptors(&self) -> &'a [Receptor] {
        &self.template.receptors
    }
    /// Modulator released when it spikes, and how much.
    pub fn release(&self) -> Option<(u16, f64)> {
        self.template.release
    }
    /// Where it (or its population) is defined.
    pub fn span(&self) -> Span {
        self.template.span
    }
    /// Its population (by index in the order populations come), if it belongs to one; neurons of one population
    /// share everything but their names and positions.
    pub fn population(&self) -> Option<&'a str> {
        self.member.map(|(p, _)| p)
    }
    /// The template it shares with the rest of its population (or its own description), by address: neurons with
    /// the same template have the same parameters.
    pub fn template(&self) -> &'a NeuronDescription {
        self.template
    }
    /// As a full description.
    pub fn to_description(&self) -> NeuronDescription {
        NeuronDescription {
            id: self.id().into_owned(),
            location_um: self.location,
            ..self.template.clone()
        }
    }
}

impl Neurons {
    /// No neurons.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds a neuron listed on its own. (Listed neurons come before populations.)
    ///
    /// # Panics
    /// After a population was added.
    pub fn push(&mut self, neuron: NeuronDescription) {
        assert!(self.populations.is_empty(), "listed neurons come before populations");
        Arc::make_mut(&mut self.listed).push(neuron);
        self.len += 1;
    }

    /// Adds a population: as many neurons like `template` as there are places, named `names` (as many) or `<name>-<i>`.
    pub fn push_population(
        &mut self,
        name: String,
        template: NeuronDescription,
        places: Places,
        names: Option<Vec<String>>,
    ) {
        debug_assert!(names.as_ref().is_none_or(|n| n.len() == places.len()));
        let first = self.len;
        self.len += places.len();
        Arc::make_mut(&mut self.populations).push(PopulationNeurons {
            name,
            template,
            first,
            places,
            names,
        });
    }

    /// How many.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Neuron `i`.
    pub fn get(&self, i: usize) -> Option<NeuronView<'_>> {
        if let Some(n) = self.listed.get(i) {
            return Some(NeuronView {
                template: n,
                member: None,
                own_name: None,
                location: n.location_um,
            });
        }
        // (The last one that begins at or before it: any before it that begin there too are empty.)
        let at = self.populations.partition_point(|p| p.first <= i).checked_sub(1)?;
        let p = &self.populations[at];
        let k = i - p.first;
        Some(NeuronView {
            template: &p.template,
            member: Some((&p.name, k as u32)),
            location: p.places.get(k)?,
            own_name: p.names.as_ref().map(|n| n[k].as_str()),
        })
    }

    /// Every neuron, in order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = NeuronView<'_>> + Clone + '_ {
        let listed = self.listed.iter().map(|n| NeuronView {
            template: n,
            member: None,
            own_name: None,
            location: n.location_um,
        });
        let members = self.populations.iter().flat_map(|p| {
            p.places.iter().zip(0u32..).map(move |(location, i)| NeuronView {
                template: &p.template,
                member: Some((&p.name, i)),
                own_name: p.names.as_ref().map(|n| n[i as usize].as_str()),
                location,
            })
        });
        Counted {
            inner: listed.chain(members),
            left: self.len,
        }
    }

    /// Every neuron's position in µm, in order. (Copied, unless they are all of one population that lists them.)
    pub fn locations(&self) -> Cow<'_, [[f64; 3]]> {
        if let ([], [only]) = (&self.listed[..], &self.populations[..])
            && let Places::Listed(places) = &only.places
        {
            return Cow::Borrowed(places);
        }
        Cow::Owned(self.iter().map(|n| n.location_um()).collect())
    }

    /// Neuron `i`'s position in µm.
    ///
    /// # Panics
    /// If there is no such neuron.
    pub fn place(&self, i: u32) -> [f64; 3] {
        self.get(i as usize).expect("a neuron of the network").location_um()
    }

    /// Whether any population's places are a list, all of them.
    pub fn are_listed(&self) -> bool {
        (self.populations.iter()).any(|p| matches!(p.places, Places::Listed(_)))
    }

    /// The same neurons, but of the listed places of populations only those of the neurons `own` (ascending): the others are NaN.
    pub fn keeping(&self, own: &NeuronRuns) -> Self {
        let populations = self.populations.iter().map(|p| {
            let mut here = NeuronRuns::new();
            for run in own.and(&p.numbers().into()).ranges() {
                here.push_range(run.start - p.first as u32..run.end - p.first as u32);
            }
            PopulationNeurons {
                name: p.name.clone(),
                template: p.template.clone(),
                first: p.first,
                places: p.places.keeping(here),
                names: p.names.clone(),
            }
        });
        Self {
            listed: Arc::clone(&self.listed),
            populations: Arc::new(populations.collect()),
            len: self.len,
        }
    }

    /// Divides the neurons, in order, into patches of consecutive ones that are close to each other
    /// ([`Places::patches`]). Calls `each` with every patch's neurons, and the middle of where they are.
    pub fn patches(&self, most: u32, mut each: impl FnMut(Range<u32>, [f64; 3])) {
        for (n, i) in self.listed.iter().zip(0..) {
            each(i..i + 1, n.location_um);
        }
        for p in self.populations.iter() {
            let first = p.first as u32;
            p.places.patches(most, |numbers, middle| {
                each(first + numbers.start..first + numbers.end, middle)
            });
        }
    }

    /// Those of `some` (ascending) that may be in any of these boxes: all that are, and others close to them, or anywhere if
    /// their places are listed.
    pub fn around(&self, some: &NeuronRuns, areas: &[Corners]) -> NeuronRuns {
        let listed = NeuronRuns::from(0..self.listed.len() as u32);
        let mut found = some.and(&listed);
        for p in self.populations.iter() {
            let mut own = some.and(&p.numbers().into());
            if own.is_empty() {
                continue;
            }
            if !p.places.are_listed() {
                let mut there: Vec<Range<u32>> = Vec::new();
                for &area in areas {
                    p.places.within(area, &mut |numbers| match there.last_mut() {
                        Some(last) if last.end == numbers.start => last.end = numbers.end,
                        _ => there.push(numbers),
                    });
                }
                there.sort_unstable_by_key(|r| (r.start, r.end));
                let (first, mut next, mut all) = (p.first as u32, 0, NeuronRuns::new());
                for r in there {
                    all.push_range(first + r.start.max(next)..first + r.end.max(next));
                    next = next.max(r.end);
                }
                own = own.and(&all);
            }
            found.append(&own);
        }
        found
    }

    /// Hashes the names of these neurons, those of a population's together: there may be very many.
    pub(crate) fn hash_names(&self, some: &NeuronRuns, h: &mut StableHash) {
        for range in some.ranges() {
            let mut next = range.start;
            while next < range.end {
                let after = self.populations.partition_point(|p| p.first <= next as usize);
                match after.checked_sub(1).map(|at| &self.populations[at]) {
                    Some(p) if p.names.is_none() => {
                        let numbers = p.numbers();
                        let end = range.end.min(numbers.end);
                        h.bytes(p.name.as_bytes());
                        h.bytes(&[0]);
                        h.bytes(&(next - numbers.start).to_le_bytes());
                        h.bytes(&(end - numbers.start).to_le_bytes());
                        next = end;
                    }
                    _ => {
                        h.bytes(
                            self.get(next as usize)
                                .expect("a neuron of the network")
                                .id()
                                .as_bytes(),
                        );
                        h.bytes(&[0]);
                        next += 1;
                    }
                }
            }
        }
    }

    /// A box that all neurons are in, if there are any.
    pub fn corners(&self) -> Option<Corners> {
        let listed = self.listed.iter().map(|n| (n.location_um, n.location_um));
        (listed.chain(self.populations.iter().filter_map(|p| p.places.corners()))).reduce(|a, b| {
            (
                std::array::from_fn(|d| a.0[d].min(b.0[d])),
                std::array::from_fn(|d| a.1[d].max(b.1[d])),
            )
        })
    }

    /// The neurons listed one by one.
    pub fn listed(&self) -> &[NeuronDescription] {
        &self.listed
    }

    /// The populations, in order.
    pub fn populations(&self) -> impl ExactSizeIterator<Item = PopulationView<'_>> + '_ {
        self.populations.iter().map(|p| PopulationView {
            name: &p.name,
            first: p.first as u32,
            count: p.places.len() as u32,
            template: &p.template,
            names: p.names.as_deref(),
            places: &p.places,
        })
    }

    /// Finding neurons by name, and naming them, without a string per neuron.
    pub fn names(&self) -> NeuronNames {
        let mut listed: HashMap<String, u32> = self.listed.iter().zip(0u32..).map(|(n, i)| (n.id.clone(), i)).collect();
        for p in self.populations.iter() {
            if let Some(names) = &p.names {
                listed.extend(names.iter().cloned().zip(p.first as u32..));
            }
        }
        NeuronNames {
            listed,
            neurons: self.clone(),
        }
    }
}

impl FromIterator<NeuronDescription> for Neurons {
    /// Neurons listed one by one.
    fn from_iter<I: IntoIterator<Item = NeuronDescription>>(iter: I) -> Self {
        let mut neurons = Self::new();
        for n in iter {
            neurons.push(n);
        }
        neurons
    }
}

/// An iterator that knows its length.
#[derive(Clone)]
struct Counted<I> {
    inner: I,
    left: usize,
}

impl<I: Iterator> Iterator for Counted<I> {
    type Item = I::Item;
    fn next(&mut self) -> Option<I::Item> {
        let item = self.inner.next()?;
        self.left -= 1;
        Some(item)
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.left, Some(self.left))
    }
}

impl<I: Iterator> ExactSizeIterator for Counted<I> {}

/// Neuron names and indices (see [`Neurons::names`]): a string for each neuron named one by one, none for the
/// others (`<population>-<i>`).
#[derive(Clone, Debug, Default)]
pub struct NeuronNames {
    /// Every neuron named one by one (listed ones, and named population members).
    listed: HashMap<String, u32>,
    neurons: Neurons,
}

impl NeuronNames {
    /// Neuron `i`'s name.
    pub fn name(&self, i: u32) -> Option<Cow<'_, str>> {
        Some(self.neurons.get(i as usize)?.id())
    }

    /// The index of the neuron with this name.
    pub fn index(&self, name: &str) -> Option<u32> {
        if let Some(&i) = self.listed.get(name) {
            return Some(i);
        }
        let (population, k) = name.rsplit_once('-')?;
        // Only the canonical spelling ("exc-7", not "exc-07" or "exc-+7").
        if k.is_empty() || !k.bytes().all(|b| b.is_ascii_digit()) || (k.len() > 1 && k.starts_with('0')) {
            return None;
        }
        let k: usize = k.parse().ok()?;
        (self.neurons.populations.iter())
            .find(|p| p.name == population && k < p.places.len() && p.names.is_none())
            .map(|p| (p.first + k) as u32)
    }

    /// How many neurons.
    pub fn len(&self) -> usize {
        self.neurons.len()
    }

    /// The same names, of the same neurons with fewer places ([`Neurons::keeping`]).
    pub fn of(&self, neurons: Neurons) -> Self {
        assert_eq!(neurons.len(), self.len(), "the same neurons");
        Self {
            listed: self.listed.clone(),
            neurons,
        }
    }

    /// The neurons they are the names of.
    pub fn neurons(&self) -> &Neurons {
        &self.neurons
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}
