//! Solve a reviewed electrical projection without serialising design labels,
//! invoking an external engine or modifying the active document.
use spicesharp::{Circuit, Element, MIN_RESISTANCE};
use tiara_circuit::proteus::operating_point::{Kind, Network};

/// Return one potential per inspected net, including ground.
///
/// # Errors
/// Reject invalid or unsupported models, incomplete networks and solver failures.
pub fn operating_point(network: &Network) -> Result<Vec<f64>, String> {
    if network.ground >= network.nets || network.nets > spicesharp::MAX_DENSE_UNKNOWNS + 1 {
        return Err("Invalid DC network size or ground.".into());
    }
    let models = network
        .cards
        .iter()
        .map(|card| crate::editable_netlist::selected_diode(card))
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
    for (name, branch) in names.iter().zip(&network.branches) {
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
            Kind::Voltage(v) => Element::Voltage(v),
            Kind::Current(i) => Element::Current(i),
            Kind::Diode(group) => Element::Diode(*models.get(group).ok_or("Missing diode model.")?),
        };
        parts.push((name.as_str(), node(a)?, node(b)?, element));
    }
    let point = Circuit::new(parts)
        .and_then(|c| c.op())
        .map_err(|e| e.to_string())?;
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
}

#[cfg(test)]
#[path = "proteus_tests.rs"]
mod tests;
