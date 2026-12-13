// Generated unsigned 32-bit SIMD datapath, II=1, latency=5.
// One keep bit per lane. Reset synchronously for at least one edge.
// Transfers occur on valid && ready. A blocked output freezes the pipeline.
module kernel_stream(input wire clk, input wire [127:0] a,b, input wire [3:0] keep, input wire rst, in_valid, in_last, out_ready,
                     output wire in_ready, out_valid, out_last,
                     output wire [127:0] y, output wire [3:0] out_keep);
  reg [4:0] valid_pipe, last_pipe;
  wire advance = !valid_pipe[4] || out_ready;
  assign in_ready = !rst && advance;
  assign out_valid = !rst && valid_pipe[4];
  assign out_last = out_valid && last_pipe[4];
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
    wire [31:0] w0 = x0;
    wire [31:0] w1 = x1;
    reg [31:0] r2;
    always @(posedge clk) if (advance) r2 <= {1'b0,w0[15:0]} + {1'b0,w1[15:0]};
    reg [31:0] r3;
    always @(posedge clk) if (advance) r3 <= w0[31:16] + w1[31:16];
    reg [31:0] r4;
    always @(posedge clk) if (advance) r4 <= w0[31:16] + w1[31:16] + 16'd1;
    reg [31:0] r5;
    always @(posedge clk) if (advance) r5 <= {(r2[16] ? r4[15:0] : r3[15:0]), r2[15:0]};
    reg [31:0] r6;
    always @(posedge clk) if (advance) r6 <= 32'd2654435769;
    reg [31:0] r7;
    always @(posedge clk) if (advance) r7 <= r6;
    reg [31:0] r8;
    always @(posedge clk) if (advance) r8 <= r5 ^ r7;
    wire [31:0] w9 = r8;
    reg [31:0] r10;
    always @(posedge clk) if (advance) r10 <= x0 ^ x1;
    reg [31:0] r11;
    always @(posedge clk) if (advance) r11 <= r10;
    reg [31:0] r12;
    always @(posedge clk) if (advance) r12 <= r11;
    wire [31:0] w13 = r12;
    reg [31:0] r14;
    always @(posedge clk) if (advance) r14 <= {1'b0,w9[15:0]} - {1'b0,w13[15:0]};
    reg [31:0] r15;
    always @(posedge clk) if (advance) r15 <= w9[31:16] - w13[31:16];
    reg [31:0] r16;
    always @(posedge clk) if (advance) r16 <= w9[31:16] - w13[31:16] - 16'd1;
    reg [31:0] r17;
    always @(posedge clk) if (advance) r17 <= {(r14[16] ? r16[15:0] : r15[15:0]), r14[15:0]};
    assign y[32*i+:32]=r17;
  end endgenerate
  reg [19:0] v;
  always @(posedge clk) if (advance) v <= (v << 4) | keep;
  assign out_keep=v[19-:4];
endmodule

// Always-running interface retained for the expression proof and legacy users.
module kernel(input wire clk, input wire [127:0] a,b, input wire [3:0] keep,
              output wire [127:0] y, output wire [3:0] out_keep);
  kernel_stream dut(.clk(clk), .a(a), .b(b), .keep(keep), .rst(1'b0),
    .in_valid(1'b1), .in_last(1'b0), .out_ready(1'b1), .y(y), .out_keep(out_keep));
endmodule
