//! Analog filter synthesis shared by Tools / Filter Design and SPICE export.
//! Check and Build go through the same circuit construction and AC validation.

use crate::filter_report::{Approximation, Realisation, Selectivity};
use serde::{Deserialize, Serialize};
use tiara_circuit::{
    schematic_document::Document,
    spice_netlist::{self, Analysis, Netlist, Sweep},
};
use tiara_simulation::ac_solver;

mod amplifier;
pub use amplifier::{Amplifier, SpiceAmplifier};
pub mod dtb;
mod macro_output;
pub use macro_output::macro_text;
mod math;
mod schematic;
#[cfg(test)]
mod tests;

/// Positive attenuation limits in dB. Edges in ascending Hz, including
/// stop edges. Resistance and active integrator capacitance are in Ω and F.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Spec {
    pub selectivity: Selectivity,
    pub approximation: Approximation,
    pub realisation: Realisation,
    #[serde(default)]
    pub amplifier: Option<Amplifier>,
    pub series_first: bool,
    pub pass_db: f64,
    pub stop_db: f64,
    /// Optional second band limits. Absent limits track the first band.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pass_db2: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop_db2: Option<f64>,
    pub edges: Vec<f64>,
    pub resistance: f64,
    pub capacitance: f64,
    pub start_hz: f64,
    pub stop_hz: f64,
}

#[derive(Debug, Serialize)]
pub struct Sample {
    pub hz: f64,
    pub db: f64,
    pub phase: f64,
}

#[derive(Debug, Serialize)]
pub struct Component {
    pub name: String,
    pub value: String,
}

#[derive(Debug, Serialize)]
pub struct Preview {
    pub order: u32,
    pub drive: f64,
    pub load: f64,
    pub points: Vec<Sample>,
    pub edges: Vec<Sample>,
    #[serde(rename = "targetEdges", skip_serializing_if = "Option::is_none")]
    pub target_edges: Option<Vec<Sample>>,
    pub parts: Vec<Component>,
    pub netlist: String,
}

/// A log grid with the exact edge frequencies included, even on narrow bands.
/// Subdivide each region so a narrow transition does not disappear in a
/// wide display range.
fn grid(spec: &Spec) -> Vec<f64> {
    let mut result = vec![spec.start_hz];
    let mut start = spec.start_hz;
    for end in spec.edges.iter().copied().chain([spec.stop_hz]) {
        if end > start {
            let ratio = end / start;
            for step in 1..64 {
                let hz = start * ratio.powf(f64::from(step) / 64.);
                if hz < end && result.last().is_some_and(|&prev| hz > prev) {
                    result.push(hz);
                }
            }
            result.push(end);
            start = end;
        }
    }
    // The geometric centre is the peak or transmission zero. Unequal
    // stop-band margins can place it between any two regular samples.
    let pass_edges = match (spec.selectivity, spec.edges.as_slice()) {
        (Selectivity::Bandpass, [_, low, high, _]) | (Selectivity::Bandstop, [low, _, _, high]) => {
            Some((*low, *high))
        }
        _ => None,
    };
    if let Some((low, high)) = pass_edges {
        let centre = (low * high).sqrt();
        if let Err(index) = result.binary_search_by(|hz| hz.total_cmp(&centre)) {
            result.insert(index, centre);
        }
    }
    result
}

// The pole calculation knows nothing about pins, node numbers or SPICE
// scaling. Compare it with the voltage at the actual Output marker, so a
// missing connection or wrong component value fails before the tab opens.
fn response(document: &Document, deck: &Netlist, edges: &[f64]) -> Result<Vec<Sample>, String> {
    if !deck.wanting.is_empty() {
        return Err(deck.wanting.join(", "));
    }
    let markers = spice_netlist::output_markers(document)?;
    let [output] = markers.as_slice() else {
        return Err("The filter needs exactly one Output marker.".into());
    };
    let table = ac_solver::ac_sweep_at(deck, edges)
        .map_err(|why| format!("Cannot verify filter response: {why}"))?;
    let expression = output.expression();
    let index = table
        .columns
        .iter()
        .position(|name| *name == expression)
        .ok_or("The filter output is disconnected.")?;
    table
        .rows
        .iter()
        .map(|row| {
            let voltage = row[index];
            let phase = row[index + 1];
            if !voltage.is_finite() || voltage < 0. || !phase.is_finite() {
                return Err(format!("Invalid AC response at {} Hz.", row[0]));
            }
            Ok(Sample {
                hz: row[0],
                db: 20. * voltage.max(1e-30).log10(),
                phase,
            })
        })
        .collect()
}

