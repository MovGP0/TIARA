//! Solve a reviewed electrical projection without serialising design labels,
//! invoking an external engine or modifying the active document.
use tiara_circuit::proteus::operating_point::{Kind, Network};
use tiara_spice::{Circuit, Element, MIN_RESISTANCE};

enum Selected {
    Diode(tiara_spice::DiodeModel),
    Npn(
        tiara_spice::BipolarModel,
        Box<tiara_spice::BipolarDynamics>,
        tiara_spice::BipolarSubstrate,
    ),
}

// Each input is an isolated logical card. Reserve the first physical line
// for the SPICE title and refuse extraneous records or unsupported effects.
fn selected(card: &str) -> Result<Selected, String> {
    let deck = format!("Selected model\n{card}\n");
    let source = tiara_format_spice::source::scan(&deck).map_err(|_| "Invalid model card.")?;
    let [record] = source.records.as_slice() else {
        return Err("Expected one model declaration.".into());
    };
    let declaration =
        tiara_format_spice::model::parse(record).map_err(|_| "Invalid SPICE model.")?;
    if declaration.family.text.eq_ignore_ascii_case("D") {
        return crate::editable_netlist::selected_diode(record).map(Selected::Diode);
    }
    if !declaration.family.text.eq_ignore_ascii_case("NPN") {
        return Err("Expected a diode or NPN model.".into());
    }
    let mut model = tiara_spice::BipolarModel::default();
    let mut storage = tiara_spice::BipolarDynamics::default();
    let mut substrate = tiara_spice::BipolarSubstrate::default();
    let mut seen = std::collections::BTreeSet::new();
    for (key, token) in declaration.assignments {
        let name = key.text.to_ascii_uppercase();
        let name = match name.as_str() {
            "VA" => "VAF",
            "VB" => "VAR",
            "IK" => "IKF",
            "PE" => "VJE",
            "PC" => "VJC",
            "ME" => "MJE",
            "MC" => "MJC",
            "CCS" => "CJS",
            "PS" => "VJS",
            "MS" => "MJS",
            name => name,
        };
        if !seen.insert(name.to_owned()) {
            return Err("Duplicate NPN parameter.".into());
        }
        let value = crate::spice_commands::parse_number(token.text)
            .map_err(|_| "Invalid NPN parameter value.")?;
        match name {
            "IS" => model.saturation_current = value,
            "BF" => model.forward_beta = value,
            "BR" => model.reverse_beta = value,
            "NF" => model.forward_emission = value,
            "NR" => model.reverse_emission = value,
            "VAF" => model.forward_early = (value != 0.).then_some(value),
            "VAR" => model.reverse_early = (value != 0.).then_some(value),
            "IKF" => model.forward_knee = (value != 0.).then_some(value),
            "IKR" => model.reverse_knee = (value != 0.).then_some(value),
            "ISE" => model.emitter_leakage = value,
            "ISC" => model.collector_leakage = value,
            "NE" => model.emitter_leak_emission = value,
            "NC" => model.collector_leak_emission = value,
            "RC" => model.collector_resistance = value,
            "RE" => model.emitter_resistance = value,
            "RB" => model.base_resistance = value,
            "RBM" => model.minimum_base_resistance = Some(value),
            "IRB" => model.half_resistance_current = value,
            "CJE" => storage.cje = value,
            "CJC" => storage.cjc = value,
            "CJS" => substrate.cjs = value,
            "VJS" => substrate.vjs = value,
            "MJS" => substrate.mjs = value,
            "VJE" => storage.vje = value,
            "VJC" => storage.vjc = value,
            "MJE" => storage.mje = value,
            "MJC" => storage.mjc = value,
            "XCJC" => storage.xcjc = value,
            "FC" => storage.fc = value,
            "TF" => storage.tf = value,
            "TR" => storage.tr = value,
            "PTF" => storage.ptf = value,
            "XTF" => storage.xtf = value,
            "VTF" => storage.vtf = value,
            "ITF" => storage.itf = value,
            _ => return Err("Unsupported NPN parameter.".into()),
        }
    }
    if !model.valid() || !storage.valid() || !substrate.valid() {
        return Err("NPN parameter outside the supported range.".into());
    }
    Ok(Selected::Npn(model, Box::new(storage), substrate))
}

