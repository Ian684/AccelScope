import { runYosys, version as yosys } from "@yowasp/yosys";
import { commands, version as nextpnr } from "@yowasp/nextpnr-ice40";
import { readFileSync, writeFileSync, mkdirSync } from "node:fs";
import { join } from "node:path";
import { createHash } from "node:crypto";
const dir = process.argv.at(-1);
const { rtl, mhz } = JSON.parse(
  readFileSync(join(dir, "request.json"), "utf8"),
);
const ops = new Set(["+", "-", "&", "|", "^"]);
const depth = (e) => (e.op ? 1 + Math.max(depth(e.a), depth(e.b)) : 0);
function leaf(e) {
  if (e.port === 0 || e.port === 1) return ["x0", "x1"][e.port];
  if (
    Number.isInteger(e.constant) &&
    e.constant >= 0 &&
    e.constant <= 0xffffffff
  )
    return "32'd" + e.constant;
  throw Error("invalid operand");
}
function formula(e) {
  if (!e.op) return leaf(e);
  if (!ops.has(e.op)) throw Error("unsupported operator");
  return `(${formula(e.a)} ${e.op} ${formula(e.b)})`;
}
function emit(lanes, style) {
  const pipe = style !== "flat";
  const split = (e) => style === "split16" && ["+", "-"].includes(e.op);
  const height = (e) =>
    e.op ? (split(e) ? 2 : 1) + Math.max(height(e.a), height(e.b)) : 0;
  const bits = lanes * 32;
  const latency = pipe ? height(rtl.tree) : 1;
  const ref = formula(rtl.tree);
  const logic = [];
  function reg(v) {
    const name = "r" + logic.length;
    logic.push(
      `    reg [31:0] ${name};\n    always @(posedge clk) if (advance) ${name} <= ${v};`,
    );
    return name;
  }
  function stage(e, cycles) {
    if (!cycles) return leaf(e);
    if (height(e) < cycles) return reg(stage(e, cycles - 1));
    if (split(e)) {
      // Split the carry chain. For subtraction bit 16 is the low-half borrow.
      const wire = (v) => {
        const name = "w" + logic.length;
        logic.push(`    wire [31:0] ${name} = ${v};`);
        return name;
      };
      const a = wire(stage(e.a, cycles - 2)),
        b = wire(stage(e.b, cycles - 2));
      const lo = reg(`{1'b0,${a}[15:0]} ${e.op} {1'b0,${b}[15:0]}`);
      const hi0 = reg(`${a}[31:16] ${e.op} ${b}[31:16]`);
      const hi1 = reg(`${a}[31:16] ${e.op} ${b}[31:16] ${e.op} 16'd1`);
      return reg(`{(${lo}[16] ? ${hi1}[15:0] : ${hi0}[15:0]), ${lo}[15:0]}`);
    }
    return reg(`${stage(e.a, cycles - 1)} ${e.op} ${stage(e.b, cycles - 1)}`);
  }
  const result = pipe ? stage(rtl.tree, latency) : reg(ref);
  const ports = `input wire clk, input wire [${bits - 1}:0] a,b, input wire [${lanes - 1}:0] keep`;
  const lane = `wire [31:0] x0=a[32*i+:32], x1=b[32*i+:32];`;
  const core = `// Generated unsigned 32-bit SIMD datapath, II=1, latency=${latency}.
// One keep bit per lane. Reset synchronously for at least one edge.
// Transfers occur on valid && ready. A blocked output freezes the pipeline.
module kernel_stream(${ports}, input wire rst, in_valid, in_last, out_ready,
                     output wire in_ready, out_valid, out_last,
                     output wire [${bits - 1}:0] y, output wire [${lanes - 1}:0] out_keep);
  reg [${latency - 1}:0] valid_pipe, last_pipe;
  wire advance = !valid_pipe[${latency - 1}] || out_ready;
  assign in_ready = !rst && advance;
  assign out_valid = !rst && valid_pipe[${latency - 1}];
  assign out_last = out_valid && last_pipe[${latency - 1}];
  always @(posedge clk) begin
    if (rst) begin
      valid_pipe <= 0;
      last_pipe <= 0;
    end else if (advance) begin
      valid_pipe <= (valid_pipe << 1) | in_valid;
      last_pipe <= (last_pipe << 1) | in_last;
    end
  end
  genvar i;
  generate for(i=0;i<${lanes};i=i+1) begin: element
    ${lane}
${logic.join("\n")}
    assign y[32*i+:32]=${result};
  end endgenerate
  reg [${lanes * latency - 1}:0] v;
  always @(posedge clk) if (advance) v <= (v << ${lanes}) | keep;
  assign out_keep=v[${lanes * latency - 1}-:${lanes}];
endmodule

// Always-running interface retained for the expression proof and legacy users.
module kernel(${ports},
              output wire [${bits - 1}:0] y, output wire [${lanes - 1}:0] out_keep);
  kernel_stream dut(.clk(clk), .a(a), .b(b), .keep(keep), .rst(1'b0),
    .in_valid(1'b1), .in_last(1'b0), .out_ready(1'b1), .y(y), .out_keep(out_keep));
endmodule
`;
  const protocol = `module protocol(${ports}, input wire rst, push, last, pop, output wire ok);
  wire ready, valid, eop;
  wire [${bits - 1}:0] y;
  wire [${lanes - 1}:0] mask;
  kernel_stream dut(clk,a,b,keep,rst,push,last,pop,ready,valid,eop,y,mask);
  reg [${latency - 1}:0] expected;
  reg [${latency * (lanes + 1) - 1}:0] tags;
  reg blocked;
  reg [${bits + lanes}:0] saved;
  wire full=expected[${latency - 1}];
  always @(posedge clk) begin
    if (rst) expected<=0;
    else if (pop || !full) begin
      expected<=(expected << 1) | push;
      tags<=(tags << ${lanes + 1}) | {last,keep};
    end
    blocked <= valid && !pop;
    saved <= {y,eop,mask};
  end
  assign ok = (rst ? (!ready && !valid && !eop) :
    (ready == (!full || pop)) && (valid == full) &&
    (!full || {eop,mask} == tags[${latency * (lanes + 1) - 1}-:${lanes + 1}]) &&
    (!blocked || (valid && {y,eop,mask} == saved)));
endmodule
`;
  const proof = `module proof(${ports}, output wire ok);
  wire [${bits - 1}:0] y,reference;
  wire [${lanes - 1}:0] out_keep;
  kernel dut(clk,a,b,keep,y,out_keep);
  genvar i;
  generate for(i=0;i<${lanes};i=i+1) begin: model
    ${lane}
    assign reference[32*i+:32]=${ref};
  end endgenerate
  reg [${(bits + lanes) * latency - 1}:0] history;
  always @(posedge clk) history <= (history << ${bits + lanes}) | {keep,reference};
  assign ok = {out_keep,y} == history[${(bits + lanes) * latency - 1}-:${bits + lanes}];
endmodule
`;
  // Serial stimulus and a registered signature avoid requiring hundreds of pins.
  // This harness measures timing, not external throughput.
  const harness = `module timing_top(input wire clk, din, vin, take, reset, fin, send, output wire dout, vout, ack);
  reg [${bits - 1}:0] x,z,signature;
  reg [${lanes - 1}:0] k,tag;
  wire [${bits - 1}:0] y;
  wire [${lanes - 1}:0] v;
  reg consume, clear, eop, submit;
  wire ready, valid, done;
  kernel_stream dut(clk,x,z,k,clear,submit,eop,consume,ready,valid,done,y,v);
  always @(posedge clk) begin
    consume <= take; clear <= reset; eop <= fin; submit <= send;
  end
  assign ack=ready ^ valid ^ done;
  always @(posedge clk) begin
    x <= (x << 1) | din;
    z <= (z << 1) | x[${bits - 1}];
    k <= (k << 1) | vin;
    signature <= (signature << 1) ^ y;
    tag <= (tag << 1) ^ v;
  end
  assign dout=signature[${bits - 1}];
  assign vout=tag[${lanes - 1}];
endmodule
`;
  return { core, proof, protocol, harness, latency };
}
const results = [];
const parse = (out, n) => JSON.parse(Buffer.from(out[n]).toString());
const options = { fetchProgress: () => {} };
const styles = ["flat"];
if (depth(rtl.tree) > 1) styles.push("staged");
if (/[+-]/.test(formula(rtl.tree))) styles.push("split16");
for (const lanes of [1, 2, 4, 8])
  for (const style of styles) {
    const name = "x" + lanes + "_" + style;
    const { core, proof, protocol, harness, latency } = emit(lanes, style);
    const path = join(dir, name);
    mkdirSync(path);
    const files = {
      "kernel.sv": core,
      "proof.sv": proof,
      "protocol.sv": protocol,
      "timing.sv": harness,
    };
    for (const [file, source] of Object.entries(files))
      writeFileSync(join(path, file), source);
    const script = [
      "read_verilog -sv kernel.sv proof.sv",
      "prep -top proof -flatten",
      `sat -seq ${latency + 1} -prove-skip ${latency} -verify -prove ok 1`,
      "design -reset",
      "read_verilog -sv kernel.sv protocol.sv",
      "prep -top protocol -flatten",
      `sat -seq ${latency + 4} -set-at 1 rst 1 -prove-skip 1 -verify -prove ok 1`,
      "design -reset",
      "read_verilog -sv kernel.sv",
      "synth_ice40 -top kernel_stream",
      "tee -o core.json stat -json",
      "design -reset",
      "read_verilog -sv kernel.sv timing.sv",
      "synth_ice40 -top timing_top -json design.json",
    ].join("; ");
    writeFileSync(join(path, "verify.ys"), script + "\n");
    const mapped = await runYosys(["-q", "-p", script], files, options);
    const cells = Object.values(parse(mapped, "core.json").modules)[0]
      .num_cells_by_type;
    const args = [
      "--hx8k",
      "--package",
      "ct256",
      "--json",
      "design.json",
      "--report",
      "timing.json",
      "--seed",
      "17",
      "--freq",
      String(mhz),
      "--timing-allow-fail",
      "--pcf-allow-unconstrained",
      "--quiet",
    ];
    const out = await commands["nextpnr-ice40"](
      args,
      { "design.json": mapped["design.json"] },
      options,
    );
    const timing = parse(out, "timing.json");
    const fmax = Math.min(...Object.values(timing.fmax).map((v) => v.achieved));
    if (!Number.isFinite(fmax) || fmax <= 0)
      throw Error("Missing post-route clock");
    const ff = Object.entries(cells).reduce(
      (n, [k, v]) => n + (k.startsWith("SB_DFF") ? v : 0),
      0,
    );
    const record = {
      name,
      lanes,
      depth: latency,
      verified: true,
      protocol_steps: latency + 4,
      fmax,
      lut: cells.SB_LUT4 || 0,
      ff,
      carry: cells.SB_CARRY || 0,
      cells,
      logic_cells: timing.utilization.ICESTORM_LC.used,
      sha256: createHash("sha256").update(core).digest("hex"),
    };
    writeFileSync(join(path, "timing.json"), JSON.stringify(timing, null, 2));
    writeFileSync(
      join(path, "evidence.json"),
      JSON.stringify({ yosys, nextpnr, args, ...record }, null, 2),
    );
    results.push({ ...record, source: core });
    console.log(
      `${name}: SAT passed, ${record.lut} LUT4, ${ff} FF, ${fmax.toFixed(2)} MHz routed`,
    );
  }
writeFileSync(
  join(dir, "feedback.json"),
  JSON.stringify({ yosys, nextpnr, results }, null, 2),
);
