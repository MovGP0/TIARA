//! The DC level stored on a `$DCGEN` generator's property text.

use crate::Generator;

impl Generator {
    /// The exact `VALUE` text of a `$DCGEN` generator. It is read from one
    /// location: the inline properties when there is no property block, or the
    /// block when the inline text is empty. Name, label and tail are ignored.
    #[must_use]
    pub fn dc_value(&self) -> Option<&str> {
        if self.symbol != "$DCGEN" {
            return None;
        }
        let text = match self.property_block.as_deref() {
            None => self.properties.text.as_str(),
            Some(block) if self.properties.text.is_empty() => block,
            Some(_) => return None,
        };
        dc_properties(text)
    }
}

/// Exactly `VALUE`, `MANUALEDITS` and `HIDDENPROPS`, once each, in any order,
/// one per LF-separated line with at most one final LF.
fn dc_properties(text: &str) -> Option<&str> {
    if text.contains('\r') {
        return None;
    }
    let body = text.strip_suffix('\n').unwrap_or(text);
    let (mut value, mut manual, mut hidden) = (None, None, None);
    for line in body.split('\n') {
        let (key, field) = line.strip_prefix('{')?.strip_suffix('}')?.split_once('=')?;
        let slot = match key {
            "VALUE" => &mut value,
            "MANUALEDITS" => &mut manual,
            "HIDDENPROPS" => &mut hidden,
            _ => return None,
        };
        if slot.replace(field).is_some() {
            return None;
        }
    }
    if !flag(manual?) || !flag(hidden?) {
        return None;
    }
    let value = value?;
    decimal(value).then_some(value)
}

fn flag(text: &str) -> bool {
    matches!(text, "TRUE" | "FALSE")
}

// Rust decimal parsing consumes the entire string and rejects unit
// suffixes and whitespace. Filter overflow, infinities and NaN separately.
fn decimal(text: &str) -> bool {
    let Ok(value) = text.parse::<f64>() else {
        return false;
    };
    let significant = text.split(['e', 'E']).next().unwrap_or_default();
    value.is_finite() && (value != 0.0 || !significant.bytes().any(|b| matches!(b, b'1'..=b'9')))
}

#[cfg(test)]
mod tests {
    use crate::{Generator, Label};

    fn label(text: &str, kind: &str) -> Label {
        Label {
            text: text.into(),
            position: [0, 0],
            visible: false,
            font: String::new(),
            kind: kind.into(),
        }
    }

    // Name and label hold misleading numbers to show they are never read.
    fn generator(inline: &str, block: Option<&str>) -> Generator {
        Generator {
            offset: 0,
            position: [0, 0],
            angle_tenths: 0,
            id: 0,
            name: "V12".into(),
            symbol: "$DCGEN".into(),
            label: label("5V", "GENERATOR LABEL"),
            properties: label(inline, "PROPERTIES"),
            property_block: block.map(Into::into),
            wires: [0, 0],
            tail: vec![],
        }
    }

    fn props(value: &str) -> String {
        format!("{{VALUE={value}}}\n{{MANUALEDITS=FALSE}}\n{{HIDDENPROPS=TRUE}}\n")
    }

    #[test]
    fn reads_inline_properties_without_block() {
        let text = props("3.3");
        assert_eq!(generator(&text, None).dc_value(), Some("3.3"));
    }

    #[test]
    fn reads_block_when_inline_is_empty() {
        let text = props("9");
        assert_eq!(generator("", Some(&text)).dc_value(), Some("9"));
    }

    #[test]
    fn reads_only_one_location() {
        let text = props("9");
        assert_eq!(generator(&text, Some(&text)).dc_value(), None);
        assert_eq!(generator("x", Some(&text)).dc_value(), None);
        assert_eq!(generator("", None).dc_value(), None);
        assert_eq!(generator("", Some("")).dc_value(), None);
    }

    #[test]
    fn rejects_other_symbols() {
        let mut source = generator(&props("9"), None);
        source.symbol = "$ACGEN".into();
        assert_eq!(source.dc_value(), None);
    }

    #[test]
    fn accepts_any_order_and_plain_decimals() {
        let text = "{HIDDENPROPS=FALSE}\n{VALUE=-0}\n{MANUALEDITS=TRUE}";
        assert_eq!(generator(text, None).dc_value(), Some("-0"));
        for value in ["0", "+2", "-1.5", ".5", "5.", "1e3", "1.5E-3", "+2e+1"] {
            let text = props(value);
            assert_eq!(generator(&text, None).dc_value(), Some(value), "{value}");
        }
    }

    #[test]
    fn rejects_malformed_layouts() {
        for text in [
            "{VALUE=9}\r\n{MANUALEDITS=FALSE}\r\n{HIDDENPROPS=TRUE}\r\n",
            "{VALUE=9}\n\n{MANUALEDITS=FALSE}\n{HIDDENPROPS=TRUE}\n",
            "{VALUE=9}\n{MANUALEDITS=FALSE}\n{HIDDENPROPS=TRUE}\n\n",
            "\n{VALUE=9}\n{MANUALEDITS=FALSE}\n{HIDDENPROPS=TRUE}",
            "{VALUE=9}\n{MANUALEDITS=FALSE}\n",
            "{VALUE=9}\n{MANUALEDITS=FALSE}\n{HIDDENPROPS=TRUE}\n{VALUE=9}\n",
            "{VALUE=9}\n{MANUALEDITS=FALSE}\n{HIDDENPROPS=TRUE}\n{TOL=1}\n",
            "{VALUE=9}\n{MANUALEDITS=NO}\n{HIDDENPROPS=TRUE}\n",
            "{VALUE=9}\n{MANUALEDITS=false}\n{HIDDENPROPS=TRUE}\n",
            "{VALUE=9}\n{MANUALEDITS=FALSE}\n{HIDDENPROPS=}\n",
            "VALUE=9\n{MANUALEDITS=FALSE}\n{HIDDENPROPS=TRUE}\n",
            "{VALUE=9\n{MANUALEDITS=FALSE}\n{HIDDENPROPS=TRUE}\n",
            "{VALUE}\n{MANUALEDITS=FALSE}\n{HIDDENPROPS=TRUE}\n",
            " {VALUE=9}\n{MANUALEDITS=FALSE}\n{HIDDENPROPS=TRUE}\n",
        ] {
            assert_eq!(generator(text, None).dc_value(), None, "{text:?}");
            assert_eq!(generator("", Some(text)).dc_value(), None, "{text:?}");
        }
    }

    #[test]
    fn rejects_values_that_are_not_plain_finite_decimals() {
        for value in [
            "", " 3.3", "3.3 ", "3.3V", "3V3", "9m", "1k", "inf", "-inf", "NaN", "infinity",
            "1e400", "1e-400", "1e", "1e+", ".", "+", "-", "1..2", "1.2.3", "0x10", "--1", "1e2.5",
            "{9}", "9}", "=9",
        ] {
            let text = props(value);
            assert_eq!(generator(&text, None).dc_value(), None, "{value:?}");
        }
    }
}
