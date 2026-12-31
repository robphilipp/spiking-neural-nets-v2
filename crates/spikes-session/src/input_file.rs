//! Input files (app plan 05): a project's stimulus protocols, `*.inputs.toml`, read and resolved against a built
//! network into the sources and trials a run takes ([`Session::set_inputs`](crate::Session::set_inputs)).
//!
//! This is the engine's own reader of the format the UI edits (`apps/spikes-ui/src/inputFile.ts` and
//! `channelLayout.ts`). It does the same: the file's sources with their targets resolved by name, prefix or set, their
//! channels mapped onto neurons by layout, and trials expanded with the run's seed (the same counter-based draws as the
//! UI's). `tests/input_file.rs` checks the two give the same sources on the sample projects.
//!
//! Realtime sources (microphone, camera, sensor) stream from devices while a run goes, which a command line has none
//! of: they are read and checked a little, and left out of the resolved sources (listed in
//! [`Resolved::skipped`]).

use std::collections::{BTreeMap, HashSet};
use std::path::Path;

use regex::Regex;
use spikes_api::protocol::{self as api, Encoding, Input};
use spikes_dna::NeuronRuns;
use spikes_signal::{DataFile, DataSet, Formula, noise};

use crate::NetworkInfo;

/// An input file that can't be read, or doesn't fit the network. The message says what and where.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputFileError(pub String);

impl std::fmt::Display for InputFileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for InputFileError {}

type Result<T> = std::result::Result<T, InputFileError>;

fn fail<T>(message: impl Into<String>) -> Result<T> {
    Err(InputFileError(message.into()))
}

/// The most data a run takes, bytes (the same as the UI's).
pub const MAX_DATA_BYTES: usize = 40 * 1024 * 1024;

/// Which neurons a source drives: by name (prefix or regular expression), or a set of the network.
#[derive(Clone, Debug, PartialEq)]
pub enum Targets {
    Prefix(String),
    Regex(String),
    Set(String),
}

/// A value drawn per trial (times in ms).
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Random {
    Uniform(f64, f64),
    Normal(f64, f64),
}

impl Random {
    fn mean(self) -> f64 {
        match self {
            Self::Uniform(a, b) => (a + b) / 2.0,
            Self::Normal(mean, _) => mean,
        }
    }
}

/// The settings that can be random per trial.
#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Field {
    Start,
    Duration,
    Mv,
    Hz,
    Period,
}

impl Field {
    const ALL: [Self; 5] = [Self::Start, Self::Duration, Self::Mv, Self::Hz, Self::Period];

