//! Input files read and resolved by the engine, on the sample projects. The golden files in `tests/golden` hold the
//! network (names, positions, sets) and the sources the engine resolves from each input file, with seed 1; the UI's
//! test (`apps/spikes-ui/test/inputFileEngine.test.ts`) resolves the same files in TypeScript and compares, so the two
//! implementations can't drift apart. Regenerate with `UPDATE_GOLDEN=1 cargo test -p spikes-session --test input_file`.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use spikes_session::{BuildSettings, Engine, input_file};

/// Every sample project's folder (`test-data/topics/<topic>/<project>`), by project name.
fn projects() -> Vec<PathBuf> {
    let topics = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-data/topics");
    let folders = |dir: &Path| -> Vec<PathBuf> {
        let entries = std::fs::read_dir(dir).unwrap();
        entries.map(|e| e.unwrap().path()).filter(|p| p.is_dir()).collect()
    };
    let mut all: Vec<PathBuf> = folders(&topics).iter().flat_map(|t| folders(t)).collect();
    all.sort_by_key(|p| p.file_name().unwrap().to_owned());
    all
}

/// The project's networks, the usual one first: `network`, or `networks` with `selected_network`.
fn networks(project: &toml::Table) -> Vec<String> {
    let name = |key: &str| project.get(key).and_then(|n| n.as_str()).map(str::to_string);
    let mut all: Vec<String> = match project.get("networks") {
        Some(list) => strings(list),
        None => name("network").into_iter().collect(),
    };
    if let Some(selected) = name("selected_network") {
        let at = all
            .iter()
            .position(|n| *n == selected)
            .expect("selected_network is listed");
        all.swap(0, at);
    }
    all
}

fn strings(list: &toml::Value) -> Vec<String> {
    let list = list.as_array().expect("a list");
    list.iter()
        .map(|v| v.as_str().expect("a file name").to_string())
        .collect()
}

/// (project folder, network file, input file) of every input file in a project, with its usual network.
fn cases() -> Vec<(PathBuf, String, PathBuf)> {
    let mut out = Vec::new();
    for dir in projects() {
        // Projects still being designed change under the golden files.
        if ["engram-soft-stdp", "engrams-learning-off-neuromodulator"]
            .contains(&dir.file_name().unwrap().to_str().unwrap())
        {
            continue;
        }
        let Ok(project) = std::fs::read_to_string(dir.join("project.toml")) else {
            continue;
        };
        let project: toml::Table = project.parse().unwrap();
        let Some(network) = networks(&project).into_iter().next() else {
            continue;
        };
        let mut inputs: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.to_string_lossy().ends_with(".inputs.toml"))
            .collect();
        inputs.sort();
        out.extend(inputs.into_iter().map(|i| (dir.clone(), network.to_string(), i)));
    }
    out
}

/// Whether two JSON values are the same, numbers to within rounding: sines and cosines (of polar positions) differ in
/// their last digit between platforms' maths libraries.
fn same(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            let (x, y) = (x.as_f64().unwrap(), y.as_f64().unwrap());
            (x - y).abs() <= 1e-12 * x.abs().max(y.abs()).max(1.0)
        }
        (Value::Array(x), Value::Array(y)) => x.len() == y.len() && x.iter().zip(y).all(|(x, y)| same(x, y)),
        (Value::Object(x), Value::Object(y)) => {
            x.len() == y.len() && x.iter().all(|(k, v)| y.get(k).is_some_and(|w| same(v, w)))
        }
        _ => a == b,
    }
}

