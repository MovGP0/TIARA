entity HalfAdder is
  port (A : in bit; S : out bit;
        B : in bit; C : out bit);
end HalfAdder;

architecture rtl of HalfAdder is
begin
  S <= A xor B after 3 ns;
  C <= A and B after 2 ns;
end rtl;
