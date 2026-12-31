//! From the syntax tree to a [`NetworkDescription`]: keys, units, defaults, types and overrides, placements, and
//! reference checks. Every problem found is reported, not just the first.

use std::collections::{BTreeMap, HashMap, HashSet};

use spikes_model::{
    Adaptation, AlphaStdp, ExponentialStdp, Homeostasis, InhibitoryStdp, IntrinsicParams, LearningRule,
    MAX_TARGETED_RECEPTORS, NeuronKind, NeuronParams, Normalization, Receptor, Release, Resonance, ShortTerm, Sign,
    Stickiness, SynapticCurrent, ThreeFactor, TripletStdp, VoltageGate, WeightDecay, WeightLimit,
};

use spikes_signal::formula::Formula;

use crate::body::{Body, BodySide, Muscles, Stretch, Touch};
use crate::description::{
    Background, ConnectionDescription, DEFAULT_RELEASE, ModulatorDescription, NetworkDescription, NeuronDescription,
    Pattern, Placement, PopulationDescription, SetDescription, SynapseSpec, WeightSpec, WiringSeed,
};
use crate::schema;
use crate::shape::{SAMPLES, Shape, TOLERANCE_UM, Tube};
use crate::syntax::{Field, Node, ParseError, Span, Value};
use crate::units::Quantity;
use crate::{NeuronRuns, Neurons, Places, Scattered};

/// Collects errors while converting.
#[derive(Default)]
struct Errors(Vec<ParseError>);

impl Errors {
    fn add(&mut self, span: Span, message: impl Into<String>) {
        self.0.push(ParseError {
            span,
            message: message.into(),
        });
    }
}

/// A record (`(k=v, …)`) being read: its own fields, or a type's merged with an instance's.
#[derive(Clone)]
struct Rec<'a> {
    fields: Vec<&'a Field>,
    span: Span,
    /// What it is, for messages: "neuron", "connection", …
    what: &'static str,
}

impl<'a> Rec<'a> {
    fn of(node: &'a Node, what: &'static str, errors: &mut Errors) -> Option<Self> {
        match &node.value {
            Value::Record(fields) => Some(Self {
                fields: fields.iter().collect(),
                span: node.span,
                what,
            }),
            _ => {
                errors.add(node.span, format!("expected a {what} in parentheses: (key=value, …)"));
                None
            }
        }
    }

    fn empty(&self) -> Rec<'a> {
        Rec {
            fields: Vec::new(),
            span: self.span,
            what: self.what,
        }
    }

    /// Reports keys that aren't allowed here, and keys given twice.
    fn check_keys(&self, allowed: &[&str], errors: &mut Errors) {
        let mut seen = HashSet::new();
        for field in &self.fields {
            if !allowed.contains(&field.key.as_str()) {
                errors.add(
                    field.span,
                    format!(
                        "unknown key '{}' in a {}; expected one of: {}",
                        field.key,
                        self.what,
                        allowed.join(", ")
                    ),
                );
            } else if !seen.insert(field.key.as_str()) {
                errors.add(field.span, format!("'{}' is given twice", field.key));
            }
        }
    }

    /// This record's fields over `base`'s: a key given here replaces the base's (a nested record whole). Keys in
    /// `own_only` (the record's own, like `name`) aren't settings: they're neither taken from `base` nor kept.
    fn over(&self, base: &Rec<'a>, own_only: &[&str]) -> Rec<'a> {
        let mut fields: Vec<&'a Field> = base
            .fields
            .iter()
            .copied()
            .filter(|f| !own_only.contains(&f.key.as_str()) && !self.fields.iter().any(|g| g.key == f.key))
            .collect();
        fields.extend(
            self.fields
                .iter()
                .copied()
                .filter(|f| !own_only.contains(&f.key.as_str())),
        );
        Rec {
            fields,
            span: self.span,
            what: self.what,
        }
    }

    fn get(&self, key: &str) -> Option<&'a Node> {
        self.fields.iter().find(|f| f.key == key).map(|f| &f.value)
    }

    fn span_of(&self, key: &str) -> Span {
        self.get(key).map_or(self.span, |n| n.span)
    }

    fn missing(&self, key: &str, errors: &mut Errors) {
        errors.add(self.span, format!("this {} needs '{key}'", self.what));
    }

    /// A number in `quantity`'s base unit; `default` if absent (or an error if there's no default).
    fn quantity(&self, key: &str, quantity: Quantity, default: Option<f64>, errors: &mut Errors) -> f64 {
        let Some(node) = self.get(key) else {
            if default.is_none() {
                self.missing(key, errors);
            }
            return default.unwrap_or(0.0);
        };
        number(node, key, quantity, errors)
    }

    /// A number if the key is there.
    fn optional(&self, key: &str, quantity: Quantity, errors: &mut Errors) -> Option<f64> {
        self.get(key).map(|node| number(node, key, quantity, errors))
    }

    /// A single word; `default` if absent. Checked against `allowed` when it isn't empty.
    fn word(&self, key: &str, default: Option<&str>, allowed: &[&str], errors: &mut Errors) -> String {
        let Some(node) = self.get(key) else {
            if default.is_none() {
                self.missing(key, errors);
            }
            return default.unwrap_or_default().to_string();
        };
        match &node.value {
            Value::Ids(words) if words.len() == 1 => {
                let word = &words[0];
                if !allowed.is_empty() && !allowed.contains(&word.as_str()) {
                    errors.add(
                        node.span,
                        format!("'{key}' must be one of: {} (got '{word}')", allowed.join(", ")),
                    );
                }
                word.clone()
            }
            _ => {
                errors.add(node.span, format!("'{key}' must be a single name"));
                String::new()
            }
        }
    }

    fn optional_word(&self, key: &str, allowed: &[&str], errors: &mut Errors) -> Option<String> {
        self.get(key).map(|_| self.word(key, None, allowed, errors))
    }

    fn boolean(&self, key: &str, default: bool, errors: &mut Errors) -> bool {
        if self.get(key).is_none() {
            return default;
        }
        match self.word(key, None, &[], errors).as_str() {
            "true" => true,
            "false" => false,
            other => {
                errors.add(
                    self.span_of(key),
                    format!("'{key}' must be true or false, got '{other}'"),
                );
                default
            }
        }
    }

    fn weight(&self, key: &str, errors: &mut Errors) -> Option<WeightSpec> {
        let node = self.get(key)?;
        match &node.value {
            Value::Number { value, unit: None } => Some(WeightSpec::Fixed(*value)),
            Value::Call { name, args } if name == "uniform" || name == "normal" => {
                let numbers: Vec<f64> = args
                    .iter()
                    .map(|a| number(a, key, Quantity::Dimensionless, errors))
                    .collect();
                let [a, b] = numbers[..] else {
                    errors.add(node.span, format!("{name}(…) takes two numbers"));
                    return None;
                };
                if name == "uniform" {
                    if a > b {
                        errors.add(
                            node.span,
                            format!("uniform({a}, {b}): the low end is above the high end"),
                        );
                    }
                    Some(WeightSpec::Uniform { low: a, high: b })
                } else {
                    if b < 0.0 {
                        errors.add(node.span, "normal(mean, sd): the standard deviation can't be negative");
                    }
                    Some(WeightSpec::Normal { mean: a, sd: b })
                }
            }
            Value::Random { low, high } => {
                errors.add(
                    node.span,
                    format!("write uniform({low}, {high}) instead of r{low}:{high}"),
                );
                None
            }
            _ => {
                errors.add(
                    node.span,
                    format!("'{key}' must be a number, uniform(low, high) or normal(mean, sd)"),
                );
                None
            }
        }
    }

    fn record(&self, key: &str, what: &'static str, errors: &mut Errors) -> Option<Rec<'a>> {
        self.get(key).and_then(|node| Rec::of(node, what, errors))
    }

    /// A point (µm, cartesian).
    fn point(&self, key: &str, errors: &mut Errors) -> Option<[f64; 3]> {
        self.get(key).map(|node| point(node, errors))
    }

    /// Three plain numbers `[a, b, c]` (counts, or sizes in µm).
    fn triple(&self, key: &str, quantity: Quantity, errors: &mut Errors) -> Option<[f64; 3]> {
        let node = self.get(key)?;
        match &node.value {
            Value::List(items) if items.len() == 3 => {
                Some(std::array::from_fn(|i| number(&items[i], key, quantity, errors)))
            }
            _ => {
                errors.add(node.span, format!("'{key}' must be three numbers: [a, b, c]"));
                None
            }
        }
    }
}

fn number(node: &Node, key: &str, quantity: Quantity, errors: &mut Errors) -> f64 {
    match &node.value {
        Value::Number { value, unit: None } => *value,
        Value::Number {
            value,
            unit: Some(unit),
        } => match quantity.factor(unit) {
            Some(factor) if quantity != Quantity::Dimensionless => value * factor,
            _ => {
                errors.add(
                    node.span,
                    if quantity == Quantity::Dimensionless {
                        format!("'{key}' takes a plain number, without a unit (got '{unit}')")
                    } else {
                        format!(
                            "'{unit}' is not a unit for '{key}' (base unit {})",
                            quantity.base_unit()
                        )
                    },
                );
                0.0
            }
        },
        _ => {
            errors.add(node.span, format!("'{key}' must be a number"));
            0.0
        }
    }
}

/// A point: `[x, y, z]`, `(x=…, y=…, z=…)`, `(r=…, phi=…, z=…)` (cylindrical) or `(r=…, theta=…, phi=…)`
/// (spherical: polar angle θ from +z, azimuth φ), in µm, cartesian.
fn point(node: &Node, errors: &mut Errors) -> [f64; 3] {
    match &node.value {
        Value::List(items) if items.len() == 3 => {
            std::array::from_fn(|i| number(&items[i], "point", Quantity::Length, errors))
        }
        Value::Record(fields) => {
            let rec = Rec {
                fields: fields.iter().collect(),
                span: node.span,
                what: "point",
            };
            let length = |k, errors: &mut Errors| rec.quantity(k, Quantity::Length, None, errors);
            let angle = |k, errors: &mut Errors| rec.quantity(k, Quantity::Angle, None, errors);
            if rec.get("theta").is_some() {
                rec.check_keys(&["r", "theta", "phi"], errors);
                let (r, theta, phi) = (length("r", errors), angle("theta", errors), angle("phi", errors));
                [
                    r * phi.cos() * theta.sin(),
                    r * phi.sin() * theta.sin(),
                    r * theta.cos(),
                ]
            } else if rec.get("r").is_some() {
                rec.check_keys(&["r", "phi", "z"], errors);
                let (r, phi, z) = (length("r", errors), angle("phi", errors), length("z", errors));
                [r * phi.cos(), r * phi.sin(), z]
            } else {
                rec.check_keys(&["x", "y", "z"], errors);
                [length("x", errors), length("y", errors), length("z", errors)]
            }
        }
        _ => {
            errors.add(
                node.span,
                "a point is [x, y, z], (r=…, phi=…, z=…) or (r=…, theta=…, phi=…)",
            );
            [0.0; 3]
        }
    }
}

