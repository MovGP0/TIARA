//! Refer noise to the measured input voltage, including its return node.
use super::{
    Document, NoiseChannel, NoiseInput, NoiseInputKind, PreparedNoise, Simulator, Table,
    VoltageOutput, source, spice_netlist,
};
use crate::schematic_document::NoteKind;

pub(super) fn resolve(document: &Document) -> Result<Option<VoltageOutput>, String> {
    let markers = spice_netlist::analysis_marker_nodes(document, NoteKind::Input)?;
    match markers.as_slice() {
        [] => Ok(None),
        [marker] if marker.signal != marker.reference => Ok(Some(VoltageOutput {
            name: marker.note.text.clone(),
            node: marker.signal.clone(),
            reference: marker.reference.clone(),
        })),
        [_] => Err("The Noise Analysis Input marker has both terminals on the same node.".into()),
        _ => Err(
            "Noise Analysis needs a single Input marker. Remove the additional input references."
                .into(),
        ),
    }
}

pub(super) fn refer(
    prepared: &PreparedNoise,
    marker: &VoltageOutput,
    channels: &mut [NoiseChannel],
    simulator: Option<&Simulator>,
) -> Result<NoiseInput, String> {
    let deck = source::with_unit_noise_input(&prepared.deck, &prepared.input.name);
    let mut offset = 0;
    for grid in prepared.frequencies.chunks(64) {
        let ac = if let Some(engine) = simulator {
            engine
                .run_excited_ac_grid(deck.clone(), grid)
                .map_err(|why| why.to_string())?
        } else {
            crate::ac_solver::ac_sweep_at(&deck, grid).map_err(|why| why.to_string())?
        };
        if ac.rows.len() != grid.len() {
            return Err("The Input marker AC response has an incomplete frequency grid.".into());
        }
        let positive = voltage(&ac, &marker.node, simulator.is_some())?;
        let negative = voltage(&ac, &marker.reference, simulator.is_some())?;
        for (&frequency, row) in grid.iter().zip(&ac.rows) {
            let (a, b) = positive.read(row)?;
            let (c, d) = negative.read(row)?;
            // FUN_017C8650 mode 7 subtracts the two complex phasors before
            // taking the magnitude. Spectra initially refer to a unit source.
            let gain = (a - c).hypot(b - d);
            if gain == 0.0 || !gain.is_finite() {
                return Err(format!(
                    "Input marker {} has zero or invalid AC voltage at {frequency} Hz.",
                    marker.name
                ));
            }
            for channel in &mut *channels {
                if let Some(input) = &mut channel.input_density[offset] {
                    *input *= gain;
                    if !input.is_finite() {
                        return Err(format!("Input noise is not finite at {frequency} Hz."));
                    }
                }
            }
            offset += 1;
        }
    }
    Ok(NoiseInput {
        name: marker.name.clone(),
        kind: NoiseInputKind::Voltage,
    })
}

struct Voltage {
    columns: Option<(usize, usize)>,
    rectangular: bool,
}

fn voltage(table: &Table, node: &str, rectangular: bool) -> Result<Voltage, String> {
    let column = |label: String| {
        table
            .columns
            .iter()
            .position(|key| key.eq_ignore_ascii_case(&label))
            .ok_or_else(|| format!("Input marker is missing {label} in the AC solution."))
    };
    let columns = if node == spice_netlist::GROUND {
        None
    } else if rectangular {
        Some((
            column(format!("Re(V({node}))"))?,
            column(format!("Im(V({node}))"))?,
        ))
    } else {
        Some((column(format!("V({node})"))?, column(format!("P({node})"))?))
    };
    Ok(Voltage {
        columns,
        rectangular,
    })
}

impl Voltage {
    fn read(&self, row: &[f64]) -> Result<(f64, f64), String> {
        let Some((i, j)) = self.columns else {
            return Ok((0.0, 0.0));
        };
        let (&first, &second) = row
            .get(i)
            .zip(row.get(j))
            .ok_or("Incomplete Input marker response.")?;
        if self.rectangular {
            return Ok((first, second));
        }
        let (sin, cos) = second.to_radians().sin_cos();
        Ok((first * cos, first * sin))
    }
}
