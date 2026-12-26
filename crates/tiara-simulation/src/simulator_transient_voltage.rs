use std::collections::{BTreeMap, BTreeSet};

use super::{
    Analysis, Capacitors, Error, InitialSample, NATIVE_INITIAL_VOLTAGE, Netlist, Table,
    TransientInitialState, capacitor_preset, source_fields, temporary_name, unsupported, zero_row,
};
use crate::dc_solver::initial_voltage::{VoltageForest, VoltagePreset};
use crate::independent_source;

pub(super) fn read_markers(netlist: &Netlist) -> Result<(Vec<usize>, Vec<VoltagePreset>), Error> {
    let mut lines = Vec::new();
    let mut markers = Vec::new();
    for (index, line) in netlist.lines.iter().enumerate() {
        let mut words = line.split_whitespace();
        if !words
            .next()
            .is_some_and(|word| word.eq_ignore_ascii_case(NATIVE_INITIAL_VOLTAGE))
        {
            continue;
        }
        let words = line.split_whitespace().collect::<Vec<_>>();
        let name = words.get(1).copied().unwrap_or(NATIVE_INITIAL_VOLTAGE);
        if let Some(mut marker) = VoltagePreset::read(&words, line, NATIVE_INITIAL_VOLTAGE)
            .map_err(|why| unsupported(name, &format!("an invalid voltage preset: {why}")))?
        {
            marker.normalize_spice_nodes();
            lines.push(index);
            if marker.from != marker.to || marker.volts != 0.0 {
                markers.push(marker);
            }
        }
    }
    Ok((lines, markers))
}

pub(super) fn node(name: &str) -> String {
    if name.eq_ignore_ascii_case("GND") {
        "0".into()
    } else {
        name.to_ascii_uppercase()
    }
}

pub(super) fn apply(
    netlist: &Netlist,
    request: &mut Netlist,
    initial: &mut InitialSample,
    capacitors: &Capacitors<'_>,
    used_names: &mut BTreeSet<String>,
    markers: &[VoltagePreset],
    state: TransientInitialState,
) -> Result<(), Error> {
    let groups = capacitors
        .iter()
        .map(|(pair, group)| capacitor_preset(pair, group).map(|preset| (pair, group, preset)))
        .collect::<Result<Vec<_>, _>>()?;
    let mut stored = VoltageForest::default();
    let mut clamps = VoltageForest::default();
    let sources = if markers.is_empty() && groups.is_empty() {
        Vec::new()
    } else {
        ideal_voltages(netlist, state)?
    };
    for source in &sources {
        add(&mut clamps, source)?;
    }
    let marked = if state == TransientInitialState::Saved && !markers.is_empty() {
        for marker in markers {
            add(&mut stored, marker)?;
        }
        for ([from, to], _, preset) in &groups {
            if let Some((name, volts)) = preset {
                stored.add(from, to, *volts, name).map_err(refused)?;
            }
        }
        stored.marked_voltages(markers).map_err(refused)?
    } else {
        BTreeMap::new()
    };
    for (pair @ [from, to], group, preset) in groups {
        let Some(first) = group.first() else { continue };
        let volts = preset.map_or_else(
            || {
                marked.get(from.as_str()).copied().unwrap_or(0.0)
                    - marked.get(to.as_str()).copied().unwrap_or(0.0)
            },
            |(_, value)| value,
        );
        if clamps.add(from, to, volts, first.name).map_err(refused)? {
            initial.constrain_capacitors(pair, group, volts, used_names)?;
        } else {
            if initial.redundant.is_none() {
                initial.redundant = Some(super::currents::Network::new(
                    netlist, capacitors, &sources,
                )?);
            }
            for capacitor in group {
                initial.deck.lines[capacitor.index].clear();
            }
        }
        if state == TransientInitialState::Saved {
            // A differential IC seeds both terminals in one solve. Per-element
            // capacitor ICs can overwrite the voltage set by an earlier card.
            push_ic(request, from, to, volts);
        }
    }
    for marker in markers {
        let VoltagePreset {
            name,
            from,
            to,
            volts,
        } = marker;
        if add(&mut clamps, marker)? {
            let source = temporary_name(used_names, name, 'V')?;
            initial
                .deck
                .lines
                .push(format!("{source} {from} {to} {volts:e}"));
        }
        if state == TransientInitialState::Saved {
            push_ic(request, from, to, *volts);
        }
    }
    Ok(())
}

