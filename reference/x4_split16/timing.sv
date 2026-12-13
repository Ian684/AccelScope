module timing_top(input wire clk, din, vin, take, reset, fin, send, output wire dout, vout, ack);
  reg [127:0] x,z,signature;
  reg [3:0] k,tag;
  wire [127:0] y;
  wire [3:0] v;
  reg consume, clear, eop, submit;
  wire ready, valid, done;
  kernel_stream dut(clk,x,z,k,clear,submit,eop,consume,ready,valid,done,y,v);
  always @(posedge clk) begin
    consume <= take; clear <= reset; eop <= fin; submit <= send;
  end
  assign ack=ready ^ valid ^ done;
  always @(posedge clk) begin
    x <= (x << 1) | din;
    z <= (z << 1) | x[127];
    k <= (k << 1) | vin;
    signature <= (signature << 1) ^ y;
    tag <= (tag << 1) ^ v;
  end
  assign dout=signature[127];
  assign vout=tag[3];
endmodule
