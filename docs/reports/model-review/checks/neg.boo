(
neuron_types=[(name=e, threshold=10 mV, decay_time=20 ms, refractory_period=2 ms)],
synapse_types=[(name=s, weight=0.5, learning=dep)],
neurons=[(name=a, type=e, position=[0,0,0]), (name=b, type=e, position=[10,0,0])],
connections=[(from=a, to=b, type=s)],
learning_rules=[(name=dep, rule=stdp_hard, potentiation=0.0, potentiation_time=20 ms, depression=0.05, depression_time=40 ms)],
)
