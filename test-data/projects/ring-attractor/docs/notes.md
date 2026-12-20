# Ring attractor: notes

A network with a set of attractors, and inputs that move it between them. There are eight discrete states around a
ring, plus a quiet state. It can **hold** a state, be **set** to any state, be **stepped** one state around the ring,
**turn** continuously while a command is held, and be switched **off**.

![The three input files on seed 1, 2 shards](figures/runs.png)

*Each panel: every state cell (state 0 at the bottom, coloured by state). The ccw shift cells are below the states,
the cw shift cells above them, and the inhibitory pool on top. Top: set 0, set 3, set 6, off. Middle: set 0, four
50 ms cw commands, two ccw. Bottom: set 2, cw held 2–3.5 s, ccw held 5–6 s.*

## The network

`network.boo` is written by `code/make_network.py`. Change the parameters there; every one can be overridden from
the environment, e.g. `W_EE=1.2 python3 code/make_network.py /tmp/p`.

| Population | Cells | Role |
| --- | --- | --- |
| `state0` … `state7` | 20 excitatory each | The attractors: balls evenly spaced on a 1 mm ring |
| `cw0` … `cw7`, `ccw0` … `ccw7` | 10 each | Shift cells: `cw<k>` drives state k+1, `ccw<k>` drives state k−1 |
| `local0` … `local7` | 6 inhibitory each | Switch state k off as it hands over |
| `inh` | 40 inhibitory | The shared pool: one state at a time |

The neurons are conductance-like. They rest at −65 mV, fire at −50 mV, and have reversal potentials of 0 mV and
−75 mV. Inhibition grows as a cell depolarizes, so the pool can hold a competing state down. Background (Poisson,
1 kHz × 0.6 mV) reaches the state cells and the pool, but not the shift cells.

The connections, and why each is there:

1. **state k → state k, slow (NMDA-like, 100 ms), 1.05.** A state keeps itself on. The slow current carries the
   activity across the gaps between spikes, so the on state fires steadily at about 50 Hz and does not burst.
2. **states → pool (p 0.5), pool → states, pool → pool.** Winner-take-all: the on state drives the pool, and the pool
   holds the other states silent.
3. **state k → cw k, ccw k, slow (100 ms), 1.3.** On its own this is below threshold. It is slow so that only a state
   that has been on for a while can drive a step (below).
4. **command → every cw (or ccw) cell, 1 kHz × 0.9 mV.** On its own this is also below threshold. Only the shift cells
   of the on state see both drives, so only they fire.
5. **cw k → state k+1, ccw k → state k−1, 2.0.** The step.
6. **cw k, ccw k → local k → state k, slow (GABA-B-like, 200 ms), 3.0.** This is the hand-over. When a state passes
   the activity on, it is switched off, and it stays off for longer than its own 100 ms recurrent current lasts. So
   the state moves rather than spreads.

## The inputs

| File | What it does | Decoded sequence (seed 1) |
| --- | --- | --- |
| `set-and-hold` | Set 0 at 1 s, set 3 at 3 s, set 6 at 5 s, off (a 400 ms kick to the pool) at 7 s | `- 0 3 6 -` |
| `step` | Set 0 at 1 s; a 50 ms cw command at 2, 3, 4 and 5 s; ccw at 6 and 7 s | `- 0 1 2 3 4 3 2` |
| `turn` | Set 2 at 1 s; cw held 2–3.5 s; ccw held 5–6 s | `- 2 → … → 3`, then `3 → … → 7` |

`code/states.py RUN_DIR [--bin ms]` decodes a recording. Per bin it prints each state's rate and the shift cells' and
the pool's rates. A bin's winner is a state above 20 Hz and at least twice the next state; `-` means quiet and `?`
means unclear. Last it prints the sequence of winners. `code/plot_runs.py` draws the figure above.

## Results

- **Step:** the decoded sequence is `-0123432` on seeds 1–4, and on 2 shards.
- **Set-and-hold:** `-036-` on seeds 1, 3 and 4. On seed 2 a state ignited by itself about 1 s after the off command
  (`-036-7`). After off, every state's NMDA-like current has decayed, so the network sits close to the edge of
  ignition at `W_EE` = 1.05: at 1.1 a state sometimes ignites, and at 1.2 one usually does.
- **Turn:** a held command moves the bump about one state per 100 ms (8–10 states per second). In 1.5 s it goes more
  than once around the ring. It stops where it is when the command ends (`3` at 3.5 s and `7` at 6 s on seed 1). How
  far it turns depends on how long the command is held, so the network integrates its input, as a head-direction
  circuit integrates angular velocity. The speed varies a little from seed to seed (seed 4 ended at 6 rather than 7),
  and the bump is briefly shared by two neighbouring states at each hand-over.

## What it took (the tuning, in order)

1. **Integrator neurons (floored at −10 mV) did not work.** Every state was on and drifting: the inhibition stops
   acting once the potential reaches the floor. Neurons with reversal potentials fixed it.
2. **Holding needed a narrow recurrent weight.** At 1.2 a state lasts, but after off one ignites spontaneously. At
   1.6 states ignite by themselves, and at 2.2 they run away. Off needed 400 ms rather than 200 ms to outlast the
   slow current. That gave `-036-`.
3. **Fast state → shift drive could not be made selective.** If it is strong enough to reach threshold together with
   the command, a state drives its shift cells by itself (drift). If it is weaker, the command alone fires the shift
   cells of every state at once, in a synchronous volley that kicks every state and then the pool. At the edge
   between the two, each newly ignited state passed the command straight on, and a wave went around the ring.
   Making the state → shift synapse slow (100 ms) fixed this. Its drive is then a steady level that builds over about
   100 ms: a state that has been on sits just below threshold, and a state that has just ignited cannot yet pass the
   command on.
4. **The incumbent came back.** With fast local inhibition, the next state ignited during the command, but state k
   reignited once the command ended: its own 100 ms recurrent current outlasted the inhibition. A slow (200 ms)
   local → state synapse keeps it off until its current has decayed.
5. **A strong set kick fired its state's shift cells** (both directions) through the slow drive, stepping it at once.
   A set at 1.5 mV rather than 2 mV, and `W_EE` at 1.05 rather than 1.1, gave `-0123432`.

## How realistic

- **Discrete attractors held by recurrent excitation through NMDA-like currents, and competing through shared
  inhibition:** the standard model of persistent activity in working memory (Wang 2001). Real circuits, though, are
  continuous rings or large assemblies, not eight pools of 20 cells.
- **Conjunctive shift cells driven by the current state and a velocity command:** the mechanism of head-direction
  models (Skaggs et al. 1995; Zhang 1996). In the fly's central complex, P-EN neurons play this role.
- **Slow state → shift drive (NMDA on the shift cells) and slow hand-over inhibition (GABA-B):** both receptors exist
  with these time constants. Using them for this purpose is a design choice, not a measured circuit.
- **Synapses all-to-all within the small pools, with no learning:** the wiring is built by hand.

## Next steps

- A finer ring (16–32 states, or a continuous ring with distance-dependent weights) should turn more smoothly. The
  speed of turning could then be set by the command's strength, as angular velocity is in head-direction cells.
- Learn the shift connections with STDP from a teacher that steps the ring, rather than wiring them by hand.
- Widen the margin on spontaneous ignition after off. Adaptation, or a slightly stronger background drive onto the
  pool, are candidates.
