//! Reference defaults for new placements. The library's shared fields stay intact.
use std::{collections::HashMap, sync::LazyLock};

use super::Component;

const IEC_STYLE: &str = "IEC 60617";

type Prefixes = HashMap<&'static str, &'static str>;

fn index(table: &'static str) -> Prefixes {
    table
        .lines()
        .filter_map(|row| row.split_once('\t'))
        .map(|(code, name)| (name, code))
        .collect()
}

static CONNECTORS: LazyLock<Prefixes> = LazyLock::new(|| index(include_str!("iec-connectors.tsv")));
static DEVICES: LazyLock<Prefixes> = LazyLock::new(|| index(include_str!("iec-devices.tsv")));

static DIODES: LazyLock<Prefixes> = LazyLock::new(|| index(include_str!("iec-diodes.tsv")));

/// EN IEC 81346-2:2019 designators are based on the function of each component.
/// Keep unreviewed symbols and already annotated references unchanged.
pub(super) fn iec_prefix(component: &Component) -> Option<&'static str> {
    if component.power.is_some() || !component.body_styles.iter().any(|name| name == IEC_STYLE) {
        return None;
    }
    let name = component.name.as_str();
    match component.field("Reference") {
        "J" | "J?" if name.starts_with("Conn_") || name.starts_with("Connector ") => Some("X"),
        "J" | "J?" => CONNECTORS.get(name).copied(),
        "U" | "U?" => DEVICES.get(name).copied(),
        "D" | "D?" => DIODES.get(name).copied(),
        _ => None,
    }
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
