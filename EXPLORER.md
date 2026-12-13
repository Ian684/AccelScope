# Hardware exploration guide

AccelScope 0.3 takes one explicitly selected loop from Clang to fixed-width RTL, bounded SAT checks, Yosys technology mapping, nextpnr placement and routing, and a resource/latency comparison. All of these steps run locally after dependency installation.

## Reproduce the example

From the source root, install the dependencies below. Use Python 3.10+, stable Rust 1.85+, Node 22+ with npm, and GCC for the independent C check. On Windows the prebuilt package includes libclang and the Rust executable. Skip the first two commands there and replace `target/release/accelscope` with `.\accelscope.exe`.

```sh
python -m pip install -r requirements.txt
cargo build --release --locked
npm ci --ignore-scripts
target/release/accelscope scan examples/stream.c
target/release/accelscope explore examples/stream.c examples/stream.json blend_u32:3 build/search
node tools/check-flow.mjs build/search
```

Open `build/search/index.html`. Use a fresh output directory for each run. The optional last command tests this bundled kernel only. It compiles the fixed C fixture with GCC, checks 64 input pairs against each of 12 generated RTL variants, verifies the CSV, and requires a counterexample after changing an adder to subtraction and after breaking backpressure separately.

To replay the example with CXXRTL and G++ (C++17), run the following commands. The simulation compares all active output lanes to the compiled C fixture under randomized stalls, partial groups and resets. Open `build/search/replay.html` to inspect the first 128 cycles per variant.

```sh
python -m pip install yowasp-yosys==0.71.0.0.post1285
node tools/check-stream.mjs build/search
```

To recalibrate on your CPU, run `python tools/calibrate.py > local.json` from a UTF-8 shell and use that profile. The demo values in examples/stream.json remain unchanged.

## Bring your own loop

1. Run `accelscope scan FILE`. A non-null `rtl` property identifies a supported expression. Inspect the input and output mapping. Input ports a and b correspond to the two input parameter names in lexicographic order, regardless of argument declaration order.
2. Run `accelscope init FILE profile.json`. Edit the machine assumptions and the selected kernel's CPU time in ns per iteration. A null CPU baseline leaves speedup unknown. Set the clock target between 1 and 1000 MHz. The explore command ignores the profile's lanes, ii and depth values in favor of generated schedules. The analyze command uses those fields directly.
3. Run `accelscope explore FILE profile.json LOOP_KEY OUTPUT_DIR` from the trusted installation root. Optionally append the same compiler flags used during scan. This path parses the selected source. It never invokes a C compiler on user files. Only run against trusted files and includes.
4. Read the results and check the timing and resource assumptions before integrating the core. Standalone SystemVerilog downloads are available from the expandable panel below the schedule table.

### Supported expressions

One ordinary void function containing only one canonical counted for loop, two disjoint unsigned 32-bit input buffers, one distinct unsigned 32-bit output and an integer count. Use a single direct assignment to out[i]. Expressions can combine a[i], b[i], unsigned decimal or hex constants with a U suffix, parentheses and the operators +, -, ^, &, |. Arithmetic wraps modulo 2^32. Stick to primitive pointer parameters and literal syntax. The subset excludes signed arithmetic, casts, multiplication, indirect access, data-dependent control flow, multiple statements and reductions. Other loops may still receive a software screening report via analyze. A null RTL field means no hardware generation.

### Datapath interface

Each lane consumes one 32-bit element from each packed bus. Lane 0 occupies bits 31:0. Use `kernel_stream` and assert active-high synchronous `rst` for at least one rising edge before use. Reset discards outstanding groups and inhibits transfers. At a rising edge, accept input when `in_valid && in_ready` and consume output when `out_valid && out_ready`. Hold a valid input and its payload until accepted or reset. Set one `keep` bit per active lane and `in_last` on the final group of a packet. Insert bubbles with `in_valid=0`. Only inspect `y` on valid lanes marked by `out_keep`. A blocked valid output freezes the whole pipeline, including `out_last`. Depth counts advancing cycles. The `kernel` wrapper operates at fixed rate for arithmetic checks.

