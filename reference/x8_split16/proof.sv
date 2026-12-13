module proof(input wire clk, input wire [255:0] a,b, input wire [7:0] keep, output wire ok);
  wire [255:0] y,reference;
  wire [7:0] out_keep;
  kernel dut(clk,a,b,keep,y,out_keep);
  genvar i;
  generate for(i=0;i<8;i=i+1) begin: model
    wire [31:0] x0=a[32*i+:32], x1=b[32*i+:32];
    assign reference[32*i+:32]=(((x0 + x1) ^ 32'd2654435769) - (x0 ^ x1));
  end endgenerate
  reg [1319:0] history;
  always @(posedge clk) history <= (history << 264) | {keep,reference};
  assign ok = {out_keep,y} == history[1319-:264];
endmodule
