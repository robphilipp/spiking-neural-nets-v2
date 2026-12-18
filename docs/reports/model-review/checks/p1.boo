(
neuron_types=[(name=e, threshold=10 mV)],
synapse_types=[(name=s, weight=0.1)],
populations=[(name=a, type=e, count=50, random=(box=(corner=[0,0,0], size=[100,100,100])))],
connections=[(from=a, to=a, pattern=random, probability=0.0000001, type=s)],
)
