// Count rising edges after a synchronous reset.
module Counter(input logic clk, reset, output logic [2:0] q);
  always_ff @(posedge clk) begin
    if (reset) q <= '0;
    else q <= q + 3'd1;
  end
endmodule
