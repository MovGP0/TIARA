//! Bind amplifier roles by declaration name. A low-frequency test drives
//! each input separately before the model is replicated through the ladder.
use super::SpiceAmplifier;
use tiara_circuit::spice_netlist::{Netlist, standalone_model_cards};
use tiara_format_spice_library::body;
use tiara_simulation::ac_solver;

impl SpiceAmplifier {
    pub(super) fn wrapper(&self) -> Result<String, String> {
        if self.source.len() > 64 * 1024 || self.source.contains('\0') {
            return Err("Supply up to 64 KiB of SPICE text.".into());
        }
        let source = self.source.trim_start_matches('\u{feff}');
        let selected = body::select(source, self.model.trim()).map_err(|why| why.to_string())?;
        let signature = &selected.root().signature;
        if !signature.optional_terminals.is_empty()
            || selected.global("TIARA_COIL").is_some()
            || selected.global("TIARA_AMP").is_some()
        {
            return Err(
                "Use fixed terminals and avoid reserved names TIARA_AMP and TIARA_COIL.".into(),
            );
        }
        let mut roles = vec![
            (&self.positive, "p"),
            (&self.negative, "n"),
            (&self.output, "out"),
        ];
        let rails = match (&self.positive_rail, &self.negative_rail, self.supply) {
            (None, None, None) => String::new(),
            (Some(plus), Some(minus), Some(v)) if v.is_finite() && v > 0. => {
                roles.extend([(plus, "vdd"), (minus, "vss")]);
                format!("Vplus vdd 0 {v:e}\nVminus vss 0 -{v:e}\n")
            }
            _ => {
                return Err(
                    "Specify both supply pins and a positive rail voltage, or omit all three."
                        .into(),
                );
            }
        };
        let mut pins = vec![""; signature.terminals.len()];
        for (name, node) in roles {
            let at = signature
                .terminals
                .iter()
                .position(|pin| pin.eq_ignore_ascii_case(name.trim()))
                .ok_or_else(|| format!("Unknown op-amp terminal {name}."))?;
            if !pins[at].is_empty() {
                return Err("Assign each op-amp terminal exactly once.".into());
            }
            pins[at] = node;
        }
        if pins.contains(&"") {
            return Err("Map every terminal of a three- or five-pin op-amp.".into());
        }

        let wrapper = format!(
            ".SUBCKT TIARA_AMP p n out\n{rails}Xuser {} {}\n.ENDS TIARA_AMP\n{source}",
            pins.join(" "),
            signature.name
        );
        let probe = body::select(&wrapper, "TIARA_AMP").map_err(|why| why.to_string())?;
        let lines = standalone_model_cards(&probe)?;
        if lines.iter().any(|line| {
            let mut fields = line.split_whitespace();
            fields.next().is_some_and(|id| id.starts_with(['I', 'V']))
                && fields
                    .skip_while(|field| *field != "AC")
                    .nth(1)
                    .is_some_and(|s| s.parse::<f64>() != Ok(0.))
        }) {
            return Err("Remove internal AC excitations from the op-amp model.".into());
        }
        check_polarity(&lines)?;
        Ok(wrapper)
    }
}

fn check_polarity(cards: &[String]) -> Result<(), String> {
    for (plus, minus, sign) in [(1, 0, 1.), (0, 1, -1.)] {
        let mut deck = Netlist::default();
        deck.lines.extend_from_slice(cards);
        deck.lines.extend([
            format!("Vpositive 1 0 DC 0 AC {plus}"),
            format!("Vnegative 2 0 DC 0 AC {minus}"),
            "Rload 3 0 1meg".into(),
        ]);
        let table = ac_solver::ac_sweep_at(&deck, &[1.])
            .map_err(|why| format!("Cannot verify op-amp pins at 1 Hz. {why}"))?;
        let mag = table.column("V(3)").ok_or("Missing op-amp output.")?[0];
        let phase = table.column("P(3)").ok_or("Missing op-amp phase.")?[0];
        if !mag.is_finite() || !phase.is_finite() || sign * mag * phase.to_radians().cos() <= 1. {
            return Err("Check op-amp polarity. At 1 Hz each input must produce opposite gain above unity into 1 MΩ.".into());
        }
    }
    Ok(())
}
