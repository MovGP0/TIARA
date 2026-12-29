// Count rising edges after a synchronous reset.
module Counter(input logic clk, reset, output logic [2:0] q);
  always_ff @(posedge clk) begin
    if (reset) q <= '0;
    else q <= q + 3'd1;
  end
endmodule

module bench;
  timeunit 1ns;
  timeprecision 1ps;

  logic clk = 0, reset = 1;
  logic [2:0] count;
  Counter dut(.clk(clk), .reset(reset), .q(count));

  always #5 clk = ~clk;
  initial begin
    @(negedge clk);
    reset = 0;
    repeat (6) begin
      @(posedge clk);
      #1; // Sample after the nonblocking update.
      $display("%0t count=%0d", $time, count);
    end
    assert (count === 3'd6) else $error("Expected six rising edges");
    $finish;
  end
endmodule
