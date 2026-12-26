# Sample projects for the tests

Copies of projects, as topics, that the tests of the engine and the UI read. They're frozen: work on the originals, wherever
those are, and change a sample only when a test needs it. Between them they have every kind of simulated source, target and data, several
networks in a project, and chart layouts. Their notes, scripts and figures are left out.

The engine's test records what each input file resolves to in `crates/spikes-session/tests/golden`, and the UI's test compares
with that. After changing a sample: `UPDATE_GOLDEN=1 cargo test -p spikes-session --test input_file`.
