"""Learned E->E weights between the assemblies, from a saved weights file (`spikes run --save-weights`).

    python seq_weights.py WEIGHTS [RECORD_DIR]

Each exc cell's E->E synapses are split into their connections, which come in the order the description lists them.
A weights file in the current format (SPKWTS02) names every synapse's neurons and connection. An older one (SPKWTS01)
has neither, so it needs RECORD_DIR, a recording of the same network (its neurons.arrow gives the neurons' names); the
connections are then found from the builder's order: each connection's synapses onto a cell are in ascending order of
the sender's index, so each connection is one ascending run. Groups are counted from the last connection (group 0: the last E->E connection, the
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
    """(post, synapse, pre, weight) per synapse; SPKWTS02 and 03 also give each synapse's connection (else None).
    SPKWTS03 also saves each synapse's equilibrium and the neurons' intrinsic shifts, which this skips."""
    b=open(path,'rb').read(); i=8
    if b[:8] in (b'SPKWTS02',b'SPKWTS03'):
        v3=b[:8]==b'SPKWTS03'
        seed,i=varint(b,i); n,i=varint(b,i); names=[]
        for _ in range(n):
            k,i=varint(b,i); names.append(b[i:i+k].decode()); i+=k
        n,i=varint(b,i)
        for _ in range(n): _,i=varint(b,i)
        n,i=varint(b,i); rows=[]; syn={}
        for _ in range(n):
            post,i=varint(b,i); pre,i=varint(b,i); c,i=varint(b,i); w=struct.unpack('<f',b[i:i+4])[0]; i+=8 if v3 else 4
            k=syn.get(post,0); syn[post]=k+1
            rows.append((names[post],k,names[pre],w,c))
        return rows,None
    assert b[:8]==b'SPKWTS01', 'not a weights file'
    seed,i=varint(b,i); n,i=varint(b,i); rows=[]
    for _ in range(n):
        post,i=varint(b,i); syn,i=varint(b,i); pre,i=varint(b,i); w=struct.unpack('<f',b[i:i+4])[0]; i+=4
        rows.append((post,syn,pre,w,None))
    t=ipc.open_file(sys.argv[2]+'/neurons.arrow').read_all().to_pydict()
    return rows,t
def main():
    rows,t=load(sys.argv[1])
    if t is None:   # names in the file; neurons are their own names, and positions come from the names' order
        order=sorted({r[0] for r in rows}|{r[2] for r in rows},key=lambda n:(n.split('-')[0],int(n.split('-')[1]) if n.split('-')[-1].isdigit() else -1))
        name={n:n for n in order}; pos={n:i for i,n in enumerate(order)}
    else:
        name=dict(zip(t['neuron'],t['name'])); pos={n:i for i,n in enumerate(t['neuron'])}
    def asm(nid):
        n=name.get(nid,'')
        if not n.startswith('exc-'): return None
        k=int(n[4:]); return 'A' if k<80 else 'B' if k<160 else 'C' if k<240 else 'r'
    from collections import defaultdict
    per=defaultdict(list)
    for post,syn,pre,w,c in rows:
        if asm(post) and asm(pre): per[post].append((syn,pos[pre],pre,w,c))
    groups=defaultdict(lambda: defaultdict(list)); ngroups=defaultdict(int)   # group index from the end (0 = last = ee_seq) -> (from,to) -> weights
    for post,l in per.items():
        l.sort(); g=[[l[0]]]
        for a,b in zip(l,l[1:]):
            new=b[4]!=a[4] if b[4] is not None else b[1]<a[1]   # another connection: named, or the ascending run restarts
            (g.append([b]) if new else g[-1].append(b))
        for k,grp in enumerate(reversed(g)):
            for _,_,pre,w,_ in grp: groups[k][(asm(pre),asm(post))].append(w)
        ngroups[len(g)]+=1
    print("groups per cell:",dict(ngroups))
    for k in sorted(groups):
        print(f"group {k} from the end:")
        for pair in [('A','A'),('A','B'),('B','C'),('B','A'),('C','B'),('A','C'),('r','A'),('r','B'),('r','C')]:
            w=groups[k].get(pair,[])
            if w: print(f"   {pair[0]}->{pair[1]}  n={len(w):5d} mean {np.mean(w):.3f}  >=1.4 mV {np.mean(np.array(w)>1.4):.2f}")


if __name__ == "__main__":
    main()