#[test]
fn the_sample_projects_resolve_as_recorded() {
    let update = std::env::var_os("UPDATE_GOLDEN").is_some();
    let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden");
    std::fs::create_dir_all(&golden).unwrap();
    let cases = cases();
    assert!(cases.len() >= 5, "found only {} input files", cases.len());
    for (dir, network, inputs) in cases {
        let label = format!(
            "{}__{}",
            dir.file_name().unwrap().to_string_lossy(),
            inputs
                .file_name()
                .unwrap()
                .to_string_lossy()
                .trim_end_matches(".inputs.toml")
        );
        let session = Engine::new()
            .create("t", std::fs::read_to_string(dir.join(&network)).unwrap())
            .unwrap_or_else(|e| panic!("{label}: {e:?}"));
        session
            .build(BuildSettings {
                seed: 1,
                ..BuildSettings::default()
            })
            .unwrap();
        let net = session.network();
        let file =
            input_file::parse(&std::fs::read_to_string(&inputs).unwrap(), &label).unwrap_or_else(|e| panic!("{e}"));
        let resolved = file
            .resolve_in(&dir, &net, 1)
            .unwrap_or_else(|e| panic!("{label}: {e}"));
        // Whatever resolves must also be something the engine takes.
        let (sources, trials) = resolved.clone().into_engine().unwrap();
        session
            .set_inputs(sources, trials)
            .unwrap_or_else(|e| panic!("{label}: {e}"));
        let value = json!({
            "network": {
                "neurons": net.neurons.iter().map(|n| json!({"index": n.index, "name": n.name, "position": n.position})).collect::<Vec<_>>(),
                "sets": net.sets.iter().map(|(name, members)| json!({"name": name, "members": members})).collect::<Vec<_>>(),
            },
            "input": inputs.file_name().unwrap().to_string_lossy(),
            "sources": resolved.sources,
            "trials": resolved.trials,
        });
        let path = golden.join(format!("{label}.json"));
        if update {
            std::fs::write(&path, serde_json::to_string_pretty(&value).unwrap() + "\n").unwrap();
        } else {
            let recorded: Value = serde_json::from_str(
                &std::fs::read_to_string(&path).unwrap_or_else(|_| panic!("{label}: no golden file (UPDATE_GOLDEN=1)")),
            )
            .unwrap();
            // Through the same text, so float parsing is the same on both sides.
            let now: Value = serde_json::from_str(&serde_json::to_string_pretty(&value).unwrap()).unwrap();
            assert!(same(&recorded, &now), "{label}\nrecorded: {recorded}\nnow: {now}");
        }
    }
}

/// A project's networks are for the same experiments: every input file it lists works with every network it lists.
/// (The usual network is checked, with its golden files, above.)
#[test]
fn every_listed_network_takes_every_listed_input_file() {
    let mut pairs = 0;
    for dir in projects() {
        let Ok(project) = std::fs::read_to_string(dir.join("project.toml")) else {
            continue;
        };
        let project: toml::Table = project.parse().unwrap();
        for network in networks(&project).iter().skip(1) {
            let label = format!("{}/{network}", dir.file_name().unwrap().to_string_lossy());
            let text = std::fs::read_to_string(dir.join(network)).unwrap_or_else(|e| panic!("{label}: {e}"));
            let session = Engine::new()
                .create("t", text)
                .unwrap_or_else(|e| panic!("{label}: {e:?}"));
            for inputs in project.get("inputs").map(strings).unwrap_or_default() {
                // (A build takes its inputs once.)
                session
                    .build(BuildSettings {
                        seed: 1,
                        ..BuildSettings::default()
                    })
                    .unwrap_or_else(|e| panic!("{label}: {e:?}"));
                let text = std::fs::read_to_string(dir.join(&inputs)).unwrap();
                let (sources, trials) = input_file::parse(&text, &inputs)
                    .and_then(|file| file.resolve_in(&dir, &session.network(), 1))
                    .unwrap_or_else(|e| panic!("{label} with {inputs}: {e}"))
                    .into_engine()
                    .unwrap();
                session
                    .set_inputs(sources, trials)
                    .unwrap_or_else(|e| panic!("{label} with {inputs}: {e}"));
                pairs += 1;
            }
        }
    }
    assert!(pairs >= 5, "found only {pairs} pairs");
}
