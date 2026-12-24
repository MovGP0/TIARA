//! Proteus DC voltmeter readout parameters of the packaged `$IDC VOLTMETER`.

use crate::Component;

/// The verbatim readout state and load strings. Units are not interpreted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct DcMeter<'a> {
    /// A blank LOAD disables the internal shunt. A missing field is ambiguous.
    pub load: &'a str,
    pub state: &'a str,
}

const KEYS: [&str; 4] = ["MODDLL", "MODFILE", "STATE", "LOAD"];
const SUFFIXES: [char; 9] = ['f', 'p', 'n', 'u', 'm', 'k', 'M', 'G', 'T'];

impl Component {
    /// Only a `$IDC VOLTMETER` instance with no value, no inline properties
    /// and exactly the readout property block defines these parameters.
    #[must_use]
    pub fn dc_meter(&self) -> Option<DcMeter<'_>> {
        if self.device != "$IDC VOLTMETER"
            || self.subcircuit.text != self.device
            || !self.value.text.is_empty()
            || !self.properties.text.is_empty()
        {
            return None;
        }
        parse_dc_meter(self.property_block.as_deref()?)
    }
}

fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// A positive decimal with at most one SI suffix letter; no sign or exponent.
fn is_load(value: &str) -> bool {
    let number = value.strip_suffix(SUFFIXES).unwrap_or(value);
    let (whole, fraction) = number
        .split_once('.')
        .map_or((number, None), |(w, f)| (w, Some(f)));
    is_digits(whole)
        && fraction.is_none_or(is_digits)
        && number
            .parse::<f64>()
            .is_ok_and(|v| v.is_finite() && v > 0.0)
}

fn parse_dc_meter(block: &str) -> Option<DcMeter<'_>> {
    let body = block.strip_suffix('\n').unwrap_or(block);
    let mut slots: [Option<&str>; 4] = [None; 4];
    for line in body.split('\n') {
        let (key, value) = line.strip_prefix('{')?.strip_suffix('}')?.split_once('=')?;
        if (key != "LOAD" && value.is_empty())
            || value.contains(['{', '}', '=', '/', '\\', ':'])
            || value.chars().any(char::is_control)
        {
            return None;
        }
        let index = KEYS.iter().position(|k| *k == key)?;
        if slots[index].replace(value).is_some() {
            return None;
        }
    }
    let [Some("READOUT"), Some("DCVMETER"), Some(state), Some(load)] = slots else {
        return None;
    };
    (matches!(state, "0" | "1" | "2") && (load.is_empty() || is_load(load)))
        .then_some(DcMeter { load, state })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::records::Label;

    const BLOCK: &str = "{MODDLL=READOUT}\n{MODFILE=DCVMETER}\n{STATE=2}\n{LOAD=100M}\n";

    const EXPECTED: DcMeter<'static> = DcMeter {
        load: "100M",
        state: "2",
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

    fn component(device: &str, value: &str, properties: &str, block: Option<&str>) -> Component {
        Component {
            offset: 0,
            reference: label("V1"),
            value: label(value),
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

    fn with_load(load: &str) -> String {
        BLOCK.replace("{LOAD=100M}", &format!("{{LOAD={load}}}"))
    }

    #[test]
    fn parses_verbatim_values_in_any_order() {
        assert_eq!(parse_dc_meter(BLOCK), Some(EXPECTED));
        let block = "{LOAD=100M}\n{STATE=2}\n{MODFILE=DCVMETER}\n{MODDLL=READOUT}\n";
        assert_eq!(parse_dc_meter(block), Some(EXPECTED));
    }

    #[test]
    fn accepts_states_and_loads() {
        for state in ["0", "1", "2"] {
            let block = BLOCK.replace("{STATE=2}", &format!("{{STATE={state}}}"));
            assert_eq!(parse_dc_meter(&block).map(|m| m.state), Some(state));
        }
        for load in ["", "100m", "100M", "1", "10k", "2.5M", "0.1G", "47"] {
            assert_eq!(parse_dc_meter(&with_load(load)).map(|m| m.load), Some(load));
        }
    }

    #[test]
    fn rejects_missing_extra_and_duplicate_fields() {
        assert_eq!(parse_dc_meter(""), None);
        assert_eq!(parse_dc_meter(&BLOCK.replace("{LOAD=100M}\n", "")), None);
        assert_eq!(parse_dc_meter(&BLOCK.replace("{STATE=2}\n", "")), None);
        assert_eq!(parse_dc_meter(&format!("{BLOCK}{{N=1}}\n")), None);
        assert_eq!(parse_dc_meter(&format!("{BLOCK}{{STATE=2}}\n")), None);
        assert_eq!(parse_dc_meter(&BLOCK.replace("DCVMETER", "ACVMETER")), None);
        assert_eq!(
            parse_dc_meter(&BLOCK.replace("READOUT", "C:\\READOUT")),
            None
        );
        assert_eq!(
            parse_dc_meter(&BLOCK.replace("DCVMETER", "lib/DCVMETER")),
            None
        );
    }

    #[test]
    fn rejects_bad_states_and_loads() {
        for state in ["3", "-1", "", "02", "2 "] {
            let block = BLOCK.replace("{STATE=2}", &format!("{{STATE={state}}}"));
            assert_eq!(parse_dc_meter(&block), None);
        }
        for load in [
            "0", "-1", "+1", "NaN", "Inf", "1e6", "1.", ".5", "1.1.1", "100MEG", "100Mk", "M",
            "1 M", "1x",
        ] {
            assert_eq!(parse_dc_meter(&with_load(load)), None, "{load}");
        }
    }

    #[test]
    fn rejects_malformed_lines() {
        assert_eq!(parse_dc_meter(&BLOCK.replace("{STATE=2}", "STATE=2")), None);
        assert_eq!(
            parse_dc_meter(&BLOCK.replace("{STATE=2}", "{STATE2}")),
            None
        );
        assert_eq!(
            parse_dc_meter(&BLOCK.replace("{STATE=2}", "{STATE=2\t}")),
            None
        );
        assert_eq!(
            parse_dc_meter(&BLOCK.replace("{STATE=2}\n", "{STATE=2}\n\n")),
            None
        );
        assert_eq!(parse_dc_meter(&BLOCK.replace('\n', "\r\n")), None);
    }

    #[test]
    fn requires_voltmeter_without_value_or_inline_properties() {
        let device = "$IDC VOLTMETER";
        assert_eq!(
            component(device, "", "", Some(BLOCK)).dc_meter(),
            Some(EXPECTED)
        );
        assert_eq!(
            component("$IDC AMMETER", "", "", Some(BLOCK)).dc_meter(),
            None
        );
        assert_eq!(component(device, "1V", "", Some(BLOCK)).dc_meter(), None);
        assert_eq!(component(device, "", "{X=1}", Some(BLOCK)).dc_meter(), None);
        assert_eq!(component(device, "", "", None).dc_meter(), None);
        let mut other = component(device, "", "", Some(BLOCK));
        other.subcircuit = label("VOLTMETER");
        assert_eq!(other.dc_meter(), None);
    }
}