/// The items of a top-level list such as `neurons=[…]`.
fn list<'a>(top: &Rec<'a>, key: &str, errors: &mut Errors) -> &'a [Node] {
    match top.get(key).map(|n| (&n.value, n.span)) {
        Some((Value::List(items), _)) => items,
        Some((_, span)) => {
            errors.add(span, format!("'{key}' must be a list: {key}=[…]"));
            &[]
        }
        None => &[],
    }
}

/// Types (neuron or synapse) by name, with `extends` chains merged: each type's own fields over its base's.
fn types<'a>(
    nodes: &'a [Node],
    record: &'static str,
    what: &'static str,
    errors: &mut Errors,
) -> HashMap<String, Rec<'a>> {
    let mut raw: Vec<(String, Rec<'a>)> = Vec::new();
    for node in nodes {
        let Some(rec) = Rec::of(node, what, errors) else {
            continue;
        };
        rec.check_keys(&schema::keys(record, None), errors);
        let name = rec.word("name", None, &[], errors);
        if raw.iter().any(|(n, _)| *n == name) {
            errors.add(rec.span, format!("{what} '{name}' is defined twice"));
            continue;
        }
        raw.push((name, rec));
    }
    let mut resolved: HashMap<String, Rec<'a>> = HashMap::new();
    for (name, own) in &raw {
        let mut chain: Vec<&Rec<'a>> = Vec::new();
        let mut at = name.clone();
        while let Some((_, rec)) = raw.iter().find(|(n, _)| *n == at) {
            if chain.iter().any(|r| std::ptr::eq(*r, rec)) {
                errors.add(own.span, format!("{what} '{name}' extends itself (through '{at}')"));
                break;
            }
            chain.push(rec);
            if rec.get("extends").is_none() {
                break;
            }
            let base = rec.word("extends", None, &[], errors);
            if !raw.iter().any(|(n, _)| *n == base) {
                errors.add(rec.span_of("extends"), format!("{what} '{base}' isn't defined"));
                break;
            }
            at = base;
        }
        // From the root down: each type's fields over its base's.
        let mut merged = own.empty();
        for rec in chain.iter().rev() {
            merged = rec.over(&merged, &["name", "extends"]);
        }
        merged.span = own.span;
        resolved.insert(name.clone(), merged);
    }
    resolved
}

/// A record's settings over those of the type it names (`type=`).
fn with_type<'a>(
    rec: &Rec<'a>,
    types: &HashMap<String, Rec<'a>>,
    what: &str,
    own_only: &[&str],
    errors: &mut Errors,
) -> Rec<'a> {
    let Some(name) = rec.optional_word("type", &[], errors) else {
        return rec.over(&rec.empty(), own_only);
    };
    match types.get(&name) {
        Some(base) => rec.over(base, own_only),
        None => {
            errors.add(rec.span_of("type"), format!("{what} '{name}' isn't defined"));
            rec.over(&rec.empty(), own_only)
        }
    }
}

const NEURON_OWN: &[&str] = &["name", "type", "position", "node"];
const POPULATION_OWN: &[&str] = &[
    "name",
    "type",
    "count",
    "positions",
    "random",
    "grid",
    "line",
    "ring",
    "seed",
    "node",
];
const CONNECTION_OWN: &[&str] = &[
    "from",
    "to",
    "pattern",
    "count",
    "probability",
    "within",
    "self",
    "type",
];

/// How long steps can be, in ms (`time_step`).
pub const TIME_STEPS_MS: std::ops::RangeInclusive<f64> = 0.02..=1.0;

