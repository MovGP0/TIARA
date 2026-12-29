//! Reference defaults for new placements. The library's shared fields stay intact.
use super::Component;

const IEC_STYLE: &str = "IEC 60617";

/// EN IEC 81346-2:2019. A connector shell alone doesn't establish its function.
/// Keep unreviewed symbols and already annotated references unchanged.
pub(super) fn iec_prefix(component: &Component) -> Option<&'static str> {
    if component.power.is_some()
        || !matches!(component.field("Reference"), "J" | "J?")
        || !component.body_styles.iter().any(|name| name == IEC_STYLE)
    {
        return None;
    }
    let name = component.name.as_str();
    if name.starts_with("Conn_") || name.starts_with("Connector ") {
        return Some("X");
    }
    include_str!("iec-connectors.tsv").lines().find_map(|line| {
        let (prefix, symbol) = line.split_once('\t')?;
        (symbol == name).then_some(prefix)
    })
}

pub(super) fn placement_fields(component: &Component, style: &str) -> Vec<(String, String)> {
    let prefix = if style == IEC_STYLE {
        iec_prefix(component)
    } else {
        None
    };
    component
        .fields
        .iter()
        .map(|field| {
            let value = if field.name == "Reference" {
                prefix.unwrap_or(&field.value)
            } else {
                &field.value
            };
            (field.name.clone(), value.to_owned())
        })
        .collect()
}
