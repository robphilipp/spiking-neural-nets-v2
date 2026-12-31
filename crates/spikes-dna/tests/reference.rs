//! Writes the reference pages of `docs/network-language/` (`reference-*.md`) from the language schema, so they list
//! every key the parser accepts, with the editor's summary, units and default, and each record's explanation
//! (`record_details`). A change shows up in `git diff`, as with `schema.json`. The other pages there are written by
//! hand.

use std::fmt::Write as _;
use std::path::Path;

use spikes_dna::record_details::{MATH_SUMMARIES, RECORD_DETAILS};
use spikes_dna::schema::{Key, RECORDS, RecordSchema, Value};

/// The reference pages: file, title, what's on it, and its records (each record on exactly one page).
const PAGES: &[(&str, &str, &str, &[&str])] = &[
    (
        "reference-network.md",
        "Reference: the network and placement",
        "The file's top-level record, and what places neurons: single neurons, populations and their placements, sets, \
         neuron types and machines.",
        &[
            "network",
            "node",
            "neuronType",
            "neuron",
            "population",
            "shape",
            "tube",
            "body",
            "namedPosition",
            "randomPlacement",
            "box",
            "ball",
            "grid",
            "line",
            "ring",
            "set",
        ],
    ),
    (
        "reference-neuron-settings.md",
        "Reference: neuron settings",
        "Every setting of a neuron, and the records within them: intrinsic plasticity, resonance, homeostasis, \
         adaptation, threshold adaptation, receptors and releases, the modulators they refer to, muscles, and
         what neurons feel of a body, and the random input they always get.",
        &[
            "neuronSettings",
            "intrinsicPlasticity",
            "resonance",
            "homeostasis",
            "adaptation",
            "thresholdAdaptation",
            "receptor",
            "modulatorRelease",
            "modulator",
            "muscle",
            "touch",
            "stretch",
            "background",
        ],
    ),
    (
        "reference-synapses.md",
        "Reference: synapses, connections and learning",
        "Every setting of a synapse and the records within them, connections, learning rules and stickiness functions.",
        &[
            "synapseSettings",
            "synapseType",
            "decay",
            "limits",
            "release",
            "synapticCurrent",
            "shortTerm",
            "normalization",
            "scaling",
            "connection",
            "learningRule",
            "stickiness",
        ],
    ),
];

/// The page a record is on.
fn page_of(record: &str) -> &'static str {
    PAGES
        .iter()
        .find(|(_, _, _, records)| records.contains(&record))
        .map_or_else(|| panic!("{record} is on no reference page"), |(file, ..)| file)
}

/// The heading id rehype-slug (and GitHub) gives `## Record: <name>` (a link to another page gets its file in
/// [`page`]).
fn anchor(record: &str) -> String {
    format!("#record-{}", record.to_lowercase())
}

fn link(record: &str) -> String {
    format!("[{record}]({})", anchor(record))
}

/// Table-cell text: no line breaks, no column separators, and no `$` (which would start math).
fn cell(text: &str) -> String {
    text.replace('\n', " ").replace('|', "\\|").replace('$', "\\$")
}

fn value(v: &Value) -> String {
    match v {
        Value::Quantity { quantity, unit } => format!("{quantity} ({unit})"),
        Value::Number => "number".into(),
        Value::Choice { values } => values.iter().map(|v| format!("`{v}`")).collect::<Vec<_>>().join(", "),
        Value::Name => "name".into(),
        Value::Reference { to } => format!("name of a {}", reference(to)),
        Value::References { to } => format!("name of a {0}, or a list of them", reference(to)),
        Value::Ids => "neurons".into(),
        Value::Bool => "`true` or `false`".into(),
        Value::Weight => "number, `uniform(…)` or `normal(…)`".into(),
        Value::Point => "point".into(),
        Value::Points => "list of points".into(),
        Value::Lengths => "length (µm), a list of them, or a formula".into(),
        Value::Formula => "formula (µm), or a length".into(),
        Value::Record { record } => format!("record: {}", link(record)),
        Value::List { record } => format!("list of {}", link(record)),
    }
}

fn reference(to: &str) -> &str {
    match to {
        "learning" => "learning rule",
        "stickiness" => "stickiness function",
        "modulator" => "modulator",
        "neuronType" => "neuron type",
        "synapseType" => "synapse type",
        "node" => "node",
        other => other,
    }
}

fn default(k: &Key) -> String {
    if k.required {
        "*required*".into()
    } else if let Some(d) = k.default {
        format!("`{}`", cell(d))
    } else {
        "–".into()
    }
}

/// Where a record is written: the keys whose value is it, or a list of it.
fn used_in(name: &str) -> Vec<String> {
    let mut uses = Vec::new();
    for r in RECORDS {
        for k in r.keys {
            match k.value {
                Value::Record { record } if record == name => uses.push(format!("`{}=(…)` in {}", k.key, link(r.name))),
                Value::List { record } if record == name => uses.push(format!("`{}=[…]` in {}", k.key, link(r.name))),
                // A population's `positions` are points, or named points.
                Value::Points if name == "namedPosition" => {
                    uses.push(format!("an item of `{}=[…]` in {}", k.key, link(r.name)))
                }
                _ => {}
            }
        }
    }
    uses
}

/// The records that take every key of this one (a population takes every neuron setting).
fn extended_by(name: &str) -> Vec<String> {
    RECORDS
        .iter()
        .filter(|r| r.extends.is_some_and(|(base, _)| base == name))
        .map(|r| link(r.name))
        .collect()
}

