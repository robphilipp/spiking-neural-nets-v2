import sys
import pyarrow as pa, pyarrow.ipc as ipc, numpy as np
d=sys.argv[1]
with pa.memory_map(d+"/membrane.arrows") as s: t=ipc.open_stream(s).read_all()
print(t.schema)
mv=t.column("mv").to_numpy() if "mv" in t.column_names else None
print(len(mv), "frac at floor(-10)", np.mean(mv<=-9.999), "frac<0", np.mean(mv<0), "mean",mv.mean(), "pct", np.percentile(mv,[1,5,25,50,75,95,99]))
