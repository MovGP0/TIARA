//! Review-only analog model references read from a component's property block.
//! Values are borrowed and inert. Nothing is opened, followed, resolved or bound.

use crate::Component;

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct AnalogReference<'a> {
    pub primitive: (&'a str, &'a str),
    pub package: &'a str,
    pub model: ModelReference<'a>,
}

#[derive(Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum ModelReference<'a> {
    /// `{MODEL=name,kind}`: an ordered pair, not a path.
    Model { name: &'a str, kind: &'a str },
    /// `{SPICEMODEL}`, `{SPICELIB}` and an optional ordered `{SPICEPINS}`.
    Spice {
        model: &'a str,
        library: &'a str,
        pins: Option<Vec<&'a str>>,
    },
}

impl Component {
    /// Returns only declarations that mention external model fields.
    ///
    /// # Errors
    /// Malformed, ambiguous or incomplete declarations cannot identify a model.
    pub fn analog_reference(&self) -> std::io::Result<Option<AnalogReference<'_>>> {
        let block = self.property_block.as_deref().unwrap_or_default();
        let inline = &self.properties.text;
        if !has_fields(block) && !has_fields(inline) {
            return Ok(None);
        }
        if inline.is_empty()
            && plain(&self.device).is_some()
            && self.device == self.subcircuit.text
            && self.device == self.value.text
            && let Some(fields) = parse(block)
        {
            return Ok(Some(fields));
        }
        Err(crate::invalid(
            "Ambiguous or unsupported external model declaration",
        ))
    }
}

fn has_fields(block: &str) -> bool {
    block.lines().any(|line| {
        let key = line
            .trim_start()
            .trim_start_matches('{')
            .split(['=', '}'])
            .next()
            .unwrap_or_default()
            .trim();
        ["MODEL", "SPICEMODEL", "SPICELIB", "SPICEPINS"]
            .iter()
            .any(|field| key.eq_ignore_ascii_case(field))
    })
}

fn parse(block: &str) -> Option<AnalogReference<'_>> {
    if block.len() > 4096 {
        return None;
    }
    let fields = parse_block(block)?;
    let get = |key: &str| fields.iter().find(|(k, _)| *k == key).map(|(_, v)| *v);
    let primitive = pair(get("PRIMITIVE")?)?;
    if !matches!(primitive.0, "ANALOG" | "ANALOGUE") {
        return None;
    }
    let package = plain(get("PACKAGE")?)?;
    let model = match (get("MODEL"), get("SPICEMODEL")) {
        (Some(model), None) if fields.len() == 3 => {
            let (name, kind) = pair(model)?;
            ModelReference::Model { name, kind }
        }
        (None, Some(model)) => {
            let pins = match get("SPICEPINS") {
                Some(list) => Some(pin_list(list)?),
                None => None,
            };
            if fields.len() != 4 + usize::from(pins.is_some()) {
                return None;
            }
            let library = plain(get("SPICELIB")?)?;
            ModelReference::Spice {
                model: model_name(model)?,
                library,
                pins,
            }
        }
        _ => return None,
    };
    Some(AnalogReference {
        primitive,
        package,
        model,
    })
}

/// Splits `{KEY=value}` lines in order. Blank lines are skipped. Duplicate keys are rejected.
fn parse_block(block: &str) -> Option<Vec<(&str, &str)>> {
    let mut fields: Vec<(&str, &str)> = Vec::new();
    for line in block.lines().filter(|line| !line.is_empty()) {
        let (key, value) = line.strip_prefix('{')?.strip_suffix('}')?.split_once('=')?;
        if fields.len() >= 5
            || key.is_empty()
            || !key.bytes().all(|b| b.is_ascii_uppercase())
            || value.contains(['{', '}', '='])
            || fields.iter().any(|(k, _)| *k == key)
        {
            return None;
        }
        fields.push((key, value));
    }
    Some(fields)
}

/// Accepts a non-empty token without separators, path syntax or substitution characters.
fn plain(value: &str) -> Option<&str> {
    let ok = (1..=128).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_+-".contains(&b));
    ok.then_some(value)
}

fn pair(value: &str) -> Option<(&str, &str)> {
    let (first, second) = value.split_once(',')?;
    Some((plain(first)?, plain(second)?))
}

/// Only the observed LM358/NS identifier may contain a slash.
fn model_name(value: &str) -> Option<&str> {
    (value == "LM358/NS")
        .then_some(value)
        .or_else(|| plain(value))
}

