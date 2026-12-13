"""Only compile and time the trusted, bundled blend example."""
import json
import os
from pathlib import Path
import statistics
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
cc = os.environ.get("CC","gcc")
with tempfile.TemporaryDirectory() as tmp:
    exe = Path(tmp)/("bench.exe" if os.name=="nt" else "bench")
    subprocess.run([cc,"-O3","-std=c11","-DBLEND","examples/stream.c",
                    "tools/benchmark.c","-o",exe],cwd=root,check=True)
    measurements = json.loads(subprocess.check_output([exe],timeout=40))["blend_u32"]
profile = dict(n=1048576, mhz=150, link_gbs=8, memory_gbs=16, launch_us=8,
               cpu_source=subprocess.check_output([cc,"--version"],text=True).splitlines()[0]
                          +" / -O3 / warm median of seven / N=1048576",
               kernels={"blend_u32:3":dict(lanes=1,ii=1,depth=1,
                                         cpu_ns=statistics.median(measurements),
                                         samples_ns=measurements)})
print(json.dumps(profile,indent=2))
