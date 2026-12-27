//! Resistive DC targets. The pot uses its original reference as a
//! selection key, never either of the two generated leg names.
use super::{BTreeMap, BTreeSet, Net, nodes_of};
use crate::device_catalogue::Symbol;
use crate::global_parameters::Bindings;
use crate::schematic_document::{Document, Part};
use crate::schematic_file::{NativeLinearModel, potentiometer::TAG};

fn safe_reference(label: &str) -> bool {
    !label.is_empty()
        && label
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

/// Only an explicit three-terminal binding establishes the wiper.
#[must_use]
pub fn is_potentiometer(part: &Part) -> bool {
    if part.pins.len() != 3 || part.registry.is_some() {
        return false;
    }
    let Some(identity) = &part.catalogue else {
        return part.kind == "POT"
            && ["1", "2", "3"]
                .iter()
                .all(|n| part.pins.iter().any(|pin| pin.name == *n));
    };
    let Symbol::Library {
        fields,
        numbers,
        exclude_from_sim: false,
        ..
    } = &identity.symbol
    else {
        return false;
    };
    let field = |key| {
        fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    };
    field("Sim.Device") == Some("R")
        && field("Sim.Type") == Some("POT")
        && field("Sim.Pins")
            .is_some_and(|pins| pins.split_whitespace().eq(["1=r0", "2=wiper", "3=r1"]))
        && numbers.len() == 3
        && ["1", "2", "3"]
            .iter()
            .all(|n| numbers.iter().any(|number| number == n))
}

pub(super) fn has_track(document: &Document, part: &Part) -> bool {
    is_potentiometer(part) && matches!(document.native_component_class(part.id), None | Some(TAG))
}

/// Additional DC sweep targets after independent sources. A potentiometer
/// is selected by wiper position and is only eligible for the main sweep.
#[must_use]
pub fn resistive_sweep_targets(document: &Document) -> Vec<String> {
    let references = super::element_references(document);
    let mut names = Vec::new();
    for part in document.parts() {
        if part.hidden || document.is_jumper(part) || document.macro_body(part.id).is_some() {
            continue;
        }
        let name = match document.native_component_class(part.id) {
            Some(0x020a) if part.pins.len() == 2 => references.get(&part.id).cloned(),
            Some(TAG)
                if is_potentiometer(part)
                    && safe_reference(&part.label)
                    && matches!(
                        part.native_linear_model,
                        Some(Ok(NativeLinearModel::Potentiometer(_)))
                    ) =>
            {
                Some(format!("POT {}", part.label))
            }
            None if part.pins.len() == 2
                && part.registry.as_ref().is_some_and(|identity| {
                    identity.linear_model()
                        == Some(crate::component_registry::LinearModel::Resistor)
                        && super::registry::numbered_pair(part)
                }) =>
            {
                Some(super::native::reference(part, 'R'))
            }
            None if is_potentiometer(part) && safe_reference(&part.label) => {
                Some(format!("POT {}", part.label))
            }
            None if part.catalogue.is_some() => super::library::target(part, &['R']),
            None if part.kind == "R"
                && part.pins.len() == 2
                && part.registry.is_none()
                && part.catalogue.is_none()
                && part.label.starts_with(['R', 'r'])
                && safe_reference(&part.label) =>
            {
                references.get(&part.id).cloned()
            }
            _ => continue,
        };
        names.extend(name);
    }
    names.sort();
    names
}

fn resolve(text: &str, bindings: &Bindings) -> Result<f64, String> {
    tiara_formats::numeric_format::parse_engineering_number(text)
        .or_else(|_| bindings.evaluate(text))
}

/// Split a draft potentiometer value without evaluating parameter references.
/// # Errors
/// Rejects a percentage without a preceding resistance.
pub fn draft_potentiometer_fields(value: &str) -> Result<(&str, Option<&str>), String> {
    let value = value.trim();
    if let Some(pair) = value.strip_suffix('%') {
        let (resistance, position) = pair
            .trim_end()
            .rsplit_once(char::is_whitespace)
            .ok_or("Enter a total resistance and optional wiper percentage, e.g. 10k 25%.")?;
        Ok((resistance.trim(), Some(position)))
    } else {
        Ok((value, None))
    }
}

fn draft_values(value: &str, bindings: &Bindings) -> Result<(f64, f64), String> {
    let (resistance, position) = draft_potentiometer_fields(value)?;
    Ok((
        resolve(resistance, bindings)?,
        position.map_or(Ok(50.), |p| resolve(p, bindings))?,
    ))
}

fn validate_track(total: f64, position: f64) -> Result<(), String> {
    if !total.is_finite() || total <= 0.0 || !(0.0..=100.0).contains(&position) {
        return Err("expected positive resistance and a wiper position from 0 to 100%".into());
    }
    Ok(())
}

/// Check a proposed draft value against the same bindings used for simulation.
/// # Errors
/// Rejects unresolved parameters, invalid resistance and out-of-range positions.
pub fn validate_draft_potentiometer(document: &Document, value: &str) -> Result<(), String> {
    let bindings =
        Bindings::new(&document.global_parameters().rows).map_err(|why| why.to_string())?;
    let (total, position) = draft_values(value, &bindings)?;
    validate_track(total, position)
}

fn terminals<'a>(part: &Part, nodes: &'a [String]) -> Result<[&'a str; 3], String> {
    let [_, _, _] = nodes else {
        return Err("connect both ends and the wiper".into());
    };
    if let Some(identity) = &part.catalogue
        && let Symbol::Library { numbers, .. } = &identity.symbol
    {
        let node = |pin| {
            numbers
                .iter()
                .zip(nodes)
                .find_map(|(n, node)| (n == pin).then_some(node.as_str()))
                .ok_or("missing numbered potentiometer terminal")
        };
        return Ok([node("1")?, node("3")?, node("2")?]);
    }
    // FUN_00f4fb30 uses terminals 1 and 2 as track ends and 3 as the wiper.
    let pin = |name| {
        part.pins
            .iter()
            .zip(nodes)
            .find_map(|(p, node)| (p.name == name).then_some(node.as_str()))
    };
    match (pin("1"), pin("2"), pin("3")) {
        (Some(first), Some(second), Some(wiper)) => Ok([first, second, wiper]),
        _ => Err("expected terminals 1, 2 and 3".into()),
    }
}

