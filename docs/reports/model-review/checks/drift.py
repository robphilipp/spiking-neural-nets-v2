import numpy as np
rng=np.random.default_rng(1)
Ap,tp,Am,tm=0.02,20.,0.012,40.
def sim(rpre,rpost,T=4000000.):
    # engine rule: presynaptic-centred nearest neighbour
    pre=np.cumsum(rng.exponential(1e3/rpre,int(T*rpre/1e3*1.2)+10)); pre=pre[pre<T]
    post=np.cumsum(rng.exponential(1e3/rpost,int(T*rpost/1e3*1.2)+10)); post=post[post<T]
    ev=sorted([(t,0) for t in pre]+[(t,1) for t in post])
    dw=0; t0=0; now=0; last=None
    for t,k in ev:
        t0*=np.exp(-(t-now)/tp); now=t
        if k==0:
            if last is not None: dw-=Am*np.exp(-(t-last)/tm)
            t0+=1
        else:
            dw+=Ap*t0; t0=0; last=t
    return dw/(T/1e3)
for r in [4,8,12.5,16,30,60]:
    th=r*10*( Ap*tp/(1+r*tp/1e3) - Am*tm/(1+r*tm/1e3))/1e3
    print(r, round(sim(10,r),5), round(th,5))