The protocol SAT check starts in reset and checks ready, valid, tags and blocked output stability through depth + 4 steps. This bounded check complements the fixed-rate arithmetic check. The ranking assumes no extra stalls beyond the modeled bank and bandwidth constraints.

### Architectures

- Flat evaluates the full expression into a single register stage.
- Staged registers every operator and delays shorter paths to align them. It is skipped for one operator.
- Split16 computes low-half carry or borrow and both upper-half candidates in parallel, then selects the correct upper half one cycle later. This option is added only for expressions with addition or subtraction.

Every available architecture is generated at 1, 2, 4 and 8 lanes. The proof harness compares the emitted data and mask to a separately scheduled reference expression derived from the same intermediate representation, at step depth + 1 for unconstrained inputs. The datapath is feed-forward. The proof does not validate the parser, external memory, or a complete C implementation. The independent C vector check adds coverage of translation for the bundled example.

### Feedback and ranking

Core counts come from Yosys synth_ice40. A separate serial input and registered signature wrapper keeps the design within the pin budget and supplies register-to-register timing paths. nextpnr uses HX8K, CT256, seed 17 and automatic pins. Its reported Fmax belongs to that harness and includes routing and wrapper effects. No bitstream or external pin assignments are provided. An unmet clock is reported and allowed in the sweep. A failed proof or tool invocation aborts ranking.

Modeled MHz is the smaller of target MHz and 90% of post-route estimated Fmax. The timing filter compares raw post-route estimates with the target. The 10% headroom is a design assumption. It does not guarantee timing closure. The nominal time in schedules.csv uses the original clock so users can measure the effect of this adjustment.

Each input and the output have independent hypothetical banks supplying one 32-bit element per bank per clock. Sweep powers of two from 1 to lane count per buffer. Group initiation interval is ceil(lanes / banks), implemented in the model by spacing successive groups. The datapath itself has II=1. The latency model assumes prefilled buffers and ignores initial gathering, final scatter and partial-group packing overhead. DDR, bank logic, controllers and DMA are not synthesized. The default link and board rates are what-if values, not HX8K board specifications. Refer to README.md for the remaining equations.

A schedule dominates another if no worse in time, core LUT4, FF and bank count, and strictly better in at least one. The HTML recomputes this frontier within the filtered set and selected transfer mode. CSV and JSON use unfiltered host mode. Matching or beating the CPU is a separate question.

## Local validation snapshot

For the bundled blend kernel at N=1,048,576 and a 150 MHz target, all 12 designs routed. Only x1_split16 (163.64 MHz) met that target under the specified seed. The 30 modeled schedules produced 17 non-dominated host choices.

| Eight lanes | Pipeline depth | LUT4 | FF | Post-route MHz |
|---|---:|---:|---:|---:|
| flat | 1 | 749 | 266 | 120.45 |
| staged | 3 | 1,173 | 1,310 | 132.64 |
| split16 | 5 | 1,685 | 2,370 | 147.12 |

The fastest modeled schedule used x8_split16 with eight banks per buffer. It used 132.41 MHz after headroom. For the default assumptions, host transfers took 1.573 ms and total time was 2.571 ms. With resident data, total time was 0.998 ms. CPU baseline was 0.107 ms. Keep this workload on the CPU under those assumptions. These are local synthetic results with no board measurements or claims about other applications.

## Inspect the evidence

- index.html, results.json and schedules.csv hold the comparison.
- request.json and feedback.json retain the operator tree, emitted HDL and tool results.
- Each variant includes kernel.sv, proof.sv, protocol.sv, timing.sv, verify.ys, evidence.json and timing.json. evidence.json records the exact tool versions, seed, arguments and RTL digest.
- With native tools available, run `yosys -s verify.ys` in a variant directory, then use the nextpnr-ice40 arguments in evidence.json. Tool versions can change placement and Fmax.
- oracle.json is written after the optional C comparison succeeds. For the precomputed example it contains all 64 triplets and checked core hashes.

- stream-check.json and replay.html summarize 49,152 simulated cycles. Of 31,698 accepted groups, 31,173 were consumed and 525 flushed on reset. All pipelines drained.
