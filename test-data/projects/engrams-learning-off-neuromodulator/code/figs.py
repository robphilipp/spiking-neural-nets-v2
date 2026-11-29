"""Draws the charts in docs/img/ from the files in data/ (needs matplotlib).

    python3 figs.py            # writes ../docs/img/*.png
    python3 figs.py OUT_DIR

Colours: the three networks use fixed categorical hues (this project blue, engrams orange, engram-soft-stdp aqua);
the noise levels use one blue ramp, light to dark, since noise is an ordered quantity.
"""
import math, os, sys
import matplotlib; matplotlib.use("Agg")
import matplotlib.pyplot as plt
from analysis import HERE, load, series, mean_weights
IMG = sys.argv[1] if len(sys.argv) > 1 else os.path.join(HERE, "..", "docs", "img")
TXT="#191919"; TXT2="#666666"; GRID="#e6e6e6"
plt.rcParams.update({"font.size":9,"axes.edgecolor":"#bbbbbb","axes.labelcolor":TXT2,"xtick.color":TXT2,"ytick.color":TXT2,
  "axes.titlecolor":TXT,"axes.titlesize":10,"axes.spines.top":False,"axes.spines.right":False,"lines.linewidth":2,
  "legend.frameon":False,"figure.facecolor":"#ffffff","axes.facecolor":"#ffffff","savefig.facecolor":"#ffffff"})
NET={"engrams (learning on, stdp_hard)":load("engrams.json"),
     "engram-soft-stdp":load("engram-soft-stdp.json"),
     "learning off (this project)":load("learning-off.json")}
COL={"learning off (this project)":"#257de0","engrams (learning on, stdp_hard)":"#f47230","engram-soft-stdp":"#00b894"}
ORDER=["learning off (this project)","engrams (learning on, stdp_hard)","engram-soft-stdp"]
DRAW=["engrams (learning on, stdp_hard)","engram-soft-stdp","learning off (this project)"]
FILES=[("no noise","learn-and-recall.inputs.toml"),("2.5 Hz noise per pixel","learn-and-recall-some-noise.inputs.toml"),("5 Hz noise per pixel","learn-and-recall-noisy.inputs.toml")]
def style(ax,xlabel=True):
    ax.grid(axis="y",color=GRID,lw=0.8); ax.set_axisbelow(True)
    if xlabel: ax.set_xlabel("simulated time (s)")
    ax.set_xlim(30,202)
# 1. recall over time: accuracy row, lead row, a column per noise level
fig,axs=plt.subplots(2,3,figsize=(12,6.2),sharex=True)
for j,(title,fn) in enumerate(FILES):
    for name in DRAW:
        xs,acc,lead=series(NET[name][fn])
        axs[0,j].plot(xs,acc,color=COL[name],marker="o",ms=4,label=name)
        axs[1,j].plot(xs,lead,color=COL[name],marker="o",ms=4,label=name)
    axs[0,j].set_title(title); axs[0,j].set_ylim(0,105); axs[1,j].axhline(0,color="#999",lw=0.8)
    axs[1,j].set_ylim(-40,180)
    for i in range(2):
        style(axs[i,j],xlabel=(i==1)); axs[i,j].axhspan(-100 if i else 0,0 if i else 16.7,color="#f3f3f3",lw=0)
axs[0,0].set_ylabel("right engram wins (%)"); axs[1,0].set_ylabel("lead over runner-up\n(spikes per presentation)")
axs[0,0].text(198,19,"chance (1 in 6)",ha="right",va="bottom",color=TXT2,fontsize=8)
h,l=axs[0,0].get_legend_handles_labels(); o=[l.index(n) for n in ORDER]; h=[h[i] for i in o]; l=[l[i] for i in o]; fig.legend(h,l,loc="upper center",ncol=3,bbox_to_anchor=(0.5,1.0))
fig.suptitle("Recall after training (36 s): 14.4 s bins, seeds 1–4",y=0.94,x=0.5,color=TXT,fontsize=10)
plt.tight_layout(rect=(0,0,1,0.9)); plt.savefig(f"{IMG}/recall-over-time.png",dpi=130); plt.close()
# 2. weights: other-pixel (solid) and own-pixel (dashed), averaged over engrams and seeds
fig,axs=plt.subplots(1,3,figsize=(12,3.6),sharey=True)
for j,(title,fn) in enumerate(FILES):
    for name in DRAW:
        rs=NET[name][fn]; pts=[mean_weights(rs,i) for i in range(len(rs[0]["weights"]))]
        xs=[p[0] for p in pts]; own=[p[1] for p in pts]; oth=[p[2] for p in pts]
        axs[j].plot(xs,oth,color=COL[name],label=name); axs[j].plot(xs,own,color=COL[name],ls=(0,(4,2)),lw=1.5)
    axs[j].axvline(36,color="#999",lw=0.8,ls=":"); axs[j].text(37,0.03,"teacher stops",color=TXT2,fontsize=8)
    axs[j].set_title(title); style(axs[j]); axs[j].set_xlim(0,202); axs[j].set_ylim(0,1.3)
