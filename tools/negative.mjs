import { runYosys } from "@yowasp/yosys";
import { readFileSync } from "node:fs";
const dut = readFileSync("rtl/add_u32.sv", "utf8").replace(" + b[", " - b[");
const script =
  "read_verilog -sv dut.sv proof.sv; prep -top proof -flatten; sat -seq 2 -prove-skip 1 -falsify -prove ok 1";
await runYosys(["-q", "-p", script], {
  "dut.sv": dut,
  "proof.sv": readFileSync("rtl/proof.sv", "utf8"),
});
console.log("Negative control: SAT found a counterexample to subtraction");
