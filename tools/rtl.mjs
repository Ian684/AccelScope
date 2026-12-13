import { runYosys, version } from "@yowasp/yosys";
import { readFileSync, writeFileSync } from "node:fs";
import { createHash } from "node:crypto";
const rtl = readFileSync("rtl/add_u32.sv", "utf8").replaceAll("\r\n", "\n");
const files = {
  "dut.sv": rtl,
  "proof.sv": readFileSync("rtl/proof.sv", "utf8"),
};
const script = [
  "read_verilog -sv dut.sv proof.sv",
  "prep -top proof -flatten",
  "sat -seq 2 -prove-skip 1 -verify -prove ok 1",
  "design -reset",
  "read_verilog -sv dut.sv",
  "synth_ice40 -top add_u32",
  "tee -o stats.json stat -json",
].join("; ");
const out = await runYosys(["-q", "-p", script], files);
const stats = JSON.parse(Buffer.from(out["stats.json"]).toString());
const cells = Object.values(stats.modules)[0].num_cells_by_type;
if (!cells.SB_LUT4 || cells.SB_DFF !== 513)
  throw Error("Unexpected 16-lane netlist");
const data = {
  tool: version,
  target: "iCE40",
  module: "add_u32",
  lanes: 16,
  proof: "Yosys SAT · registered sum and valid at step 2",
  cells,
  sha256: createHash("sha256").update(rtl).digest("hex"),
};
writeFileSync("examples/rtl.json", JSON.stringify(data, null, 2) + "\n");
console.log(data);