pub(crate) fn convert(root: &Node) -> Result<NetworkDescription, Vec<ParseError>> {
    let mut errors = Errors::default();
    let Some(top) = Rec::of(root, "network description", &mut errors) else {
        return Err(errors.0);
    };
    top.check_keys(&schema::keys("network", None), &mut errors);
    let wiring = match top
        .word("wiring", Some("by_position"), schema::WIRINGS, &mut errors)
        .as_str()
    {
        "by_name" => WiringSeed::ByName,
        _ => WiringSeed::ByPosition,
    };
    let placement = match top
        .word("placement", Some("by_neuron"), schema::PLACEMENTS, &mut errors)
        .as_str()
    {
        "by_area" => Placement::ByArea,
        _ => Placement::ByNeuron,
    };
    let time_step_ms = top.optional("time_step", Quantity::Time, &mut errors);
    if time_step_ms.is_some_and(|ms| !TIME_STEPS_MS.contains(&ms)) {
        let (from, to) = (TIME_STEPS_MS.start(), TIME_STEPS_MS.end());
        errors.add(
            top.span_of("time_step"),
            format!("'time_step' must be from {from} ms to {to} ms"),
        );
    }
    let neuron_defaults = match top.word("defaults", Some("v1"), schema::DEFAULTS, &mut errors).as_str() {
        "cortical" => NeuronDefaults::CORTICAL,
        _ => NeuronDefaults::V1,
    };
    if top.get("neurons").is_none() && top.get("populations").is_none() {
        errors.add(
            top.span,
            "a network needs neurons: 'neurons' (one by one) or 'populations'",
        );
    }

    // Nodes.
    let mut nodes: Vec<String> = Vec::new();
    for node in list(&top, "nodes", &mut errors) {
        let Some(rec) = Rec::of(node, "node", &mut errors) else {
            continue;
        };
        rec.check_keys(&schema::keys("node", None), &mut errors);
        let name = rec.word("name", None, &[], &mut errors);
        if name == "main" || nodes.contains(&name) {
            errors.add(
                rec.span,
                format!("node '{name}' is defined twice ('main' is the engine itself)"),
            );
        }
        nodes.push(name);
    }
    let node_of = |rec: &Rec<'_>, errors: &mut Errors| -> Option<String> {
        let name = rec.optional_word("node", &[], errors)?;
        if name != "main" && !nodes.contains(&name) {
            errors.add(rec.span_of("node"), format!("node '{name}' isn't defined in 'nodes'"));
        }
        if placement == Placement::ByArea {
            errors.add(
                rec.span_of("node"),
                "'node' doesn't go together with 'placement=by_area', where each machine gets an area: give the machines \
                 different shares of the network instead",
            );
        }
        Some(name)
    };

    // Learning rules, stickiness, modulators.
    let mut learning: BTreeMap<String, LearningRule> = BTreeMap::from([("flat".to_string(), LearningRule::None)]);
    for node in list(&top, "learning_rules", &mut errors) {
        if let Some((name, rule, span)) = learning_rule(node, &mut errors)
            && learning.insert(name.clone(), rule).is_some()
        {
            errors.add(span, format!("learning rule '{name}' is defined twice"));
        }
    }
    let mut stickiness: BTreeMap<String, Stickiness> = BTreeMap::from([("none".to_string(), Stickiness::None)]);
    for node in list(&top, "stickiness", &mut errors) {
        let Some(rec) = Rec::of(node, "stickiness function", &mut errors) else {
            continue;
        };
        rec.check_keys(&schema::keys("stickiness", None), &mut errors);
        let name = rec.word("name", None, &[], &mut errors);
        let tau_ms = rec.quantity("time", Quantity::Time, None, &mut errors);
        if stickiness
            .insert(name.clone(), Stickiness::Sigmoid { tau_ms })
            .is_some()
        {
            errors.add(rec.span, format!("stickiness function '{name}' is defined twice"));
        }
    }
    let modulators: Vec<ModulatorDescription> = list(&top, "modulators", &mut errors)
        .iter()
        .filter_map(|node| modulator(node, &mut errors))
        .collect();
    let mut modulator_index = HashMap::new();
    for (i, m) in modulators.iter().enumerate() {
        if modulator_index.insert(m.name.clone(), i as u16).is_some() {
            errors.add(top.span, format!("modulator '{}' is defined twice", m.name));
        }
    }

    // Each learning rule's index (its position in `learning`), for receptors that name rules.
    let rule_index: HashMap<String, u16> = learning
        .keys()
        .enumerate()
        .map(|(i, name)| (name.clone(), u16::try_from(i).unwrap_or(u16::MAX)))
        .collect();
    let refs = Refs {
        modulators: &modulator_index,
        rules: &rule_index,
        defaults: neuron_defaults,
    };

    // Neurons: types, then listed neurons, then populations.
    let neuron_types = types(
        list(&top, "neuron_types", &mut errors),
        "neuronType",
        "neuron type",
        &mut errors,
    );
    let mut neurons = Neurons::new();
    let mut taken: HashMap<String, Span> = HashMap::new();
    let mut muscles = MuscleList::default();
    let mut touch = TouchList::default();
    let mut stretch = StretchList::default();
    let mut background: Vec<Background> = Vec::new();
    for node in list(&top, "neurons", &mut errors) {
        let Some(rec) = Rec::of(node, "neuron", &mut errors) else {
            continue;
        };
        rec.check_keys(&schema::keys("neuron", None), &mut errors);
        let name = rec.word("name", None, &[], &mut errors);
        if let Some(first) = taken.insert(name.clone(), rec.span) {
            errors.add(rec.span, format!("neuron '{name}' is already defined at {first}"));
        }
        let settings = with_type(&rec, &neuron_types, "neuron type", NEURON_OWN, &mut errors);
        let location = rec.point("position", &mut errors).unwrap_or_else(|| {
            rec.missing("position", &mut errors);
            [0.0; 3]
        });
        let node_name = node_of(&rec, &mut errors);
        if let Some(mut n) = neuron_settings(&settings, &refs, &mut errors) {
            n.id = name;
            n.location_um = location;
            n.node = node_name;
            n.span = rec.span;
            let i = neurons.len() as u32;
            muscles.add(&settings, i..i + 1, &n.id, &mut errors);
            touch.add(&settings, i..i + 1, &n.id, &mut errors);
            stretch.add(&settings, i..i + 1, &n.id, &mut errors);
            add_background(&mut background, &settings, i..i + 1, &mut errors);
            neurons.push(n);
        }
    }
    let mut populations: Vec<PopulationDescription> = Vec::new();
    for node in list(&top, "populations", &mut errors) {
        let Some(rec) = Rec::of(node, "population", &mut errors) else {
            continue;
        };
        rec.check_keys(&schema::keys("population", None), &mut errors);
        let name = rec.word("name", None, &[], &mut errors);
        if populations.iter().any(|p| p.name == name) || taken.contains_key(&name) {
            errors.add(
                rec.span,
                format!("'{name}' is already the name of a population or neuron"),
            );
        }
        let settings = with_type(&rec, &neuron_types, "neuron type", POPULATION_OWN, &mut errors);
        let node_name = node_of(&rec, &mut errors);
        let Some(mut template) = neuron_settings(&settings, &refs, &mut errors) else {
            continue;
        };
        template.node = node_name.clone();
        template.span = rec.span;
        let (places, own_names) = places(&rec, &name, placement, &mut errors);
        if neurons.len() + places.len() >= u32::MAX as usize {
            errors.add(rec.span, "a network can have at most 4,294,967,294 neurons");
            continue;
        }
        if let Some(own_names) = &own_names {
            for n in own_names {
                if let Some(first) = taken.insert(n.clone(), rec.span) {
                    errors.add(rec.span, format!("neuron '{n}' is already defined at {first}"));
                }
            }
        }
        let first = neurons.len() as u32;
        let count = places.len() as u32;
        muscles.add(&settings, first..first + count, &name, &mut errors);
        touch.add(&settings, first..first + count, &name, &mut errors);
        stretch.add(&settings, first..first + count, &name, &mut errors);
        add_background(&mut background, &settings, first..first + count, &mut errors);
        neurons.push_population(name.clone(), template, places, own_names);
        populations.push(PopulationDescription {
            name,
            first,
            count,
            node: node_name,
            span: rec.span,
        });
    }
    let names = neurons.names();
    // A neuron named one by one can't have the name of a population's neuron (`<population>-<i>`).
    for (n, &span) in &taken {
        if let Some((p, k)) = n.rsplit_once('-')
            && let Some(pop) = populations.iter().find(|q| q.name == p)
            && k.parse::<u32>().is_ok_and(|k| k < pop.count)
            && names
                .index(n)
                .is_some_and(|i| !(pop.first..pop.first + pop.count).contains(&i))
        {
            errors.add(
                span,
                format!("neuron '{n}' has the name of a neuron of population '{p}'"),
            );
        }
    }

    let shape = top.get("shape").and_then(|node| shape(node, &mut errors));
    if let Some(shape) = &shape {
        check_inside(shape, &neurons, &mut errors);
    }
    let body = body(top.get("body"), muscles, touch, stretch, &mut errors);

    // Sets, in order (a set may use earlier ones).
    let mut sets: Vec<SetDescription> = Vec::new();
    for node in list(&top, "sets", &mut errors) {
        let Some(rec) = Rec::of(node, "set", &mut errors) else {
            continue;
        };
        rec.check_keys(&schema::keys("set", None), &mut errors);
        let name = rec.word("name", None, &[], &mut errors);
        if sets.iter().any(|s| s.name == name)
            || populations.iter().any(|p| p.name == name)
            || names.index(&name).is_some()
        {
            errors.add(
                rec.span,
                format!("'{name}' is already the name of a set, population or neuron"),
            );
        }
        let members = resolve(&rec, "members", &names, &populations, &sets, &mut errors).ascending();
        sets.push(SetDescription {
            name,
            members,
            node: node_of(&rec, &mut errors),
            span: rec.span,
        });
    }

    // Connections.
    let synapse_types = types(
        list(&top, "synapse_types", &mut errors),
        "synapseType",
        "synapse type",
        &mut errors,
    );
    let mut connections = Vec::new();
    for node in list(&top, "connections", &mut errors) {
        let Some(rec) = Rec::of(node, "connection", &mut errors) else {
            continue;
        };
        rec.check_keys(&schema::keys("connection", None), &mut errors);
        let from = resolve(&rec, "from", &names, &populations, &sets, &mut errors);
        let to = resolve(&rec, "to", &names, &populations, &sets, &mut errors);
        let pattern = match rec
            .word("pattern", Some("all_to_all"), schema::PATTERNS, &mut errors)
            .as_str()
        {
            "one_to_one" => {
                if from.len() != to.len() {
                    errors.add(
                        rec.span,
                        format!(
                            "one_to_one needs as many senders as receivers ({} and {})",
                            from.len(),
                            to.len()
                        ),
                    );
                }
                Pattern::OneToOne
            }
            "fan_in" => {
                let count = rec.quantity("count", Quantity::Dimensionless, None, &mut errors);
                if !(count >= 0.0 && count.fract() == 0.0 && count <= f64::from(u32::MAX)) {
                    errors.add(rec.span_of("count"), "'count' must be a whole number");
                }
                Pattern::FanIn(count as u32)
            }
            "random" => {
                let p = rec.quantity("probability", Quantity::Dimensionless, None, &mut errors);
                if !(0.0..=1.0).contains(&p) {
                    errors.add(rec.span_of("probability"), "'probability' must be from 0 to 1");
                }
                Pattern::Random(p)
            }
            _ => Pattern::AllToAll,
        };
        for (key, applies) in [
            ("count", matches!(pattern, Pattern::FanIn(_))),
            ("probability", matches!(pattern, Pattern::Random(_))),
        ] {
            if !applies && rec.get(key).is_some() {
                errors.add(rec.span_of(key), format!("'{key}' doesn't apply to this pattern"));
            }
        }
        let within_um = rec.optional("within", Quantity::Length, &mut errors);
        let autapses = rec.boolean("self", false, &mut errors);
        let settings = with_type(&rec, &synapse_types, "synapse type", CONNECTION_OWN, &mut errors);
        let Some(synapse) = synapse_spec(&settings, &learning, &stickiness, &mut errors) else {
            continue;
        };
        connections.push(ConnectionDescription {
            from,
            to,
            pattern,
            within_um,
            autapses,
            synapse,
            span: rec.span,
        });
    }

    if errors.0.is_empty() {
        Ok(NetworkDescription {
            wiring,
            placement,
            time_step_ms,
            shape,
            body,
            background,
            nodes,
            neurons,
            populations,
            sets,
            connections,
            learning,
            stickiness,
            modulators,
        })
    } else {
        errors.0.sort_by_key(|e| e.span);
        errors.0.dedup();
        Err(errors.0)
    }
}

/// The neurons that are muscles, as they're read.
#[derive(Default)]
struct MuscleList {
    /// By their settings.
    groups: Vec<Muscles>,
    /// The first one, or its population, and where it is.
    first: Option<(String, Span)>,
}

impl MuscleList {
    /// Adds these neurons, called `name`, if their settings make them muscles.
    fn add(&mut self, settings: &Rec<'_>, neurons: std::ops::Range<u32>, name: &str, errors: &mut Errors) {
        let Some(rec) = settings.record("muscle", "muscle", errors) else {
            return;
        };
        rec.check_keys(&schema::keys("muscle", None), errors);
        let side = match rec.word("side", None, schema::BODY_SIDES, errors).as_str() {
            "belly" => BodySide::Belly,
            _ => BodySide::Back,
        };
        let strength = above_zero(&rec, "strength", Quantity::Dimensionless, 1.0, errors);
        if self.first.is_none() {
            self.first = Some((name.into(), settings.span));
        }
        let same = |m: &&mut Muscles| m.side == side && m.strength == strength;
        if let Some(group) = self.groups.iter_mut().find(same) {
            group.neurons.push_range(neurons);
        } else {
            self.groups.push(Muscles {
                side,
                strength,
                neurons: neurons.into(),
            });
        }
    }
}

/// The neurons that feel a touch, as they're read.
#[derive(Default)]
struct TouchList {
    /// By their settings.
    groups: Vec<Touch>,
    /// The first one, or its population, and where it is.
    first: Option<(String, Span)>,
}

impl TouchList {
    /// Adds these neurons, called `name`, if their settings make them feel touch.
    fn add(&mut self, settings: &Rec<'_>, neurons: std::ops::Range<u32>, name: &str, errors: &mut Errors) {
        let Some(rec) = settings.record("touch", "touch", errors) else {
            return;
        };
        rec.check_keys(&schema::keys("touch", None), errors);
        let (ahead_um, behind_um) = reach(&rec, "touch", "`touch=(ahead=100 µm)`", errors);
        let rate_hz = above_zero(&rec, "rate", Quantity::Frequency, 100.0, errors);
        let input_mv = above_zero(&rec, "input", Quantity::Potential, 12.0, errors);
        if self.first.is_none() {
            self.first = Some((name.into(), settings.span));
        }
        let new = Touch {
            ahead_um,
            behind_um,
            rate_hz,
            input_mv,
            neurons: NeuronRuns::new(),
        };
        let same = |t: &Touch| {
            (t.ahead_um, t.behind_um, t.rate_hz, t.input_mv) == (new.ahead_um, new.behind_um, new.rate_hz, new.input_mv)
        };
        let at = self.groups.iter().position(same).unwrap_or_else(|| {
            self.groups.push(new);
            self.groups.len() - 1
        });
        self.groups[at].neurons.push_range(neurons);
    }
}

/// The neurons that feel the body bend, as they're read.
#[derive(Default)]
struct StretchList {
    /// By their settings.
    groups: Vec<Stretch>,
    /// The first one, or its population, and where it is.
    first: Option<(String, Span)>,
}