    fn name(self) -> &'static str {
        match self {
            Self::Start => "start",
            Self::Duration => "duration",
            Self::Mv => "mv",
            Self::Hz => "hz",
            Self::Period => "period",
        }
    }

    fn is_time(self) -> bool {
        matches!(self, Self::Start | Self::Duration | Self::Period)
    }

    /// The slot of its draws (the UI's `FIELD_INDEX`).
    fn slot(self) -> u32 {
        self as u32
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Grid {
    pub cols: usize,
    pub rows: usize,
}

impl Grid {
    fn cells(self) -> usize {
        self.cols * self.rows
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Plane {
    Xy,
    Xz,
    Yz,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Axis {
    X,
    Y,
    Z,
}

/// Which target neurons a source's channels drive.
#[derive(Clone, Debug, PartialEq)]
pub enum Layout {
    Grid {
        plane: Plane,
        grid: Option<Grid>,
    },
    Axis(Axis),
    Name {
        pattern: Option<String>,
        base: i64,
        grid: Option<Grid>,
    },
}

/// What a source does.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Pulse {
        at: Vec<f64>,
        mv: f64,
    },
    Poisson {
        hz: f64,
        mv: f64,
        /// Drawn by the neurons themselves (see [`crate::InputSpec::Background`]).
        in_neurons: bool,
    },
    Periodic {
        period: f64,
        mv: f64,
    },
    Signal {
        formula: String,
        sample: f64,
        encoding: Encoding,
        channels: Option<usize>,
        layout: Option<Layout>,
    },
    File {
        data: String,
        gain: f64,
        sample: f64,
        encoding: Encoding,
        channels: Option<usize>,
        layout: Option<Layout>,
    },
    /// A microphone, camera or sensor: streams from a device while a run goes. Not run here.
    Realtime(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Source {
    pub name: String,
    pub targets: Targets,
    /// ms from the run's start (a trial source: from its trial's start).
    pub start: f64,
    /// ms; `None`: for ever (a trial source: to its trial's end).
    pub duration: Option<f64>,
    pub enabled: bool,
    /// On in each trial.
    pub trial: bool,
    /// Settings drawn per trial (their plain fields hold the mean).
    pub random: BTreeMap<Field, Random>,
    pub kind: Kind,
}

/// A data file of the project, by the name formulas and `file` sources use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DataRef {
    pub name: String,
    pub file: String,
}

#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Order {
    Shuffled,
    Blocked,
    Alternating,
}

/// What the gap between trials is.
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Gap {
    Fixed(f64),
    Random(Random),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Trials {
    /// Per condition.
    pub count: usize,
    /// Each trial, ms.
    pub length: f64,
    pub gap: Gap,
    /// The first trial, ms from the run's start.
    pub start: f64,
    pub order: Order,
    /// (name, the trial sources on in it).
    pub conditions: Vec<(String, Vec<String>)>,
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct InputFile {
    pub description: String,
    pub data: Vec<DataRef>,
    pub sources: Vec<Source>,
    pub trials: Option<Trials>,
}

// ----- reading -----

type Table = toml::map::Map<String, toml::Value>;

fn show(v: Option<&toml::Value>) -> String {
    match v {
        None => "undefined".into(),
        Some(toml::Value::String(s)) => format!("{s:?}"),
        Some(v) => v.to_string(),
    }
}

fn as_number(v: &toml::Value) -> Option<f64> {
    match v {
        toml::Value::Integer(i) => Some(*i as f64),
        toml::Value::Float(f) => Some(*f),
        _ => None,
    }
}

fn text(v: Option<&toml::Value>) -> Option<&str> {
    v.and_then(toml::Value::as_str)
}

fn num(v: Option<&toml::Value>, what: &str, ok: impl Fn(f64) -> bool) -> Result<f64> {
    match v.and_then(as_number) {
        Some(n) if n.is_finite() && ok(n) => Ok(n),
        _ => fail(format!("{what} isn't valid ({})", show(v))),
    }
}

fn any_number(v: Option<&toml::Value>, what: &str) -> Result<f64> {
    num(v, what, |_| true)
}

fn whole(n: f64) -> bool {
    n.fract() == 0.0
}

/// "500 ms", "1.5 s", "2 min" or a number (ms) → ms.
pub fn parse_time(value: Option<&toml::Value>, what: &str) -> Result<f64> {
    if let Some(n) = value.and_then(as_number)
        && n.is_finite()
        && n >= 0.0
    {
        return Ok(n);
    }
    if let Some(s) = text(value) {
        let re = Regex::new(r"^\s*(\d+(?:\.\d*)?|\.\d+)\s*(ns|µs|us|ms|s|min|h)?\s*$").expect("a valid pattern");
        if let Some(m) = re.captures(s) {
            let factor = match m.get(2).map_or("ms", |u| u.as_str()) {
                "ns" => 1e-6,
                "µs" | "us" => 1e-3,
                "s" => 1e3,
                "min" => 6e4,
                "h" => 3.6e6,
                _ => 1.0,
            };
            return Ok(m[1].parse::<f64>().map_err(|e| InputFileError(e.to_string()))? * factor);
        }
    }
    fail(format!(
        "{what} must be a time like \"500 ms\" or \"1 s\" (got {})",
        show(value)
    ))
}

fn parse_time_str(x: &str, what: &str) -> Result<f64> {
    parse_time(Some(&toml::Value::String(x.to_string())), what)
}

/// "uniform(1 s, 2 s)" or "normal(10, 2)" (times or plain numbers): a random value; otherwise `None`.
fn parse_random(value: Option<&toml::Value>, time: bool, what: &str) -> Result<Option<Random>> {
    let Some(s) = text(value) else { return Ok(None) };
    let re = Regex::new(r"^\s*(uniform|normal)\(\s*([^,]+?)\s*,\s*([^)]+?)\s*\)\s*$").expect("a valid pattern");
    let Some(m) = re.captures(s) else { return Ok(None) };
    let arg = |x: &str| -> Result<f64> {
        if time {
            parse_time_str(x, what)
        } else {
            x.trim()
                .parse::<f64>()
                .ok()
                .filter(|n| n.is_finite())
                .map_or_else(|| fail(format!("{what}: {x} isn't a number")), Ok)
        }
    };
    let (a, b) = (arg(&m[2])?, arg(&m[3])?);
    if &m[1] == "uniform" {
        if a > b {
            return fail(format!(
                "{what}: uniform({}, {}): the low end is above the high end",
                &m[2], &m[3]
            ));
        }
        return Ok(Some(Random::Uniform(a, b)));
    }
    if b < 0.0 {
        return fail(format!(
            "{what}: normal({}, {}): the standard deviation can't be negative",
            &m[2], &m[3]
        ));
    }
    Ok(Some(Random::Normal(a, b)))
}

fn targets_of(v: Option<&toml::Value>, what: &str) -> Result<Targets> {
    let t = v.and_then(toml::Value::as_table);
    let get = |k: &str| t.and_then(|t| t.get(k)).and_then(toml::Value::as_str);
    let found: Vec<(&str, &str)> = ["prefix", "regex", "set"]
        .iter()
        .filter_map(|k| get(k).map(|v| (*k, v)))
        .collect();
    match found.as_slice() {
        [("prefix", v)] => Ok(Targets::Prefix((*v).to_string())),
        [("regex", v)] => Ok(Targets::Regex((*v).to_string())),
        [("set", v)] => Ok(Targets::Set((*v).to_string())),
        _ => fail(format!(
            "{what}: neurons must be {{ prefix = \"…\" }}, {{ regex = \"…\" }} or {{ set = \"…\" }}"
        )),
    }
}

fn encoding_of(v: Option<&toml::Value>, what: &str) -> Result<Encoding> {
    let e = v.and_then(toml::Value::as_table);
    let get = |k: &str| e.and_then(|e| e.get(k));
    let kind = text(get("kind"));
    match kind {
        Some("current") => Ok(Encoding::Current {
            gain_mv: any_number(get("gain_mv"), &format!("{what}: encoding.gain_mv"))? as f32,
        }),
        Some("rate") => Ok(Encoding::Rate {
            max_hz: num(get("max_hz"), &format!("{what}: encoding.max_hz"), |n| n > 0.0)?,
            mv: any_number(get("mv"), &format!("{what}: encoding.mv"))? as f32,
        }),
        Some("threshold") => Ok(Encoding::Threshold {
            level: num(get("level"), &format!("{what}: encoding.level"), |n| n > 0.0)? as f32,
            mv: any_number(get("mv"), &format!("{what}: encoding.mv"))? as f32,
        }),
        Some("spikes") => Ok(Encoding::Spikes {
            mv: any_number(get("mv"), &format!("{what}: encoding.mv"))? as f32,
        }),
        _ => fail(format!(
            "{what}: encoding.kind must be current, rate or threshold (got {})",
            show(get("kind"))
        )),
    }
}

/// "16x16" (columns × rows); the multiplication sign also reads.
fn parse_grid(v: Option<&toml::Value>, what: &str) -> Result<Grid> {
    const MAX_GRID: usize = 128;
    let re = Regex::new(r"(?i)^\s*(\d+)\s*[x×]\s*(\d+)\s*$").expect("a valid pattern");
    let cells = text(v).and_then(|s| re.captures(s)).and_then(|m| {
        let (c, r) = (m[1].parse::<usize>().ok()?, m[2].parse::<usize>().ok()?);
        ((1..=MAX_GRID).contains(&c) && (1..=MAX_GRID).contains(&r)).then_some(Grid { cols: c, rows: r })
    });
    cells.map_or_else(
        || {
            fail(format!(
                "{what}: grid must be columns×rows like \"16x16\", each from 1 to {MAX_GRID} (got {})",
                show(v)
            ))
        },
        Ok,
    )
}

/// A signal's or file's position mapping (`layout`, `plane`, `axis`, `pattern`, `base`, `grid`).
fn layout_of(r: &Table, what: &str) -> Result<Option<Layout>> {
    let name = match r.get("layout") {
        None => "order",
        Some(toml::Value::String(s)) if ["order", "grid", "axis", "name"].contains(&s.as_str()) => s.as_str(),
        other => {
            return fail(format!(
                "{what}: layout must be order, grid, axis or name (got {})",
                show(other)
            ));
        }
    };
    let takes: &[&str] = match name {
        "grid" => &["plane", "grid"],
        "axis" => &["axis"],
        "name" => &["pattern", "base", "grid"],
        _ => &[],
    };
    for key in ["plane", "axis", "pattern", "base", "grid"] {
        if r.contains_key(key) && !takes.contains(&key) {
            let needs = match key {
                "plane" => "grid",
                "axis" => "axis",
                "pattern" | "base" => "name",
                _ => "grid or name",
            };
            let layout = if name == "order" {
                String::new()
            } else {
                format!(" (the layout is {name})")
            };
            return fail(format!("{what}: {key} needs layout = {needs}{layout}"));
        }
    }
    let grid = if r.contains_key("grid") {
        Some(parse_grid(r.get("grid"), &format!("{what}: grid"))?)
    } else {
        None
    };
    Ok(match name {
        "grid" => {
            let plane = match r.get("plane") {
                None => Plane::Xy,
                Some(toml::Value::String(s)) if s == "xy" => Plane::Xy,
                Some(toml::Value::String(s)) if s == "xz" => Plane::Xz,
                Some(toml::Value::String(s)) if s == "yz" => Plane::Yz,
                other => return fail(format!("{what}: plane must be xy, xz or yz (got {})", show(other))),
            };
            Some(Layout::Grid { plane, grid })
        }
        "axis" => {
            let axis = match text(r.get("axis")) {
                Some("x") => Axis::X,
                Some("y") => Axis::Y,
                Some("z") => Axis::Z,
                _ => return fail(format!("{what}: axis must be x, y or z (got {})", show(r.get("axis")))),
            };
            Some(Layout::Axis(axis))
        }
        "name" => {
            let pattern = match r.get("pattern") {
                None => None,
                Some(toml::Value::String(s)) => Some(s.clone()),
                Some(_) => return fail(format!("{what}: pattern must be text")),
            };
            let base = match r.get("base") {
                None => 0.0,
                v => num(v, &format!("{what}: base"), whole)?,
            } as i64;
            Some(Layout::Name { pattern, base, grid })
        }
        _ => None,
    })
}

/// What a source says about its layout that can be wrong without a network.
fn layout_problem(layout: Option<&Layout>, grid: Option<Grid>) -> Option<String> {
    let Some(Layout::Name {
        pattern: Some(pattern), ..
    }) = layout
    else {
        return None;
    };
    let groups = match Regex::new(pattern) {
        Ok(re) => re.captures_len() - 1,
        Err(e) => return Some(format!("pattern isn't a valid regular expression: {e}")),
    };
    if !(1..=2).contains(&groups) {
        return Some(format!(
            "pattern needs one capture group (the channel) or two (column, row), it has {groups}"
        ));
    }
    if groups == 2 && grid.is_none() {
        return Some("a pattern with two groups (column, row) needs a grid setting".into());
    }
    None
}

fn layout_grid(layout: Option<&Layout>) -> Option<Grid> {
    match layout {
        Some(Layout::Grid { grid, .. } | Layout::Name { grid, .. }) => *grid,
        _ => None,
    }
}

fn positive_int(v: Option<&toml::Value>, what: &str) -> Result<Option<usize>> {
    match v {
        None => Ok(None),
        v => Ok(Some(num(v, what, |n| whole(n) && n >= 1.0)? as usize)),
    }
}

/// Reads an input file (`file` names it in errors).
///
/// # Errors
/// An [`InputFileError`] saying what's wrong and where.
pub fn parse(source_text: &str, file: &str) -> Result<InputFile> {
    let toml: Table = source_text
        .parse::<Table>()
        .map_err(|e| InputFileError(format!("{file}: {}", e.message())))?;
    let list = match toml.get("source") {
        None => Vec::new(),
        Some(toml::Value::Array(a)) => a.clone(),
        Some(_) => return fail(format!("{file}: [[source]] must be a list of sources")),
    };
    let mut names = HashSet::new();
    let mut sources = Vec::new();
    for (i, raw) in list.iter().enumerate() {
        let Some(mut r) = raw.as_table().cloned() else {
            return fail(format!("{file}: source {} must be a table", i + 1));
        };
        let name = match text(r.get("name")) {
            Some(n) if !n.is_empty() => n.to_string(),
            _ => format!("source {}", i + 1),
        };
        let what = format!("{file}: source '{name}'");
        // Random settings: kept aside, their mean in the plain field.
        let mut random = BTreeMap::new();
        for field in Field::ALL {
            let x = parse_random(
                r.get(field.name()),
                field.is_time(),
                &format!("{what}: {}", field.name()),
            )?;
            if let Some(x) = x {
                random.insert(field, x);
                r.insert(field.name().into(), toml::Value::Float(x.mean()));
            }
        }
        match r.get("scope") {
            None => {}
            Some(toml::Value::String(s)) if s == "run" || s == "trial" => {}
            other => {
                return fail(format!(
                    "{what}: scope must be \"run\" or \"trial\" (got {})",
                    show(other)
                ));
            }
        }
        if !names.insert(name.clone()) {
            return fail(format!("{file}: two sources are named '{name}'"));
        }
        let trial = text(r.get("scope")) == Some("trial");
        let targets = targets_of(r.get("neurons"), &what)?;
        let start = match r.get("start") {
            None => 0.0,
            v => parse_time(v, &format!("{what}: start"))?,
        };
        let duration = match r.get("duration") {
            None => None,
            v => Some(parse_time(v, &format!("{what}: duration"))?),
        };
        let enabled = r.get("enabled").is_none_or(|v| v.as_bool() == Some(true));
        let mut source = Source {
            name,
            targets,
            start,
            duration,
            enabled,
            trial,
            random,
            kind: Kind::Realtime(String::new()),
        };
        source.kind = match text(r.get("kind")) {
            Some("pulse") => {
                let at = match r.get("at") {
                    None => Vec::new(),
                    Some(toml::Value::Array(a)) => a
                        .iter()
                        .map(|t| parse_time(Some(t), &format!("{what}: at")))
                        .collect::<Result<_>>()?,
                    Some(one) => vec![parse_time(Some(one), &format!("{what}: at"))?],
                };
                Kind::Pulse {
                    at,
                    mv: any_number(r.get("mv"), &format!("{what}: mv"))?,
                }
            }
            Some("poisson") => Kind::Poisson {
                hz: num(r.get("hz"), &format!("{what}: hz"), |n| n > 0.0)?,
                mv: any_number(r.get("mv"), &format!("{what}: mv"))?,
                in_neurons: match r.get("in_neurons") {
                    None => false,
                    Some(toml::Value::Boolean(own)) => *own,
                    other => {
                        return fail(format!(
                            "{what}: in_neurons must be true or false (got {})",
                            show(other)
                        ));
                    }
                },
            },
            Some("periodic") => Kind::Periodic {
                period: parse_time(r.get("period"), &format!("{what}: period"))?,
                mv: any_number(r.get("mv"), &format!("{what}: mv"))?,
            },
            Some("signal") => {
                let formula = text(r.get("formula")).unwrap_or_default().to_string();
                if let Err(e) = Formula::compile(&formula) {
                    return fail(format!("{what}: formula: {e}"));
                }
                let encoding = encoding_of(r.get("encoding"), &what)?;
                if matches!(encoding, Encoding::Spikes { .. }) {
                    return fail(format!("{what}: a signal's encoding is current, rate or threshold"));
                }
                let sample = sample_of(&r, &what)?;
                let channels = positive_int(r.get("channels"), &format!("{what}: channels"))?;
                let layout = layout_of(&r, &what)?;
                if let Some(p) = layout_problem(layout.as_ref(), layout_grid(layout.as_ref())) {
                    return fail(format!("{what}: {p}"));
                }
                Kind::Signal {
                    formula,
                    sample,
                    encoding,
                    channels,
                    layout,
                }
            }
            Some("file") => {
                let Some(data) = text(r.get("data")).filter(|d| !d.is_empty()) else {
                    return fail(format!(
                        "{what}: data must name a [[data]] table, like data = \"odour\""
                    ));
                };
                let encoding = encoding_of(r.get("encoding"), &what)?;
                if matches!(encoding, Encoding::Spikes { .. }) {
                    return fail(format!("{what}: a file's encoding is current, rate or threshold"));
                }
                let sample = sample_of(&r, &what)?;
                let gain = match r.get("gain") {
                    None => 1.0,
                    v => any_number(v, &format!("{what}: gain"))?,
                };
                let channels = positive_int(r.get("channels"), &format!("{what}: channels"))?;
                let layout = layout_of(&r, &what)?;
                if let Some(p) = layout_problem(layout.as_ref(), layout_grid(layout.as_ref())) {
                    return fail(format!("{what}: {p}"));
                }
                Kind::File {
                    data: data.to_string(),
                    gain,
                    sample,
                    encoding,
                    channels,
                    layout,
                }
            }
            Some(k @ ("microphone" | "camera" | "sensor")) => {
                if source.trial {
                    return fail(format!(
                        "{what}: a {k} streams for the whole run; it can't be a trial source"
                    ));
                }
                if r.contains_key("start") || r.contains_key("duration") {
                    return fail(format!(
                        "{what}: a {k} streams while the run goes; it has no start or duration"
                    ));
                }
                encoding_of(r.get("encoding"), &what)?;
                Kind::Realtime(k.to_string())
            }
            _ => {
                return fail(format!(
                    "{what}: kind must be pulse, poisson, periodic, signal, file, microphone, camera or sensor (got {})",
                    show(r.get("kind"))
                ));
            }
        };
        sources.push(source);
    }
    let data = parse_data_refs(toml.get("data"), file)?;
    for s in &sources {
        for name in data_names_of(s) {
            if !data.iter().any(|d| d.name == name) {
                return fail(format!(
                    "{file}: source '{}' uses data '{name}', which isn't in a [[data]] table",
                    s.name
                ));
            }
        }
    }
    let trials = match toml.get("trials") {
        None => None,
        Some(t) => Some(parse_trials(t, &sources, file)?),
    };
    if trials.is_none()
        && let Some(orphan) = sources.iter().find(|s| s.trial)
    {
        return fail(format!(
            "{file}: source '{}' is a trial source, but there's no [trials]",
            orphan.name
        ));
    }
    Ok(InputFile {
        description: text(toml.get("description")).unwrap_or_default().to_string(),
        data,
        sources,
        trials,
    })
}

fn sample_of(r: &Table, what: &str) -> Result<f64> {
    let sample = match r.get("sample") {
        None => 1.0,
        v => parse_time(v, &format!("{what}: sample"))?,
    };
    if sample > 0.0 {
        Ok(sample)
    } else {
        fail(format!("{what}: sample must be positive"))
    }
}

fn parse_data_refs(raw: Option<&toml::Value>, file: &str) -> Result<Vec<DataRef>> {
    let Some(raw) = raw else { return Ok(Vec::new()) };
    let Some(list) = raw.as_array() else {
        return fail(format!("{file}: [[data]] must be a list of tables"));
    };
    let mut names = HashSet::new();
    let mut out = Vec::new();
    for (i, d) in list.iter().enumerate() {
        let what = format!("{file}: data {}", i + 1);
        let t = d.as_table();
        let name = t.and_then(|t| text(t.get("name"))).unwrap_or_default();
        if name.is_empty() || name.contains(['"', '\\']) {
            return fail(format!("{what}: name must be text without quotes, like \"odour\""));
        }
        let path = t.and_then(|t| text(t.get("file"))).unwrap_or_default();
        if path.is_empty() {
            return fail(format!(
                "{what}: file must be a path in the project folder, like \"odour.csv\""
            ));
        }
        let drive =
            path.as_bytes().first().is_some_and(u8::is_ascii_alphabetic) && path.as_bytes().get(1) == Some(&b':');
        if path.contains("..") || path.starts_with('/') || path.contains('\\') || drive {
            return fail(format!(
                "{what}: file '{path}' must be inside the project folder (no .. and no absolute paths)"
            ));
        }
        if !names.insert(name.to_string()) {
            return fail(format!("{file}: two data files are named '{name}'"));
        }
        out.push(DataRef {
            name: name.to_string(),
            file: path.to_string(),
        });
    }
    Ok(out)
}

/// The data names a source reads: a file source's, and the `data("name", …)` calls of a signal's formula.
fn data_names_of(s: &Source) -> Vec<String> {
    match &s.kind {
        Kind::File { data, .. } => vec![data.clone()],
        Kind::Signal { formula, .. } => {
            let mut names: Vec<String> = Vec::new();
            if let Ok(f) = Formula::compile(formula) {
                for u in f.data_uses() {
                    if !names.contains(&u.name) {
                        names.push(u.name.clone());
                    }
                }
            }
            names
        }
        _ => Vec::new(),
    }
}

fn parse_trials(raw: &toml::Value, sources: &[Source], file: &str) -> Result<Trials> {
    let empty = Table::new();
    let t = raw.as_table().unwrap_or(&empty);
    let what = format!("{file}: trials");
    let count = num(t.get("count"), &format!("{what}.count"), |n| whole(n) && n >= 1.0)? as usize;
    let length = parse_time(t.get("length"), &format!("{what}.length"))?;
    if length <= 0.0 {
        return fail(format!("{what}.length must be positive"));
    }
    let gap = match t.get("gap") {
        None => Gap::Fixed(0.0),
        v => match parse_random(v, true, &format!("{what}.gap"))? {
            Some(r) => Gap::Random(r),
            None => Gap::Fixed(parse_time(v, &format!("{what}.gap"))?),
        },
    };
    let order = match t.get("order") {
        None => Order::Shuffled,
        Some(toml::Value::String(s)) if s == "shuffled" => Order::Shuffled,
        Some(toml::Value::String(s)) if s == "blocked" => Order::Blocked,
        Some(toml::Value::String(s)) if s == "alternating" => Order::Alternating,
        other => {
            return fail(format!(
                "{what}.order must be shuffled, blocked or alternating (got {})",
                show(other)
            ));
        }
    };
    let trial_sources: HashSet<&str> = sources.iter().filter(|s| s.trial).map(|s| s.name.as_str()).collect();
    let list = match t.get("condition") {
        None => Vec::new(),
        Some(toml::Value::Array(a)) => a.clone(),
        Some(_) => return fail(format!("{what}: [[trials.condition]] must be a list")),
    };
    let mut conditions = Vec::new();
    for (i, c) in list.iter().enumerate() {
        let r = c.as_table().unwrap_or(&empty);
        let name = match text(r.get("name")) {
            Some(n) if !n.is_empty() => n.to_string(),
            _ => format!("condition {}", i + 1),
        };
        let mut names = Vec::new();
        for n in r.get("sources").and_then(toml::Value::as_array).into_iter().flatten() {
            match n.as_str() {
                Some(s) if trial_sources.contains(s) => names.push(s.to_string()),
                _ => {
                    return fail(format!(
                        "{what}: condition '{name}' names '{}', which isn't a trial source (scope = \"trial\")",
                        n.as_str().map_or_else(|| n.to_string(), str::to_string)
                    ));
                }
            }
        }
        conditions.push((name, names));
    }
    Ok(Trials {
        count,
        length,
        gap,
        start: match t.get("start") {
            None => 0.0,
            v => parse_time(v, &format!("{what}.start"))?,
        },
        order,
        conditions,
    })
}

// ----- trials: expanded into sources, with the run's seed -----

/// A value for trial `trial` (0-based): drawn from `random` with `key`, or `value` itself.
fn drawn(value: f64, random: Option<Random>, key: u64, slot: u32, trial: u64) -> f64 {
    match random {
        None => value,
        Some(Random::Uniform(lo, hi)) => lo + (hi - lo) * noise::uniform(key, slot, trial, 0, 0),
        Some(Random::Normal(mean, sd)) => mean + sd * noise::gauss(key, slot, trial, 0),
    }
}

/// A source with its random settings drawn for trial `trial` (its key: the seed and its name).
fn draw_source(s: &Source, seed: u64, trial: u64) -> Source {
    if s.random.is_empty() {
        return s.clone();
    }
    let key = noise::key(seed, &format!("trial:{}", s.name));
    let d = |field: Field, value: f64| drawn(value, s.random.get(&field).copied(), key, field.slot(), trial);
    let mut out = s.clone();
    out.start = d(Field::Start, s.start).max(0.0);
    if s.duration.is_some() || s.random.contains_key(&Field::Duration) {
        out.duration = Some(d(Field::Duration, s.duration.unwrap_or(0.0)).max(0.0));
    }
    match &mut out.kind {
        Kind::Pulse { mv, .. } => *mv = d(Field::Mv, *mv),
        Kind::Poisson { hz, mv, .. } => {
            *mv = d(Field::Mv, *mv);
            *hz = d(Field::Hz, *hz);
        }
        Kind::Periodic { period, mv } => {
            *mv = d(Field::Mv, *mv);
            *period = d(Field::Period, *period).max(0.0);
        }
        _ => {}
    }
    out.random.clear();
    out
}

/// The order of the trials' conditions (indices; `None` without conditions).
fn condition_order(t: &Trials, seed: u64) -> Vec<Option<usize>> {
    let n = t.conditions.len();
    if n == 0 {
        return vec![None; t.count];
    }
    let mut blocked: Vec<Option<usize>> = (0..n).flat_map(|c| std::iter::repeat_n(Some(c), t.count)).collect();
    match t.order {
        Order::Blocked => blocked,
        Order::Alternating => (0..t.count * n).map(|i| Some(i % n)).collect(),
        Order::Shuffled => {
            // Fisher–Yates, from the seed.
            let key = noise::key(seed, "trials");
            for i in (1..blocked.len()).rev() {
                let j = (noise::uniform(key, 1, i as u64, 0, 0) * (i + 1) as f64).floor() as usize;
                blocked.swap(i, j);
            }
            blocked
        }
    }
}

/// A trial of the run.
#[derive(Clone, Debug, PartialEq)]
pub struct Trial {
    pub number: u32,
    pub condition: String,
    pub start_ms: f64,
    pub end_ms: f64,
}

impl InputFile {
    /// The file as the run gets it: its trials expanded with the run's seed into concrete sources (each trial source
    /// once per trial it's on in, named `<name> #<trial>`, its start and duration within the trial, its random
    /// settings drawn), the run sources' random settings drawn, and the list of trials. The same file and seed always
    /// give the same.
    pub fn expand_trials(&self, seed: u64) -> (InputFile, Vec<Trial>) {
        let run: Vec<Source> = self
            .sources
            .iter()
            .filter(|s| !s.trial)
            .map(|s| draw_source(s, seed, 0))
            .collect();
        let with = |sources| InputFile {
            description: self.description.clone(),
            data: self.data.clone(),
            sources,
            trials: None,
        };
        let Some(t) = &self.trials else {
            return (with(run), Vec::new());
        };
        let trial_sources: Vec<&Source> = self.sources.iter().filter(|s| s.trial && s.enabled).collect();
        let gap_key = noise::key(seed, "trials");
        let mut trials = Vec::new();
        let mut instances = Vec::new();
        let mut at = t.start;
        for (k, c) in condition_order(t, seed).into_iter().enumerate() {
            let condition = c.map(|c| &t.conditions[c]);
            let (start_ms, end_ms) = (at, at + t.length);
            trials.push(Trial {
                number: k as u32 + 1,
                condition: condition.map_or(String::new(), |c| c.0.clone()),
                start_ms,
                end_ms,
            });
            for s in &trial_sources {
                if condition.is_some_and(|c| !c.1.contains(&s.name)) {
                    continue;
                }
                let d = draw_source(s, seed, k as u64);
                if d.start >= t.length {
                    continue; // starts after the trial
                }
                let duration = d.duration.unwrap_or(f64::INFINITY).min(t.length - d.start);
                let dead = matches!(d.kind, Kind::Poisson { hz, .. } if hz <= 0.0 || hz.is_nan());
                if dead || duration <= 0.0 {
                    continue;
                }
                instances.push(Source {
                    name: format!("{} #{}", s.name, k + 1),
                    start: start_ms + d.start,
                    duration: Some(duration),
                    trial: false,
                    ..d
                });
            }
            let gap = match t.gap {
                Gap::Fixed(g) => g,
                Gap::Random(r) => drawn(0.0, Some(r), gap_key, 0, k as u64).max(0.0),
            };
            at = end_ms + gap;
        }
        let mut sources = run;
        sources.extend(instances);
        (with(sources), trials)
    }
}

// ----- running: targets and channels in a built network -----

fn describe_targets(t: &Targets) -> String {
    match t {
        Targets::Set(s) => format!("the set '{s}'"),
        Targets::Prefix(p) if p.is_empty() => "every neuron".into(),
        Targets::Prefix(p) => format!("names starting with '{p}'"),
        Targets::Regex(r) if r.is_empty() => "every neuron".into(),
        Targets::Regex(r) => format!("names matching /{r}/"),
    }
}

/// Which neurons `targets` picks in `network` (in network order).
fn target_neurons(targets: &Targets, network: &NetworkInfo) -> Result<NeuronRuns> {
    match targets {
        Targets::Set(name) => {
            let Some((_, members)) = network.sets.iter().find(|(n, _)| n == name) else {
                return fail(format!("the network has no set '{name}'"));
            };
            Ok(members.ascending())
        }
        Targets::Prefix(p) => Ok(network.neurons.starting_with(p)),
        Targets::Regex(pattern) => {
            let re = Regex::new(pattern).map_err(|e| InputFileError(format!("not a regular expression: {e}")))?;
            Ok(network
                .neurons
                .iter()
                .filter(|n| re.is_match(&n.name))
                .map(|n| n.index)
                .collect())
        }
    }
}

fn api_neurons(neurons: &NeuronRuns) -> api::Neurons {
    let mut some = api::Neurons::default();
    neurons.ranges().for_each(|range| some.push(range));
    some
}

/// Compares names in natural order: digit runs as numbers, the rest as case-sensitive text.
fn natural_compare(a: &str, b: &str) -> std::cmp::Ordering {
    use std::cmp::Ordering;
    let runs = Regex::new(r"\d+|\D+").expect("a valid pattern");
    let parts = |s: &str| runs.find_iter(s).map(|m| m.as_str().to_string()).collect::<Vec<_>>();
    let (pa, pb) = (parts(a), parts(b));
    for (x, y) in pa.iter().zip(&pb) {
        let digits = |s: &str| s.as_bytes()[0].is_ascii_digit();
        if digits(x) && digits(y) {
            let d = x.parse::<f64>().unwrap_or(0.0) - y.parse::<f64>().unwrap_or(0.0);
            if d != 0.0 {
                return if d < 0.0 { Ordering::Less } else { Ordering::Greater };
            }
        } else if x != y {
            return x.cmp(y);
        }
    }
    pa.len().cmp(&pb.len()).then_with(|| a.cmp(b))
}

fn extent(xs: &[f64]) -> (f64, f64) {
    xs.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), &x| {
        (lo.min(x), hi.max(x))
    })
}

fn bin(x: f64, lo: f64, hi: f64, k: usize) -> usize {
    if hi > lo {
        (k - 1).min((((x - lo) / (hi - lo)) * k as f64).floor() as usize)
    } else {
        0
    }
}

/// Targets split into `grid`'s cells in `plane`, row-major.
fn grid_cells(network: &NetworkInfo, targets: &[u32], plane: Plane, grid: Grid) -> Vec<Vec<u32>> {
    let (a, b) = match plane {
        Plane::Xy => (0, 1),
        Plane::Xz => (0, 2),
        Plane::Yz => (1, 2),
    };
    let pos = |i: u32| network.neurons.position(i).unwrap_or([0.0; 3]);
    let us: Vec<f64> = targets.iter().map(|&i| pos(i)[a]).collect();
    let vs: Vec<f64> = targets.iter().map(|&i| pos(i)[b]).collect();
    let ((u0, u1), (v0, v1)) = (extent(&us), extent(&vs));
    let mut cells = vec![Vec::new(); grid.cells()];
    for (k, &neuron) in targets.iter().enumerate() {
        cells[bin(vs[k], v0, v1, grid.rows) * grid.cols + bin(us[k], u0, u1, grid.cols)].push(neuron);
    }
    cells
}

/// Targets split into `count` equal slabs along `axis`.
fn slab_cells(network: &NetworkInfo, targets: &[u32], axis: Axis, count: usize) -> Vec<Vec<u32>> {
    let a = axis as usize;
    let xs: Vec<f64> = targets
        .iter()
        .map(|&i| network.neurons.position(i).unwrap_or([0.0; 3])[a])
        .collect();
    let (lo, hi) = extent(&xs);
    let mut cells = vec![Vec::new(); count];
    for (k, &neuron) in targets.iter().enumerate() {
        cells[bin(xs[k], lo, hi, count)].push(neuron);
    }
    cells
}

/// The neurons each channel of a signal or file source drives, among `targets` (network indices, in network order).
fn channel_targets(
    kind: &str,
    channels: Option<usize>,
    layout: Option<&Layout>,
    network: &NetworkInfo,
    targets: &[u32],
    data_channels: Option<usize>,
) -> Result<Vec<Vec<u32>>> {
    let grid = layout_grid(layout);
    if let Some(p) = layout_problem(layout, grid) {
        return fail(p);
    }
    if targets.is_empty() {
        return fail(format!("{kind} has no target neurons"));
    }
    let n = if kind == "signal" {
        channels.unwrap_or_else(|| grid.map_or(targets.len(), Grid::cells))
    } else {
        let Some(d) = data_channels else {
            return fail("the data file isn't loaded");
        };
        channels.unwrap_or(usize::MAX).min(d)
    };
    let needs = |n: usize| format!("{kind} needs {n} target neurons, has {}", targets.len());
    match layout {
        None => {
            if targets.len() < n {
                return fail(needs(n));
            }
            Ok(targets[..n].iter().map(|&i| vec![i]).collect())
        }
        Some(Layout::Grid { plane, grid }) => {
            if let Some(g) = grid
                && g.cells() != n
            {
                return fail(format!(
                    "grid {}x{} has {} cells, the {kind} has {n} channels",
                    g.cols,
                    g.rows,
                    g.cells()
                ));
            }
            Ok(grid_cells(
                network,
                targets,
                *plane,
                grid.unwrap_or(Grid { cols: 1, rows: n }),
            ))
        }
        Some(Layout::Axis(axis)) => Ok(slab_cells(network, targets, *axis, n)),
        Some(Layout::Name { pattern: None, .. }) => {
            let mut sorted = targets.to_vec();
            let name = |i: u32| network.neurons.get(i).map(|n| n.name).unwrap_or_default();
            sorted.sort_by(|&a, &b| natural_compare(&name(a), &name(b)));
            if sorted.len() < n {
                return fail(needs(n));
            }
            Ok(sorted[..n].iter().map(|&i| vec![i]).collect())
        }
        Some(Layout::Name {
            pattern: Some(pattern),
            base,
            grid,
        }) => {
            let re = Regex::new(pattern).map_err(|e| InputFileError(e.to_string()))?;
            let groups = re.captures_len() - 1;
            let g = if groups == 2 { *grid } else { None };
            let mut cells: Vec<Vec<u32>> = vec![Vec::new(); g.map_or(n, Grid::cells)];
            for &i in targets {
                let name = network.neurons.get(i).map(|n| n.name).unwrap_or_default();
                let nums: Option<Vec<i64>> = re.captures(&name).and_then(|m| {
                    (1..=groups)
                        .map(|k| {
                            let digits = m.get(k)?.as_str();
                            digits
                                .chars()
                                .all(|c| c.is_ascii_digit())
                                .then(|| digits.parse::<i64>().ok().map(|v| v - base))?
                        })
                        .collect()
                });
                let channel = nums.and_then(|nums| match g {
                    Some(g) => {
                        let (col, row) = (nums[0], nums[1]);
                        ((0..g.cols as i64).contains(&col) && (0..g.rows as i64).contains(&row))
                            .then(|| row as usize * g.cols + col as usize)
                    }
                    None => (0..cells.len() as i64).contains(&nums[0]).then(|| nums[0] as usize),
                });
                if let Some(c) = channel {
                    cells[c].push(i);
                }
            }
            Ok(cells)
        }
    }
}

/// What a run takes: the sources (targets and channels resolved), the trials, and the data files they read.
#[derive(Clone, Debug, PartialEq)]
pub struct Resolved {
    pub sources: Vec<api::InputSource>,
    pub trials: Vec<api::Trial>,
    pub data: Vec<DataFile>,
    /// Realtime sources a command line can't run (names).
    pub skipped: Vec<String>,
}

/// The data a file's enabled sources read, as files and parsed: `bytes` gives a data file's content by its path in the
/// project folder.
fn load_data(file: &InputFile, bytes: &dyn Fn(&str) -> std::io::Result<Vec<u8>>) -> Result<Vec<(DataFile, DataSet)>> {
    let used: HashSet<String> = file
        .sources
        .iter()
        .filter(|s| s.enabled)
        .flat_map(data_names_of)
        .collect();
    let mut out = Vec::new();
    let mut total = 0usize;
    for d in file.data.iter().filter(|d| used.contains(&d.name)) {
        let content =
            bytes(&d.file).map_err(|e| InputFileError(format!("data file '{}' ({}): {e}", d.name, d.file)))?;
        total += content.len();
        let set = DataSet::parse(&d.name, &content).map_err(|e| InputFileError(e.to_string()))?;
        out.push((
            DataFile {
                name: d.name.clone(),
                bytes: content,
            },
            set,
        ));
    }
    if total > MAX_DATA_BYTES {
        return fail(format!(
            "the data files are {} MB; the engine takes at most {} MB of data per run",
            total / 1_048_576,
            MAX_DATA_BYTES / 1_048_576
        ));
    }
    Ok(out)
}

/// The `data(…)` call that plays a file source: its data at the source's time, for the channel, times its gain.
fn file_formula(data: &str, gain: f64) -> String {
    if (gain - 1.0).abs() < f64::EPSILON {
        format!("data(\"{data}\", t, c)")
    } else {
        format!("data(\"{data}\", t, c) * {}", js_number(gain))
    }
}

/// A number as JavaScript writes it (so a file source's formula is the same text as the UI's).
fn js_number(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 1e21 {
        format!("{x:.0}")
    } else {
        format!("{x}")
    }
}

impl InputFile {
    /// The engine's sources for the file's enabled simulated sources, with targets resolved in `network`, trials
    /// expanded with `seed`. `data_bytes` reads a data file by its path in the project folder.
    ///
    /// # Errors
    /// An [`InputFileError`] naming the source that can't run (no neurons match, an unknown set, a missing data file, a
    /// layout that doesn't fit).
    pub fn resolve(
        &self,
        network: &NetworkInfo,
        seed: u64,
        data_bytes: &dyn Fn(&str) -> std::io::Result<Vec<u8>>,
    ) -> Result<Resolved> {
        let (expanded, trials) = self.expand_trials(seed);
        let data = load_data(&expanded, data_bytes)?;
        let skipped = expanded
            .sources
            .iter()
            .filter(|s| s.enabled && matches!(s.kind, Kind::Realtime(_)))
            .map(|s| s.name.clone())
            .collect();
        let mut sources = Vec::new();
        for s in expanded
            .sources
            .iter()
            .filter(|s| s.enabled && !matches!(s.kind, Kind::Realtime(_)))
        {
            let bad = |m: String| InputFileError(format!("input '{}': {m}", s.name));
            let targets = target_neurons(&s.targets, network).map_err(|e| bad(e.0))?;
            if targets.is_empty() {
                return Err(bad(format!("no neurons have {}", describe_targets(&s.targets))));
            }
            for name in data_names_of(s) {
                if !data.iter().any(|(f, _)| f.name == name) {
                    return Err(bad(format!("the data file '{name}' isn't loaded")));
                }
            }
            let duration_ms = s.duration;
            let channels_of = |kind, channels, layout, data_channels| -> Result<Vec<api::Neurons>> {
                let targets: Vec<u32> = targets.iter().collect();
                let each = channel_targets(kind, channels, layout, network, &targets, data_channels);
                Ok(each.map_err(|e| bad(e.0))?.into_iter().map(Into::into).collect())
            };
            let input = match &s.kind {
                Kind::Pulse { at, mv } => Input::Pulses {
                    targets: api_neurons(&targets),
                    at_ms: at.clone(),
                    mv: *mv as f32,
                },
                Kind::Poisson { hz, mv, in_neurons } => Input::Poisson {
                    rate_hz: hz * targets.len() as f64,
                    targets: api_neurons(&targets),
                    mv: *mv as f32,
                    duration_ms,
                    in_neurons: *in_neurons,
                },
                Kind::Periodic { period, mv } => Input::Periodic {
                    targets: api_neurons(&targets),
                    period_ms: *period,
                    mv: *mv as f32,
                    duration_ms,
                },
                Kind::Signal {
                    formula,
                    sample,
                    encoding,
                    channels,
                    layout,
                } => Input::Signal {
                    channels: channels_of("signal", *channels, layout.as_ref(), None)?,
                    formula: formula.clone(),
                    sample_ms: *sample,
                    encoding: *encoding,
                    duration_ms,
                },
                Kind::File {
                    data: name,
                    gain,
                    sample,
                    encoding,
                    channels,
                    layout,
                } => {
                    let set = &data.iter().find(|(f, _)| &f.name == name).expect("checked above").1;
                    Input::Signal {
                        channels: channels_of("file", *channels, layout.as_ref(), Some(set.channel_count()))?,
                        formula: file_formula(name, *gain),
                        sample_ms: *sample,
                        encoding: *encoding,
                        duration_ms,
                    }
                }
                Kind::Realtime(_) => unreachable!("filtered out"),
            };
            sources.push(api::InputSource {
                name: s.name.clone(),
                start_ms: s.start,
                input,
            });
        }
        Ok(Resolved {
            sources,
            trials: trials
                .into_iter()
                .map(|t| api::Trial {
                    number: t.number,
                    condition: t.condition,
                    start_ms: t.start_ms,
                    end_ms: t.end_ms,
                })
                .collect(),
            data: data.into_iter().map(|(f, _)| f).collect(),
            skipped,
        })
    }

    /// Like [`Self::resolve`], reading data files from the folder `dir` (the input file's own).
    ///
    /// # Errors
    /// As [`Self::resolve`].
    pub fn resolve_in(&self, dir: &Path, network: &NetworkInfo, seed: u64) -> Result<Resolved> {
        self.resolve(network, seed, &|path| std::fs::read(dir.join(path)))
    }
}

impl Resolved {
    /// The sources and trials in the engine's form, for [`Session::set_inputs`](crate::Session::set_inputs).
    ///
    /// # Errors
    /// For a value the engine can't take (a negative time).
    pub fn into_engine(self) -> Result<(Vec<crate::InputSource>, Vec<crate::Trial>)> {
        crate::connection::input_set(self.sources, self.trials, &self.data).map_err(|e| InputFileError(e.message))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn times_read_in_every_unit() {
        let t = |s: &str| parse_time_str(s, "x").unwrap();
        assert_eq!(t("500 ms"), 500.0);
        assert_eq!(t("1.5 s"), 1500.0);
        assert_eq!(t("2 min"), 120_000.0);
        assert!((t("250 us") - 0.25).abs() < 1e-12);
        assert_eq!(parse_time(Some(&toml::Value::Integer(7)), "x").unwrap(), 7.0);
        assert!(parse_time_str("soon", "x").is_err());
    }

    #[test]
    fn natural_order_puts_input_2_before_input_10() {
        let mut v = vec!["input-10", "input-2", "input-1"];
        v.sort_by(|a, b| natural_compare(a, b));
        assert_eq!(v, ["input-1", "input-2", "input-10"]);
    }

    #[test]
    fn a_trial_file_expands_the_same_way_twice() {
        let text = r#"
[trials]
count = 3
length = "1 s"
gap = "uniform(100 ms, 200 ms)"
[[trials.condition]]
name = "a"
sources = ["tap"]
[[trials.condition]]
name = "b"
sources = ["tap"]
[[source]]
name = "tap"
kind = "pulse"
scope = "trial"
neurons = { prefix = "n" }
at = ["0 ms"]
start = "uniform(100 ms, 300 ms)"
mv = "uniform(8, 12)"
"#;
        let file = parse(text, "t").unwrap();
        let (a, ta) = file.expand_trials(7);
        let (b, tb) = file.expand_trials(7);
        assert_eq!((&a, &ta), (&b, &tb));
        assert_eq!(ta.len(), 6);
        assert_eq!(a.sources.len(), 6);
        assert!(ta.windows(2).all(|w| w[1].start_ms >= w[0].end_ms));
        assert_ne!(a.sources, file.expand_trials(8).0.sources);
    }

    #[test]
    fn mistakes_are_named() {
        assert!(
            parse("[[source]]\nname = \"a\"\nkind = \"poisson\"\nhz = 5\nmv = 1\n", "f")
                .unwrap_err()
                .0
                .contains("neurons must be")
        );
        assert!(
            parse(
                "[[source]]\nname = \"a\"\nkind = \"zap\"\nneurons = { prefix = \"x\" }\n",
                "f"
            )
            .unwrap_err()
            .0
            .contains("kind must be")
        );
        let e = parse("[[source]]\nname = \"a\"\nkind = \"signal\"\nneurons = { prefix = \"x\" }\nformula = \"sin(\"\nencoding = { kind = \"current\", gain_mv = 1 }\n", "f").unwrap_err();
        assert!(e.0.contains("formula"), "{e}");
        let e = parse("[[source]]\nname = \"a\"\nkind = \"poisson\"\nneurons = { prefix = \"x\" }\nhz = 5\nmv = 1\nin_neurons = \"yes\"\n", "f").unwrap_err();
        assert!(e.0.contains("in_neurons must be true or false"), "{e}");
    }
}
