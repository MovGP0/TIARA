//! CERN isolation, RF control and supply protection orders.
use super::{Fixture, exercise, find, library};
use crate::desktop::parts::Asset;

// Numbered in package order. A grounded, optional NC is passive. A reserved
// lead that has to stay open is no_connect. The final f marks a falling edge.
const CONTACTS: &[(&str, &str)] = &[
    ("A1101LLHLX", "VCC:w VOUT:cl GND:w"),
    (
        "AMC23C15",
        "VDD1:w IN:i REF:i GND1:w GND2:w OUT1:cl OUT2:cl VDD2:w",
    ),
    (
        "AMC3302",
        "DCDC_OUT:v DCDC_HGND:w HLDO_IN:w NC:p HLDO_OUT:v INP:i INN:i HGND:w \
        GND:w OUTN:o OUTP:o VDD:w LDO_OUT:v ~{DIAG}:cl DCDC_GND:w DCDC_IN:w",
    ),
    (
        "AS5047P-AT",
        "~{CS}:il CLK:if MISO:t MOSI:i TEST:i B:o A:o W/PWM:o V:o U:o \
        VDD:w VDD3V3:p GND:w I/PWM:o",
    ),
    ("INA138NA", "OUT:o GND:w VIN+:i VIN-:i V+:w"),
    (
        "ISO1641B",
        "VCC1:w SDA1:b SCL1:ik GND1:w GND2:w SCL2:c SDA2:b VCC2:w",
    ),
    (
        "TPSI3052-Q1",
        "EN:ik PXFR:i VDDP:w VSSP:w VSSS:w VDDM:v VDDH:v VDRV:o",
    ),
    (
        "HMC642A",
        "NC:p NC:p NC:p NC:p GND:w RFIN:i GND:w NC:p BIT_6:i BIT_5:i BIT_4:i VSS:w \
        BIT_3:i BIT_2:i BIT_1:i VDD:w NC:p GND:w RFOUT:o GND:w NC:p NC:p NC:p NC:p \
        NC:p NC:p NC:p NC:p NC:p NC:p NC:p NC:p GND:w",
    ),
    (
        "PE43712B",
        "GND:w VDD:w ~{P}/S:i A0:i GND:w GND:w RF1:i GND:w GND:w GND:w GND:w \
        GND:w GND:w GND:w GND:w GND:w GND:w RF2:o GND:w GND:w A2:i A1:i LE:i CLK:ik \
        SI:i C16:i C8:i C4:i C2:i C1:i C0.5:i C0.25:i EP:w",
    ),
    (
        "QPC3614",
        "C16:i RFIN:i DATA:i CLK:ik LE:i VDD:w NC:n NC:n VDD:w GND:w GND:w \
        VSS:w ~{P}/S:i RFOUT:o C8:i C4:i C2:i GND:w C1:i C0.5:i EP:w",
    ),
    (
        "SKY53540",
        "GND:w VDDOA:w Q0:t ~{Q0}:t VDDOA:w Q1:t ~{Q1}:t GND:w SFOUT0:i \
        VDD:w XA:i XB:o CLK_SEL0:i CLK0:i ~{CLK0}:i CLK_SEL1:i GND:w ~{Q3}:t Q3:t \
        VDDOB:w ~{Q2}:t Q2:t VDDOB:w GND:w NC:n ~{CLK1}:i CLK1:i VDD:w REFOUT:t \
        VDDOC:w OE_REF:i SFOUT1:i GND:w",
    ),
    (
        "TA9110K",
        "NC:p NC:p VGG/RFIN:i NC:p NC:p NC:p NC:p NC:p NC:p VDD/RFOUT:o \
        NC:p NC:p NC:p NC:p NC:p NC:p EP:w",
    ),
    (
        "TQP4M9072",
        "NC:n CLK:ik SERIN:i LE:i GND:w RF_IN:b ACGND1:p ACGND2:p ACGND3:p \
        ACGND4:p ACGND5:p ACGND6:p RF_OUT:b GND:w SEROUT:o NC:n NC:n VDD:w NC:n NC:n \
        NC:n NC:n NC:n NC:n EP:w",
    ),
    ("LTC1728ES5-3.3", "~{RST}:cl GND:w VCCA:i VCC18:w VCC3:w"),
    (
        "TPS25946",
        "EN/UVLO:i OVLO:i PG:c PGTH:i IN:b OUT:b DVDT:o GND:w ILM:o ITIMER:o",
    ),
    (
        "TPS26636PWP",
        "IN:w IN:w IN:w B_GATE:o DRV:o IN_SYS:w UVLO:i PLIM:i GND:w \
        dVdT:b ILIM:b MODE:i ~{SHDN}:il IMON:o ~{FLT}:cl PGTH:i PGOOD:c OUT:v OUT:p OUT:p EP:w",
    ),
    (
        "TPS3435CXXXXDDF",
        "SET0:i ~{MR}:il WDI:if GND:w SET1:i WD-EN:i ~{WDO}:cl VDD:w",
    ),
    (
        "TPS3842A011DRLRQ1",
        "VDD:w SENSE:i ~{RESET}:cl CTS:i GND:w CTR:i",
    ),
];

#[test]
fn isolation_rf_and_protection_orders_keep_contact_roles() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let items = library("Analog & Interface")?;
    for &(model, map) in CONTACTS {
        let item = find(&items, model)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(model.into());
        };
        assert_eq!(symbol.body_styles, ["Standard", "Alternate"], "{model}");
        for key in ["Description", "ki_keywords"] {
            assert_eq!(
                symbol.field(key).contains("NRND"),
                model == "TQP4M9072",
                "{model}"
            );
        }
        exercise(item, map, &fixture)?;
    }
    Ok(())
}
