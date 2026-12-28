//! Pin assignments from the driver and receiver package diagrams.
//! Testing every package also checks `KiCad` symbol inheritance.
use super::{Case, check_library};

const AM26LS31CD_PINS: &str = "1:1A:i 2:1Y:o 3:1Z:o 4:G:i 5:2Z:o 6:2Y:o 7:2A:i 8:GND:w 9:3A:i 10:3Y:o 11:3Z:o 12:~{G}:i 13:4Z:o 14:4Y:o 15:4A:i 16:VCC:w";
const AM26LV32XD_PINS: &str = "1:1B:i 2:1A:i 3:1Y:o 4:G:i 5:2Y:o 6:2A:i 7:2B:i 8:GND:w 9:3B:i 10:3A:i 11:3Y:o 12:~{G}:i 13:4Y:o 14:4A:i 15:4B:i 16:VCC:w";
const DS90C402_PINS: &str = "1:VCC:w 2:RO1:o 3:RI1+:i 4:RI1-:i 5:GND:w 6:RO2:o 7:RI2+:i 8:RI2-:i";
const DS90LV011A_PINS: &str = "1:VDD:w 2:GND:w 3:OUT-:o 4:OUT+:o 5:IN:i";
const DS90LV027A_PINS: &str = "1:VCC:w 2:DI1:i 3:DI2:i 4:GND:w 5:DO-2:o 6:DO+2:o 7:DO+1:o 8:DO-1:o";
const FIN1019M_PINS: &str =
    "1:DE:i 2:DI:i 4:RO:o 7:GND:w 8:~{RE}:i 9:RI-:i 10:RI+:i 11:DO-:o 12:DO+:o 14:VCC:w";
