# AccelScope

Screen C and C++ loops for FPGA offload. Compare CPU time with the cost of launching, transferring data and running a proposed pipeline. Reports are standalone HTML (Traditional Chinese) and JSON.

[繁體中文快速入門](README.zh-TW.md)

## AccelScope 0.3 — from a C loop to a streaming FPGA core

The [architecture explorer](EXPLORER.md) generates synthesizable SystemVerilog, checks it with Yosys SAT and routes the datapath in an iCE40 HX8K timing harness. The included experiment compares 12 hardware variants across 30 schedules. It identifies which designs can meet the clock and whether offloading still makes sense after transfers.

The generated streaming interface supports ready/valid backpressure, partial groups, packet boundaries and synchronous reset. Download the repository and open [the explorer](reference/index.html) or [the waveform replay](reference/replay.html) locally. Jump to a stall or reset and step through the first 128 cycles of any design.

![Eight-lane output held stable under backpressure](docs/stream.png)

```sh
python -m pip install -r requirements.txt
npm ci --ignore-scripts
cargo run --release --locked -- explore examples/stream.c examples/stream.json blend_u32:3 build/search
node tools/check-flow.mjs build/search
python -m pip install yowasp-yosys==0.71.0.0.post1285
node tools/check-stream.mjs build/search
```

Open `build/search/index.html`. The example checks need GCC and G++ with C++17. The stream check generates `build/search/replay.html`. For the simple software screening example below, no HDL tools are required.

## Try the example

With stable Rust 1.85+ and Cargo, run from the repository root.

```sh
cargo run --release --locked -- demo demo-report
```

Open `demo-report/index.html`. The example embeds a checked-in Clang scan, CPU samples and synthesis evidence. It requires no Python or FPGA. Choose a new output directory each time.

At 1,048,576 iterations, these results use the bundled CPU measurements and **hypothetical** schedules at 250 MHz with an 8 GB/s host link, 64 GB/s of board bandwidth and 8 µs launch time.

| Kernel | Host transfers | 4× link | Already resident |
|---|---:|---:|---:|
| add_u32 | 0.075× | 0.209× | 0.514× |
| mix_u32 | 0.256× | 0.711× | 1.746× |
| dot_u16 | 0.150× | 0.368× | 0.714× |

For mix_u32, moving a batch both ways would require about **62.44 GB/s** of effective host bandwidth to match this CPU. Consider chaining stages on the device. For addition and dot product the proposed schedule already loses before host transfers. These estimates have not been validated on a board. Different clocks, schedules, cache conditions and bus traffic will change the outcome.

## Analyze your own translation unit

Python 3.10+ with libclang is required for live parsing. Set ACCELSCOPE_PYTHON to the interpreter path if needed. Supply your own include paths and macros directly after the positional arguments, for example `-Iinclude -DSIZE=128 -std=c++20`.

```sh
python -m pip install -r requirements.txt
cargo build --release --locked
target/release/accelscope scan examples/kernels.c
target/release/accelscope init examples/kernels.c my-design.json
# Edit the new profile before interpreting results
target/release/accelscope analyze examples/kernels.c my-design.json my-report
```

Only analyze source and headers you trust. Parsing reads includes and does not compile or execute your program. The tool uses the host ABI. It does not load a compilation database. The report contains identifiers, file names and your CPU source label. Review before sharing.

### Input contract

- `n` is a scenario iteration count for all selected loops. It is not inferred from source. The sweep uses powers of two up to 2^26 plus the selected N.
- `mhz`, `link_gbs`, `memory_gbs` and `launch_us` are target clock, effective host and on-board bandwidth in decimal GB/s, and dispatch overhead. The supplied settings are illustrative.
- Each kernel key is function:line, with a column suffix for collisions. Rescan after edits. Keys are not content hashes.
- `lanes` counts elements issued together, `ii` is cycles per group and `depth` is cycles until the first output. Set these from your own design. Include reduction drain latency. Generated values of 1 are placeholders.
- Set `cpu_ns` to measured nanoseconds **per iteration** and describe the source in `cpu_source`. Null leaves speedup and parity unavailable. Optional `samples_ns` preserves measurements. CPU time scales linearly here, including away from the calibration point.

### Timing model

Each unique direct array contributes its element width once per direction per iteration. A recognized unsigned reduction returns one scalar per batch. Aliasing is assumed absent across distinct arguments. For N iterations, total traffic B bytes and link multiplier M, times are in µs.

```text
cycles   = depth + (ceil(N / lanes) - 1) * ii
device   = max(cycles / mhz, B / (1000 * memory_gbs))
transfer = B / (1000 * link_gbs * M)   [zero in resident mode]
total    = launch_us + transfer + device
cpu      = N * cpu_ns / 1000
speedup  = cpu / total
break_even_gbs = B / (1000 * (cpu - launch_us - device))
```

The parity field is null if the denominator is nonpositive or CPU time is unavailable. First win is the first sampled size above 1×. Compute and board traffic overlap ideally. Host traffic does not overlap device work. Resident mode excludes initial placement and final retrieval. No pin, BRAM, routing, timing closure, arbitration or resource feasibility checks are implied.

### PYNQ board smoke evidence

Z2 and ZU PYNQ boards have been checked with their bundled `base.bit` overlays:

- Z2: XC7Z020, PYNQ 2.5, two CPUs; a 1,048,576-item benchmark had a 95.13 ms median over five rounds.
- ZU: PYNQ-ZU RevB, XCZU5EG, PYNQ 3.0.1, four CPUs; a 1,048,576-item benchmark had a 39.30 ms median over five rounds.

Run `python tools/pynq-board-test.py --output board-test.json` on a PYNQ board to reproduce the overlay-load and CPU smoke check. Raw checked-in evidence is in `reference/pynq-board-smoke.json`. This is board connectivity and overlay verification, not validation of an AccelScope-generated custom overlay or DMA datapath.

### Supported subset

The libclang frontend walks ordinary for loops in the primary file. It recognizes simple zero-based unit-stride direct accesses and a limited unsigned += reduction. It flags shifted indices, indirection, hidden calls, branching and other uncertain patterns for review. This is a syntactic heuristic, not a dependence proof. C++ templates, hidden side effects, aliases, macros, shared state, multiple nested scopes and complex expressions can be missed or misclassified. Inspect each candidate before using its estimates. Operator counts are descriptive, never a resource estimate.

## Reproduce the evidence

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
python tools/measure.py > local.json
target/release/accelscope analyze examples/kernels.c local.json local-report
npm ci --ignore-scripts
npm run rtl
node tools/negative.mjs
```

Use a UTF-8 shell for redirection. The optional measurement script builds only the bundled examples with GCC -O3 and no LTO, warms each kernel, then takes the median of seven timing batches of at least 50 ms using C clock(). The compiler and raw samples are recorded. Cache and system load affect the results.

The optional Node 22+ flow runs pinned YoWASP Yosys. It checks a separate hand-written 16-lane unsigned addition kernel against a registered reference at step two, then maps the core with synth_ice40. The negative control substitutes subtraction in memory and requires a counterexample. This does not prove equivalence to the C program. The result covers a fixed-rate datapath with no external I/O, DMA, stalls, place-and-route or frequency verification. The demo embeds examples/rtl.json at build time. Rebuild after updating fixtures.

The Windows build and tests were exercised locally. The workflow is provided for future CI.
