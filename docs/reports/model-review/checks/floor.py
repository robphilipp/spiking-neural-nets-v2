import math
def kern(tm,ts,t):
    r=1/tm-1/ts; return (math.exp(-t/ts)-math.exp(-t/tm))/r
def run(steps,T=60,tm=10,ta=100,a=3,umin=-10):
    u=umin; I=-a/ta; dt=T/steps
    for _ in range(steps):
        u=max(umin,u*math.exp(-dt/tm)+I*kern(tm,ta,dt)); I*=math.exp(-dt/ta)
    return u
for s in [1,2,5,20,200,2000]: print(s, round(run(s),3))
# noise variance vs event interval
for D in [0.1,1,5,10,20,50]:
    tm=20; v=math.exp(-2*D/tm)*D/(1-math.exp(-2*D/tm)); print("Delta",D,"var/(sigma^2)",round(v,3),"exact",tm/2)
