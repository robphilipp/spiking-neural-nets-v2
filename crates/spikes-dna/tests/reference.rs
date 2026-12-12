//! Writes the reference part of `docs/network-language.md` (between its `GENERATED REFERENCE` markers) from the
//! language schema, so the page lists every key the parser accepts, with the editor's summary, units and default. A
//! change shows up in `git diff`, as with `schema.json`.

use std::fmt::Write as _;
use std::path::Path;

use spikes_dna::schema::{Key, RECORDS, RecordSchema, Value};

const BEGIN: &str = "<!-- BEGIN GENERATED REFERENCE -->";
const END: &str = "<!-- END GENERATED REFERENCE -->";

/// The heading id rehype-slug (and GitHub) gives `### Record: <name>`.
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
        Value::Ids => "neurons".into(),
        Value::Bool => "`true` or `false`".into(),
        Value::Weight => "number, `uniform(…)` or `normal(…)`".into(),
        Value::Point => "point".into(),
        Value::Points => "list of points".into(),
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

fn record(out: &mut String, r: &RecordSchema) {
    writeln!(out, "### Record: {}\n", r.name).unwrap();
    let mut about = vec![cell(r.doc)];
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
    writeln!(out, "{}", about.join(" ")).unwrap();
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
            cell(k.doc)
        )
        .unwrap();
    }
    out.push('\n');
}

fn reference_markdown() -> String {
    let mut out = String::from("\n");
    for r in RECORDS {
        record(&mut out, r);
    }
    out
}

#[test]
fn write_the_language_reference() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/network-language.md");
    let page = std::fs::read_to_string(&path).unwrap();
    let (start, end) = (
        page.find(BEGIN).expect("begin marker"),
        page.find(END).expect("end marker"),
    );
    let updated = format!("{}{BEGIN}\n{}{}", &page[..start], reference_markdown(), &page[end..]);
    if updated != page {
        std::fs::write(&path, updated).unwrap();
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
