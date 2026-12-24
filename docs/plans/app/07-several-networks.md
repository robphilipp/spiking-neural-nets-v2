# 07 Several networks in a project

Status: **N1–N5 done** (2026-12-24).

A project has one network and several input files. This plan lets it have several networks too, so that small changes
to a network can be compared on the same inputs. Some projects already keep more than one `.boo` file
(`thought-attractors`, `ring-jitter`, `engram-ei/variants`), but the app opens only the one `project.toml` names.

**The rule:** every network listed works with every input file listed. A network that needs its own inputs belongs in
its own project.

## The project file

```toml
networks = ["network.boo", "network-linked.boo", "network-facilitating.boo"]
selected_network = "network.boo"
```

- `networks`: `.boo` files inside the project folder (subfolders are fine), in the order shown. Listed by hand, so
  scratch files stay out.
- `selected_network`: the project's usual network, one of `networks`. Default: the first.
- `network = "network.boo"` stays valid, and means a list of one. Giving both `network` and `networks` is an error.
  A project with one network is still written as `network = …`, so existing files don't change.
- `[[views]]` needs no change: its `network` is already a pattern, matched against the network in use.

## Descriptions

A `.boo` file can start with a documentation block, as `project.toml` and input files do, with `//` comments:

```
// @doc[start]
// # Linked thoughts
//
// `network.boo` plus weak links from each cluster k to cluster k+3: a train of thought.
// @doc[end]
```

`extractDoc` accepts only `#` comments today, and learns `//`. The list shows the block's heading and first
paragraph. Without a block, it shows the file's opening `//` comment, which many variants already have; without
either, the file name alone.

## Opening a project

The dialog shown when a project opens (`OpenProjectDialog`: run it or edit its network, with which input file) gets
the list of networks, above the input files. There is no second dialog.

- Shown each time, when there is more than one network. The last one used is preselected, so Enter continues.
- The chosen network's full description is shown beside the list.
- **Run** and **Edit network** both act on the chosen network.
- The last one used is remembered on this computer, by folder. It isn't written to `project.toml`, so choosing a
  network doesn't leave the project with unsaved changes. `selected_network` is used the first time.

## Switching on the Run page

A network selector beside the input file's, shown when there is more than one. Switching stops the run and rebuilds
with the same input file, seed and run settings. The chart layout follows from `[[views]]`.

An unsaved layout draft belongs to the layout in use, and is dropped when that changes. So switching warns first when
the layout is "modified" and the other network has a different one. A network with errors isn't switched to: the one
before stays in use.

## Holding several networks

The app holds one network's text (`description` in the session store, `savedDescription` in the project store), and
Save writes it to `project.network`. Switching would lose unsaved edits, or worse, save one network's text into
another's file. So the project store holds every network's text and its last saved text, by file name, as it does
for input files. "Unsaved changes" covers all of them. Save writes only the ones changed in the app: the others may
have been edited elsewhere (a generator script, say) since the project was opened.

- **In use or selected:** `project.network` keeps meaning the network in use, so everything that reads it now
  (`viewFor`, Save, `launch.ts`) keeps working. `selected_network` is separate: it is what `project.toml` says, and
  switching doesn't change it or count as an unsaved change.
- **On a switch:** the session store's `description` (what the Network page edits) goes back to the project store
  under the old file's name. Then the new text is loaded with `networkLoaded()`, which clears what was applied, and
  the network is rebuilt. Skipping the first step would lose edits not yet applied.

A listed network whose file is missing is shown in the list with the reason, and the others still open. One that
doesn't parse says so when it's run, and is opened in the editor with its errors marked, as now.

## Checking the rule

- **In the app:** an input source that matches no neurons is already reported for the network in use. That stays.
- **In the tests:** `crates/spikes-session/tests/input_file.rs` resolves every sample input file against its
  project's one network. It also resolves the listed ones against the other listed networks. Golden files stay for
  the selected network only.

This shows that a pair runs, not that it's a useful experiment. Variants should keep the same population and set
names, since input files and chart layouts pick neurons by them.

## Writing the variants

**Decided (2026-12-24): each network is a full copy.** Networks stay independent: changing one never changes
another, so a variant's results stay reproducible, and each file works with everything that reads a `.boo` file.

The cost is that a fix has to be repeated in each copy. If that becomes a nuisance, a follow-on can compare networks
and merge chosen changes from one into others. The files would still be full copies.

A `base="network.boo"` in the language, holding only a variant's changes, was considered and not chosen: a change to
the base would silently change every network built on it.

A generator script (as in `ring-jitter`) remains the way to make sweeps.

## Steps

| Step | What | Done when |
| --- | --- | --- |
| N1 | `networks` and `selected_network` in `project.ts`; `//` doc blocks and the opening-comment fallback | Unit tests: both forms round-trip; errors name the key |
| N2 | The project store and saving hold several networks | Edits to two networks survive switching, and each is saved to its own file |
| N3 | The list in the open dialog; the last one used is remembered | e2e: choose a network, run it, reopen, and it's preselected |
| N4 | The Run page's selector | e2e: switching rebuilds with the same input file and seed, and warns about unsaved layout changes |
| N5 | The all-pairs test; `thought-attractors` and `ring-jitter` list their networks, with descriptions; user docs | The engine test covers every listed pair |
| Later | Show the differences between networks, and merge chosen changes | If repeating fixes becomes a nuisance |

N1 comes first; N2 comes before N3 and N4, which would otherwise lose edits.

`engram-ei` isn't converted here. Its variants were made for particular steps and inputs, so by the rule it should
be split into several projects (its own decision).