axs[0].set_ylabel("mean weight (mV)")
axs[0].text(4,1.23,"dashed: the symbol's own pixels",fontsize=8,color=TXT2); axs[0].text(4,0.27,"solid: all other pixels",fontsize=8,color=TXT2)
h,l=axs[0].get_legend_handles_labels(); o=[l.index(n) for n in ORDER]; h=[h[i] for i in o]; l=[l[i] for i in o]; fig.legend(h,l,loc="upper center",ncol=3,bbox_to_anchor=(0.5,1.02))
plt.tight_layout(rect=(0,0,1,0.9)); plt.savefig(f"{IMG}/weights.png",dpi=130); plt.close()
# 3. noise tolerance with learning off: lead over time at 0..20 Hz (sequential blue)
G=load("learning-off.json"); H=load("learning-off-high-noise.json")
lev=[("none",G["learn-and-recall.inputs.toml"]),("2.5 Hz",G["learn-and-recall-some-noise.inputs.toml"]),("5 Hz",G["learn-and-recall-noisy.inputs.toml"]),
     ("10 Hz",H["noise-10hz.inputs.toml"]),("20 Hz",H["noise-20hz.inputs.toml"])]
RAMP=["#84b9f3","#519ced","#2370cd","#1757ac","#0e3d7e"]
fig,ax=plt.subplots(1,1,figsize=(7,3.6))
for (name,rs),c in zip(lev,RAMP):
    xs,acc,lead=series(rs); ax.plot(xs,lead,color=c,marker="o",ms=4,label=name)
ax.set_ylabel("lead over runner-up (spikes per presentation)"); ax.set_ylim(0,175); style(ax)
ax.set_title("Learning off: margin at each noise level (accuracy 99–100% in every bin)")
ax.legend(loc="lower left",fontsize=8,ncol=5,title="noise per pixel",alignment="left")
plt.tight_layout(); plt.savefig(f"{IMG}/noise-tolerance.png",dpi=130); plt.close()
E=load("engrams-high-noise.json")
HI=[("10 Hz noise per pixel",E["noise-10hz.inputs.toml"],H["noise-10hz.inputs.toml"]),("20 Hz noise per pixel",E["noise-20hz.inputs.toml"],H["noise-20hz.inputs.toml"])]
fig,axs=plt.subplots(2,2,figsize=(9.5,5.6),sharex=True)
for j,(title,er,gr) in enumerate(HI):
    for name,rs in [("engrams (learning on, stdp_hard)",er),("learning off (this project)",gr)]:
        xs,acc,lead=series(rs); axs[0,j].plot(xs,acc,color=COL[name],marker="o",ms=4,label=name); axs[1,j].plot(xs,lead,color=COL[name],marker="o",ms=4,label=name)
    axs[0,j].set_title(title); axs[0,j].set_ylim(0,105); axs[1,j].set_ylim(-70,180); axs[1,j].axhline(0,color="#999",lw=0.8)
    for i in range(2): style(axs[i,j],xlabel=(i==1)); axs[i,j].axhspan(-100 if i else 0,0 if i else 16.7,color="#f3f3f3",lw=0)
axs[0,0].set_ylabel("right engram wins (%)"); axs[1,0].set_ylabel("lead over runner-up\n(spikes per presentation)")
h,l=axs[0,0].get_legend_handles_labels(); fig.legend(h[::-1],l[::-1],loc="upper center",ncol=2,bbox_to_anchor=(0.5,1.0))
plt.tight_layout(rect=(0,0,1,0.93)); plt.savefig(f"{IMG}/high-noise.png",dpi=130); plt.close()
# 4. the gate: modulator concentration and plasticity factor around 36 s, computed from the model's formula (a sum of
#    pulses, each decaying with the clearance time), with the settings in network.boo and the gate source
CLR=500.0; PER=50.0; LAT=1.0
ts=[35.8+i*0.0005 for i in range(int((37.0-35.8)/0.0005)+1)]
def conc(t):
    ms=t*1000; c=0; k=0
    while True:
        tk=36000+k*PER+LAT
        if tk>ms: break
        c+=math.exp(-(ms-tk)/CLR); k+=1
    return c
cs=[conc(t) for t in ts]; fac=[max(0,1-c) for c in cs]
fig,axs=plt.subplots(3,1,figsize=(8,5.2),sharex=True,gridspec_kw={"height_ratios":[0.7,1.4,1]})
axs[0].vlines([36+k*0.05 for k in range(int(1.0/0.05)+1)],0,1,color="#257de0",lw=1.5); axs[0].set_yticks([]); axs[0].set_ylabel("gate\nspikes")
axs[0].axvspan(35.8,36.0,color="#fde4d6",lw=0); axs[0].text(35.81,0.5,"teacher on",fontsize=8,color=TXT2,va="center")
axs[1].plot(ts,cs,color="#257de0"); axs[1].axhline(1,color="#999",lw=0.8,ls="--"); axs[1].text(36.95,1.4,"c = 1: learning fully off",ha="right",fontsize=8,color=TXT2)
axs[1].set_ylabel("consolidate\nconcentration c")
axs[2].plot(ts,fac,color="#257de0"); axs[2].set_ylim(-0.05,1.1); axs[2].set_ylabel("STDP scale\nmax(0, 1 − c)")
axs[2].set_xlabel("simulated time (s)")
for a in axs: a.grid(axis="y",color=GRID,lw=0.8); a.set_axisbelow(True); a.set_xlim(35.8,37.0)
axs[0].spines["left"].set_visible(False)
fig.suptitle("How the gate switches learning off at 36 s",color=TXT,fontsize=10)
plt.tight_layout(); plt.savefig(f"{IMG}/gate.png",dpi=130); plt.close()
print("wrote charts to", os.path.abspath(IMG))
