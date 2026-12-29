`timescale 1ns/1ps
module HalfAdder(input A, output S,
                 input B, output C);
  assign #3 S = A ^ B;
  assign #2 C = A & B;
endmodule
