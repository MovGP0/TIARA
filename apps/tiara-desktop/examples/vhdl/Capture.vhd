library ieee;
use ieee.std_logic_1164.all;

entity Capture is
  port (clk, rst : in std_logic;
        D : in std_logic_vector(1 downto 0);
        Q : out std_logic_vector(0 to 1));
end Capture;

architecture rtl of Capture is
begin
  process(clk, rst)
  begin
    if rst = '1' then
      Q <= (others => '0');
    elsif rising_edge(clk) then
      Q <= D;
    end if;
  end process;
end rtl;
