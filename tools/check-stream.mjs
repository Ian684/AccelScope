import { runYosys } from "@yowasp/yosys";
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync, readFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { createHash } from "node:crypto";
import assert from "node:assert/strict";
const dir = process.argv[2];
const input = JSON.parse(readFileSync(join(dir, "results.json"), "utf8"));
assert.equal(input.loop.key, "blend_u32:3");
const include = execFileSync(
  process.env.ACCELSCOPE_PYTHON ||
    (process.platform === "win32" ? "python" : "python3"),
  [
    "-c",
    "import yowasp_yosys,pathlib;print(pathlib.Path(yowasp_yosys.__file__).parent/'share/include/backends/cxxrtl/runtime')",
  ],
  { encoding: "utf8" },
).trim();
const tmp = mkdtempSync(join(tmpdir(), "accelscope-sim-"));
try {
  const inc = [],
    cases = [];
  for (const [i, c] of input.feedback.results.entries()) {
    assert.match(c.name, /^x[1248]_(flat|staged|split16)$/);
    assert(
      [1, 2, 4, 8].includes(c.lanes) &&
        Number.isInteger(c.depth) &&
        c.depth >= 1 &&
        c.depth <= 64,
    );
    const sv = readFileSync(join(dir, c.name, "kernel.sv"), "utf8");
    assert.equal(createHash("sha256").update(sv).digest("hex"), c.sha256);
    const out = await runYosys(
      [
        "-q",
        "-p",
        `read_verilog -sv kernel.sv; prep -top kernel_stream; write_cxxrtl -namespace dut${i} sim.cc`,
      ],
      { "kernel.sv": sv },
      { fetchProgress: () => {} },
    );
    writeFileSync(join(tmp, `dut${i}.cc`), out["sim.cc"]);
    inc.push(`#include "dut${i}.cc"`);
    if (i) cases.push('std::cout<<",";');
    cases.push(
      `exercise<dut${i}::p_kernel__stream,${c.lanes},${c.depth}>("${c.name}");`,
    );
  }
  writeFileSync(join(tmp, "models.inc"), inc.join("\n"));
  writeFileSync(join(tmp, "cases.inc"), cases.join("\n"));
  const ref = join(tmp, "ref.o"),
    exe = join(tmp, "sim.exe");
  execFileSync(
    process.env.CC || "gcc",
    ["-std=c11", "-O2", "-c", "examples/stream.c", "-o", ref],
    { stdio: "inherit" },
  );
  execFileSync(
    process.env.CXX || "g++",
    [
      "-std=c++17",
      "-O0",
      "-I" + include,
      "-I" + tmp,
      "tools/stream-test.cpp",
      ref,
      "-o",
      exe,
    ],
    { stdio: "inherit" },
  );
  const runs = JSON.parse(
    execFileSync(exe, {
      encoding: "utf8",
      timeout: 60000,
      maxBuffer: 4 * 1024 * 1024,
    }),
  );
  assert.equal(runs.length, 12);
  const result = {
    seed: "0x7314a261",
    fields: [
      "reset",
      "in_valid",
      "in_ready",
      "out_valid",
      "out_ready",
      "out_last",
      "out_keep",
      "in_id",
      "out_id",
      "lane0",
      "in_last",
      "in_keep",
    ],
    runs,
  };
  const raw = JSON.stringify(result);
  writeFileSync(join(dir, "stream-check.json"), raw + "\n");
  const page = readFileSync("web/replay.html", "utf8").replace(
    "__TRACE__",
    () => raw.replaceAll("<", "\\u003c"),
  );
  writeFileSync(join(dir, "replay.html"), page);
  console.table(runs.map(({ trace, ...stats }) => stats));
} finally {
  rmSync(tmp, { recursive: true, force: true });
}
