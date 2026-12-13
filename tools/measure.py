"""Compile the bundled C kernels only, without link-time optimization."""
import json
import os
from pathlib import Path
import statistics
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
cc = os.environ.get("CC", "gcc")
with tempfile.TemporaryDirectory() as tmp:
    exe = Path(tmp) / ("bench.exe" if os.name == "nt" else "bench")
    subprocess.run([cc, "-O3", "-std=c11", "examples/kernels.c", "tools/benchmark.c", "-o", exe],
                   cwd=root, check=True)
    samples = json.loads(subprocess.check_output([exe], timeout=60))
profile = json.loads((root / "examples/design.json").read_text())
profile["cpu_source"] = subprocess.check_output([cc, "--version"], text=True).splitlines()[0] + " · -O3 · median of 7 warm runs at N=1048576"
for key, row in profile["kernels"].items():
    data = samples[key.split(":")[0]]
    row["cpu_ns"] = statistics.median(data)
    row["samples_ns"] = data
print(json.dumps(profile, indent=2))