impl StretchList {
    /// Adds these neurons, called `name`, for each stretch that their settings make them feel.
    fn add(&mut self, settings: &Rec<'_>, neurons: std::ops::Range<u32>, name: &str, errors: &mut Errors) {
        for node in list(settings, "stretch", errors) {
            let Some(rec) = Rec::of(node, "stretch", errors) else {
                continue;
            };
            rec.check_keys(&schema::keys("stretch", None), errors);
            let side = match rec.word("side", None, schema::BODY_SIDES, errors).as_str() {
                "belly" => BodySide::Belly,
                _ => BodySide::Back,
            };
            let strength = rec.quantity("strength", Quantity::Drive, None, errors);
            if strength < 0.0 || strength.is_infinite() {
                errors.add(
                    rec.span_of("strength"),
                    "'strength' can't be below 0 or infinite (for the opposite effect, give the other side)",
                );
            }
            let example = "`stretch=[(side=back, strength=1 mV/ms, ahead=200 µm)]`";
            let (ahead_um, behind_um) = reach(&rec, "stretch", example, errors);
            let fade_ms = rec.optional("fade_time", Quantity::Time, errors);
            if fade_ms.is_some_and(|t| t <= 0.0 || t.is_infinite()) {
                errors.add(rec.span_of("fade_time"), "'fade_time' must be above 0");
            }
            if self.first.is_none() {
                self.first = Some((name.into(), settings.span));
            }
            let new = Stretch {
                side,
                strength,
                ahead_um,
                behind_um,
                fade_ms,
                neurons: NeuronRuns::new(),
            };
            let same = |s: &Stretch| {
                (s.side, s.strength, s.ahead_um, s.behind_um, s.fade_ms)
                    == (new.side, new.strength, new.ahead_um, new.behind_um, new.fade_ms)
                    // (The same stretch twice counts twice.)
                    && s.neurons.get(s.neurons.len() - 1).is_none_or(|last| last < neurons.start)
            };
            let at = self.groups.iter().position(same).unwrap_or_else(|| {
                self.groups.push(new);
                self.groups.len() - 1
            });
            self.groups[at].neurons.push_range(neurons.clone());
        }
    }
}

/// Adds the random input that the settings of these neurons give them all the time.
fn add_background(
    groups: &mut Vec<Background>,
    settings: &Rec<'_>,
    neurons: std::ops::Range<u32>,
    errors: &mut Errors,
) {
    for node in list(settings, "background", errors) {
        let Some(rec) = Rec::of(node, "background", errors) else {
            continue;
        };
        rec.check_keys(&schema::keys("background", None), errors);
        let rate_hz = rec.quantity("rate", Quantity::Frequency, None, errors);
        if rec.get("rate").is_some() && (rate_hz <= 0.0 || rate_hz.is_infinite()) {
            errors.add(rec.span_of("rate"), "'rate' must be above 0");
        }
        let input_mv = rec.quantity("input", Quantity::Potential, None, errors);
        if rec.get("input").is_some() && (input_mv == 0.0 || input_mv.is_infinite()) {
            errors.add(rec.span_of("input"), "'input' can't be 0 or infinite");
        }
        if neurons.is_empty() {
            continue;
        }
        let same = |b: &Background| {
            (b.rate_hz, b.input_mv) == (rate_hz, input_mv)
                // (The same one twice counts twice.)
                && b.neurons.get(b.neurons.len() - 1).is_none_or(|last| last < neurons.start)
        };
        let at = groups.iter().position(same).unwrap_or_else(|| {
            groups.push(Background {
                rate_hz,
                input_mv,
                neurons: NeuronRuns::new(),
            });
            groups.len() - 1
        });
        groups[at].neurons.push_range(neurons.clone());
    }
}

/// How far along the body a neuron feels, in µm: `ahead` of its own place and `behind` it. `what` it is, with an
/// example.
fn reach(rec: &Rec<'_>, what: &str, example: &str, errors: &mut Errors) -> (f64, f64) {
    let mut of = |key| {
        let v = rec.quantity(key, Quantity::Length, Some(0.0), errors);
        if v < 0.0 || v.is_infinite() {
            errors.add(rec.span_of(key), format!("'{key}' can't be below 0 or infinite"));
        }
        v
    };
    let (ahead, behind) = (of("ahead"), of("behind"));
    if ahead == 0.0 && behind == 0.0 {
        errors.add(
            rec.span,
            format!("a '{what}' needs `ahead` or `behind`: how far along the body the neuron feels, e.g. {example}"),
        );
    }
    (ahead, behind)
}

/// A setting that has to be above 0.
fn above_zero(rec: &Rec<'_>, key: &str, quantity: Quantity, default: f64, errors: &mut Errors) -> f64 {
    let v = rec.quantity(key, quantity, Some(default), errors);
    if v <= 0.0 || v.is_infinite() {
        errors.add(rec.span_of(key), format!("'{key}' must be above 0"));
    }
    v
}

/// The network's `body`, with its muscles and what feels it.
fn body(
    node: Option<&Node>,
    muscles: MuscleList,
    touch: TouchList,
    stretch: StretchList,
    errors: &mut Errors,
) -> Option<Body> {
    let Some(node) = node else {
        if let Some((name, span)) = muscles.first {
            let others = muscles.groups.iter().map(|m| m.neurons.len()).sum::<usize>() - 1;
            let who = match others {
                0 => format!("'{name}' is a muscle"),
                n => format!("'{name}' and {n} more are muscles"),
            };
            errors.add(
                span,
                format!("{who}, but the network has no 'body': add `body=()` for the usual one"),
            );
        }
        if let Some((name, span)) = touch.first {
            errors.add(
                span,
                format!("'{name}' feels touch, but the network has no 'body' to touch: it needs a `body` and muscles"),
            );
        }
        if let Some((name, span)) = stretch.first {
            errors.add(
                span,
                format!("'{name}' feels a body bend, but the network has no 'body': it needs a `body` and muscles"),
            );
        }
        return None;
    };
    let rec = Rec::of(node, "body", errors)?;
    rec.check_keys(&schema::keys("body", None), errors);
    for (side, word) in [(BodySide::Back, "back"), (BodySide::Belly, "belly")] {
        if !muscles.groups.iter().any(|m| m.side == side && !m.neurons.is_empty()) {
            errors.add(
                rec.span,
                format!("a 'body' needs muscles on both sides, but no neuron has `muscle=(side={word})`"),
            );
        }
    }
    Some(Body {
        pull_ms: above_zero(&rec, "pull_time", Quantity::Time, 150.0, errors),
        follow_ms: above_zero(&rec, "follow_time", Quantity::Time, 80.0, errors),
        full_difference_hz: above_zero(&rec, "full_difference", Quantity::Frequency, 25.0, errors),
        most_bend: above_zero(&rec, "most_bend", Quantity::Angle, 11.0, errors),
        muscles: muscles.groups,
        touch: touch.groups,
        stretch: stretch.groups,
    })
}

/// The network's `shape`.
fn shape(node: &Node, errors: &mut Errors) -> Option<Shape> {
    let rec = Rec::of(node, "shape", errors)?;
    rec.check_keys(&schema::keys("shape", None), errors);
    if rec.get("tube").is_none() {
        rec.missing("tube", errors);
    }
    let tube = rec.record("tube", "tube", errors)?;
    tube.check_keys(&schema::keys("tube", None), errors);
    let tube = if ["x", "y", "z"].iter().any(|k| tube.get(k).is_some()) {
        tube_of_formulas(&tube, errors)
    } else {
        tube_through_points(&tube, errors)
    };
    tube.map(Shape::Tube)
}

fn tube_through_points(tube: &Rec<'_>, errors: &mut Errors) -> Option<Tube> {
    let before = errors.0.len();
    let mut points: Vec<[f64; 3]> = Vec::new();
    match tube.get("points").map(|n| &n.value) {
        Some(Value::List(items)) => {
            for item in items {
                let p = point(item, errors);
                if points.last() == Some(&p) {
                    errors.add(item.span, "this point is the same as the one before it");
                }
                points.push(p);
            }
            if points.len() < 2 {
                errors.add(tube.span_of("points"), "a tube needs at least two points");
            }
        }
        Some(_) => errors.add(tube.span_of("points"), "'points' must be a list of points"),
        None => errors.add(
            tube.span,
            "a tube needs 'points', or formulas for its center line: 'x', 'y' and 'z'",
        ),
    }
    let positive = |node: &Node, errors: &mut Errors| {
        let r = number(node, "radius", Quantity::Length, errors);
        if r.is_nan() || r <= 0.0 {
            errors.add(node.span, "a tube's radius must be positive");
        }
        r
    };
    let radii: Vec<f64> = match tube.get("radius") {
        Some(node) => match &node.value {
            Value::List(items) => {
                if items.len() != points.len() {
                    let (radii, points) = (items.len(), points.len());
                    errors.add(
                        node.span,
                        format!("'radius' must be one length, or one for each point ({radii} for {points} points)"),
                    );
                }
                items.iter().map(|item| positive(item, errors)).collect()
            }
            Value::Text(_) => {
                let why = "a formula for the radius goes with formulas for 'x', 'y' and 'z', not with 'points'";
                errors.add(node.span, why);
                Vec::new()
            }
            _ => vec![positive(node, errors); points.len()],
        },
        None => {
            tube.missing("radius", errors);
            Vec::new()
        }
    };
    (errors.0.len() == before).then(|| Tube::through(&points, &radii))
}

/// A length, or how it changes along a tube: a formula of `s`, which goes from 0 at one end to 1 at the other.
enum Along {
    Same(f64),
    Formula(Formula),
}

/// A formula is at most this long (nobody writes one that is, and reading it takes space for each parenthesis).
const LONGEST_FORMULA: usize = 1000;
/// What a formula gives has to be less than this, µm: a kilometer.
const FARTHEST_UM: f64 = 1e9;

fn along(node: &Node, key: &str, errors: &mut Errors) -> Option<Along> {
    let Value::Text(text) = &node.value else {
        if matches!(node.value, Value::Number { .. }) {
            return Some(Along::Same(number(node, key, Quantity::Length, errors)));
        }
        let what = format!("'{key}' must be a length, or a formula of s in double quotes, like \"100*s\"");
        errors.add(node.span, what);
        return None;
    };
    if text.chars().count() > LONGEST_FORMULA {
        errors.add(
            node.span,
            format!("a formula can have up to {LONGEST_FORMULA} characters"),
        );
        return None;
    }
    match Formula::compile_of(text, "s") {
        Ok(formula) => Some(Along::Formula(formula)),
        Err(e) => {
            // (After the quote, all on one line.)
            let column = node.span.column + 1 + e.position as u32;
            errors.add(Span { column, ..node.span }, e.message);
            None
        }
    }
}