const LTC1518_PINS: &str = "1:B1:i 2:A1:i 3:Out1:o 4:EN:i 5:Out2:o 6:A2:i 7:B2:i 8:GND:w 9:B3:i 10:A3:i 11:Out3:o 12:~{EN}:i 13:Out4:o 14:A4:i 15:B4:i 16:VDD:w";
const LTC1519_PINS: &str = "1:B1:i 2:A1:i 3:Out1:o 4:EN12:i 5:Out2:o 6:A2:i 7:B2:i 8:GND:w 9:B3:i 10:A3:i 11:Out3:o 12:EN34:i 13:Out4:o 14:A4:i 15:B4:i 16:VDD:w";
const LTC1688_PINS: &str = "1:DI1:i 2:DO1A:o 3:DO1B:o 4:EN:i 5:DO2B:o 6:DO2A:o 7:DI2:i 8:GND:w 9:DI3:i 10:DO3A:o 11:DO3B:o 12:~{EN}:i 13:DO4B:o 14:DO4A:o 15:DI4:i 16:VDD:w";
const LTC1689_PINS: &str = "1:DI1:i 2:DO1A:o 3:DO1B:o 4:EN12:i 5:DO2B:o 6:DO2A:o 7:DI2:i 8:GND:w 9:DI3:i 10:DO3A:o 11:DO3B:o 12:EN34:i 13:DO4B:o 14:DO4A:o 15:DI4:i 16:VDD:w";
const SN65LVDS047D_PINS: &str = "1:EN:i 2:DIN1:i 3:DIN2:i 4:VCC:w 5:GND:w 6:DIN3:i 7:DIN4:i 8:~{EN}:i 9:DOUT4-:o 10:DOUT4+:o 11:DOUT3+:o 12:DOUT3-:o 13:DOUT2-:o 14:DOUT2+:o 15:DOUT1+:o 16:DOUT1-:o";
const SN65LVDS1D_PINS: &str = "1:V_{CC}:w 2:D:i 4:GND:w 7:Y:o 8:Z:o";
const SN65LVDS1DBV_PINS: &str = "1:V_{CC}:w 2:GND:w 3:Z:o 4:Y:o 5:D:i";
const SN65LVDS2D_PINS: &str = "1:B:i 2:A:i 5:GND:w 7:R:o 8:V_{CC}:w";
const SN65LVDS2DBV_PINS: &str = "1:V_{CC}:w 2:GND:w 3:A:i 4:B:i 5:R:o";
const TB5D1MD_PINS: &str = "1:AI:i 2:AO:o 3:~{AO}:o 4:E1:i 5:~{BO}:o 6:BO:o 7:BI:i 8:GND:w 9:CI:i 10:CO:o 11:~{CO}:o 12:~{E2}:i 13:~{DO}:o 14:DO:o 15:DI:i 16:VCC:w";
const TB5R1D_PINS: &str = "1:~{AI}:i 2:AI:i 3:AO:o 4:E1:i 5:BO:o 6:BI:i 7:~{BI}:i 8:GND:w 9:~{CI}:i 10:CI:i 11:CO:o 12:~{E2}:i 13:DO:o 14:DI:i 15:~{DI}:i 16:VCC:w";
const CASES: &[Case] = &[
    Case {
        model: "AM26LS31CD",
        pins: &[AM26LS31CD_PINS],
        inverted: "3 5 11 12 13",
        tri_state: "2 3 5 6 10 11 13 14",
        nc: "",
        units: &[],
    },
    Case {
        model: "AM26LS31CDB",
        pins: &[AM26LS31CD_PINS],
        inverted: "3 5 11 12 13",
        tri_state: "2 3 5 6 10 11 13 14",
        nc: "",
        units: &[],
    },
    Case {
        model: "AM26LS31CN",
        pins: &[AM26LS31CD_PINS],
        inverted: "3 5 11 12 13",
        tri_state: "2 3 5 6 10 11 13 14",
        nc: "",
        units: &[],
    },
    Case {
        model: "AM26LS31MJ",
        pins: &[AM26LS31CD_PINS],
        inverted: "3 5 11 12 13",
        tri_state: "2 3 5 6 10 11 13 14",
        nc: "",
        units: &[],
    },
    Case {
        model: "AM26LS31xNS",
        pins: &[AM26LS31CD_PINS],
        inverted: "3 5 11 12 13",
        tri_state: "2 3 5 6 10 11 13 14",
        nc: "",
        units: &[],
    },
    Case {
        model: "AM26LV32xD",
        pins: &[AM26LV32XD_PINS],
        inverted: "1 7 9 12 15",
        tri_state: "3 5 11 13",
        nc: "",
        units: &[],
    },
    Case {
        model: "AM26LV32xNS",
        pins: &[AM26LV32XD_PINS],
        inverted: "1 7 9 12 15",
        tri_state: "3 5 11 13",
        nc: "",
        units: &[],
    },
    Case {
        model: "DS90C402",
        pins: &[DS90C402_PINS],
        inverted: "4 8",
        tri_state: "",
        nc: "",
        units: &[],
    },
    Case {
        model: "DS90LV011A",
        pins: &[DS90LV011A_PINS],
        inverted: "3",
        tri_state: "",
        nc: "",
        units: &[],
    },
    Case {
        model: "DS90LV027A",
        pins: &[DS90LV027A_PINS],
        inverted: "5 8",
        tri_state: "",
        nc: "",
        units: &[],
    },
    Case {
        model: "FIN1019M",
        pins: &[FIN1019M_PINS],
        inverted: "8 9 11",
        tri_state: "4 11 12",
        nc: "3 5 6 13",
        units: &[],
    },
    Case {
        model: "FIN1019MTC",
        pins: &[FIN1019M_PINS],
        inverted: "8 9 11",
        tri_state: "4 11 12",
        nc: "3 5 6 13",
        units: &[],
    },
    Case {
        model: "LTC1518",
        pins: &[LTC1518_PINS],
        inverted: "1 7 9 12 15",
        tri_state: "3 5 11 13",
        nc: "",
        units: &[],
    },
    Case {
        model: "LTC1519",
        pins: &[LTC1519_PINS],
        inverted: "1 7 9 15",
        tri_state: "3 5 11 13",
        nc: "",
        units: &["1 2 3 4 5 6 7", "9 10 11 12 13 14 15", "8 16"],
    },
    Case {
        model: "LTC1688",
        pins: &[LTC1688_PINS],
        inverted: "3 5 11 12 13",
        tri_state: "2 3 5 6 10 11 13 14",
        nc: "",
        units: &[],
    },
    Case {
        model: "LTC1689",
        pins: &[LTC1689_PINS],
        inverted: "3 5 11 13",
        tri_state: "2 3 5 6 10 11 13 14",
        nc: "",
        units: &["1 2 3 4 5 6 7", "9 10 11 12 13 14 15", "8 16"],
    },
    Case {
        model: "SN65LVDS047D",
        pins: &[SN65LVDS047D_PINS],
        inverted: "8 9 12 13 16",
        tri_state: "9 10 11 12 13 14 15 16",
        nc: "",
        units: &[],
    },
    Case {
        model: "SN65LVDS047PW",
        pins: &[SN65LVDS047D_PINS],
        inverted: "8 9 12 13 16",
        tri_state: "9 10 11 12 13 14 15 16",
        nc: "",
        units: &[],
    },
    Case {
        model: "SN65LVDS1D",
        pins: &[SN65LVDS1D_PINS],
        inverted: "8",
        tri_state: "",
        nc: "3 5 6",
        units: &[],
    },
    Case {
        model: "SN65LVDS1DBV",
        pins: &[SN65LVDS1DBV_PINS],
        inverted: "3",
        tri_state: "",
        nc: "",
        units: &[],
    },
    Case {
        model: "SN65LVDS2D",
        pins: &[SN65LVDS2D_PINS],
        inverted: "1",
        tri_state: "",
        nc: "3 4 6",
        units: &[],
    },
    Case {
        model: "SN65LVDS2DBV",
        pins: &[SN65LVDS2DBV_PINS],
        inverted: "4",
        tri_state: "",
        nc: "",
        units: &[],
    },
    Case {
        model: "SN65LVDT2D",
        pins: &[SN65LVDS2D_PINS],
        inverted: "1",
        tri_state: "",
        nc: "3 4 6",
        units: &[],
    },
    Case {
        model: "SN65LVDT2DBV",
        pins: &[SN65LVDS2DBV_PINS],
        inverted: "4",
        tri_state: "",
        nc: "",
        units: &[],
    },
    Case {
        model: "TB5D1MD",
        pins: &[TB5D1MD_PINS],
        inverted: "3 5 11 12 13",
        tri_state: "2 3 5 6 10 11 13 14",
        nc: "",
        units: &[],
    },
    Case {
        model: "TB5D1MDW",
        pins: &[TB5D1MD_PINS],
        inverted: "3 5 11 12 13",
        tri_state: "2 3 5 6 10 11 13 14",
        nc: "",
        units: &[],
    },
    Case {
        model: "TB5D2H",
        pins: &[TB5D1MD_PINS],
        inverted: "3 5 11 12 13",
        tri_state: "2 3 5 6 10 11 13 14",
        nc: "",
        units: &[],
    },
    Case {
        model: "TB5D2HDW",
        pins: &[TB5D1MD_PINS],
        inverted: "3 5 11 12 13",
        tri_state: "2 3 5 6 10 11 13 14",
        nc: "",
        units: &[],
    },
    Case {
        model: "TB5R1D",
        pins: &[TB5R1D_PINS],
        inverted: "1 7 9 12 15",
        tri_state: "3 5 11 13",
        nc: "",
        units: &[],
    },
    Case {
        model: "TB5R1DW",
        pins: &[TB5R1D_PINS],
        inverted: "1 7 9 12 15",
        tri_state: "3 5 11 13",
        nc: "",
        units: &[],
    },
    Case {
        model: "TB5R2D",
        pins: &[TB5R1D_PINS],
        inverted: "1 7 9 12 15",
        tri_state: "3 5 11 13",
        nc: "",
        units: &[],
    },
    Case {
        model: "TB5R2DW",
        pins: &[TB5R1D_PINS],
        inverted: "1 7 9 12 15",
        tri_state: "3 5 11 13",
        nc: "",
        units: &[],
    },
];
#[test]
fn kicad_interface_line_packages() -> Result<(), String> {
    check_library("kicad", "Interface", CASES, false)
}
