//! Proteus LEDA model parameters of the packaged LED-RED device.

use crate::Component;

/// The verbatim LEDA parameter strings. Units are not interpreted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LedA<'a> {
    pub vf: &'a str,
    pub imax: &'a str,
    pub bv: &'a str,
    pub rs: &'a str,
    pub roff: &'a str,
    pub tlitmin: &'a str,
}

const KEYS: [&str; 7] = ["MODFILE", "VF", "IMAX", "BV", "RS", "ROFF", "TLITMIN"];

impl Component {
    /// Only an LED-RED instance with no inline properties and exactly the
    /// LEDA property block defines these parameters.
    #[must_use]
    pub fn led_a(&self) -> Option<LedA<'_>> {
        if self.device != "LED-RED"
            || self.subcircuit.text != self.device
            || !self.properties.text.is_empty()
        {
            return None;
        }
        parse_led_a(self.property_block.as_deref()?)
    }
}

fn is_scalar(value: &str) -> bool {
    let scalar = value.trim_end_matches(|c: char| c.is_ascii_alphabetic());
    scalar
        .parse::<f64>()
        .is_ok_and(|v| v.is_finite() && v > 0.0)
        && !value[scalar.len()..].starts_with(['e', 'E'])
}

fn parse_led_a(block: &str) -> Option<LedA<'_>> {
    let body = block.strip_suffix('\n').unwrap_or(block);
    let mut slots: [Option<&str>; 7] = [None; 7];
    for line in body.split('\n') {
        let (key, value) = line.strip_prefix('{')?.strip_suffix('}')?.split_once('=')?;
        if key != "MODFILE" && !is_scalar(value) {
            return None;
        }
        let index = KEYS.iter().position(|k| *k == key)?;
        if slots[index].replace(value).is_some() {
            return None;
        }
    }
    let [
        Some(modfile),
        Some(vf),
        Some(imax),
        Some(bv),
        Some(rs),
        Some(roff),
        Some(tlitmin),
    ] = slots
    else {
        return None;
    };
    (modfile == "LEDA").then_some(LedA {
        vf,
        imax,
        bv,
        rs,
        roff,
        tlitmin,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::records::Label;

    const BLOCK: &str =
        "{MODFILE=LEDA}\n{VF=2.2V}\n{IMAX=10mA}\n{BV=4V}\n{RS=3}\n{ROFF=100k}\n{TLITMIN=0.1ms}\n";

    const EXPECTED: LedA<'static> = LedA {
        vf: "2.2V",
        imax: "10mA",
        bv: "4V",
        rs: "3",
        roff: "100k",
        tlitmin: "0.1ms",
    };

    fn label(text: &str) -> Label {
        Label {
            text: text.to_owned(),
            position: [0, 0],
            visible: false,
            font: String::new(),
            kind: String::new(),
        }
    }

    fn component(device: &str, properties: &str, block: Option<&str>) -> Component {
        Component {
            offset: 0,
            reference: label("D1"),
            value: label("LED-RED"),
            subcircuit: label(device),
            properties: label(properties),
            property_block: block.map(str::to_owned),
            device: device.to_owned(),
            position: [0, 0],
            angle_tenths: 0,
            index: 0,
            pins: Vec::new(),
        }
    }

    #[test]
    fn parses_verbatim_values() {
        assert_eq!(parse_led_a(BLOCK), Some(EXPECTED));
    }

    #[test]
    fn accepts_any_order() {
        let block = "{TLITMIN=0.1ms}\n{ROFF=100k}\n{RS=3}\n{BV=4V}\n{IMAX=10mA}\n{VF=2.2V}\n{MODFILE=LEDA}\n";
        assert_eq!(parse_led_a(block), Some(EXPECTED));
    }

    #[test]
    fn rejects_missing_extra_and_duplicate_fields() {
        assert_eq!(parse_led_a(""), None);
        assert_eq!(parse_led_a(&BLOCK.replace("{RS=3}\n", "")), None);
        assert_eq!(parse_led_a(&format!("{BLOCK}{{N=1}}\n")), None);
        assert_eq!(parse_led_a(&format!("{BLOCK}{{RS=3}}\n")), None);
        assert_eq!(parse_led_a(&BLOCK.replace("LEDA", "LEDB")), None);
    }

    #[test]
    fn rejects_malformed_lines_and_values() {
        for value in ["model", "NaN", "1.1.1", "3e", "-3", "0", "Inf", "3+7"] {
            assert_eq!(
                parse_led_a(&BLOCK.replace("{RS=3}", &format!("{{RS={value}}}"))),
                None
            );
        }
        assert_eq!(parse_led_a(&BLOCK.replace("{RS=3}", "RS=3")), None);
        assert_eq!(parse_led_a(&BLOCK.replace("{RS=3}", "{RS3}")), None);
        assert_eq!(parse_led_a(&BLOCK.replace("{RS=3}", "{RS=}")), None);
        assert_eq!(parse_led_a(&BLOCK.replace("{RS=3}", "{RS=3 }")), None);
        assert_eq!(parse_led_a(&BLOCK.replace("{RS=3}", "{RS=3\t}")), None);
        assert_eq!(parse_led_a(&BLOCK.replace("{RS=3}", "{RS=a=b}")), None);
        assert_eq!(parse_led_a(&BLOCK.replace("{RS=3}\n", "{RS=3}\n\n")), None);
        assert_eq!(parse_led_a(&BLOCK.replace('\n', "\r\n")), None);
    }

    #[test]
    fn requires_led_red_without_inline_properties() {
        assert_eq!(
            component("LED-RED", "", Some(BLOCK)).led_a(),
            Some(EXPECTED)
        );
        assert_eq!(component("LED-GREEN", "", Some(BLOCK)).led_a(), None);
        assert_eq!(component("LED-RED", "{X=1}", Some(BLOCK)).led_a(), None);
        assert_eq!(component("LED-RED", "", None).led_a(), None);
        let mut other = component("LED-RED", "", Some(BLOCK));
        other.subcircuit = label("LED");
        assert_eq!(other.led_a(), None);
    }
}