pub(super) fn legs(
    part: &Part,
    nets: &[Net],
    numbers: &BTreeMap<u32, String>,
    names: &mut BTreeSet<String>,
    bindings: &Bindings,
) -> Result<[String; 2], String> {
    if !safe_reference(&part.label) {
        return Err("the potentiometer needs an alphanumeric reference".into());
    }
    if part
        .pin_places()
        .into_iter()
        .any(|(_, at)| nets.iter().any(|n| n.is_a_bus && n.holds(at)))
    {
        return Err("a potentiometer terminal connects to a bus".into());
    }
    let (nodes, loose) = nodes_of(part, nets, numbers);
    if !loose.is_empty() {
        return Err(format!(
            "unconnected potentiometer pin(s) {}",
            loose.join(", ")
        ));
    }
    let [first, second, wiper] = terminals(part, &nodes)?;
    let (total, position) = match &part.native_linear_model {
        Some(Ok(NativeLinearModel::Potentiometer(model))) => model.values(&part.value, bindings)?,
        Some(Err(message)) => return Err((*message).into()),
        Some(Ok(_)) => return Err("its native model does not match the potentiometer".into()),
        None => draft_values(&part.value, bindings)?,
    };
    validate_track(total, position)?;
    let [left, right] = ["A", "B"].map(|leg| format!("R{}_{leg}", part.label));
    let keys = [&left, &right].map(|name| name.to_ascii_uppercase());
    if keys.iter().any(|key| names.contains(key)) {
        return Err("a potentiometer leg name is already in use".into());
    }
    names.extend(keys);
    let (a, b) = potentiometer_legs(total, position);
    if a <= 0.0 || b <= 0.0 {
        return Err("the potentiometer resistance is too small to resolve".into());
    }
    Ok([
        format!("{left} {first} {wiper} {a:e}"),
        format!("{right} {wiper} {second} {b:e}"),
    ])
}

/// Split a positive track resistance at a validated 0–100 percent setting.
///
/// The solver needs two positive resistances, so limit each end stop to
/// one ten-billionth of the track and preserve the total resistance.
#[must_use]
pub fn potentiometer_legs(total: f64, percent: f64) -> (f64, f64) {
    let a = total * (percent / 100.0).clamp(1e-10, 1.0 - 1e-10);
    (a, total - a)
}
