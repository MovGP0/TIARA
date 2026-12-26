use std::collections::{BTreeMap, BTreeSet};

use super::{Analysis, Error, Netlist, Table, TransientInitialState};
use crate::dc_solver::initial_voltage::VoltagePreset;
use crate::independent_source::source_fields;
use crate::spice_netlist::{NATIVE_INITIAL_VOLTAGE, NATIVE_NODESET};
use crate::transient_storage::{
    check_parallel_presets, initial_condition, oriented_pair, preset_value,
};

#[path = "simulator_transient_currents.rs"]
mod currents;
#[path = "simulator_transient_distributed.rs"]
mod distributed;
#[path = "simulator_transient_voltage.rs"]
mod voltage;
use voltage::Bias;

pub(super) fn request(netlist: &Netlist) -> Option<(TransientInitialState, &str)> {
    match netlist.asking.as_ref()? {
        Analysis::TransientConfigured {
            initial_state,
            start,
            ..
        } => Some((*initial_state, start)),
        Analysis::Transient { start, .. } => Some((TransientInitialState::OperatingPoint, start)),
        _ => None,
    }
}

pub(super) struct InitialSample {
    pub deck: Netlist,
    pub bias: Option<Bias>,
    currents: BTreeMap<String, InitialCurrent>,
    redundant: Option<currents::Network>,
    markers: Vec<String>,
}

struct InitialCurrent {
    column: String,
    fraction: f64,
}

struct StorageCard {
    terminals: [String; 2],
    amount: f64,
    saved: Option<f64>,
}

struct Capacitor<'a> {
    index: usize,
    name: &'a str,
    farads: f64,
    voltage: Option<f64>,
    polarity: f64,
}

type Capacitors<'a> = BTreeMap<[String; 2], Vec<Capacitor<'a>>>;

pub(super) fn prepare(
    netlist: &Netlist,
    state: TransientInitialState,
) -> Result<(Netlist, Option<InitialSample>), Error> {
    if !netlist.wanting.is_empty() {
        return Err(Error::Refused(netlist.wanting.join("\n")));
    }
    let expanded =
        crate::spice_netlist::expand_transient_subcircuits(netlist).map_err(Error::Refused)?;
    let netlist = expanded.as_ref().unwrap_or(netlist);
    let (marker_lines, markers) = voltage::read_markers(netlist)?;
    let markers = if state == TransientInitialState::Zero {
        &[]
    } else {
        markers.as_slice()
    };
    let mut request = netlist.clone();
    let mut initial = (state != TransientInitialState::OperatingPoint || !markers.is_empty())
        .then(|| InitialSample::new(netlist, state, markers));
    for index in marker_lines {
        request.lines[index].clear();
        if let Some(initial) = &mut initial {
            initial.deck.lines[index].clear();
        }
    }
    let mut used_names = netlist
        .lines
        .iter()
        .filter_map(|line| line.split_whitespace().next())
        .map(str::to_ascii_uppercase)
        .collect::<BTreeSet<_>>();
    let capacitors = prepare_storage(
        netlist,
        state,
        &mut request,
        initial.as_mut(),
        &mut used_names,
    )?;
    if let Some(initial) = &mut initial {
        voltage::apply(
            netlist,
            &mut request,
            initial,
            &capacitors,
            &mut used_names,
            markers,
            state,
        )?;
    }
    Ok((request, initial))
}

