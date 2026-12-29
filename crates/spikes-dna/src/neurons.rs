//! A description's neurons, compactly: neurons listed one by one (`neurons`) as they are, and each population
//! (`populations`) as one template and its neurons' positions. A population of millions costs 24 bytes a neuron, not
//! a full description each. A copy of [`Neurons`] shares them, so whatever needs the neurons' names or places keeps one.
//!
//! Neurons are numbered densely: listed ones first, in file order, then each population's in turn. A population's
//! neurons are named `<population>-<i>`, unless they were named one by one.

use std::borrow::Cow;
use std::collections::HashMap;
use std::sync::Arc;

use spikes_model::{NeuronParams, Receptor};

use crate::{NeuronDescription, Span};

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
    locations: Vec<[f64; 3]>,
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

    /// Adds a population: `locations.len()` neurons like `template`, named `names` (as many) or `<name>-<i>`.
    pub fn push_population(
        &mut self,
        name: String,
        template: NeuronDescription,
        locations: Vec<[f64; 3]>,
        names: Option<Vec<String>>,
    ) {
        debug_assert!(names.as_ref().is_none_or(|n| n.len() == locations.len()));
        let first = self.len;
        self.len += locations.len();
        Arc::make_mut(&mut self.populations).push(PopulationNeurons {
            name,
            template,
            first,
            locations,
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
            location: *p.locations.get(k)?,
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
            p.locations.iter().zip(0u32..).map(move |(&location, i)| NeuronView {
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

    /// Every neuron's position in µm, in order. (Copied, unless they are all of one population.)
    pub fn locations(&self) -> Cow<'_, [[f64; 3]]> {
        match (&self.listed[..], &self.populations[..]) {
            ([], [only]) => Cow::Borrowed(&only.locations),
            _ => Cow::Owned(self.iter().map(|n| n.location_um()).collect()),
        }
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
            count: p.locations.len() as u32,
            template: &p.template,
            names: p.names.as_deref(),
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
            .find(|p| p.name == population && k < p.locations.len() && p.names.is_none())
            .map(|p| (p.first + k) as u32)
    }

    /// How many neurons.
    pub fn len(&self) -> usize {
        self.neurons.len()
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
