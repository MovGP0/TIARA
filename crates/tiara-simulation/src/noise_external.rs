//! Noise spectra from the external SPICE process.

use super::{NoiseChannel, read_noise_channel, source};
use crate::simulator::{NoiseSamples, Simulator};
use crate::spice_netlist::{Netlist, VoltageOutput};

// After a null, bound the number of directives repeated on further refusals.
const RETRY_BATCH_POINTS: usize = 64;

pub(super) fn channel(
    simulator: &Simulator,
    deck: &Netlist,
    input: &str,
    output: &VoltageOutput,
    frequencies: &[f64],
) -> Result<NoiseChannel, String> {
    let mut result = NoiseChannel {
        name: output.name.clone(),
        output_kind: super::NoiseQuantity::Voltage,
        output_density: Vec::with_capacity(frequencies.len()),
        input_density: Vec::with_capacity(frequencies.len()),
    };
    let expression = output.expression();
    let mut remaining = frequencies;
    let mut nulls = Vec::new();
    while !remaining.is_empty() {
        let count = if nulls.is_empty() {
            remaining.len()
        } else {
            remaining.len().min(RETRY_BATCH_POINTS)
        };
        let requested = &remaining[..count];
        let samples = run_batch(simulator, deck, input, &expression, requested)?;
        let completed = samples.transfer_null.unwrap_or(count);
        if completed > 0 {
            let prefix = read_noise_channel(output, &requested[..completed], &samples.table)?;
            result.output_density.extend(prefix.output_density);
            result.input_density.extend(prefix.input_density);
        }
        if samples.transfer_null.is_some() {
            nulls.push(result.output_density.len());
            result.output_density.push(0.0);
            result.input_density.push(None);
        }
        remaining = &remaining[completed + usize::from(samples.transfer_null.is_some())..];
    }
    if !nulls.is_empty() {
        let missing: Vec<_> = nulls.iter().map(|&index| frequencies[index]).collect();
        let recovered = recover_output_density(simulator, deck, output, &missing)
            .map_err(|error| format!("Cannot recover output noise at zero transfer: {error}"))?;
        for (index, density) in nulls.into_iter().zip(recovered) {
            result.output_density[index] = density;
        }
    }
    restore_input_density(simulator, deck, output, frequencies, &mut result)?;
    Ok(result)
}

// Check every zero (including an omitted CSV input) and every apparent
// minimum power gain of 1e-20 against the physical unit-drive transfer.
// Even a very small nonzero gain still carries signal.
fn restore_input_density(
    simulator: &Simulator,
    deck: &Netlist,
    output: &VoltageOutput,
    frequencies: &[f64],
    result: &mut NoiseChannel,
) -> Result<(), String> {
    let candidates: Vec<_> = result
        .output_density
        .iter()
        .zip(&result.input_density)
        .enumerate()
        .filter_map(|(index, (&out, &input))| {
            let input = input?;
            (input == 0. || (out / input).mul_add(1e10, -1.0).abs() <= 16.0 * f64::EPSILON)
                .then_some(index)
        })
        .collect();
    for batch in candidates.chunks(RETRY_BATCH_POINTS) {
        let grid: Vec<_> = batch.iter().map(|&i| frequencies[i]).collect();
        let ac = simulator
            .run_excited_ac_grid(deck.clone(), &grid)
            .map_err(|error| error.to_string())?;
        let pair = |node: &str| -> Result<_, String> {
            if node == crate::spice_netlist::GROUND {
                return Ok(None);
            }
            let column = |part: &str| {
                let name = format!("{part}(V({node}))");
                ac.columns
                    .iter()
                    .position(|key| key.eq_ignore_ascii_case(&name))
                    .ok_or_else(|| format!("Missing {name} in noise transfer check."))
            };
            Ok(Some((column("Re")?, column("Im")?)))
        };
        let positive = pair(&output.node)?;
        let negative = pair(&output.reference)?;
        for (&index, row) in batch.iter().zip(&ac.rows) {
            let voltage = |columns: Option<(usize, usize)>| {
                columns.map_or((0.0, 0.0), |(re, im)| (row[re], row[im]))
            };
            let (a, b) = voltage(positive);
            let (c, d) = voltage(negative);
            let gain = (a - c).hypot(b - d);
            let density = (gain != 0.).then(|| result.output_density[index] / gain);
            if !gain.is_finite() || density.is_some_and(|v| !v.is_finite()) {
                return Err(format!("Invalid input noise at {} Hz.", frequencies[index]));
            }
            result.input_density[index] = density;
        }
    }
    Ok(())
}

fn run_batch(
    simulator: &Simulator,
    deck: &Netlist,
    input: &str,
    output: &str,
    frequencies: &[f64],
) -> Result<NoiseSamples, String> {
    let mut requested = deck.clone();
    // One-point directives preserve TIARA's inclusive grid, including a
    // fractional-decade interval that a SPICE DEC sweep would repartition.
    requested.lines.extend(
        frequencies
            .iter()
            .map(|frequency| format!(".NOISE {output} {input} LIN 1 {frequency:e} {frequency:e}")),
    );
    simulator
        .run_noise_samples(&requested, frequencies)
        .map_err(|error| error.to_string())
}

fn recover_output_density(
    simulator: &Simulator,
    deck: &Netlist,
    output: &VoltageOutput,
    frequencies: &[f64],
) -> Result<Vec<f64>, String> {
    let used = deck.lines.join("\n").to_ascii_lowercase();
    let tag = (1..=usize::MAX)
        .map(|index| format!("tiara_noise_{index}_"))
        .find(|tag| !used.contains(tag))
        .ok_or("No free isolated noise probe name.")?;
    let drive = format!("V{tag}drive");
    let shift = format!("{tag}shift");
    let probe = format!("{tag}probe");
    let mut recovery = source::with_unit_noise_input(deck, &drive);
    // An ideal VCVS observes the original differential voltage without
    // drawing current. The isolated AC source adds unit transfer to the
    // copy but contributes no noise and does not change the original bias.
    recovery.lines.push(format!("{drive} {shift} 0 DC 0 AC 1"));
    recovery.lines.push(format!(
        "E{tag}copy {probe} {shift} {} {} 1",
        output.node, output.reference
    ));
    let samples = run_batch(
        simulator,
        &recovery,
        &drive,
        &format!("V({probe})"),
        frequencies,
    )?;
    if samples.transfer_null.is_some() {
        return Err("The isolated noise probe reported zero transfer.".into());
    }
    Ok(read_noise_channel(output, frequencies, &samples.table)?.output_density)
}