fn verify(
    document: &Document,
    deck: &Netlist,
    design: &math::Design,
    edges: &[f64],
) -> Result<(), String> {
    for sample in response(document, deck, edges)? {
        let hz = sample.hz;
        let (db, phase) = design.response(hz);
        let target = 10_f64.powf(db / 20.);
        let measured = 10_f64.powf(sample.db / 20.);
        // At a transmission zero, the phase is undefined. Check the
        // complex error in volts to keep the comparison meaningful there.
        let (sin, cos) = (sample.phase - phase).to_radians().sin_cos();
        let error = measured.mul_add(cos, -target).hypot(measured * sin);
        if !error.is_finite() || error > target.mul_add(1e-5, 1e-12) {
            return Err(format!(
                "The generated filter failed AC verification at {hz} Hz."
            ));
        }
    }
    Ok(())
}

fn synthesize(spec: &Spec) -> Result<(math::Design, Document, Netlist), String> {
    let design = math::calculate(spec)?;
    let document = schematic::build(spec, &design)?;
    let deck = spice_netlist::of(&document, "TIARA analog filter").asking_for(Analysis::Ac {
        sweep: Sweep::Decade,
        points: 64,
        from: spec.start_hz.to_string(),
        to: spec.stop_hz.to_string(),
    });
    let mut frequencies = spec.edges.clone();
    frequencies.extend(
        design
            .notches()
            .filter(|hz| (spec.start_hz..=spec.stop_hz).contains(hz)),
    );
    frequencies.sort_by(f64::total_cmp);
    frequencies.dedup();
    if spec.nonideal() {
        response(&document, &deck, &frequencies)?;
    } else {
        verify(&document, &deck, &design, &frequencies)?;
    }
    Ok((design, document, deck))
}

/// Calculate the response and preview the parts and deck of the actual draft.
///
/// # Errors
/// Returns the field, synthesis or electrical verification error.
pub fn check(spec: &Spec) -> Result<Preview, String> {
    let (design, document, deck) = synthesize(spec)?;
    let sample = |hz| {
        let (db, phase) = design.response(hz);
        Sample { hz, db, phase }
    };
    let mut frequencies = grid(spec);
    for zero in design.notches() {
        if (spec.start_hz..=spec.stop_hz).contains(&zero)
            && let Err(i) = frequencies.binary_search_by(|hz| hz.total_cmp(&zero))
        {
            frequencies.insert(i, zero);
        }
    }
    let targets: Vec<_> = spec.edges.iter().copied().map(sample).collect();
    let (points, edges, target_edges) = if spec.nonideal() {
        (
            response(&document, &deck, &frequencies)?,
            response(&document, &deck, &spec.edges)?,
            Some(targets),
        )
    } else {
        (frequencies.into_iter().map(sample).collect(), targets, None)
    };
    Ok(Preview {
        order: design.order,
        drive: design.drive,
        load: design.load,
        points,
        edges,
        target_edges,
        parts: document
            .parts()
            .iter()
            .filter(|part| part.kind != spice_netlist::GROUND_PART)
            .map(|part| Component {
                name: part.label.clone(),
                value: part.value.clone(),
            })
            .collect(),
        netlist: deck.to_text(),
    })
}

/// Rebuild from the input only. Never accept a client-supplied preview.
///
/// # Errors
/// Returns the same validation errors as [`check`].
pub fn verified_draft(spec: &Spec) -> Result<Document, String> {
    synthesize(spec).map(|(_, document, _)| document)
}