fn tube_of_formulas(tube: &Rec<'_>, errors: &mut Errors) -> Option<Tube> {
    let before = errors.0.len();
    if tube.get("points").is_some() {
        let both = "a tube goes through 'points' or has formulas for 'x', 'y' and 'z', not both";
        errors.add(tube.span_of("points"), both);
    }
    if tube.get("radius").is_none() {
        tube.missing("radius", errors);
    }
    let mut lengths = |key: &str| match tube.get(key) {
        Some(node) => along(node, key, errors),
        None => Some(Along::Same(0.0)),
    };
    let formulas = ["x", "y", "z", "radius"].map(|key| (key, lengths(key)));
    if errors.0.len() > before {
        return None;
    }
    // Each of them, everywhere. (One mistake for each is enough.)
    let mut values = [const { Vec::new() }; 4];
    for ((key, along), values) in formulas.iter().zip(&mut values) {
        for i in 0..SAMPLES {
            let s = i as f64 / (SAMPLES - 1) as f64;
            let mut v = match along.as_ref()? {
                Along::Same(v) => *v,
                Along::Formula(f) => f.value(s),
            };
            // (Such as a sine of pi, which isn't quite 0.)
            if *key == "radius" && (-1e-9..0.0).contains(&v) {
                v = 0.0;
            }
            let wrong = if v.is_nan() {
                "isn't a number"
            } else if v.abs() > FARTHEST_UM {
                "is too large"
            } else if *key == "radius" && v < 0.0 {
                "is negative"
            } else {
                values.push(v);
                continue;
            };
            let s = (s * 1e4).round() / 1e4;
            errors.add(tube.span_of(key), format!("'{key}' {wrong} at s = {s}"));
            break;
        }
    }
    if errors.0.len() > before {
        return None;
    }
    let [x, y, z, radius] = values;
    if radius.iter().all(|&r| r <= 0.0) {
        errors.add(tube.span_of("radius"), "a tube's radius must be positive");
    }
    if [&x, &y, &z].iter().all(|v| v.iter().all(|a| *a == v[0])) {
        let still = "the tube's center line stays in one place: 'x', 'y' or 'z' has to change with s, like \"100*s\"";
        errors.add(tube.span, still);
    }
    if errors.0.len() > before {
        return None;
    }
    let places: Vec<_> = (0..SAMPLES).map(|i| ([x[i], y[i], z[i]], radius[i])).collect();
    Some(Tube::along(&places))
}

/// Reports each neuron outside the shape: each one listed on its own, and each population's first ones and how many more.
fn check_inside(shape: &Shape, neurons: &Neurons, errors: &mut Errors) {
    const OF_A_POPULATION: usize = 10;
    // Coordinates to at most three decimals.
    let short = |v: f64| ((v * 1e3).round() / 1e3 + 0.0).to_string();
    // The population that the last neurons were in, and how many of its neurons are outside.
    let mut of: Option<(&str, Span, usize)> = None;
    let more = |of: Option<(&str, Span, usize)>, errors: &mut Errors| {
        if let Some((name, span, count)) = of
            && count > OF_A_POPULATION
        {
            let rest = count - OF_A_POPULATION;
            errors.add(
                span,
                format!("{rest} more of population '{name}' are outside the shape"),
            );
        }
    };
    for n in neurons.iter() {
        let at = n.location_um();
        let outside = shape.outside_um(at);
        if outside <= TOLERANCE_UM {
            continue;
        }
        if let Some(population) = n.population() {
            if of.is_none_or(|(name, ..)| name != population) {
                more(of.take(), errors);
                of = Some((population, n.span(), 0));
            }
            let count = of.as_mut().map_or(0, |(.., count)| {
                *count += 1;
                *count
            });
            if count > OF_A_POPULATION {
                continue;
            }
        }
        // (A neuron just outside isn't "0 µm" outside.)
        let far = if outside < 0.01 {
            "less than 0.01".into()
        } else {
            format!("{}", (outside * 100.0).round() / 100.0)
        };
        let [x, y, z] = at.map(short);
        errors.add(
            n.span(),
            format!(
                "neuron '{}' at [{x}, {y}, {z}] µm is outside the shape, by {far} µm",
                n.id()
            ),
        );
    }
    more(of, errors);
}

/// The neurons a `from`, `to` or `members` names: populations, sets, neuron names, id ranges, or a list of them.
fn resolve(
    rec: &Rec<'_>,
    key: &str,
    names: &crate::NeuronNames,
    populations: &[PopulationDescription],
    sets: &[SetDescription],
    errors: &mut Errors,
) -> NeuronRuns {
    let Some(node) = rec.get(key) else {
        rec.missing(key, errors);
        return NeuronRuns::new();
    };
    let items: Vec<&Node> = match &node.value {
        Value::List(items) => items.iter().collect(),
        _ => vec![node],
    };
    let mut words: Vec<&String> = Vec::new();
    for item in items {
        match &item.value {
            Value::Ids(ids) => words.extend(ids.iter()),
            _ => errors.add(
                item.span,
                format!("'{key}' takes neurons: names, populations, sets or id ranges"),
            ),
        }
    }
    let mut out = NeuronRuns::new();
    let mut unknown: Vec<&str> = Vec::new();
    for word in words {
        if let Some(p) = populations.iter().find(|p| p.name == *word) {
            out.push_range(p.first..p.first + p.count);
        } else if let Some(s) = sets.iter().find(|s| s.name == *word) {
            out.append(&s.members);
        } else if let Some(i) = names.index(word) {
            out.push(i);
        } else {
            unknown.push(word);
        }
    }
    match unknown.as_slice() {
        [] => {}
        [one] => errors.add(
            node.span,
            format!("'{one}' isn't a neuron, a population or a set (defined before here)"),
        ),
        many => errors.add(
            node.span,
            format!(
                "{} names aren't neurons, populations or sets: {}{}",
                many.len(),
                many.iter().take(5).copied().collect::<Vec<_>>().join(", "),
                if many.len() > 5 { ", …" } else { "" }
            ),
        ),
    }
    out
}

/// A population's positions (and names, if it names its neurons), from its placement.
fn places(rec: &Rec<'_>, name: &str, placement: Placement, errors: &mut Errors) -> (Places, Option<Vec<String>>) {
    let none = || (Places::Listed(Vec::new()), None);
    let given: Vec<&str> = ["positions", "random", "grid", "line", "ring"]
        .into_iter()
        .filter(|k| rec.get(k).is_some())
        .collect();
    // (Where each neuron counts for itself, or its place is kept.)
    const FEW: f64 = 1e8;
    let most = match placement {
        Placement::ByArea => 4e9,
        Placement::ByNeuron => FEW,
    };
    let counted = |most: f64, errors: &mut Errors| -> u32 {
        let c = rec.quantity("count", Quantity::Dimensionless, None, errors);
        if !((1.0..=most).contains(&c) && c.fract() == 0.0) {
            errors.add(
                rec.span_of("count"),
                format!("'count' must be a whole number from 1 to {most:e}"),
            );
            return 0;
        }
        c as u32
    };
    let no_count = |why: &str, errors: &mut Errors| {
        if rec.get("count").is_some() {
            errors.add(rec.span_of("count"), format!("'count' comes from {why}; leave it out"));
        }
    };
    match given.as_slice() {
        ["positions"] => {
            no_count("the positions", errors);
            let Some(Value::List(items)) = rec.get("positions").map(|n| &n.value) else {
                errors.add(rec.span_of("positions"), "'positions' must be a list of points");
                return none();
            };
            let named = items
                .first()
                .is_some_and(|n| matches!(&n.value, Value::Record(f) if f.iter().any(|f| f.key == "at")));
            if named {
                let mut locations = Vec::new();
                let mut names = Vec::new();
                for item in items {
                    let Some(p) = Rec::of(item, "named position", errors) else {
                        continue;
                    };
                    p.check_keys(&schema::keys("namedPosition", None), errors);
                    names.push(p.word("name", None, &[], errors));
                    locations.push(p.point("at", errors).unwrap_or_else(|| {
                        p.missing("at", errors);
                        [0.0; 3]
                    }));
                }
                (Places::Listed(locations), Some(names))
            } else {
                (Places::Listed(items.iter().map(|n| point(n, errors)).collect()), None)
            }
        }
        ["random"] => {
            let Some(r) = rec.record("random", "random placement", errors) else {
                return none();
            };
            r.check_keys(&schema::keys("randomPlacement", None), errors);
            let seed = rec.quantity("seed", Quantity::Dimensionless, Some(1.0), errors) as u64;
            use rand::{RngExt, SeedableRng};
            // Positions depend only on the population (its name and seed), not on what else is in the file.
            let name_hash = name.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x1000_0000_01b3)
            });
            let seed = seed ^ name_hash;
            let mut rng = rand_xoshiro::Xoshiro256PlusPlus::seed_from_u64(seed);
            match (r.record("box", "box", errors), r.record("ball", "ball", errors)) {
                (Some(b), None) => {
                    let n = counted(most, errors);
                    b.check_keys(&schema::keys("box", None), errors);
                    let corner = b.point("corner", errors).unwrap_or_else(|| {
                        b.missing("corner", errors);
                        [0.0; 3]
                    });
                    let size = b.triple("size", Quantity::Length, errors).unwrap_or_else(|| {
                        b.missing("size", errors);
                        [0.0; 3]
                    });
                    if size.iter().any(|s| s.is_nan() || *s < 0.0) {
                        errors.add(b.span, "a box's sides can't be negative");
                    }
                    let places = match placement {
                        Placement::ByArea => Places::Scattered(Scattered::new(corner, size, n, seed)),
                        Placement::ByNeuron => Places::Listed(
                            (0..n)
                                .map(|_| std::array::from_fn(|d| corner[d] + size[d] * rng.random::<f64>()))
                                .collect(),
                        ),
                    };
                    (places, None)
                }
                (None, Some(b)) => {
                    let n = counted(FEW, errors);
                    b.check_keys(&schema::keys("ball", None), errors);
                    let center = b.point("center", errors).unwrap_or_else(|| {
                        b.missing("center", errors);
                        [0.0; 3]
                    });
                    let radius = b.quantity("radius", Quantity::Length, None, errors);
                    if radius.is_nan() || radius <= 0.0 {
                        errors.add(b.span, "a ball needs a positive radius");
                        return none();
                    }
                    let locations = (0..n)
                        .map(|_| {
                            loop {
                                let p: [f64; 3] = std::array::from_fn(|_| 2.0 * rng.random::<f64>() - 1.0);
                                if p.iter().map(|v| v * v).sum::<f64>() <= 1.0 {
                                    break std::array::from_fn(|d| center[d] + radius * p[d]);
                                }
                            }
                        })
                        .collect();
                    (Places::Listed(locations), None)
                }
                _ => {
                    counted(most, errors);
                    errors.add(r.span, "random placement needs a box=(…) or a ball=(…), not both");
                    none()
                }
            }
        }
        ["grid"] => {
            no_count("the grid's shape", errors);
            let Some(g) = rec.record("grid", "grid", errors) else {
                return none();
            };
            g.check_keys(&schema::keys("grid", None), errors);
            let origin = g.point("origin", errors).unwrap_or([0.0; 3]);
            let spacing = g.triple("spacing", Quantity::Length, errors).unwrap_or_else(|| {
                g.missing("spacing", errors);
                [0.0; 3]
            });
            let shape = g.triple("shape", Quantity::Dimensionless, errors).unwrap_or_else(|| {
                g.missing("shape", errors);
                [1.0; 3]
            });
            if shape.iter().any(|s| *s < 1.0 || s.fract() != 0.0) || shape.iter().product::<f64>() > most {
                errors.add(
                    g.span_of("shape"),
                    format!("a grid's shape is three whole numbers of at least 1, for at most {most:e} neurons"),
                );
                return none();
            }
            let shape = shape.map(|s| s as u32);
            (Places::Grid { origin, spacing, shape }, None)
        }
        ["line"] => {
            let count = counted(most, errors);
            let Some(l) = rec.record("line", "line", errors) else {
                return none();
            };
            l.check_keys(&schema::keys("line", None), errors);
            let from = l.point("from", errors).unwrap_or_else(|| {
                l.missing("from", errors);
                [0.0; 3]
            });
            let to = l.point("to", errors).unwrap_or_else(|| {
                l.missing("to", errors);
                [0.0; 3]
            });
            (Places::Line { from, to, count }, None)
        }
        ["ring"] => {
            let n = counted(FEW, errors);
            let Some(r) = rec.record("ring", "ring", errors) else {
                return none();
            };
            r.check_keys(&schema::keys("ring", None), errors);
            let center = r.point("center", errors).unwrap_or([0.0; 3]);
            let radius = r.quantity("radius", Quantity::Length, None, errors);
            let axis = r.word("axis", Some("z"), &["x", "y", "z"], errors);
            let start = r.quantity("start_angle", Quantity::Angle, Some(0.0), errors);
            // (Listed, as not every machine comes to the same sine.)
            let locations = (0..n)
                .map(|i| {
                    let a = start + std::f64::consts::TAU * f64::from(i) / f64::from(n);
                    let (u, v) = (radius * a.cos(), radius * a.sin());
                    let offset = match axis.as_str() {
                        "x" => [0.0, u, v],
                        "y" => [v, 0.0, u],
                        _ => [u, v, 0.0],
                    };
                    std::array::from_fn(|d| center[d] + offset[d])
                })
                .collect();
            (Places::Listed(locations), None)
        }
        [] => {
            errors.add(
                rec.span,
                "a population needs a placement: positions, random, grid, line or ring",
            );
            none()
        }
        _ => {
            errors.add(
                rec.span,
                format!("a population has one placement, not {}", given.join(" and ")),
            );
            none()
        }
    }
}

