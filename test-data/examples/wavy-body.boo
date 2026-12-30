// A network inside a body written as formulas: a worm-like tube that waves once from head to tail and narrows toward both ends.
//
// In a formula, s goes from 0 at one end of the tube to 1 at the other, and the result is in µm. Update the 3D view (below, on
// the Network page), then make the wave higher (90 instead of 60) or the body thinner (25 instead of 40): a formula that can't be
// read, and every neuron that is no longer inside, is marked in the editor.
(
shape=(tube=(x="600*s", y="60*sin(2*pi*s)", radius="40*sin(pi*s)^0.3")),
neuron_types=[(name=cell, threshold=5 mV, membrane_noise=0 mV, conduction_speed=0.5 m/s)],
populations=[
    (name=head, type=cell, count=20, random=(ball=(center=[60, 35, 0], radius=18))),
    (name=neck, type=cell, count=40, random=(ball=(center=[180, 57, 0], radius=28))),
    (name=middle, type=cell, count=40, random=(ball=(center=[300, 0, 0], radius=28))),
    (name=back, type=cell, count=40, random=(ball=(center=[420, -57, 0], radius=28))),
    (name=tail, type=cell, count=20, random=(ball=(center=[540, -35, 0], radius=18))),
],
connections=[
    (from=head, to=neck, pattern=fan_in, count=4, weight=2),
    (from=neck, to=middle, pattern=fan_in, count=4, weight=2),
    (from=middle, to=back, pattern=fan_in, count=4, weight=2),
    (from=back, to=tail, pattern=fan_in, count=6, weight=2),
    (from=head, to=tail, pattern=one_to_one, weight=1),
],
)
