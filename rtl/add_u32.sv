// One vector per clock. The surrounding interface must not stall.
module add_u32 #(parameter LANES=16) (
  input wire clk, input wire valid,
  input wire [32*LANES-1:0] a, b,
  output reg [32*LANES-1:0] y,
  output reg ready_valid
);
  genvar lane;
  generate for (lane=0; lane<LANES; lane=lane+1) begin: add
    always @(posedge clk)
      y[lane*32 +: 32] <= a[lane*32 +: 32] + b[lane*32 +: 32];
  end endgenerate
  always @(posedge clk) ready_valid <= valid;
endmodule