/// Whether a quantity is above 0. (One that isn't a number isn't.)
fn positive(x: f64) -> bool {
    x > 0.0
}

fn learning_rule(node: &Node, errors: &mut Errors) -> Option<(String, LearningRule, Span)> {
    let rec = Rec::of(node, "learning rule", errors)?;
    let rule = rec.word("rule", None, schema::RULES, errors);
    rec.check_keys(&schema::keys("learningRule", Some(&rule)), errors);
    let exponential = |errors: &mut Errors| ExponentialStdp {
        inhibition_amplitude: rec.quantity("depression", Quantity::Dimensionless, None, errors),
        inhibition_period_ms: rec.quantity("depression_time", Quantity::Time, None, errors),
        excitation_amplitude: rec.quantity("potentiation", Quantity::Dimensionless, None, errors),
        excitation_period_ms: rec.quantity("potentiation_time", Quantity::Time, None, errors),
    };
    let value = match rule.as_str() {
        "stdp_hard" => LearningRule::HardLimit(exponential(errors)),
        "stdp_soft" => LearningRule::SoftLimit(exponential(errors)),
        "stdp_alpha" => LearningRule::Alpha(AlphaStdp::new(
            rec.quantity("baseline", Quantity::Dimensionless, None, errors),
            rec.quantity("time", Quantity::Time, None, errors),
            rec.quantity("rate", Quantity::Dimensionless, None, errors),
        )),
        "stdp_mu" => {
            let mu = rec.quantity("mu", Quantity::Dimensionless, None, errors);
            if mu.is_nan() || mu < 0.0 {
                errors.add(rec.span, "'mu' must be 0 or more");
            }
            LearningRule::Mu(exponential(errors), mu)
        }
        "stdp_triplet" => {
            let e = exponential(errors);
            let sliding = rec.get("homeostatic_rate").map(|_| {
                (
                    rec.quantity("homeostatic_rate", Quantity::Frequency, None, errors),
                    rec.quantity("homeostatic_window", Quantity::Time, Some(1_000.0), errors),
                )
            });
            let triplet_ms = rec.quantity("triplet_time", Quantity::Time, Some(114.0), errors);
            if !(e.inhibition_period_ms > 0.0 && e.excitation_period_ms > 0.0 && triplet_ms > 0.0)
                || sliding.is_some_and(|(r, w)| !(r > 0.0 && w > 0.0))
            {
                errors.add(
                    rec.span,
                    "the triplet rule's times and 'homeostatic_rate' must be above 0",
                );
            }
            LearningRule::Triplet(TripletStdp {
                pair_potentiation: e.excitation_amplitude,
                triplet_potentiation: rec.quantity("triplet_potentiation", Quantity::Dimensionless, Some(0.0), errors),
                depression: e.inhibition_amplitude,
                potentiation_ms: e.excitation_period_ms,
                depression_ms: e.inhibition_period_ms,
                triplet_ms,
                sliding,
            })
        }
        "istdp" => LearningRule::Inhibitory(InhibitoryStdp {
            learning_rate: rec.quantity("rate", Quantity::Dimensionless, None, errors),
            time_ms: rec.quantity("time", Quantity::Time, None, errors),
            target_rate_hz: rec.quantity("target_rate", Quantity::Frequency, None, errors),
        }),
        _ => return None,
    };
    let name = rec.word("name", None, &[], errors);
    if name == "flat" {
        errors.add(rec.span, "'flat' means no learning; give this rule another name");
    }
    Some((name, value, rec.span))
}

fn modulator(node: &Node, errors: &mut Errors) -> Option<ModulatorDescription> {
    let rec = Rec::of(node, "modulator", errors)?;
    rec.check_keys(&schema::keys("modulator", None), errors);
    let description = ModulatorDescription {
        name: rec.word("name", None, &[], errors),
        clearance_ms: rec.quantity("clearance_time", Quantity::Time, None, errors),
        radius_um: rec.quantity("reach", Quantity::Length, Some(f64::INFINITY), errors),
        speed_m_per_s: rec.quantity("speed", Quantity::Speed, Some(f64::INFINITY), errors),
        latency_ms: rec.quantity("latency", Quantity::Time, Some(1.0), errors),
        falloff_um: rec.optional("falloff", Quantity::Length, errors),
    };
    if description.clearance_ms <= 0.0 {
        errors.add(rec.span, "the clearance time must be positive");
    }
    Some(description)
}

/// Looks up a modulator by the name in `key`.
fn modulator_ref(rec: &Rec<'_>, key: &str, modulators: &HashMap<String, u16>, errors: &mut Errors) -> u16 {
    let name = rec.word(key, None, &[], errors);
    match modulators.get(&name) {
        Some(&i) => i,
        None => {
            errors.add(
                rec.span_of(key),
                format!("modulator '{name}' isn't defined in 'modulators'"),
            );
            0
        }
    }
}

fn receptor(node: &Node, refs: &Refs<'_>, errors: &mut Errors) -> Option<Receptor> {
    let modulators = refs.modulators;
    let rec = Rec::of(node, "receptor", errors)?;
    rec.check_keys(&schema::keys("receptor", None), errors);
    let three_factor = match (rec.get("eligibility_time"), rec.get("learning_rate")) {
        (None, None) => None,
        (Some(_), Some(_)) => Some(ThreeFactor {
            eligibility_ms: rec.quantity("eligibility_time", Quantity::Time, None, errors),
            rate: rec.quantity("learning_rate", Quantity::Dimensionless, None, errors),
        }),
        _ => {
            errors.add(
                rec.span,
                "three-factor learning needs both 'eligibility_time' and 'learning_rate'",
            );
            None
        }
    };
    Some(Receptor {
        modulator: modulator_ref(&rec, "modulator", modulators, errors),
        excitatory_gain: rec.quantity("excitatory_gain", Quantity::Dimensionless, Some(0.0), errors),
        inhibitory_gain: rec.quantity("inhibitory_gain", Quantity::Dimensionless, Some(0.0), errors),
        threshold: rec.quantity("threshold_gain", Quantity::Dimensionless, Some(0.0), errors),
        plasticity: rec.quantity("plasticity_gain", Quantity::Dimensionless, Some(0.0), errors),
        rules: rule_mask(&rec, refs.rules, errors),
        decay: decay_gain(&rec, errors),
        three_factor,
        direct_mv: rec.quantity("direct_potential", Quantity::Potential, Some(0.0), errors),
    })
}

/// A receptor's `decay_gain`: a speed-up of weight decay, so not negative (a slower decay would need a rate that
/// stops at zero, which can't be integrated exactly).
fn decay_gain(rec: &Rec<'_>, errors: &mut Errors) -> f64 {
    let gain = rec.quantity("decay_gain", Quantity::Dimensionless, Some(0.0), errors);
    if gain < 0.0 {
        let span = rec.get("decay_gain").map_or(rec.span, |n| n.span);
        errors.add(span, "'decay_gain' speeds up weight decay: it can't be negative");
        return 0.0;
    }
    gain
}