/// What the record is for, with its equations (see `record_details`).
fn details(record: &str) -> &'static str {
    RECORD_DETAILS
        .iter()
        .find(|(r, _)| *r == record)
        .map_or("", |(_, d)| d.trim())
}

/// A key's one-line summary for the table: the typeset version if it has a formula, else the schema's, as plain text.
fn summary(record: &str, k: &Key) -> String {
    MATH_SUMMARIES
        .iter()
        .find(|(r, key, _)| *r == record && *key == k.key)
        .map_or_else(|| cell(k.doc), |(_, _, m)| m.replace('\n', " ").replace('|', "\\|"))
}

/// A summary that looks like it holds a formula (an exponential, or a gain written `(1 + …)`).
fn has_formula(doc: &str) -> bool {
    doc.contains("e^") || doc.contains("(1 +") || doc.contains('×')
}

fn record(out: &mut String, r: &RecordSchema) {
    writeln!(out, "## Record: {}\n", r.name).unwrap();
    let mut about = Vec::new();
    let uses = used_in(r.name);
    if !uses.is_empty() {
        about.push(format!("Written as {}.", uses.join("; ")));
    }
    if r.name == "network" {
        about.push("The whole file is this record.".into());
    }
    let takers = extended_by(r.name);
    if !takers.is_empty() {
        about.push(format!("Every {} takes these keys.", takers.join(", ")));
    }
    if let Some((base, _)) = r.extends {
        about.push(format!("Also takes every key of {}.", link(base)));
    }
    if let Some(kind) = r.kind_key {
        about.push(format!("Which keys apply depends on `{kind}`."));
    }
    if !about.is_empty() {
        writeln!(out, "*{}*\n", about.join(" ")).unwrap();
    }
    writeln!(out, "{}", details(r.name)).unwrap();
    writeln!(out, "\n| Key | Value | Default | Meaning |\n| --- | --- | --- | --- |").unwrap();
    for k in r.keys.iter().filter(|k| !k.hidden) {
        let only = if k.only.is_empty() {
            String::new()
        } else {
            let kinds = k.only.iter().map(|o| format!("`{o}`")).collect::<Vec<_>>().join(", ");
            format!(" *Only for {kinds}.*")
        };
        writeln!(
            out,
            "| `{}` | {} | {} | {}{only} |",
            k.key,
            value(&k.value),
            default(k),
            summary(r.name, k)
        )
        .unwrap();
    }
    out.push('\n');
}

/// A reference page: its title, a line back to the other pages, its records, and links to records on other pages
/// pointed at those pages.
fn page(file: &str, title: &str, about: &str, records: &[&str]) -> String {
    let others = PAGES
        .iter()
        .filter(|(f, ..)| *f != file)
        .map(|(f, t, ..)| format!("[{}]({f})", t.trim_start_matches("Reference: ")))
        .collect::<Vec<_>>()
        .join(" · ");
    let mut out = format!(
        "<!-- Generated from the schema by `cargo test -p spikes-dna` (crates/spikes-dna/tests/reference.rs): edit \
         crates/spikes-dna/src/schema.rs or record_details.rs, not this file. -->\n\n# {title}\n\n*Part of [the network \
         language](README.md). The other reference pages: {others}.*\n\n{about} A key marked *required* must be \
         given; one with no default is off when absent.\n\n"
    );
    for name in records {
        record(&mut out, RECORDS.iter().find(|r| r.name == *name).unwrap());
    }
    for r in RECORDS {
        let target = page_of(r.name);
        if target != file {
            let here = format!("]({})", anchor(r.name));
            out = out.replace(&here, &format!("]({target}{})", anchor(r.name)));
        }
    }
    out.trim_end().to_string() + "\n"
}

#[test]
fn write_the_language_reference() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/network-language");
    for (file, title, about, records) in PAGES {
        let path = dir.join(file);
        let text = page(file, title, about, records);
        if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
            std::fs::write(&path, text).unwrap();
        }
    }
}

#[test]
fn every_record_is_on_one_reference_page() {
    for r in RECORDS {
        let on = PAGES
            .iter()
            .filter(|(_, _, _, records)| records.contains(&r.name))
            .count();
        assert_eq!(on, 1, "{} is on {on} reference pages", r.name);
    }
}

#[test]
fn every_record_is_reachable_from_the_network() {
    for r in RECORDS.iter().filter(|r| r.name != "network") {
        assert!(
            !used_in(r.name).is_empty() || !extended_by(r.name).is_empty(),
            "the reference doesn't say where {} is written",
            r.name
        );
    }
}

#[test]
fn every_record_is_explained() {
    for r in RECORDS {
        assert!(!details(r.name).is_empty(), "record_details has nothing for {}", r.name);
    }
    for (name, _) in RECORD_DETAILS {
        assert!(
            RECORDS.iter().any(|r| r.name == *name),
            "record_details names a record that doesn't exist: {name}"
        );
    }
}

#[test]
fn every_formula_in_a_summary_is_typeset() {
    for r in RECORDS {
        for k in r.keys.iter().filter(|k| has_formula(k.doc)) {
            assert!(
                MATH_SUMMARIES
                    .iter()
                    .any(|(rec, key, _)| *rec == r.name && *key == k.key),
                "{}.{}'s summary has a formula; give MATH_SUMMARIES a typeset version",
                r.name,
                k.key
            );
        }
    }
    for (rec, key, _) in MATH_SUMMARIES {
        assert!(
            RECORDS
                .iter()
                .any(|r| r.name == *rec && r.keys.iter().any(|k| k.key == *key)),
            "MATH_SUMMARIES names a key that doesn't exist: {rec}.{key}"
        );
    }
}
