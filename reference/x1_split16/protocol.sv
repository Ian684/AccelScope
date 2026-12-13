module protocol(input wire clk, input wire [31:0] a,b, input wire [0:0] keep, input wire rst, push, last, pop, output wire ok);
  wire ready, valid, eop;
  wire [31:0] y;
  wire [0:0] mask;
  kernel_stream dut(clk,a,b,keep,rst,push,last,pop,ready,valid,eop,y,mask);
  reg [4:0] expected;
  reg [9:0] tags;
  reg blocked;
  reg [33:0] saved;
  wire full=expected[4];
  always @(posedge clk) begin
    if (rst) expected<=0;
    else if (pop || !full) begin
      expected<=(expected << 1) | push;
      tags<=(tags << 2) | {last,keep};
    end
    blocked <= valid && !pop;
    saved <= {y,eop,mask};
  end
  assign ok = (rst ? (!ready && !valid && !eop) :
    (ready == (!full || pop)) && (valid == full) &&
    (!full || {eop,mask} == tags[9-:2]) &&
    (!blocked || (valid && {y,eop,mask} == saved)));
endmodule