fn with_circuit<T>(
    network: &Network,
    initial: Option<(usize, f64)>,
    evaluate: impl FnOnce(&Circuit<'_>, &[String], &[String]) -> Result<T, String>,
) -> Result<T, String> {
    if network.ground >= network.nets || network.nets > tiara_spice::MAX_SPARSE_UNKNOWNS + 1 {
        return Err("Invalid DC network size or ground.".into());
    }
    let models = network
        .cards
        .iter()
        .map(|card| selected(card))
        .collect::<Result<Vec<_>, _>>()?;
    let nodes: Vec<_> = (0..network.nets)
        .map(|i| {
            if i == network.ground {
                "0".to_owned()
            } else {
                format!("N{i}")
            }
        })
        .collect();
    let node = |i: usize| nodes.get(i).map(String::as_str).ok_or("Unknown DC net.");
    let names: Vec<_> = (0..network.branches.len())
        .map(|i| format!("B{i}"))
        .collect();
    let mut parts = Vec::new();
    let mut dynamics = Vec::new();
    for (index, (name, branch)) in names.iter().zip(&network.branches).enumerate() {
        let bias = |value| {
            initial
                .filter(|(i, _)| *i == index)
                .map_or(value, |(_, v)| v)
        };
        let [a, b] = branch.ends;
        if a == b {
            return Err("Shorted DC branch.".into());
        }
        let element = match branch.kind {
            Kind::Resistance(r) if r < MIN_RESISTANCE => {
                return Err("Resistance below the solver minimum.".into());
            }
            Kind::Resistance(r) => Element::Resistor(r),
            Kind::Capacitance(c) => Element::Capacitor(c),
            Kind::Inductance(l) => Element::Inductor(l),
            Kind::Voltage(v) => Element::Voltage(bias(v)),
            Kind::Current(i) => Element::Current(bias(i)),
            Kind::Diode(group) => {
                let Some(Selected::Diode(diode)) = models.get(group) else {
                    return Err("Missing diode model.".into());
                };
                Element::Diode(*diode)
            }
            Kind::Npn { group, base } => {
                let Some(Selected::Npn(model, storage, substrate)) = models.get(group) else {
                    return Err("Missing NPN model.".into());
                };
                dynamics.push((name.as_str(), **storage, *substrate));
                Element::Bipolar(node(base)?, *model)
            }
        };
        parts.push((name.as_str(), node(a)?, node(b)?, element));
    }
    let mut circuit = crate::parallel::circuit(parts).map_err(|e| e.to_string())?;
    for (name, storage, substrate) in dynamics {
        circuit = circuit
            .with_bipolar_dynamics(name, storage)
            // Reviewed three-pin Q devices omit the optional substrate node.
            // SPICE connects this terminal to ground, even for a floating emitter.
            .and_then(|bound| bound.with_bipolar_substrate(name, "0", substrate))
            .map_err(|e| e.to_string())?;
    }
    evaluate(&circuit, &nodes, &names)
}

/// Return one potential per inspected net, including ground.
///
/// # Errors
/// Reject invalid or unsupported models, incomplete networks and solver failures.
pub fn operating_point(network: &Network) -> Result<Vec<f64>, String> {
    with_circuit(network, None, |circuit, nodes, _| {
        let point = circuit.op().map_err(|e| e.to_string())?;
        nodes
            .iter()
            .map(|name| {
                let v = point.voltage(name).map_err(|e| e.to_string())?;
                if v.is_finite() {
                    Ok(v)
                } else {
                    Err("Non-finite DC result.".into())
                }
            })
            .collect()
    })
}

#[path = "proteus_transient.rs"]
mod time;
pub use time::{Excitation, Integration, TransientRequest, transient};

fn stimulus(network: &Network, source: usize, output: usize) -> Result<usize, String> {
    if output >= network.nets || output == network.ground {
        return Err("Choose an output net other than GND.".into());
    }
    let &branch = network
        .sources
        .get(&source)
        .ok_or("Select an independent source.")?;
    if !network
        .branches
        .get(branch)
        .is_some_and(|b| matches!(b.kind, Kind::Voltage(_) | Kind::Current(_)))
    {
        return Err("Invalid source binding.".into());
    }
    Ok(branch)
}

/// Frequency limits in hertz, inclusive. Source and output are indices
/// from the original project inspection, independent of display names.
#[derive(Debug, Clone, Copy)]
pub struct AcSweep {
    pub source: usize,
    pub output: usize,
    pub start: f64,
    pub stop: f64,
    pub points: u32,
    pub logarithmic: bool,
}

/// Small-signal voltage relative to ground with a single unit excitation.
///
/// Each row is frequency, real part and imaginary part. Voltage sources
/// give V/V, current sources give V/A in their confirmed direction.
///
/// # Errors
/// Rejects invalid or oversized sweeps, missing sources, ground as the
/// output and any failed sample. Never returns partial results.
pub fn ac_sweep(network: &Network, sweep: AcSweep) -> Result<Vec<[f64; 3]>, String> {
    let AcSweep {
        source,
        output,
        start,
        stop,
        points,
        logarithmic,
    } = sweep;
    if !(start > 0. && stop > start && (stop * std::f64::consts::TAU).is_finite()) {
        return Err("Choose positive, increasing frequencies in Hz.".into());
    }
    if !(2..=1001).contains(&points) {
        return Err("Choose between 2 and 1001 frequency points.".into());
    }
    let branch = stimulus(network, source, output)?;
    with_circuit(network, None, |circuit, nodes, names| {
        let drives = [(names[branch].as_str(), tiara_spice::Complex64::ONE)];
        let mut previous = 0.;
        (0..points)
            .map(|i| {
                // Interpolate the logarithms independently so stop/start cannot overflow.
                let fraction = f64::from(i) / f64::from(points - 1);
                let hz = if i == 0 {
                    start
                } else if i == points - 1 {
                    stop
                } else if logarithmic {
                    (stop.ln() - start.ln()).mul_add(fraction, start.ln()).exp()
                } else {
                    (stop - start).mul_add(fraction, start)
                };
                if !hz.is_finite() || hz <= previous || hz > stop {
                    return Err("Frequency points are indistinguishable. Widen the sweep.".into());
                }
                previous = hz;
                let value = circuit
                    .ac(hz, &drives)
                    .and_then(|p| p.voltage(&nodes[output]))
                    .map_err(|e| format!("AC at {hz} Hz: {e}"))?;
                if !value.norm().is_finite() {
                    return Err("Non-finite AC response.".into());
                }
                Ok([hz, value.re, value.im])
            })
            .collect()
    })
}

#[cfg(test)]
#[path = "proteus_tests.rs"]
mod tests;
