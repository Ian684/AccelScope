// Generated unsigned 32-bit SIMD datapath, II=1, latency=3.
// One keep bit per lane. Reset synchronously for at least one edge.
// Transfers occur on valid && ready. A blocked output freezes the pipeline.
module kernel_stream(input wire clk, input wire [127:0] a,b, input wire [3:0] keep, input wire rst, in_valid, in_last, out_ready,
                     output wire in_ready, out_valid, out_last,
                     output wire [127:0] y, output wire [3:0] out_keep);
  reg [2:0] valid_pipe, last_pipe;
  wire advance = !valid_pipe[2] || out_ready;
  assign in_ready = !rst && advance;
  assign out_valid = !rst && valid_pipe[2];
  assign out_last = out_valid && last_pipe[2];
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
  generate for(i=0;i<4;i=i+1) begin: element
    wire [31:0] x0=a[32*i+:32], x1=b[32*i+:32];
    reg [31:0] r0;
    always @(posedge clk) if (advance) r0 <= x0 + x1;
    reg [31:0] r1;
    always @(posedge clk) if (advance) r1 <= 32'd2654435769;
    reg [31:0] r2;
    always @(posedge clk) if (advance) r2 <= r0 ^ r1;
    reg [31:0] r3;
    always @(posedge clk) if (advance) r3 <= x0 ^ x1;
    reg [31:0] r4;
    always @(posedge clk) if (advance) r4 <= r3;
    reg [31:0] r5;
    always @(posedge clk) if (advance) r5 <= r2 - r4;
    assign y[32*i+:32]=r5;
  end endgenerate
  reg [11:0] v;
  always @(posedge clk) if (advance) v <= (v << 4) | keep;
  assign out_keep=v[11-:4];
endmodule

// Always-running interface retained for the expression proof and legacy users.
module kernel(input wire clk, input wire [127:0] a,b, input wire [3:0] keep,
              output wire [127:0] y, output wire [3:0] out_keep);
  kernel_stream dut(.clk(clk), .a(a), .b(b), .keep(keep), .rst(1'b0),
    .in_valid(1'b1), .in_last(1'b0), .out_ready(1'b1), .y(y), .out_keep(out_keep));
endmodule
