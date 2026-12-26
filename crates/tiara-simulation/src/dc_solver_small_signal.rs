//! Junction derivatives at the released working point. The Newton offset
//! currents and convergence shunts have no corresponding AC excitation.
use super::{Circuit, Error, Part, across_each, diode, solve_with_nodesets, transistor};
use crate::spice_netlist::Netlist;

pub(super) fn incremental(netlist: &Netlist) -> Result<Vec<Part>, Error> {
    let circuit = Circuit::read(netlist)?;
    if !circuit
        .parts
        .iter()
        .any(|part| matches!(part, Part::Diode { .. } | Part::Transistor { .. }))
    {
        return Ok(circuit.parts);
    }
    // The generic cards describe exactly the DC solver's documented laws.
    // Never infer that a particular manufacturer part has those parameters.
    for line in &netlist.lines {
        let fields = line.split_whitespace().collect::<Vec<_>>();
        let Some(name) = fields.first() else { continue };
        let supported = match name.as_bytes()[0].to_ascii_uppercase() {
            b'D' => {
                matches!(fields.as_slice(), [_, _, _, model] if model.eq_ignore_ascii_case("D"))
            }
            b'Q' => {
                matches!(fields.as_slice(), [_, _, _, _, model] if model.eq_ignore_ascii_case("NPN") || model.eq_ignore_ascii_case("PNP"))
            }
            _ => true,
        };
        if !supported {
            return Err(Error::Beyond(format!("{name}: unbound AC model in {line}")));
        }
    }
    let bias = solve_with_nodesets(&circuit.parts, &circuit.nodesets, false)?;
    let voltages = across_each(&circuit.parts, &bias);
    let mut parts = Vec::with_capacity(circuit.parts.len());
    for (part, [v1, v2]) in circuit.parts.into_iter().zip(voltages) {
        match part {
            Part::Diode { from, to } => {
                let scale = diode::THERMAL * diode::EMISSION;
                let slope =
                    diode::SATURATION / scale * (v1.min(diode::STRAIGHT_ABOVE) / scale).exp();
                parts.push(conductance(&from, &to, slope));
            }
            Part::Transistor {
                collector,
                base,
                emitter,
                npn,
            } => {
                let sign = if npn { 1.0 } else { -1.0 };
                let slope = |voltage: f64| {
                    let exponent = sign * voltage / diode::THERMAL;
                    if exponent >= 40.0 {
                        return Err(Error::Beyond(
                            "transistor bias at the exponential limit".into(),
                        ));
                    }
                    Ok(transistor::SATURATION / diode::THERMAL * exponent.exp())
                };
                let forward = slope(v1)?;
                let reverse = slope(v2)?;
                // dIb = gf/BF dVbe + gr/BR dVbc. The two transport terms
                // flow from collector to emitter with opposite signs.
                parts.push(conductance(
                    &base,
                    &emitter,
                    forward / transistor::FORWARD_GAIN,
                ));
                parts.push(conductance(
                    &base,
                    &collector,
                    reverse / transistor::REVERSE_GAIN,
                ));
                for (sense, gain) in [(&emitter, forward), (&collector, -reverse)] {
                    parts.push(Part::Vccs {
                        from: collector.clone(),
                        to: emitter.clone(),
                        sense_from: base.clone(),
                        sense_to: sense.clone(),
                        gain,
                    });
                }
            }
            other => parts.push(other),
        }
    }
    Ok(parts)
}

fn conductance(from: &str, to: &str, gain: f64) -> Part {
    Part::Vccs {
        from: from.into(),
        to: to.into(),
        sense_from: from.into(),
        sense_to: to.into(),
        gain,
    }
}