/// A receptor's `rules`: a learning rule's name or a list of them, as a bit mask over rule indices (0 if none).
fn rule_mask(rec: &Rec<'_>, rules: &HashMap<String, u16>, errors: &mut Errors) -> u64 {
    let Some(node) = rec.get("rules") else {
        return 0;
    };
    let names: Vec<(&str, Span)> = match &node.value {
        Value::Ids(words) => words.iter().map(|w| (w.as_str(), node.span)).collect(),
        Value::List(items) => items
            .iter()
            .flat_map(|item| match &item.value {
                Value::Ids(words) => words.iter().map(|w| (w.as_str(), item.span)).collect(),
                _ => {
                    errors.add(item.span, "'rules' takes names of learning rules");
                    Vec::new()
                }
            })
            .collect(),
        _ => {
            errors.add(
                node.span,
                "'rules' takes a learning rule's name or a list of them: rules=[a, b]",
            );
            return 0;
        }
    };
    if names.is_empty() {
        errors.add(node.span, "'rules' is empty: leave it out to modulate every rule");
    }
    let mut mask = 0u64;
    for (name, span) in names {
        match rules.get(name) {
            None => errors.add(
                span,
                format!("learning rule '{name}' isn't defined in 'learning_rules'"),
            ),
            Some(&i) if i >= 64 => errors.add(
                span,
                format!(
                    "'rules' can name only the first 64 learning rules (in name order); '{name}' is number {}",
                    i + 1
                ),
            ),
            Some(&i) => mask |= 1u64 << i,
        }
    }
    mask
}

/// Defaults for settings a neuron doesn't give.
mod default {
    pub const THRESHOLD_MV: f64 = 10.0;
    pub const BISTABLE_THRESHOLD_MV: f64 = 15.0;
    pub const RESTING_THRESHOLD_MV: f64 = 10.0;
    pub const TONIC_RATE_HZ: f64 = 10.0;
    pub const REFRACTORY_MS: f64 = 20.0;
    pub const BASE_REFRACTORINESS: f64 = 0.08; // 8e-8 Wb
    pub const DECAY_MS: f64 = 250.0;
    pub const RISE_MS: f64 = 2.0;
    pub const NOISE_MV: f64 = 0.1;
    pub const SPIKE_MV: f64 = 1.0;
    pub const CONDUCTION_M_PER_S: f64 = 10.0;
    pub const IP_DECAY_MS: f64 = 600_000.0; // 10 min
}

/// The defaults that differ between `defaults=v1` and `defaults=cortical`.
#[derive(Copy, Clone)]
struct NeuronDefaults {
    refractory_ms: f64,
    base_refractoriness: f64,
    decay_ms: f64,
    rise_ms: f64,
    noise_mv: f64,
}

impl NeuronDefaults {
    /// The original simulator's.
    const V1: Self = Self {
        refractory_ms: default::REFRACTORY_MS,
        base_refractoriness: default::BASE_REFRACTORINESS,
        decay_ms: default::DECAY_MS,
        rise_ms: default::RISE_MS,
        noise_mv: default::NOISE_MV,
    };
    /// Cortical time scales, and nothing implicit: no refractoriness kernel, rise delay or noise.
    const CORTICAL: Self = Self {
        refractory_ms: 2.0,
        base_refractoriness: 0.0,
        decay_ms: 20.0,
        rise_ms: 0.0,
        noise_mv: 0.0,
    };
}

/// A neuron's settings (a type's merged with its own), without its name, position or node.
/// What a neuron's settings can refer to by name.
struct Refs<'a> {
    /// Modulator indices.
    modulators: &'a HashMap<String, u16>,
    /// Learning-rule indices.
    rules: &'a HashMap<String, u16>,
    /// Defaults for settings a neuron leaves out (`defaults=`).
    defaults: NeuronDefaults,
}

fn neuron_settings(rec: &Rec<'_>, refs: &Refs<'_>, errors: &mut Errors) -> Option<NeuronDescription> {
    let modulators = refs.modulators;
    let q = |key, quantity, default, errors: &mut Errors| rec.quantity(key, quantity, Some(default), errors);
    let dynamics = rec.word("dynamics", Some("monostable_integrator"), schema::DYNAMICS, errors);
    let inhibitory = rec.boolean("inhibitory", false, errors);

    let mut threshold_mv = q("threshold", Quantity::Potential, default::THRESHOLD_MV, errors);
    let resonance = |errors: &mut Errors| -> Option<(Resonance, Rec<'_>)> {
        let Some(res) = rec.record("resonance", "resonance", errors) else {
            rec.missing("resonance", errors);
            return None;
        };
        res.check_keys(&schema::keys("resonance", None), errors);
        let r = Resonance {
            frequency_hz: res.quantity("frequency", Quantity::Frequency, None, errors),
            damping_ms: res.quantity("damping_time", Quantity::Time, None, errors),
        };
        if r.frequency_hz <= 0.0 {
            errors.add(res.span, "the resonant frequency must be positive");
        }
        Some((r, res))
    };
    let kind = match dynamics.as_str() {
        "bistable_integrator" => {
            threshold_mv = q(
                "tonic_on_threshold",
                Quantity::Potential,
                default::BISTABLE_THRESHOLD_MV,
                errors,
            );
            NeuronKind::BistableIntegrator {
                resting_threshold_mv: q(
                    "tonic_off_threshold",
                    Quantity::Potential,
                    default::RESTING_THRESHOLD_MV,
                    errors,
                ),
                tonic_rate_hz: q("tonic_rate", Quantity::Frequency, default::TONIC_RATE_HZ, errors),
            }
        }
        "monostable_resonator" => NeuronKind::MonostableResonator(resonance(errors)?.0),
        "bistable_resonator" => {
            let (r, res) = resonance(errors)?;
            let cycle_mv = res.quantity("limit_cycle", Quantity::Potential, None, errors);
            let separatrix_mv = res.quantity("separatrix", Quantity::Potential, None, errors);
            if separatrix_mv >= cycle_mv {
                errors.add(res.span, "the separatrix must be smaller than the limit cycle");
            }
            NeuronKind::BistableResonator {
                resonance: r,
                cycle_mv,
                separatrix_mv,
            }
        }
        _ => NeuronKind::MonostableIntegrator,
    };

    let homeostasis = rec.record("homeostasis", "homeostasis", errors).map(|h| {
        h.check_keys(&schema::keys("homeostasis", None), errors);
        Homeostasis {
            target_hz: h.quantity("target_rate", Quantity::Frequency, None, errors),
            strength: h.quantity("strength", Quantity::Dimensionless, None, errors),
            window_ms: h.quantity("window", Quantity::Time, Some(1_000.0), errors),
            min_mv: h.quantity("min_shift", Quantity::Potential, Some(f64::NEG_INFINITY), errors),
            max_mv: h.quantity("max_shift", Quantity::Potential, Some(f64::INFINITY), errors),
        }
    });
    let intrinsic = rec.record("intrinsic_plasticity", "intrinsic plasticity", errors);
    if let Some(ip) = &intrinsic {
        ip.check_keys(&schema::keys("intrinsicPlasticity", None), errors);
    }
    let ip = |key, quantity, default, errors: &mut Errors| {
        intrinsic
            .as_ref()
            .map_or(default, |r| r.quantity(key, quantity, Some(default), errors))
    };
    let adaptation = rec.record("adaptation", "adaptation", errors).and_then(|a| {
        a.check_keys(&schema::keys("adaptation", None), errors);
        let amount_mv = a.quantity("amount", Quantity::Potential, None, errors);
        let tau_ms = a.quantity("time", Quantity::Time, None, errors);
        if tau_ms.is_nan() || tau_ms <= 0.0 {
            errors.add(a.span, "'adaptation' needs a 'time' above 0");
            return None;
        }
        if !matches!(
            kind,
            NeuronKind::MonostableIntegrator | NeuronKind::BistableIntegrator { .. }
        ) {
            errors.add(
                a.span,
                "'adaptation' is for integrators: a resonator has no slow currents",
            );
            return None;
        }
        Some(Adaptation { amount_mv, tau_ms })
    });
    let threshold_adaptation = rec
        .record("threshold_adaptation", "threshold adaptation", errors)
        .and_then(|a| {
            a.check_keys(&schema::keys("thresholdAdaptation", None), errors);
            let amount_mv = a.quantity("amount", Quantity::Potential, None, errors);
            let tau_ms = a.quantity("time", Quantity::Time, None, errors);
            if tau_ms.is_nan() || tau_ms <= 0.0 {
                errors.add(a.span, "'threshold_adaptation' needs a 'time' above 0");
                return None;
            }
            Some(Adaptation { amount_mv, tau_ms })
        });
    let ceiling_mv = intrinsic.as_ref().and_then(|r| {
        r.get("ceiling")?;
        let c = r.quantity("ceiling", Quantity::Potential, None, errors);
        if c.is_nan() || c <= 0.0 {
            errors.add(r.span, "'ceiling' must be above 0");
            return None;
        }
        Some(c)
    });

    let opt_mv = |key: &str, errors: &mut Errors| {
        rec.get(key)?;
        Some(rec.quantity(key, Quantity::Potential, None, errors))
    };
    let floor_mv = q("resting_potential", Quantity::Potential, 0.0, errors);
    let leak_mv = opt_mv("leak_reversal", errors);
    let reset_mv = opt_mv("reset_potential", errors);
    if let Some(reset) = reset_mv
        && reset < floor_mv
    {
        errors.add(
            rec.span,
            "'reset_potential' can't be below 'resting_potential' (the floor)",
        );
    }
    let leak = leak_mv.unwrap_or(0.0);
    let excitatory_reversal_mv = opt_mv("excitatory_reversal", errors);
    if excitatory_reversal_mv.is_some_and(|e| e <= leak) {
        errors.add(rec.span, "'excitatory_reversal' must be above the leak reversal");
    }
    let inhibitory_reversal_mv = opt_mv("inhibitory_reversal", errors);
    if inhibitory_reversal_mv.is_some_and(|e| e >= leak) {
        errors.add(rec.span, "'inhibitory_reversal' must be below the leak reversal");
    }
    let params = NeuronParams {
        kind,
        threshold_mv,
        refractory_ms: q("refractory_period", Quantity::Time, refs.defaults.refractory_ms, errors),
        base_refractoriness: q(
            "relative_refractoriness",
            Quantity::Flux,
            refs.defaults.base_refractoriness,
            errors,
        ),
        min_potential_mv: floor_mv,
        decay_ms: q("decay_time", Quantity::Time, refs.defaults.decay_ms, errors),
        rise_ms: q("rise_time", Quantity::Time, refs.defaults.rise_ms, errors),
        noise_mv: q("membrane_noise", Quantity::Potential, refs.defaults.noise_mv, errors),
        spike_mv: q("spike_potential", Quantity::Potential, default::SPIKE_MV, errors),
        intrinsic: IntrinsicParams {
            base_mv: ip("step", Quantity::Potential, 0.0, errors),
            learning_mv: ip("amplitude", Quantity::Potential, 0.0, errors),
            decay_ms: ip("decay_time", Quantity::Time, default::IP_DECAY_MS, errors),
            homeostasis,
            ceiling_mv,
        },
        adaptation,
        threshold_adaptation,
        leak_mv,
        reset_mv,
        excitatory_reversal_mv,
        inhibitory_reversal_mv,
    };

    let receptors = match rec.get("receptors").map(|n| (&n.value, n.span)) {
        None => Vec::new(),
        Some((Value::List(items), span)) => {
            let receptors: Vec<Receptor> = items.iter().filter_map(|n| receptor(n, refs, errors)).collect();
            let targeted = receptors.iter().filter(|r| r.rules != 0).count();
            if targeted > MAX_TARGETED_RECEPTORS {
                errors.add(
                    span,
                    format!("at most {MAX_TARGETED_RECEPTORS} receptors of a neuron can name 'rules' (got {targeted})"),
                );
            }
            receptors
        }
        Some((_, span)) => {
            errors.add(span, "'receptors' must be a list: receptors=[(modulator=…, …)]");
            Vec::new()
        }
    };
    let release = rec.record("releases", "release", errors).map(|r| {
        r.check_keys(&schema::keys("modulatorRelease", None), errors);
        (
            modulator_ref(&r, "modulator", modulators, errors),
            r.quantity("amount", Quantity::Dimensionless, Some(1.0), errors),
        )
    });

    Some(NeuronDescription {
        id: String::new(),
        node: None,
        inhibitory,
        params,
        conduction_m_per_s: q("conduction_speed", Quantity::Speed, default::CONDUCTION_M_PER_S, errors),
        location_um: [0.0; 3],
        receptors,
        release,
        span: rec.span,
    })
}

