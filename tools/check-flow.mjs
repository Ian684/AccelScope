// Only the fixed, bundled source is compiled. No user source is executed.
import { runYosys } from "@yowasp/yosys";
import { execFileSync } from "node:child_process";
import { readFileSync, writeFileSync, mkdtempSync, rmSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";
import { createHash } from "node:crypto";
import assert from "node:assert/strict";
const dir = process.argv[2];
const data = JSON.parse(readFileSync(join(dir, "results.json"), "utf8"));
assert.equal(data.loop.key, "blend_u32:3");
assert.equal(data.feedback.results.length, 12);
assert.equal(data.rows.length, 30);
const csv = readFileSync(join(dir, "schedules.csv"), "utf8")
  .trim()
  .split(/\r?\n/);
assert.equal(csv.length, 31);
for (const [i, row] of data.rows.entries()) {
  const cols = csv[i + 1].split(",");
  assert.equal(cols.length, 19);
  assert.equal(cols[0], data.feedback.results[row.core].name);
  assert.equal(Number(cols[13]), row.host.total);
  assert.equal(cols[18], String(row.pareto));
}
assert(
  data.rows.every(
    (r) =>
      r.mhz <= data.design.mhz &&
      r.mhz <= 0.9 * data.feedback.results[r.core].fmax,
  ),
);
const tmp = mkdtempSync(join(tmpdir(), "accelscope-check-"));
let words;
try {
  const exe = join(tmp, "oracle.exe");
  execFileSync(process.env.CC || "gcc", [
    "-std=c11",
    "-O2",
    "examples/stream.c",
    "tools/oracle.c",
    "-o",
    exe,
  ]);
  words = execFileSync(exe, { encoding: "utf8" })
    .trim()
    .split(/\r?\n/)
    .map((l) => l.split(" "));
} finally {
  rmSync(tmp, { recursive: true, force: true });
}
assert.equal(words.length, 64);
const report = [];
for (const c of data.feedback.results) {
  const dut = readFileSync(join(dir, c.name, "kernel.sv"), "utf8");
  assert.equal(createHash("sha256").update(dut).digest("hex"), c.sha256);
  const commands = ["read_verilog -sv kernel.sv", "prep -top kernel -flatten"];
  const n = c.lanes;
  for (let i = 0; i < words.length; i += n) {
    const group = words.slice(i, i + n).reverse();
    const bits = (k) => `${32 * n}'h${group.map((row) => row[k]).join("")}`;
    const mask = `${n}'d${(i / n + 1) % (1 << n)}`;
    commands.push(
      `sat -seq ${c.depth + 1} -prove-skip ${c.depth} -verify -set-at 1 a ${bits(0)} -set-at 1 b ${bits(1)} -set-at 1 keep ${mask} -prove y ${bits(2)} -prove out_keep ${mask}`,
    );
  }
  await runYosys(
    ["-q", "-p", commands.join("; ")],
    { "kernel.sv": dut },
    { fetchProgress: () => {} },
  );
  report.push({ name: c.name, words: words.length, sha256: c.sha256 });
  console.log(c.name, "matched all", words.length, "C results");
}
const test = join(dir, "x2_staged");
const corrupt = readFileSync(join(test, "kernel.sv"), "utf8").replace(
  "x0 + x1",
  "x0 - x1",
);
assert(corrupt.includes("x0 - x1"));
await runYosys(
  [
    "-q",
    "-p",
    "read_verilog -sv kernel.sv proof.sv; prep -top proof -flatten; sat -seq 4 -prove-skip 3 -falsify -prove ok 1",
  ],
  {
    "kernel.sv": corrupt,
    "proof.sv": readFileSync(join(test, "proof.sv"), "utf8"),
  },
  { fetchProgress: () => {} },
);
const broken = readFileSync(join(test, "kernel.sv"), "utf8").replace(
  " || out_ready;",
  " || 1'b1;",
);
assert(broken.includes(" || 1'b1;"));
await runYosys(
  [
    "-q",
    "-p",
    "read_verilog -sv kernel.sv protocol.sv; prep -top protocol -flatten; sat -seq 7 -set-at 1 rst 1 -prove-skip 1 -falsify -prove ok 1",
  ],
  {
    "kernel.sv": broken,
    "protocol.sv": readFileSync(join(test, "protocol.sv"), "utf8"),
  },
  { fetchProgress: () => {} },
);
console.log("Arithmetic and ready/valid negative controls passed");

writeFileSync(
  join(dir, "oracle.json"),
  JSON.stringify(
    {
      seed: "0x7b41d357",
      negative_control:
        "subtraction and ignored out_ready counterexamples found",
      report,
      words,
    },
    null,
    2,
  ),
);