fn pin_list(value: &str) -> Option<Vec<&str>> {
    let mut pins: Vec<&str> = Vec::new();
    for pin in value.split(',') {
        if pins.len() >= 64 || pins.contains(&plain(pin)?) {
            return None;
        }
        pins.push(pin);
    }
    Some(pins)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_ordered_fields_and_trailing_blank_line() {
        let block = "{SPICEMODEL=LM358/NS}\n{SPICEPINS=+IP,-IP,V+,V-,OP}\n\n";
        assert_eq!(
            parse_block(block),
            Some(vec![
                ("SPICEMODEL", "LM358/NS"),
                ("SPICEPINS", "+IP,-IP,V+,V-,OP")
            ])
        );
        assert_eq!(
            pin_list("+IP,-IP,V+,V-,OP"),
            Some(vec!["+IP", "-IP", "V+", "V-", "OP"])
        );
    }

    #[test]
    fn rejects_malformed_or_duplicate_lines() {
        assert_eq!(parse_block("{A=1}\n{A=2}\n"), None);
        assert_eq!(parse_block("A=1\n"), None);
        assert_eq!(parse_block("{a=1}\n"), None);
        assert_eq!(parse_block("{A={B}}\n"), None);
        assert_eq!(pin_list("A,A"), None);
        assert_eq!(pin_list("A,"), None);
    }

    #[test]
    fn model_names_and_pairs_are_inert_tokens() {
        assert_eq!(model_name("LM358/NS"), Some("LM358/NS"));
        for bad in [
            "a/b", "a/b/c", "/x", "x/", "../x", "C:x", "%X%", "$X", "a\\b",
        ] {
            assert_eq!(model_name(bad), None, "{bad}");
        }
        assert_eq!(
            pair("LX_NPN_SSHF,BIPOLAR"),
            Some(("LX_NPN_SSHF", "BIPOLAR"))
        );
        assert_eq!(pair("A,B,C"), None);
        assert_eq!(pair("A/B,C"), None);
    }

    const AMP: &str = "{SPICEMODEL=LM358/NS}\n{SPICELIB=NATOA}\n{SPICEPINS=+IP,-IP,V+,V-,OP}\n{PACKAGE=DIL08}\n{PRIMITIVE=ANALOG,SUBCKT}\n\n";

    #[test]
    fn separate_model_forms_preserve_primitive_and_package() {
        let q = parse("{PRIMITIVE=ANALOGUE,NPN}\n{MODEL=LX_NPN_SSHF,BIPOLAR}\n{PACKAGE=TO18}\n")
            .unwrap();
        assert_eq!(q.primitive, ("ANALOGUE", "NPN"));
        assert_eq!(q.package, "TO18");
        assert_eq!(
            q.model,
            ModelReference::Model {
                name: "LX_NPN_SSHF",
                kind: "BIPOLAR"
            }
        );
        let amp = parse(AMP).unwrap();
        assert_eq!(
            amp.model,
            ModelReference::Spice {
                model: "LM358/NS",
                library: "NATOA",
                pins: Some(vec!["+IP", "-IP", "V+", "V-", "OP"])
            }
        );
        let diode = parse(
            "{PRIMITIVE=ANALOG,DIODE}\n{SPICELIB=DIODESINC}\n{PACKAGE=DO41}\n{SPICEMODEL=1N4001}\n",
        )
        .unwrap();
        assert_eq!(
            diode.model,
            ModelReference::Spice {
                model: "1N4001",
                library: "DIODESINC",
                pins: None
            }
        );
    }

    #[test]
    fn incomplete_overridden_or_unsafe_blocks_have_no_projection() {
        for block in [
            AMP.replace("NATOA", "../NATOA"),
            AMP.replace("NATOA", r"C:\lib"),
            AMP.replace("{SPICELIB=NATOA}\n", ""),
            AMP.replace("SPICELIB", "MODEL"),
            AMP.replace("LM358/NS", "./LM358/NS"),
            AMP.replace("V+,V-", "V+,V+"),
            AMP.replace("DIL08", "DIL/08"),
            AMP.replace("ANALOG,", "DIGITAL,"),
            AMP.replace("NATOA", &"X".repeat(129)),
            format!("{AMP}{{MODEL=X,Y}}"),
            format!("{AMP}{{OTHER=2}}"),
            format!("{AMP}{{SPICELIB=NATOA}}"),
            format!("{AMP}{}", "\n".repeat(4096)),
        ] {
            assert!(has_fields(&block));
            assert!(parse(&block).is_none());
        }
        assert!(!has_fields("{MODFILE=POT_LIN}\n{STATE=5}\n"));
        assert!(has_fields("{spiceModel =test}"));
    }
}
