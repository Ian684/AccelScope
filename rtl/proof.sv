module proof(input clk, input valid, input [511:0] a,b, output ok);
  wire [511:0] y;
  wire v;
  add_u32 dut(clk,valid,a,b,y,v);
  reg [511:0] expected;
  reg last_valid;
  integer i;
  always @(posedge clk) begin
    last_valid <= valid;
    for(i=0;i<16;i=i+1)
      expected[i*32+:32] <= b[i*32+:32] + a[i*32+:32];
  end
  assign ok = (v == last_valid) && (!v || y == expected);
endmodule