fn prepare_storage<'a>(
    netlist: &'a Netlist,
    state: TransientInitialState,
    request: &mut Netlist,
    mut initial: Option<&mut InitialSample>,
    used_names: &mut BTreeSet<String>,
) -> Result<Capacitors<'a>, Error> {
    let mut previous_storage = None;
    let mut capacitors = Capacitors::new();
    for (index, line) in netlist.lines.iter().enumerate() {
        let Some(name) = line.split_whitespace().next() else {
            continue;
        };
        let upper = name.to_ascii_uppercase();
        if upper.starts_with(['*', ';']) {
            continue;
        }
        if upper.starts_with('+') {
            if let Some(device) = previous_storage {
                return Err(unsupported(device, "a continued storage card"));
            }
            continue;
        }
        previous_storage = None;
        if upper == NATIVE_NODESET && state != TransientInitialState::OperatingPoint {
            request.lines[index].clear();
            if let Some(initial) = &mut initial {
                initial.deck.lines[index].clear();
            }
            continue;
        }
        if upper == ".IC" {
            return Err(unsupported(name, "a node initial-condition directive"));
        }
        let kind = upper.as_bytes()[0];
        if matches!(kind, b'K' | b'T')
            && let Some(sample) = initial.as_deref_mut()
        {
            distributed::prepare(netlist, index, name, sample, used_names)?;
            previous_storage = Some(name);
            continue;
        }
        if initial.is_some()
            && (matches!(kind, b'O' | b'U' | b'W' | b'X' | b'Y')
                || matches!(upper.as_str(), ".INC" | ".INCLUDE" | ".LIB" | ".SUBCKT"))
        {
            return Err(unsupported(
                name,
                "storage state outside a direct C or L card",
            ));
        }
        if !matches!(kind, b'C' | b'L') {
            continue;
        }
        previous_storage = Some(name);
        let preset = initial_condition(line, name).map_err(Error::Refused)?;
        let mut base = line.clone();
        let saved = preset.map(|preset| {
            base.replace_range(preset.clause, "");
            preset.value
        });
        let Some(initial) = initial.as_deref_mut() else {
            request.lines[index] = base;
            continue;
        };
        if let Some(bias) = &mut initial.bias {
            if kind == b'L' {
                bias.inductors.push((index, upper));
            }
            initial.deck.lines[index].clone_from(&base);
            request.lines[index] = base;
            continue;
        }
        let saved = saved.filter(|_| state == TransientInitialState::Saved);
        let (storage, code_end) = StorageCard::read(&base, name, saved)?;
        if kind == b'C' {
            let (pair, polarity) = capacitor_pair(storage.terminals);
            capacitors.entry(pair).or_default().push(Capacitor {
                index,
                name,
                farads: storage.amount,
                voltage: storage.saved.map(|value| value * polarity),
                polarity,
            });
            request.lines[index] = base;
        } else {
            let replacement = temporary_name(used_names, &upper, 'I')?;
            let [from, to] = storage.terminals;
            let amps = storage.saved.unwrap_or(0.0);
            initial.deck.lines[index] = format!("{replacement} {from} {to} {amps:e}");
            initial.map_current(&upper, &replacement, 1.0);
            request.lines[index] = if let Some(value) = storage.saved {
                format!("{} IC={value:e}", base[..code_end].trim_end())
            } else {
                base
            };
        }
    }
    Ok(capacitors)
}

fn capacitor_pair(terminals: [String; 2]) -> ([String; 2], f64) {
    oriented_pair(terminals.map(|node| voltage::node(&node)))
}

fn capacitor_preset<'a>(
    [from, to]: &[String; 2],
    group: &[Capacitor<'a>],
) -> Result<Option<(&'a str, f64)>, Error> {
    let mut specified = group
        .iter()
        .filter_map(|cap| Some((cap.name, cap.voltage?)));
    let Some(preset) = specified.next() else {
        return Ok(None);
    };
    for other in specified {
        check_parallel_presets([from, to], preset, other).map_err(Error::Refused)?;
    }
    Ok(Some(preset))
}

impl StorageCard {
    fn read(base: &str, name: &str, saved: Option<&str>) -> Result<(Self, usize), Error> {
        let (fields, code_end) = source_fields(base);
        let [_, from, to, value] = fields.as_slice() else {
            return Err(unsupported(
                name,
                "a storage card other than a scalar C or L",
            ));
        };
        let amount = crate::expression::evaluate(&base[value.clone()])
            .ok()
            .filter(|value| value.is_finite() && *value > 0.0)
            .ok_or_else(|| unsupported(name, "a non-positive or unresolved storage value"))?;
        let saved = saved
            .map(|value| preset_value(name, value))
            .transpose()
            .map_err(Error::Refused)?;
        Ok((
            Self {
                terminals: [base[from.clone()].to_owned(), base[to.clone()].to_owned()],
                amount,
                saved,
            },
            code_end,
        ))
    }
}

fn temporary_name(
    used: &mut BTreeSet<String>,
    device: &str,
    prefix: char,
) -> Result<String, Error> {
    let device = device.to_ascii_uppercase();
    (0..=used.len())
        .map(|index| format!("{prefix}TIARA_INIT_{device}_{index}"))
        .find(|candidate| used.insert(candidate.clone()))
        .ok_or_else(|| unsupported(&device, "no available temporary source name"))
}

