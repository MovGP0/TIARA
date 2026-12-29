module PairSum(input logic A, output logic S,
               input logic B, output logic C);
  always_comb S = A ^ B;
  always_comb C = A & B;
endmodule
