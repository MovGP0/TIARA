//! Interactive AC uses the individual native test frequencies. The impedance
//! meters publish readings on the sheet without replacing an AC sweep page.
use crate::editor::context::meter_channel;
use serde::Serialize;
use std::collections::BTreeMap;
use tiara_circuit::schematic_document::{Document, Id, Part};
use tiara_circuit::schematic_file::is_impedance_meter_tag;
use tiara_circuit::spice_netlist::{self, MeterBinding};
use tiara_formats::numeric_format::parse_engineering_number;
use tiara_simulation::ac_solver::ComplexQuantity;
use tiara_simulation::instrument::{CircuitId, ImpedanceError, ImpedanceTest, Port};

use crate::editor::analysis::single_ac_point;

#[derive(Debug, Clone, Serialize)]
pub(super) struct Reading {
    pub id: Id,
    pub meter: String,
    pub frequency: f64,
    pub impedance: Option<ComplexQuantity>,
    pub admittance: Option<ComplexQuantity>,
}

fn meters(document: &Document) -> impl Iterator<Item = &Part> {
    document.parts().iter().filter(|part| {
        !part.hidden
            && document
                .native_component_class(part.id)
                .is_some_and(is_impedance_meter_tag)
    })
}

pub(super) fn has_meters(document: &Document) -> bool {
    meters(document).next().is_some()
}

pub(super) fn measure(circuit: CircuitId, document: &Document) -> Result<Vec<Reading>, String> {
    let mut meters_by_channel = BTreeMap::new();
    let mut tests = Vec::new();
    for component in meters(document) {
        let binding = spice_netlist::meter_at(document, component.id)
            .ok_or_else(|| format!("{} has no verified meter terminals.", component.label))??;
        let MeterBinding::Impedance(port) = binding else {
            return Err(format!("{} is not an impedance meter.", component.label));
        };
        let frequency = parse_engineering_number(&component.value)
            .ok()
            .filter(|hz| hz.is_finite() && *hz > 0.0)
            .ok_or_else(|| format!("{} needs a valid positive test frequency in Hz.", port.name))?;
        let channel = meter_channel(circuit, component.id);
        meters_by_channel.insert(channel, (component.id, port.name, frequency));
        tests.push(ImpedanceTest {
            method: tiara_simulation::instrument::ImpedanceMethod::TwoWire,
            connection: circuit.connect(channel, Port::Terminals(port.terminals))?,
            frequency_hz: Some(frequency),
        });
    }
    let readings = circuit
        .test_impedances(&tests, |frequency| {
            let hz = frequency.ok_or("Interactive AC requires a test frequency")?;
            spice_netlist::native_ac(document, "Interactive AC", single_ac_point(hz))
        })
        .map_err(|why| match why {
            ImpedanceError::Deck(message) => message,
            ImpedanceError::Network(error) => {
                format!("Interactive impedance requires a passive network. {error}")
            }
            ImpedanceError::Coupled(channel) => format!(
                "Isolate {} from the other impedance meters. Their test signals may interact.",
                meters_by_channel[&channel].1
            ),
            ImpedanceError::Channel(channel, message) => {
                let (_, name, hz) = &meters_by_channel[&channel];
                format!("{name} at {hz} Hz: {message}")
            }
        })?;
    Ok(meters_by_channel
        .into_iter()
        .map(|(channel, (id, meter, frequency))| {
            let (impedance, admittance) = readings[&channel].quantities();
            Reading {
                id,
                meter,
                frequency,
                impedance,
                admittance,
            }
        })
        .collect())
}
