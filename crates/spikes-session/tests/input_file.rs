//! Input files read and resolved by the engine, on the sample projects. The golden files in `tests/golden` hold the
//! network (names, positions, sets) and the sources the engine resolves from each input file, with seed 1; the UI's
//! test (`apps/spikes-ui/test/inputFileEngine.test.ts`) resolves the same files in TypeScript and compares, so the two
//! implementations can't drift apart. Regenerate with `UPDATE_GOLDEN=1 cargo test -p spikes-session --test input_file`.

use std::path::{Path, PathBuf};

use serde_json::{Value, json};
use spikes_session::{BuildSettings, Engine, input_file};

fn projects() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-data/projects")
}

/// (project folder, network file, input file) of every input file in a project that names one network.
fn cases() -> Vec<(PathBuf, String, PathBuf)> {
    let mut out = Vec::new();
    let mut dirs: Vec<_> = std::fs::read_dir(projects())
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    dirs.sort();
    for dir in dirs {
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
        let Some(network) = project.get("network").and_then(|n| n.as_str()) else {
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
            assert_eq!(recorded, now, "{label}");
        }
    }
}
