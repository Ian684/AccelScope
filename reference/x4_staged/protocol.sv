module protocol(input wire clk, input wire [127:0] a,b, input wire [3:0] keep, input wire rst, push, last, pop, output wire ok);
  wire ready, valid, eop;
  wire [127:0] y;
  wire [3:0] mask;
  kernel_stream dut(clk,a,b,keep,rst,push,last,pop,ready,valid,eop,y,mask);
  reg [2:0] expected;
  reg [14:0] tags;
  reg blocked;
  reg [132:0] saved;
  wire full=expected[2];
  always @(posedge clk) begin
    if (rst) expected<=0;
    else if (pop || !full) begin
      expected<=(expected << 1) | push;
      tags<=(tags << 5) | {last,keep};
    end
    blocked <= valid && !pop;
    saved <= {y,eop,mask};
  end
  assign ok = (rst ? (!ready && !valid && !eop) :
    (ready == (!full || pop)) && (valid == full) &&
    (!full || {eop,mask} == tags[14-:5]) &&
    (!blocked || (valid && {y,eop,mask} == saved)));
endmodule
