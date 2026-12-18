import sys
import pyarrow as pa, pyarrow.ipc as ipc
def rd(d):
    with pa.memory_map(d+"/spikes.arrows") as s: t=ipc.open_stream(s).read_all()
    return sorted(zip(t.column(0).to_pylist(), t.column(1).to_pylist()))
a,b=rd(sys.argv[1]),rd(sys.argv[2]); print(len(a),len(b),a==b)