/// A synapse's settings (a type's merged with a connection's).
fn synapse_spec(
    rec: &Rec<'_>,
    learning: &BTreeMap<String, LearningRule>,
    stickiness: &BTreeMap<String, Stickiness>,
    errors: &mut Errors,
) -> Option<SynapseSpec> {
    let Some(weight) = rec.weight("weight", errors) else {
        if rec.get("weight").is_none() {
            errors.add(
                rec.span,
                "this connection needs a 'weight' (here or in its synapse type)",
            );
        }
        return None;
    };
    let learning_name = rec.word("learning", Some("flat"), &[], errors);
    if !learning.contains_key(&learning_name) {
        errors.add(
            rec.span_of("learning"),
            format!("learning rule '{learning_name}' isn't defined in 'learning_rules'"),
        );
    }
    let stickiness_name = rec.word("stickiness", Some("none"), &[], errors);
    if !stickiness.contains_key(&stickiness_name) {
        errors.add(
            rec.span_of("stickiness"),
            format!("stickiness function '{stickiness_name}' isn't defined in 'stickiness'"),
        );
    }
    let decay = match rec.record("decay", "weight decay", errors) {
        None => WeightDecay::None,
        Some(d) => {
            d.check_keys(&schema::keys("decay", None), errors);
            WeightDecay::Exponential {
                tau_ms: d.quantity("time", Quantity::Time, None, errors),
            }
        }
    };
    let limit = match rec.record("limits", "weight limits", errors) {
        None => WeightLimit::Unbounded,
        Some(l) => {
            l.check_keys(&schema::keys("limits", None), errors);
            let lower = l.quantity("min", Quantity::Dimensionless, None, errors);
            let upper = l.quantity("max", Quantity::Dimensionless, None, errors);
            if lower > upper {
                errors.add(
                    l.span,
                    format!("the lower bound {lower} is above the upper bound {upper}"),
                );
            }
            if lower < 0.0 {
                errors.add(
                    l.span,
                    "a weight is a magnitude (the synapse's sign makes it excitatory or inhibitory), so 'min' can't be \
                     below 0",
                );
            }
            WeightLimit::Bounded { lower, upper }
        }
    };
    let release = rec.record("release", "release", errors).map(|r| {
        r.check_keys(&schema::keys("release", None), errors);
        let d = DEFAULT_RELEASE;
        let n = |key, default, errors: &mut Errors| r.quantity(key, Quantity::Dimensionless, Some(default), errors);
        let t = |key, default, errors: &mut Errors| r.quantity(key, Quantity::Time, Some(default), errors);
        Release {
            facilitation_base: n("facilitation_base", d.facilitation_base, errors),
            facilitation_magnitude: n("facilitation_step", d.facilitation_magnitude, errors),
            facilitation_tau_ms: t("facilitation_time", d.facilitation_tau_ms, errors),
            depletion_base: n("depletion_base", d.depletion_base, errors),
            depletion_magnitude: n("depletion_step", d.depletion_magnitude, errors),
            depletion_tau_ms: t("depletion_time", d.depletion_tau_ms, errors),
        }
    });
    let current = rec.record("current", "synaptic current", errors).and_then(|c| {
        c.check_keys(&schema::keys("synapticCurrent", None), errors);
        let tau_ms = c.quantity("time", Quantity::Time, None, errors);
        if tau_ms.is_nan() || tau_ms <= 0.0 {
            errors.add(c.span, "a synaptic 'current' needs a 'time' above 0");
            return None;
        }
        let gate = if c.get("magnesium").is_some() {
            if c.get("half_activation").is_some() || c.get("slope").is_some() {
                errors.add(c.span, "give 'magnesium' or 'half_activation' and 'slope', not both");
                return None;
            }
            let mg = c.quantity("magnesium", Quantity::Dimensionless, None, errors);
            if !positive(mg) {
                errors.add(c.span, "'magnesium' must be above 0 (mM)");
                return None;
            }
            Some(VoltageGate::magnesium_block(mg))
        } else {
            c.get("half_activation").is_some().then(|| VoltageGate {
                half_mv: c.quantity("half_activation", Quantity::Potential, None, errors),
                slope_mv: c.quantity("slope", Quantity::Potential, Some(2.0), errors),
            })
        };
        if gate.is_some_and(|g| g.slope_mv.is_nan() || g.slope_mv <= 0.0) {
            errors.add(c.span, "the voltage gate's 'slope' must be above 0 mV");
            return None;
        }
        let ratio = c
            .get("ratio")
            .is_some()
            .then(|| c.quantity("ratio", Quantity::Dimensionless, None, errors));
        if ratio.is_some_and(|r| !positive(r)) {
            errors.add(c.span, "a synaptic current's 'ratio' must be above 0");
            return None;
        }
        Some(SynapticCurrent { tau_ms, gate, ratio })
    });
    let short_term = rec.record("short_term", "short-term plasticity", errors).and_then(|s| {
        s.check_keys(&schema::keys("shortTerm", None), errors);
        let use_base = s.quantity("use", Quantity::Dimensionless, None, errors);
        let facilitation_tau_ms = s.quantity("facilitation_time", Quantity::Time, None, errors);
        let recovery_tau_ms = s.quantity("recovery_time", Quantity::Time, None, errors);
        if !(use_base > 0.0 && use_base <= 1.0) {
            errors.add(s.span, "short-term plasticity's 'use' must be above 0 and at most 1");
            return None;
        }
        if !(facilitation_tau_ms > 0.0 && recovery_tau_ms > 0.0) {
            errors.add(s.span, "short-term plasticity's times must be above 0");
            return None;
        }
        Some(ShortTerm {
            use_base,
            facilitation_tau_ms,
            recovery_tau_ms,
        })
    });
    if release.is_some() && short_term.is_some() {
        errors.add(
            rec.span,
            "a synapse has either stochastic 'release' or deterministic 'short_term' plasticity, not both",
        );
    }
    let sign = rec
        .optional_word("sign", &["excitatory", "inhibitory"], errors)
        .map(|s| {
            if s == "inhibitory" {
                Sign::Inhibitory
            } else {
                Sign::Excitatory
            }
        });
    let normalization = rec.record("normalization", "normalization", errors).map(|n| {
        n.check_keys(&schema::keys("normalization", None), errors);
        let multiplicative =
            n.word("mode", Some("subtractive"), &["subtractive", "multiplicative"], errors) == "multiplicative";
        let target = n
            .get("target")
            .map(|_| n.quantity("target", Quantity::Dimensionless, None, errors));
        let time_ms = n.get("time").map(|_| n.quantity("time", Quantity::Time, None, errors));
        if time_ms.is_some_and(|t| !positive(t)) {
            errors.add(n.span, "normalization's 'time' must be above 0");
        }
        Normalization {
            multiplicative,
            target,
            time_ms,
        }
    });
    let scaling = rec.record("scaling", "scaling", errors).map(|s| {
        s.check_keys(&schema::keys("scaling", None), errors);
        let scaling = spikes_model::Scaling {
            target_hz: s.quantity("target_rate", Quantity::Frequency, None, errors),
            time_ms: s.quantity("time", Quantity::Time, None, errors),
        };
        for (key, x) in [("target_rate", scaling.target_hz), ("time", scaling.time_ms)] {
            if s.get(key).is_some() && !positive(x) {
                errors.add(s.span, format!("scaling's '{key}' must be above 0"));
            }
        }
        scaling
    });
    Some(SynapseSpec {
        weight,
        equilibrium: rec.weight("equilibrium", errors),
        sign,
        delay_ms: rec.quantity("delay", Quantity::Time, Some(SynapseSpec::DEFAULT_DELAY_MS), errors),
        learning: learning_name,
        stickiness: stickiness_name,
        decay,
        limit,
        release,
        weight_noise: rec.quantity("weight_noise", Quantity::Dimensionless, Some(0.0), errors),
        normalize: rec.boolean("normalize", false, errors) || normalization.is_some(),
        normalization: normalization.unwrap_or_default(),
        scaling,
        current,
        short_term,
    })
}
