# Projects

A project is one experiment, or a few close variants of it: a network, the input it gets, how it's run, and how its charts are
set up. It's a folder that normally has everything it needs, so it can be run again later, or by someone else.

A [topic](README.md) groups projects that belong together. So there are three levels:

| Level | What it's for | Example |
| --- | --- | --- |
| Topic | A subject, or a question that several experiments ask | *Rings*: how do waves of spikes travel round a ring? |
| Project | One experiment, with networks and input files that work together | *ring-jitter*: what if the neurons are spaced unevenly? |
| Network and input file | One run: a network of the project, with one of its input files | `network.boo` with `one-pulse.inputs.toml` |

## What's in a project

```
rings/                          the topic
    topic.toml
    docs/notes.md
    ring-jitter/                a project
        project.toml            what belongs to the project, and how it's run
        network.boo             its networks
        network-uneven.boo
        one-pulse.inputs.toml   its input files
        trials.inputs.toml
        pulse.csv               data that an input file reads
        views/                  chart layouts
        docs/notes.md           its notes
```

- **Networks** (`.boo`): the neurons, how they're connected, and how they learn. You edit them on the Network page, where
  **Language help** explains how to write one.
- **Input files** (`.inputs.toml`): what drives the network from outside: pulses, background noise, signals, recorded data, or
  live sources such as a microphone. You edit them on the Inputs page. A run uses one of them.
- **Run settings**: the seed, the speed and the like, in `project.toml`.
- **Chart layouts** (`.view.toml`): which charts the Run page shows, and for which networks and input files.
- **Notes and a description**: what the experiment asks, and what came out.

Recordings of runs aren't in the project. The app keeps them, and the Recordings page lists them for all projects.

## Networks and input files have to match

**Every network in a project has to work with every input file in that project.** You can then run any pair of them, and
compare runs: the same input on two networks, or two inputs on the same network.

They depend on each other through names. An input file doesn't contain neurons. It says which ones to drive, by the start of
their names, by a pattern, or by a set that the network defines. This source drives every neuron whose name starts with
`input-`:

```toml
[[source]]
name = "start"
kind = "pulse"
neurons = { prefix = "input-" }
at = ["100 ms"]
mv = 40
```

So every network in the project needs neurons with names like that. When one of them doesn't match:

- **If a source finds no neurons, the network can't be run with that file.** The app says which source it is, such as
  *input 'start': no neurons have names starting with 'input-'*.
- **If it finds other neurons than you meant, the run starts anyway.** Nothing warns you, and the results are wrong for that
  comparison. This is the one to look out for.

The app checks the pair you run, not every pair beforehand. After you rename a population or change a set, run each network with
each input file once.

To keep them matching:

- Give the same populations the same names, and the same sets, in every network. Chart layouts pick neurons by name too.
- A network may have neurons that no input file mentions. That's fine.
- Signals and data with several channels also need the right number and arrangement of neurons, not only the right names.

### Another network, or another project?

| You want to… | Do this |
| --- | --- |
| Change a weight, a delay, a learning rule or the wiring, and compare | Add a network to the project |
| Try another stimulus, or more noise, on the same networks | Add an input file |
| Use a network that needs inputs of its own, since its populations are different | Make another project in the same topic |
| Ask a different question | Make another topic |

## Several networks in a project

List them in `project.toml`, with `networks` in place of `network`:

```toml
name = "ring-jitter"
networks = ["network.boo", "network-uneven.boo"]
selected_network = "network.boo"
inputs = ["one-pulse.inputs.toml", "trials.inputs.toml"]
selected_inputs = "one-pulse.inputs.toml"
docs = "docs/notes.md"
```

The app has no button for this yet: close the project, copy the `.boo` file, add its name to the list in a text editor, and
open the project again.

- The app then asks which network to use when you open the project, and suggests the last one you used. The Run page can switch
  between them too.
- `selected_network` is the usual one. Without it, that's the first.
- Each network is a complete copy. Changing one doesn't change the others, so a correction has to be made in each.
- Start each file with a description, so that you can tell them apart in the list:

```
// @doc[start]
// # Uneven spacing
//
// `network.boo`, with each neuron moved a little at random.
// @doc[end]
```

## Several input files

The Inputs page adds, copies, renames and describes input files. One that's in the folder but isn't listed in `project.toml` is
shown too, marked as not in the project: **Add to project** lists it.

An input file can read data from a file, such as a `.csv`. The app never changes such data files.

## Notes and the description

The description is a comment at the top of `project.toml`, written like the one above but with `#` in place of `//`. Its first
lines show in the topic's list. For the notes, `docs` names a Markdown page in the project's folder.

Say what the experiment asks, what you expected, and what you found, with the settings and the seed. A later reader, who may
be you, then knows which runs matter.

## Good to know

- **The seed makes a run repeatable.** Chance, such as background noise or random wiring, follows from it. What isn't
  repeatable is what comes from outside: live sources such as a microphone, pulses you fire by hand, and the timing of a
  best-effort run on several computers. To see whether a result holds up, try a few seeds.
- **Save writes `project.toml`, the input files, and the networks you changed.** You can edit the files in another program too, but
  close the project first: the app doesn't notice changes made elsewhere, and could overwrite them.
- **Save as… doesn't copy everything.** It leaves out the notes, the chart layouts and the data files. For a full copy, use **Copy a
  project here…** in a topic.
- **Projects can share data files.** An input file can read one from another project of the topic, as
  `../other-project/pulse.csv`. Moving or renaming that project then breaks this one.
- **A folder with only a `.boo` file is a project too.** The app opens it, and Save writes its `project.toml`.
- **With [git](git.md), commit before you start changing a network.** You can then compare, and go back.