impl InitialSample {
    fn new(netlist: &Netlist, state: TransientInitialState, markers: &[VoltagePreset]) -> Self {
        // A short transient exports the same voltages and currents as the main
        // run. Without UIC, RSpice evaluates the sources at t=0 and solves that
        // row with our storage constraints. Its .OP export omits device currents.
        Self {
            deck: netlist.clone().asking_for(Analysis::Transient {
                step: "1n".into(),
                stop: "1n".into(),
                start: "0".into(),
            }),
            bias: (state == TransientInitialState::OperatingPoint).then(Bias::default),
            currents: BTreeMap::new(),
            redundant: None,
            markers: markers.iter().map(|marker| marker.name.clone()).collect(),
        }
    }

    fn map_current(&mut self, device: &str, replacement: &str, fraction: f64) {
        self.currents.insert(
            format!("I({})", device.to_ascii_uppercase()),
            InitialCurrent {
                column: format!("I({replacement})"),
                fraction,
            },
        );
    }

    fn constrain_capacitors(
        &mut self,
        [from, to]: &[String; 2],
        group: &[Capacitor<'_>],
        voltage: f64,
        used_names: &mut BTreeSet<String>,
    ) -> Result<(), Error> {
        let Some((first, rest)) = group.split_first() else {
            return Ok(());
        };
        let replacement = temporary_name(used_names, first.name, 'V')?;
        self.deck.lines[first.index] = format!("{replacement} {from} {to} {voltage:e}");
        for cap in rest {
            self.deck.lines[cap.index].clear();
        }
        // A shared voltage has a shared derivative. Split the constraint
        // current by C_i / sum(C), with each current oriented to its card.
        let largest = group.iter().map(|cap| cap.farads).fold(0.0, f64::max);
        let total: f64 = group.iter().map(|cap| cap.farads / largest).sum();
        for cap in group {
            self.map_current(
                cap.name,
                &replacement,
                cap.polarity * (cap.farads / largest) / total,
            );
        }
        Ok(())
    }

    pub(super) fn could_not_solve(&self, cause: Error) -> Error {
        let Error::Refused(cause) = cause else {
            return cause;
        };
        let devices = self
            .currents
            .keys()
            .map(|column| &column[2..column.len() - 1])
            .chain(self.markers.iter().map(String::as_str))
            .collect::<Vec<_>>()
            .join(", ");
        let scope = if devices.is_empty() {
            String::new()
        } else {
            format!(" for {devices}")
        };
        Error::Refused(format!(
            "Could not solve the transient initial conditions{scope}: {cause}"
        ))
    }

    pub(super) fn replace_first_sample(
        &self,
        table: &mut Table,
        fixed: &Table,
    ) -> Result<(), Error> {
        let error = || {
            Error::Unreadable(
                "The external transient did not return a valid time-zero sample.".into(),
            )
        };
        let fixed_values = zero_row(fixed).ok_or_else(error)?;
        zero_row(table).ok_or_else(error)?;
        let mut by_name = fixed
            .columns
            .iter()
            .zip(fixed_values)
            .map(|(name, value)| (name.to_ascii_uppercase(), *value))
            .collect::<BTreeMap<_, _>>();
        if by_name.len() != fixed.columns.len() {
            return Err(error());
        }
        if let Some(network) = &self.redundant {
            network.recover(&self.currents, &mut by_name)?;
        }
        let first = table
            .columns
            .iter()
            .map(|name| {
                let key = name.to_ascii_uppercase();
                let (lookup, fraction) = self
                    .currents
                    .get(&key)
                    .filter(|_| self.redundant.is_none() || !key.starts_with("I(C"))
                    .map_or((key.as_str(), 1.0), |current| {
                        (current.column.as_str(), current.fraction)
                    });
                by_name
                    .get(lookup)
                    .map(|total| total * fraction)
                    .ok_or_else(|| {
                        Error::Unreadable(format!(
                            "{name}: the simulator did not report its initial sample."
                        ))
                    })
            })
            .collect::<Result<Vec<_>, _>>()?;
        table.rows[0] = first;
        Ok(())
    }
}

fn zero_row(table: &Table) -> Option<&[f64]> {
    let row = table.rows.first()?;
    (table.columns.first()?.eq_ignore_ascii_case("time")
        && row.first().copied()? == 0.0
        && row.len() == table.columns.len()
        && row.iter().all(|value| value.is_finite()))
    .then_some(row)
}

fn unsupported(name: &str, reason: &str) -> Error {
    Error::Refused(format!(
        "{name}: cannot verify transient initial conditions with {reason}."
    ))
}