fn add<'a>(forest: &mut VoltageForest<'a>, preset: &'a VoltagePreset) -> Result<bool, Error> {
    forest
        .add(&preset.from, &preset.to, preset.volts, &preset.name)
        .map_err(refused)
}

fn refused(why: crate::dc_solver::Error) -> Error {
    match why {
        crate::dc_solver::Error::ConflictingPresets(message) => Error::Refused(message),
        other => Error::Refused(other.to_string()),
    }
}

fn ideal_voltages(
    netlist: &Netlist,
    state: TransientInitialState,
) -> Result<Vec<VoltagePreset>, Error> {
    let mut sources = Vec::new();
    for line in &netlist.lines {
        let (fields, _) = source_fields(line);
        let [name, from, to, ..] = fields.as_slice() else {
            continue;
        };
        let name = &line[name.clone()];
        let volts = match name.as_bytes().first().map(u8::to_ascii_uppercase) {
            Some(b'V') => {
                let source = independent_source::read(line).map_err(|why| {
                    unsupported(name, &format!("an unverified ideal source at t = 0: {why}"))
                })?;
                source
                    .waveform
                    .as_ref()
                    .map_or(source.dc, |waveform| waveform.at(0.0))
            }
            Some(b'L') if state == TransientInitialState::OperatingPoint => 0.0,
            _ => continue,
        };
        sources.push(VoltagePreset {
            name: name.into(),
            from: node(&line[from.clone()]),
            to: node(&line[to.clone()]),
            volts,
        });
    }
    Ok(sources)
}

fn push_ic(deck: &mut Netlist, from: &str, to: &str, volts: f64) {
    let target = if to == "0" {
        from.to_owned()
    } else {
        format!("{from},{to}")
    };
    deck.lines.push(format!(".IC V({target})={volts:e}"));
}

#[derive(Default)]
pub(in crate::simulator) struct Bias {
    pub(super) inductors: Vec<(usize, String)>,
}

impl Bias {
    pub(in crate::simulator) fn seed(
        &self,
        deck: &mut Netlist,
        solved: &Table,
    ) -> Result<(), Error> {
        let row = zero_row(solved).ok_or_else(|| {
            Error::Unreadable(
                "The simulator did not return the constrained operating point at time zero.".into(),
            )
        })?;
        for (column, volts) in solved.columns.iter().zip(row) {
            if let Some(name) = column
                .strip_prefix("V(")
                .and_then(|name| name.strip_suffix(')'))
            {
                push_ic(deck, name, "0", *volts);
            }
        }
        for (index, name) in &self.inductors {
            let column = format!("I({name})");
            let amps = solved
                .columns
                .iter()
                .zip(row)
                .find(|(candidate, _)| candidate.eq_ignore_ascii_case(&column))
                .map(|(_, current)| *current)
                .ok_or_else(|| {
                    Error::Unreadable(format!(
                        "{name}: the simulator omitted its operating-point current."
                    ))
                })?;
            let line = &mut deck.lines[*index];
            let (_, code_end) = source_fields(line);
            *line = format!("{} IC={amps:e}", line[..code_end].trim_end());
        }
        // The temporary sources establish the constrained DC point. The main
        // deck integrates from those histories with the temporary sources gone.
        match &mut deck.asking {
            Some(Analysis::TransientConfigured { initial_state, .. }) => {
                *initial_state = TransientInitialState::Saved;
            }
            Some(Analysis::Transient { step, stop, start }) => {
                deck.asking = Some(Analysis::TransientConfigured {
                    step: step.clone(),
                    stop: stop.clone(),
                    start: start.clone(),
                    max_step: None,
                    initial_state: TransientInitialState::Saved,
                    integration: None,
                });
            }
            _ => {}
        }
        Ok(())
    }
}
