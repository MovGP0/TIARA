//! Reference defaults for new placements. The library's shared fields stay intact.
use std::{collections::HashMap, sync::LazyLock};

use super::Component;

fn is_iec_style(component: &Component, style: &str) -> bool {
    style == "IEC 60617"
        // KiCad 9 also uses Alternate for De Morgan views. Only the reviewed
        // CERN database symbols in this table use it for the IEC drawing.
        || (style == "Alternate"
            && component.body_styles == ["Standard", "Alternate"]
            && component.field("Value") == "${DEVICE}"
            && matches!(component.field("Reference"), "IC" | "IC?")
            && STANDARD_LOGIC.contains_key(component.name.as_str()))
        || (matches!(component.field("Reference"), "J" | "J?" | "SK" | "SK?")
            && include_str!("iec-connector-styles.txt")
                .lines()
                .any(|face| style == face))
}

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

static MAGNETICS: LazyLock<Prefixes> = LazyLock::new(|| index(include_str!("iec-magnetics.tsv")));
static SOCKETS: LazyLock<Prefixes> = LazyLock::new(|| index(include_str!("iec-sockets.tsv")));
static STANDARD_LOGIC: LazyLock<Prefixes> =
    LazyLock::new(|| index(include_str!("iec-standard-logic.tsv")));
static MODULES: LazyLock<Prefixes> = LazyLock::new(|| index(include_str!("iec-modules.tsv")));
static RELAYS: LazyLock<Prefixes> = LazyLock::new(|| index(include_str!("iec-relays.tsv")));
static TRANSISTORS: LazyLock<Prefixes> =
    LazyLock::new(|| index(include_str!("iec-transistors.tsv")));
static DIODES: LazyLock<Prefixes> = LazyLock::new(|| index(include_str!("iec-diodes.tsv")));

/// EN IEC 81346-2:2019 designators are based on the function of each component.
/// Keep unreviewed symbols and already annotated references unchanged.
pub(super) fn iec_prefix(component: &Component) -> Option<&'static str> {
    if component.power.is_some()
        || !component
            .body_styles
            .iter()
            .any(|name| is_iec_style(component, name))
    {
        return None;
    }
    let name = component.name.as_str();
    match component.field("Reference") {
        "J" | "J?" if name.starts_with("Conn_") || name.starts_with("Connector ") => {
            CONNECTORS.get(name).copied().or(Some("X"))
        }
        "RLS" | "RLS?" | "SK" | "SK?" if name.starts_with("RELS") => RELAYS.get(name).copied(),
        "SK" | "SK?" | "LDS" | "LDS?" => SOCKETS.get(name).copied(),
        "RL" | "RL?" => RELAYS.get(name).copied(),
        "J" | "J?" => CONNECTORS.get(name).or_else(|| SOCKETS.get(name)).copied(),
        "U" | "U?" => DEVICES.get(name).copied(),
        "IC" | "IC?" if matches!(name, "LSK389A_SOIC_8L" | "QPD1013") => {
            TRANSISTORS.get(name).copied()
        }
        "IC" | "IC?" => STANDARD_LOGIC
            .get(name)
            .or_else(|| MODULES.get(name))
            .copied(),
        "PCBM" | "PCBM?" => MODULES.get(name).copied(),
        "T" | "T?" => TRANSISTORS.get(name).copied(),
        "CORE" if matches!(name, "Core" | "Core_RM6" | "Core_RM7" | "Core_ETD54") => {
            MAGNETICS.get(name).copied()
        }
        "AS" if name == "Core_Adjusting_Screw_RM6" => MAGNETICS.get(name).copied(),
        "CL" if matches!(name, "Core_Clamp" | "Core_Clamp_RM6") => MAGNETICS.get(name).copied(),
        "YOKE" if name == "Core_Yoke_ETD54" => MAGNETICS.get(name).copied(),
        "COILF FORMER" if name.starts_with("Coil_Former_") => MAGNETICS.get(name).copied(),
        "DL" | "DL?" if name == "DL_DATA-DELAY-DEVICES_1513" => MAGNETICS.get(name).copied(),
        "TR" | "TR?"
            if name == "IND_WURTH_WE-SL_74420 4 windings"
                || name.starts_with("XFMR_")
                || name.starts_with("Transformer ") =>
        {
            MAGNETICS.get(name).copied()
        }
        "L" | "L?"
            if name.starts_with("IND_")
                || name.starts_with("Inductor Common Mode ")
                || name.starts_with("Inductor With Magnetic core")
                || matches!(
                    name,
                    "Inductor" | "Inductor 1Dot" | "Inductor Noise Suppression"
                )
                || matches!(
                    name,
                    "Ferrite Bead" | "Ferrite Bead Type2" | "Ferrite Bead [alt]"
                )
                || matches!(name, "Inductor 1Dot+2NC" | "XFMR_LAIRD_CMX1211Z321B-10") =>
        {
            MAGNETICS.get(name).copied()
        }
        "FL" | "FL?" if name.starts_with("FIL_") || name == "XFMR_MURATA_DXW21BN7511SL07" => {
            MAGNETICS.get(name).copied()
        }
        "D" | "D?" => DIODES.get(name).copied(),
        _ => None,
    }
}

pub(super) fn placement_fields(component: &Component, style: &str) -> Vec<(String, String)> {
    let prefix = if is_iec_style(component, style) {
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
