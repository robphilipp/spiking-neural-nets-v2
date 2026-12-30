// A network inside a bent tube, like a body that curves: every neuron has to be inside the shape.
//
// Update the 3D view (below, on the Network page) to see the tube around the neurons, and switch it off with Shape. Move a
// neuron out of it (say end-2 to [330, 90, 0]) and the editor says which neuron is outside, where it is and by how much.
//
// Connections stay inside too: point at one that goes from start to end to see how much longer the way around the bends is.
(
shape=(tube=(points=[[0, 0, 0], [80, 60, 0], [160, 0, 0], [240, -60, 0], [320, 0, 0]], radius=[14, 24, 24, 24, 14])),
neuron_types=[(name=cell, threshold=5 mV, membrane_noise=0 mV, conduction_speed=0.5 m/s)],
populations=[
    (name=start, type=cell, count=12, ring=(center=[0, 0, 0], radius=10, axis=x)),
    (name=bend, type=cell, count=60, random=(ball=(center=[80, 60, 0], radius=22))),
    (name=middle, type=cell, count=30, random=(ball=(center=[160, 0, 0], radius=22))),
    (name=dip, type=cell, count=60, random=(ball=(center=[240, -60, 0], radius=22))),
    (name=end, type=cell, count=12, ring=(center=[320, 0, 0], radius=10, axis=x)),
],
connections=[
    (from=start, to=bend, pattern=fan_in, count=3, weight=3),
    (from=bend, to=middle, pattern=fan_in, count=4, weight=2),
    (from=middle, to=dip, pattern=fan_in, count=4, weight=2),
    (from=dip, to=end, pattern=fan_in, count=6, weight=2),
    (from=start, to=end, pattern=one_to_one, weight=1),
],
)
