"""Learned E->E weights between the assemblies, from a saved weights file (`spikes run --save-weights`).

    python seq_weights.py WEIGHTS RECORD_DIR

RECORD_DIR is a recording of the same network (its neurons.arrow gives the neurons' names). Each exc cell's E->E
synapses are split into their connections: the builder makes each connection's synapses onto a cell in ascending
order of the sender's index, so each connection is one ascending run, and connections come in the order the
description lists them. Groups are counted from the last connection (group 0: the last E->E connection, the
sequence layer in the step 9 networks; group 1: the one before, `ee`). For each group: the mean weight from one
assembly to another (A = exc 0-79, B = 80-159, C = 160-239, r = the rest) and the share at 1.4 mV or more.
"""
import sys, struct, numpy as np
import pyarrow.ipc as ipc
def varint(b,i):
    r=s=0
    while True:
        x=b[i]; i+=1; r|=(x&0x7f)<<s; s+=7
        if x<0x80: return r,i
def load(path):
    b=open(path,'rb').read(); assert b[:8]==b'SPKWTS01'; i=8
    seed,i=varint(b,i); n,i=varint(b,i); rows=[]
    for _ in range(n):
        post,i=varint(b,i); syn,i=varint(b,i); pre,i=varint(b,i); w=struct.unpack('<f',b[i:i+4])[0]; i+=4
        rows.append((post,syn,pre,w))
    return rows
rows=load(sys.argv[1]); t=ipc.open_file(sys.argv[2]+'/neurons.arrow').read_all().to_pydict()
name=dict(zip(t['neuron'],t['name'])); pos={n:i for i,n in enumerate(t['neuron'])}
def asm(nid):
    n=name.get(nid,'')
    if not n.startswith('exc-'): return None
    k=int(n[4:]); return 'A' if k<80 else 'B' if k<160 else 'C' if k<240 else 'r'
from collections import defaultdict
per=defaultdict(list)
for post,syn,pre,w in rows:
    if asm(post) and asm(pre): per[post].append((syn,pos[pre],pre,w))
groups=defaultdict(lambda: defaultdict(list)); ngroups=defaultdict(int)   # group index from the end (0 = last = ee_seq) -> (from,to) -> weights
for post,l in per.items():
    l.sort(); g=[[l[0]]]
    for a,b in zip(l,l[1:]):
        (g.append([b]) if b[1]<a[1] else g[-1].append(b))
    for k,grp in enumerate(reversed(g)):
        for _,_,pre,w in grp: groups[k][(asm(pre),asm(post))].append(w)
    ngroups[len(g)]+=1
print("groups per cell:",dict(ngroups))
for k in sorted(groups):
    print(f"group {k} from the end:")
    for pair in [('A','A'),('A','B'),('B','C'),('B','A'),('C','B'),('A','C'),('r','A'),('r','B'),('r','C')]:
        w=groups[k].get(pair,[])
        if w: print(f"   {pair[0]}->{pair[1]}  n={len(w):5d} mean {np.mean(w):.3f}  >=1.4 mV {np.mean(np.array(w)>1.4):.2f}")
