//! Working out where a linear circuit sits with nothing changing.
//!
//! The port hands a netlist to a simulator when it has one
//! ([`crate::simulator`]). It does not need one for the simplest and most
//! useful question of all - what voltage is at each node of a circuit of
//! resistors and sources - and answering that here means a divider can be
//! drawn and solved with nothing installed.
//!
//! This is **modified nodal analysis**, which is how every SPICE has done
//! it since Berkeley. One unknown per node, one more per voltage source:
//!
//! ```text
//!   a resistor between two nodes adds its conductance to both diagonals
//!   and subtracts it from the two crossings
//!   a current source adds its current to one side and takes it from the
//!   other
//!   a voltage source adds a row and a column saying the two nodes differ
//!   by its value, and its own unknown is the current through it
//! ```
//!
//! Then the matrix is solved by elimination with partial pivoting.
//!
//! **What it does and does not do.** Resistors, independent voltage and
//! current sources, and node 0 as ground: those exactly. Anything else in
//! the netlist - a diode, a subcircuit, a capacitor - is refused by name
//! rather than quietly left out, because a wrong answer is worse than no
//! answer. A circuit beyond it wants the simulator, which is why both
//! exist.

use std::collections::{BTreeMap, BTreeSet, btree_map::Entry};

use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};

use crate::expression;
use crate::independent_source::{self, Waveform};
use crate::simulator::Table;
use crate::spice_commands::strict::{IterationLimits, TransientTolerances};
use crate::spice_netlist::{GROUND, NATIVE_INITIAL_VOLTAGE, NATIVE_NODESET};
use crate::transient_storage::{
    check_parallel_presets, initial_condition, oriented_pair, preset_value,
};
use crate::transient_timing::{MAX_TRANSIENT_STEPS, TransientOutput, TransientTiming};

#[path = "dc_solver_bound.rs"]
mod bound;
#[path = "dc_solver_coupling.rs"]
mod coupling;
#[path = "dc_solver_line.rs"]
mod line;
pub(crate) use line::{BoundLine, LineModel};
#[path = "dc_solver_jfet.rs"]
mod jfet;
pub(crate) use jfet::BoundJfet;
#[path = "dc_solver_switch.rs"]
mod switch;
pub(crate) use switch::BoundSwitch;
#[path = "dc_solver_bipolar.rs"]
mod bipolar;
pub(crate) use bipolar::BoundBipolar;
#[path = "dc_solver_mosfet.rs"]
mod mosfet;
pub(crate) use mosfet::{BoundMosfet, MosModel};
#[path = "dc_solver_cutset.rs"]
mod cutset;
#[path = "dc_solver_fixed_grid.rs"]
mod fixed_grid;
#[path = "dc_solver_initial_voltage.rs"]
pub(crate) mod initial_voltage;
#[path = "dc_solver_pwl.rs"]
mod pwl;
#[path = "dc_solver_small_signal.rs"]
mod small_signal;
#[path = "dc_solver_steady.rs"]
pub mod steady;
#[path = "dc_solver_transient_adaptive.rs"]
mod transient_adaptive;
use initial_voltage::{VoltageForest, VoltagePreset};

/// What a diode does, with SPICE's own defaults.
///
/// `I = IS * (exp(V / (N * VT)) - 1)`, where `IS` is the saturation
/// current, `N` the emission coefficient and `VT` the thermal voltage. The
/// numbers are SPICE's defaults: a `.MODEL` card would give its own, and
/// the port has nowhere to read one from yet - most of the installed model
/// libraries are encrypted - so a diode is the default diode and says so.
pub mod diode {
    /// The saturation current SPICE assumes.
    pub const SATURATION: f64 = 1e-14;

    /// The emission coefficient SPICE assumes.
    pub const EMISSION: f64 = 1.0;

    /// The thermal voltage at 27 C, which is the temperature Analysis
    /// Parameters ships.
    pub const THERMAL: f64 = 0.025_852;

    /// Beyond this the exponential is taken as a straight line, so that a
    /// step of the search cannot overflow to infinity and lose the answer.
    pub(super) const STRAIGHT_ABOVE: f64 = 0.8;

    /// The current through a diode at a voltage across it.
    #[must_use]
    pub fn current(across: f64) -> f64 {
        let scale = EMISSION * THERMAL;
        if across > STRAIGHT_ABOVE {
            // Carried on as the tangent at the limit, which keeps the
            // search finite without changing the answer where it settles.
            let at = SATURATION * (STRAIGHT_ABOVE / scale).exp_m1();
            let slope = conductance(STRAIGHT_ABOVE);
            return slope.mul_add(across - STRAIGHT_ABOVE, at);
        }
        SATURATION * (across / scale).exp_m1()
    }

    /// How the current changes with the voltage, which is what the search
    /// linearises around.
    #[must_use]
    pub fn conductance(across: f64) -> f64 {
        let scale = EMISSION * THERMAL;
        let at = across.min(STRAIGHT_ABOVE);
        // Never nothing: a conductance of zero leaves a node joined to
        // nothing and the matrix unsolvable.
        (SATURATION / scale * (at / scale).exp()).max(1e-12)
    }
}

/// What a bipolar transistor does, with SPICE's own defaults.
///
/// The transport model: two junctions, and what goes in at one comes out
/// at the other less what the gain loses.
///
/// ```text
///   If = IS * (exp(Vbe / VT) - 1)      forward, through the base-emitter
///   Ir = IS * (exp(Vbc / VT) - 1)      reverse, through the base-collector
///   Ic = If - Ir * (1 + 1/BR)
///   Ib = If / BF + Ir / BR
/// ```
///
/// `IS`, `BF` and `BR` are SPICE's defaults, for the same reason the
/// diode's are: a `.MODEL` card would give its own and most of the
/// installed libraries are encrypted, so a transistor is the default
/// transistor and says so.
pub mod transistor {
    /// The saturation current SPICE assumes.
    pub const SATURATION: f64 = 1e-16;

    /// The forward current gain SPICE assumes.
    pub const FORWARD_GAIN: f64 = 100.0;

    /// The reverse current gain SPICE assumes.
    pub const REVERSE_GAIN: f64 = 1.0;

    /// The current through one junction at a voltage across it.
    #[must_use]
    pub fn junction(across: f64) -> f64 {
        SATURATION * limited(across).exp_m1()
    }

    /// How that current changes with the voltage.
    #[must_use]
    pub fn slope(across: f64) -> f64 {
        (SATURATION / super::diode::THERMAL * limited(across).exp()).max(1e-14)
    }

    /// The exponent, held below where it would overflow.
    ///
    /// Past this the junction is carried on as its tangent, exactly as the
    /// diode's is and for the same reason: one wide step of the search
    /// must not lose the answer.
    fn limited(across: f64) -> f64 {
        (across / super::diode::THERMAL).min(40.0)
    }
}

/// Only an integration trial can be retried on a smaller interval.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewtonPhase {
    Bias,
    Initial,
    Step,
    Edge,
}

/// What can go wrong working a circuit out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    /// The caller stopped a continuous solve or a multi-point analysis.
    Cancelled,
    /// A part this cannot do. The text names it.
    Beyond(String),
    /// A value that could not be read. The text is the line.
    Unreadable(String),
    /// An external solver could extrapolate or choose a slope arbitrarily.
    PwlDomain(String),
    /// Two capacitors constrain the same voltage to incompatible values.
    ConflictingPresets(String),
    /// A named device cannot apply a voltage or charge constraint.
    DeviceConstraint { device: String, detail: String },
    /// The circuit has no ground, so nothing is measured against anything.
    NoGround,
    /// A transient resistor (possibly a storage companion) has a nonpositive resistance.
    StepResistance,
    /// An explicit PIVTOL rejected a nonzero pivot.
    Pivot(String),
    /// A named nonlinear device exhausted the iterations for this phase.
    Newton { device: String, phase: NewtonPhase },
    /// The circuit does not settle anywhere - two sources fighting, or a
    /// node joined to nothing.
    DoesNotSettle,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Cancelled => f.write_str("Analysis cancelled."),
            Self::Beyond(what) => write!(f, "{what} is beyond the built-in solver"),
            Self::Unreadable(line) => write!(f, "this cannot be read: {line}"),
            Self::PwlDomain(what) | Self::ConflictingPresets(what) => f.write_str(what),
            Self::DeviceConstraint { device, detail } => write!(f, "{device}: {detail}"),
            Self::NoGround => write!(f, "the circuit has no ground"),
            Self::Pivot(detail) => f.write_str(detail),
            Self::StepResistance => write!(f, "transient resistance must be positive"),
            Self::Newton { device, phase } => {
                let context = match phase {
                    NewtonPhase::Bias => "transient bias (ITL1)",
                    NewtonPhase::Initial => "initial conditions (ITL4)",
                    NewtonPhase::Step => "transient step (ITL4)",
                    NewtonPhase::Edge => "source edge (ITL4)",
                };
                write!(
                    f,
                    "Nonlinear iteration did not converge at {device} during {context}"
                )
            }
            Self::DoesNotSettle => write!(f, "the circuit does not settle"),
        }
    }
}

impl std::error::Error for Error {}

/// One part of a circuit this can solve.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Part {
    Resistor {
        from: String,
        to: String,
        ohms: f64,
    },
    Voltage {
        from: String,
        to: String,
        volts: f64,
    },
    Current {
        from: String,
        to: String,
        amps: f64,
    },
    /// Storage, which only a run over time can do anything with.
    Capacitor {
        from: String,
        to: String,
        farads: f64,
    },
    /// The same, the other way round.
    Inductor {
        from: String,
        to: String,
        henries: f64,
    },
    /// The first part here that is not a straight line.
    Diode {
        from: String,
        to: String,
    },
    /// A current that follows a voltage somewhere else.
    ///
    /// SPICE's `G` element, and what a transistor's gain becomes once it
    /// has been linearised.
    Vccs {
        from: String,
        to: String,
        sense_from: String,
        sense_to: String,
        gain: f64,
    },
    /// An ideal voltage source whose output is gain times a differential input.
    Vcvs {
        from: String,
        to: String,
        sense_from: String,
        sense_to: String,
        gain: f64,
    },
    /// Three terminals and two junctions.
    Transistor {
        collector: String,
        base: String,
        emitter: String,
        /// Whether it is an NPN. A PNP is the same with the signs turned
        /// round.
        npn: bool,
    },
}

/// Works out the operating point of a netlist.
///
/// The answer is a [`Table`] of one row, in the same shape an external
/// simulator's is, so whatever draws one draws the other.
///
/// # Errors
///
/// [`Error::Beyond`] for a part this cannot do, [`Error::Unreadable`] for a
/// value it cannot read, [`Error::NoGround`] where nothing is node 0, and
/// [`Error::DoesNotSettle`] where the circuit has no single answer.
pub fn operating_point(netlist: &crate::spice_netlist::Netlist) -> Result<Table, Error> {
    if let Some(model) = crate::editable_netlist::schematic_models(netlist)? {
        return model.schematic_bias(false);
    }
    operating_point_with(netlist, Vec::new())
}

/// Solve the DC results table, retaining winding currents after the ordinary
/// voltage-source columns.
///
/// A tiny winding drop can round to zero even with
/// nonzero current, so use the same branch equations as transient startup.
///
/// # Errors
/// Reports the same bias and model errors as [`operating_point`].
pub fn operating_point_with_currents(
    netlist: &crate::spice_netlist::Netlist,
) -> Result<Table, Error> {
    if let Some(model) = crate::editable_netlist::schematic_models(netlist)? {
        return model.schematic_bias(true);
    }
    let circuit = pwl::read(netlist)?;
    pwl::initial(&circuit, &circuit.parts, &mut Vec::new())
}

pub(crate) fn winding_names(netlist: &crate::spice_netlist::Netlist) -> impl Iterator<Item = &str> {
    netlist
        .lines
        .iter()
        .filter_map(|line| line.split_whitespace().next())
        .filter(|name| name.starts_with(['L', 'l']))
}

/// Append temporary instrument branches after the schematic's own branches.
/// This preserves the ordinal current columns of the original voltage sources.
pub(crate) fn operating_point_with(
    netlist: &crate::spice_netlist::Netlist,
    instruments: Vec<Part>,
) -> Result<Table, Error> {
    if netlist.lines.iter().any(|line| pwl::behavioral(line)) {
        return pwl::operating_point(netlist, instruments);
    }
    let mut circuit = Circuit::read(netlist)?;
    circuit.parts.extend(instruments);
    solve_with_nodesets(&circuit.parts, &circuit.nodesets, false)
}

/// Only AC analysis uses incremental conductances. Other readers must
/// continue to refuse behavioral cards until they implement their own law.
pub(crate) fn small_signal_parts(
    netlist: &crate::spice_netlist::Netlist,
) -> Result<Vec<Part>, Error> {
    if netlist.lines.iter().any(|line| pwl::behavioral(line)) {
        pwl::small_signal(netlist)
    } else {
        small_signal::incremental(netlist)
    }
}

/// Reads a complete netlist without discarding its preflight diagnostics.
///
/// # Errors
/// Refuses the first named missing capability, or a malformed component line.
pub(crate) fn read_netlist(netlist: &crate::spice_netlist::Netlist) -> Result<Vec<Part>, Error> {
    Ok(Circuit::read(netlist)?.parts)
}

/// A passive bench test must not silently discard a stored voltage or current.
pub(crate) fn uncharged_parts(netlist: &crate::spice_netlist::Netlist) -> Result<Vec<Part>, Error> {
    let circuit = Circuit::read(netlist)?;
    if circuit
        .saved_storage
        .iter()
        .any(|preset| preset.value != 0.0)
        || !circuit.voltage_presets.is_empty()
    {
        return Err(Error::Beyond(
            "an initial condition during a passive test".into(),
        ));
    }
    Ok(circuit.parts)
}

/// Independent sources must represent steps from zero, without hidden
/// startup energy or time-dependent cards that would change the transform.
pub(crate) fn read_step_parts(netlist: &crate::spice_netlist::Netlist) -> Result<Vec<Part>, Error> {
    let circuit = Circuit::read(netlist)?;
    if !circuit.drives.is_empty() {
        return Err(Error::Beyond(
            "a waveform source in a symbolic step response".into(),
        ));
    }
    if !circuit.saved_storage.is_empty() || !circuit.voltage_presets.is_empty() {
        return Err(Error::Beyond(
            "an initial condition in a symbolic step response".into(),
        ));
    }
    Ok(circuit.parts)
}

/// Parse device cards after the editor has bound local models separately.
pub(crate) fn read_devices(lines: &[String]) -> Result<Vec<Part>, Error> {
    Ok(read_cards(lines)?.parts)
}

#[derive(Debug, Clone, Default, PartialEq)]
struct Circuit {
    tolerances: tiara_spice::Tolerances,
    pivoting: tiara_spice::Pivoting,
    iterations: IterationLimits,
    error_control: TransientTolerances,
    diode_models: BTreeMap<usize, (String, tiara_spice::DiodeModel)>,
    jfets: Vec<BoundJfet>,
    mosfets: Vec<BoundMosfet>,
    bipolars: Vec<BoundBipolar>,
    switches: Vec<BoundSwitch>,
    lines: Vec<BoundLine>,
    couplings: tiara_spice::Couplings,
    clamps: Vec<pwl::Branch>,
    parts: Vec<Part>,
    drives: Vec<(usize, Waveform)>,
    saved_storage: Vec<StoragePreset>,
    voltage_presets: Vec<VoltagePreset>,
    nodesets: Vec<VoltagePreset>,
}

#[derive(Debug, Clone, PartialEq)]
struct StoragePreset {
    part: usize,
    name: String,
    value: f64,
}

impl StoragePreset {
    fn read(part: usize, name: &str, line: &str) -> Result<Option<Self>, Error> {
        let Some(preset) = initial_condition(line, name).map_err(Error::Unreadable)? else {
            return Ok(None);
        };
        Ok(Some(Self {
            part,
            name: name.to_owned(),
            value: preset_value(name, preset.value).map_err(Error::Unreadable)?,
        }))
    }
}

impl Circuit {
    fn read(netlist: &crate::spice_netlist::Netlist) -> Result<Self, Error> {
        if let Some(missing) = netlist.wanting.first() {
            return Err(Error::Beyond(missing.clone()));
        }
        read_bound_cards(&netlist.lines, netlist.programs.as_deref())
    }
}

fn read_cards(lines: &[String]) -> Result<Circuit, Error> {
    read_bound_cards(lines, None)
}

fn read_bound_cards(
    lines: &[String],
    programs: Option<&crate::spice_netlist::NativePrograms>,
) -> Result<Circuit, Error> {
    let mut parts = Vec::with_capacity(lines.len());
    let mut drives = Vec::new();
    let mut saved_storage = Vec::new();
    let mut voltage_presets = Vec::new();
    let mut nodesets = Vec::new();
    for line in lines {
        let words: Vec<&str> = line.split_whitespace().collect();
        if let Some(preset) = VoltagePreset::read(&words, line, NATIVE_INITIAL_VOLTAGE)? {
            voltage_presets.push(preset);
            continue;
        }
        if let Some(hint) = VoltagePreset::read(&words, line, NATIVE_NODESET)? {
            nodesets.push(hint);
            continue;
        }
        let (Some(name), Some(from), Some(to)) = (words.first(), words.get(1), words.get(2)) else {
            return Err(Error::Unreadable(line.clone()));
        };
        // What kind of part it is comes first. A diode's value is a model
        // name, which is not a number and never will be, so asking whether
        // the value reads before asking what the part is would call every
        // unknown part unreadable instead of naming it.
        let first = name.chars().next().unwrap_or(' ').to_ascii_uppercase();
        if !matches!(first, 'R' | 'V' | 'I' | 'C' | 'L' | 'D' | 'Q' | 'G' | 'E') {
            return Err(Error::Beyond((*name).to_owned()));
        }

        // A controlled source names four nodes and then its gain.
        if matches!(first, 'E' | 'G') {
            parts.push(read_controlled(&words, line, first)?);
            continue;
        }

        // A transistor has three terminals and a model name, so it is
        // read before anything that expects two and a number. Whether it
        // is a PNP is taken from the model's name, which is all the port
        // has to go on until it reads model cards.
        if first == 'Q' {
            parts.push(read_transistor(&words, line)?);
            continue;
        }

        // The bare-card path uses the default diode. Explicit models are
        // bound separately by the editable netlist compiler.
        if first == 'D' {
            parts.push(Part::Diode {
                from: (*from).to_owned(),
                to: (*to).to_owned(),
            });
            continue;
        }

        let number = if matches!(first, 'V' | 'I') {
            let source = independent_source::read_with_programs(line, programs)?;
            if let Some(waveform) = source.waveform {
                drives.push((parts.len(), waveform));
            }
            source.dc
        } else {
            steady_value(&words[3..])
                .ok_or_else(|| Error::Unreadable(line.clone()))
                .and_then(|value| {
                    expression::evaluate(&value).map_err(|_| Error::Unreadable(line.clone()))
                })?
        };
        if matches!(first, 'C' | 'L') {
            saved_storage.extend(StoragePreset::read(parts.len(), name, line)?);
        }
        let (from, to) = ((*from).to_owned(), (*to).to_owned());
        parts.push(match first {
            'R' => Part::Resistor {
                from,
                to,
                ohms: number,
            },
            'V' => Part::Voltage {
                from,
                to,
                volts: number,
            },
            'I' => Part::Current {
                from,
                to,
                amps: number,
            },
            'C' => Part::Capacitor {
                from,
                to,
                farads: number,
            },
            'L' => Part::Inductor {
                from,
                to,
                henries: number,
            },
            // Nothing else reaches here: the kind was checked above.
            _ => return Err(Error::Beyond((*name).to_owned())),
        });
    }
    Ok(Circuit {
        parts,
        drives,
        saved_storage,
        voltage_presets,
        nodesets,
        ..Circuit::default()
    })
}

fn read_transistor(words: &[&str], line: &str) -> Result<Part, Error> {
    let [_, collector, base, emitter, model @ ..] = words else {
        return Err(Error::Unreadable(line.to_owned()));
    };
    let model = model.first().copied().unwrap_or_default();
    Ok(Part::Transistor {
        collector: (*collector).to_owned(),
        base: (*base).to_owned(),
        emitter: (*emitter).to_owned(),
        npn: !model.to_ascii_uppercase().contains("PNP"),
    })
}

fn read_controlled(words: &[&str], line: &str, kind: char) -> Result<Part, Error> {
    if kind == 'E' {
        let [name, from, to, sense_from, sense_to, gain] = words else {
            return Err(Error::Beyond(words[0].to_owned()));
        };
        let gain = tiara_circuit::spice_commands::parse_number(gain)
            .map_err(|_| Error::Unreadable(format!("{name} gain in {line}")))?;
        return Ok(Part::Vcvs {
            from: (*from).into(),
            to: (*to).into(),
            sense_from: (*sense_from).into(),
            sense_to: (*sense_to).into(),
            gain,
        });
    }
    let [_, from, to, sense_from, sense_to, gain, ..] = words else {
        return Err(Error::Unreadable(line.to_owned()));
    };
    Ok(Part::Vccs {
        from: (*from).to_owned(),
        to: (*to).to_owned(),
        sense_from: (*sense_from).to_owned(),
        sense_to: (*sense_to).to_owned(),
        gain: expression::evaluate(gain).map_err(|_| Error::Unreadable(line.to_owned()))?,
    })
}

/// Legacy value-token handling retained for passive cards.
///
/// Independent sources use the shared source reader, which keeps an AC phase
/// separate from the DC value.
fn steady_value(words: &[&str]) -> Option<String> {
    let mut at = 0;
    let mut bare = None;
    while at < words.len() {
        let word = words[at];
        if word.eq_ignore_ascii_case("DC") {
            return words.get(at + 1).map(|it| (*it).to_owned());
        }
        if word.eq_ignore_ascii_case("AC") {
            at += 2;
            continue;
        }
        if bare.is_none() {
            bare = Some(word.to_owned());
        }
        at += 1;
    }
    // Nothing but an AC magnitude means nothing steady, which is a source
    // of zero rather than a line that cannot be read.
    Some(bare.unwrap_or_else(|| "0".to_owned()))
}

/// The two nodes a part is joined to.
pub(crate) const fn ends_of(part: &Part) -> [&str; 2] {
    match part {
        Part::Resistor { from, to, .. }
        | Part::Voltage { from, to, .. }
        | Part::Current { from, to, .. }
        | Part::Capacitor { from, to, .. }
        | Part::Inductor { from, to, .. }
        | Part::Diode { from, to }
        | Part::Vcvs { from, to, .. }
        | Part::Vccs { from, to, .. } => [from.as_str(), to.as_str()],
        // A transistor has three, and the search wants the two junctions
        // rather than one pair, so this is not the way to ask about one.
        Part::Transistor {
            collector, emitter, ..
        } => [collector.as_str(), emitter.as_str()],
    }
}

/// The nodes a circuit has, ground apart, numbered from zero.
pub(crate) fn nodes_of(parts: &[Part]) -> BTreeMap<String, usize> {
    let mut found: Vec<&str> = Vec::new();
    for part in parts {
        for name in ends_of(part) {
            if name == crate::spice_netlist::GROUND || found.contains(&name) {
                continue;
            }
            found.push(name);
        }
    }
    // Retain output-node order and include control-only nodes so a floating
    // input gives a singular system instead of being silently grounded.
    for part in parts {
        if let Part::Vcvs {
            sense_from,
            sense_to,
            ..
        } = part
        {
            for name in [sense_from.as_str(), sense_to.as_str()] {
                if name != GROUND && !found.contains(&name) {
                    found.push(name);
                }
            }
        }
    }
    found
        .into_iter()
        .enumerate()
        .map(|(at, name)| (name.to_owned(), at))
        .collect()
}

/// How many goes the search gets before it is called a failure.
const TRIES: usize = 200;

/// How close two goes must be for the answer to be settled, in volts.
const CLOSE_ENOUGH: f64 = 1e-9;

/// Solves a circuit, whether or not anything in it is a straight line.
///
/// With nothing but resistors and sources one matrix answers it. With a
/// diode in it the answer is searched for: the diode is replaced by the
/// straight line that touches its curve at the present guess, that circuit
/// is solved, and the guess is moved to what came out. That is
/// **Newton-Raphson**, and it is how every SPICE handles a part that bends.
///
/// The search stops when two goes running agree to within
/// [`CLOSE_ENOUGH`]; it gives up after [`TRIES`] and says the circuit does
/// not settle rather than returning whatever it had reached.
pub(crate) fn solve(parts: &[Part]) -> Result<Table, Error> {
    solve_with_inductor_currents(parts, false)
}

fn solve_with_inductor_currents(parts: &[Part], measure_inductors: bool) -> Result<Table, Error> {
    solve_from(parts, measure_inductors, None)
}

fn solve_with_nodesets(
    parts: &[Part],
    nodesets: &[VoltagePreset],
    measure_inductors: bool,
) -> Result<Table, Error> {
    let clamped = nodeset_operating_point(parts, nodesets, measure_inductors)?;
    solve_from(parts, measure_inductors, clamped.as_ref())
}

fn nodeset_operating_point(
    parts: &[Part],
    nodesets: &[VoltagePreset],
    measure_inductors: bool,
) -> Result<Option<Table>, Error> {
    if nodesets.is_empty() {
        return Ok(None);
    }
    let nodes = nodes_of(parts);
    for hint in nodesets {
        for node in [&hint.from, &hint.to] {
            if node != GROUND && !nodes.contains_key(node) {
                return Err(Error::Unreadable(format!(
                    "{}: unknown Nodeset terminal {node}",
                    hint.name
                )));
            }
        }
    }
    let mut forest = VoltageForest::default();
    forest.include_circuit_sources(parts, measure_inductors)?;
    let mut clamped = parts.to_vec();
    for hint in VoltageForest::independent(nodesets)? {
        match forest.add(&hint.from, &hint.to, hint.volts, &hint.name) {
            Ok(true) => clamped.push(Part::Voltage {
                from: hint.from.clone(),
                to: hint.to.clone(),
                volts: hint.volts,
            }),
            // A physical source takes precedence over a temporary guess.
            Ok(false) | Err(Error::ConflictingPresets(_)) => {}
            Err(error) => return Err(error),
        }
    }
    if clamped.len() == parts.len() {
        return Ok(None);
    }
    solve_with_inductor_currents(&clamped, measure_inductors).map(Some)
}

fn solve_from(
    parts: &[Part],
    measure_inductors: bool,
    initial: Option<&Table>,
) -> Result<Table, Error> {
    let bends = parts
        .iter()
        .any(|part| matches!(part, Part::Diode { .. } | Part::Transistor { .. }));
    if !bends {
        // Use the same current equations during bias, startup and integration.
        // The adapter also returns regularized coil currents for initial storage.
        return crate::linear::bias(parts, measure_inductors)
            .unwrap_or_else(|| solve_once(parts, measure_inductors));
    }

    let mut guess = initial.map_or_else(
        || vec![[0.0; 2]; parts.len()],
        |table| across_each(parts, table),
    );
    for _ in 0..TRIES {
        let standing = linearised(parts, &guess);
        let table = solve_once(&standing, measure_inductors)?;

        let now = held_back(parts, &guess, &across_each(parts, &table));
        // Only the junctions decide whether the search has settled: the
        // straight lines are right from the first go.
        let moved = guess
            .iter()
            .zip(now.iter())
            .enumerate()
            .filter(|(which, _)| is_a_junction(parts.get(*which)))
            .flat_map(|(_, (before, after))| {
                [(before[0] - after[0]).abs(), (before[1] - after[1]).abs()]
            })
            .fold(0.0_f64, f64::max);
        guess = now;

        if moved < CLOSE_ENOUGH {
            return Ok(table);
        }
    }
    Err(Error::DoesNotSettle)
}

/// How far a junction may move in one go of the search, in volts.
///
/// Newton-Raphson on an exponential overshoots: a step worked out where the
/// curve is nearly flat lands far up where it is nearly vertical, and the
/// next step throws it back further still. Holding each move to half a volt
/// is the simplest of the limiters every SPICE carries, and it costs only
/// goes of the search, never accuracy - the answer it settles on is the
/// same one.
const FURTHEST: f64 = 0.5;

/// The next guess, with each junction held to [`FURTHEST`] of the last.
///
/// Only the parts that bend are held back and only they are watched for the
/// search settling. Everything else is a straight line whose voltage the
/// matrix gets right in one go, and holding those back would make a
/// hundred-volt source walk up half a volt at a time.
fn held_back(parts: &[Part], was: &[[f64; 2]], now: &[[f64; 2]]) -> Vec<[f64; 2]> {
    now.iter()
        .enumerate()
        .map(|(which, after)| {
            if !is_a_junction(parts.get(which)) {
                return *after;
            }
            let before = was.get(which).copied().unwrap_or([0.0; 2]);
            [
                before[0] + (after[0] - before[0]).clamp(-FURTHEST, FURTHEST),
                before[1] + (after[1] - before[1]).clamp(-FURTHEST, FURTHEST),
            ]
        })
        .collect()
}

/// Whether a part is one the search is actually searching for.
const fn is_a_junction(part: Option<&Part>) -> bool {
    matches!(part, Some(Part::Diode { .. } | Part::Transistor { .. }))
}

/// The circuit with each diode replaced by the straight line that touches
/// its curve at the present guess.
fn linearised(parts: &[Part], guess: &[[f64; 2]]) -> Vec<Part> {
    let mut standing = Vec::with_capacity(parts.len() + 1);
    for (which, part) in parts.iter().enumerate() {
        match part {
            Part::Diode { from, to } => {
                let across = guess.get(which).map_or(0.0, |it| it[0]);
                let conductance = diode::conductance(across);
                // The line through the curve at this point: a conductance,
                // and whatever current is left over at zero volts.
                let leftover = conductance.mul_add(-across, diode::current(across));
                standing.push(Part::Resistor {
                    from: from.clone(),
                    to: to.clone(),
                    ohms: 1.0 / conductance,
                });
                standing.push(Part::Current {
                    from: from.clone(),
                    to: to.clone(),
                    amps: leftover,
                });
            }
            Part::Transistor {
                collector,
                base,
                emitter,
                npn,
            } => standing.extend(as_straight_lines(
                collector,
                base,
                emitter,
                *npn,
                guess.get(which).copied().unwrap_or([0.0, 0.0]),
            )),
            other => standing.push(other.clone()),
        }
    }
    standing
}

/// A transistor as the straight lines that touch it where it sits.
///
/// Two junctions, each a conductance and whatever current is left over at
/// no volts across it, and the gain as a current that follows the
/// base-emitter voltage. A PNP is an NPN with the signs turned round, so
/// one lot of arithmetic serves both.
fn as_straight_lines(
    collector: &str,
    base: &str,
    emitter: &str,
    npn: bool,
    guess: [f64; 2],
) -> Vec<Part> {
    let mut standing = Vec::with_capacity(6);
    let sign = if npn { 1.0 } else { -1.0 };
    let [emitter_side, collector_side] = guess;
    let (be, bc) = (sign * emitter_side, sign * collector_side);

    let forward = transistor::junction(be);
    let reverse = transistor::junction(bc);
    let gpi = transistor::slope(be) / transistor::FORWARD_GAIN;
    let gmu = transistor::slope(bc) / transistor::REVERSE_GAIN;
    let gm = transistor::slope(be);

    for (a, b, conductance, current, across) in [
        (base, emitter, gpi, forward / transistor::FORWARD_GAIN, be),
        (base, collector, gmu, reverse / transistor::REVERSE_GAIN, bc),
    ] {
        standing.push(Part::Resistor {
            from: a.to_owned(),
            to: b.to_owned(),
            ohms: 1.0 / conductance.max(1e-14),
        });
        standing.push(Part::Current {
            from: a.to_owned(),
            to: b.to_owned(),
            amps: sign * conductance.mul_add(-across, current),
        });
    }

    standing.push(Part::Vccs {
        from: collector.to_owned(),
        to: emitter.to_owned(),
        sense_from: base.to_owned(),
        sense_to: emitter.to_owned(),
        // Not signed: this multiplies the voltage between two nodes, which
        // already carries the sign, and signing both would cancel them.
        gain: gm,
    });
    standing.push(Part::Current {
        from: collector.to_owned(),
        to: emitter.to_owned(),
        amps: sign * gm.mul_add(-be, forward - reverse),
    });
    standing
}

/// What stands across each part, for the next go of the search.
fn across_each(parts: &[Part], table: &Table) -> Vec<[f64; 2]> {
    let voltage = |name: &str| -> f64 {
        if name == crate::spice_netlist::GROUND {
            return 0.0;
        }
        table
            .column(&format!("V({name})"))
            .and_then(|it| it.first().copied())
            .unwrap_or_default()
    };
    parts
        .iter()
        .map(|part| {
            // A transistor is guessed at by its two junctions; everything
            // else by the one pair it spans.
            if let Part::Transistor {
                collector,
                base,
                emitter,
                ..
            } = part
            {
                return [
                    voltage(base) - voltage(emitter),
                    voltage(base) - voltage(collector),
                ];
            }
            let [from, to] = ends_of(part);
            [voltage(from) - voltage(to), 0.0]
        })
        .collect()
}

/// Puts every conductance into the matrix.
///
/// Each of these is a straight line by the time it reaches here: the search
/// has already replaced anything that bends.
fn stamp(
    parts: &[Part],
    nodes: &BTreeMap<String, usize>,
    size: usize,
    matrix: &mut [Vec<f64>],
    measure_inductors: bool,
) -> Result<(), Error> {
    for part in parts {
        match part {
            Part::Resistor { from, to, ohms } => {
                if *ohms == 0.0 {
                    return Err(Error::DoesNotSettle);
                }
                stamp_conductance(from, to, 1.0 / ohms, nodes, matrix);
            }
            Part::Current { from, to, amps } => {
                stamp_current_source(from, to, *amps, nodes, size, matrix);
            }
            Part::Vccs {
                from,
                to,
                sense_from,
                sense_to,
                gain,
            } => {
                stamp_vccs(from, to, sense_from, sense_to, *gain, nodes, matrix);
            }
            Part::Inductor { from, to, .. } if !measure_inductors => {
                // A wire is a very small resistance, which keeps the
                // matrix solvable rather than leaving two nodes joined by
                // nothing.
                stamp_conductance(from, to, DC_INDUCTOR_CONDUCTANCE, nodes, matrix);
            }
            // Voltage sources and measured inductors get branch equations.
            // Capacitors are open and nonlinear parts have been linearized.
            Part::Voltage { .. }
            | Part::Vcvs { .. }
            | Part::Capacitor { .. }
            | Part::Diode { .. }
            | Part::Transistor { .. }
            | Part::Inductor { .. } => {}
        }
    }
    Ok(())
}

fn stamp_conductance(
    from: &str,
    to: &str,
    conductance: f64,
    nodes: &BTreeMap<String, usize>,
    matrix: &mut [Vec<f64>],
) {
    let (a, b) = (nodes.get(from).copied(), nodes.get(to).copied());
    if let Some(a) = a {
        matrix[a][a] += conductance;
    }
    if let Some(b) = b {
        matrix[b][b] += conductance;
    }
    if let (Some(a), Some(b)) = (a, b) {
        matrix[a][b] -= conductance;
        matrix[b][a] -= conductance;
    }
}

fn stamp_current_source(
    from: &str,
    to: &str,
    amps: f64,
    nodes: &BTreeMap<String, usize>,
    size: usize,
    matrix: &mut [Vec<f64>],
) {
    // Current is taken to flow from the first node to the second inside the source.
    if let Some(a) = nodes.get(from).copied() {
        matrix[a][size] -= amps;
    }
    if let Some(b) = nodes.get(to).copied() {
        matrix[b][size] += amps;
    }
}

fn stamp_vccs(
    from: &str,
    to: &str,
    sense_from: &str,
    sense_to: &str,
    gain: f64,
    nodes: &BTreeMap<String, usize>,
    matrix: &mut [Vec<f64>],
) {
    // A current out of `from` and into `to`, following the sensed voltage.
    for (node, sign) in [(from, 1.0_f64), (to, -1.0_f64)] {
        let Some(row) = nodes.get(node).copied() else {
            continue;
        };
        if let Some(column) = nodes.get(sense_from).copied() {
            matrix[row][column] = sign.mul_add(gain, matrix[row][column]);
        }
        if let Some(column) = nodes.get(sense_to).copied() {
            matrix[row][column] = sign.mul_add(-gain, matrix[row][column]);
        }
    }
}

pub(crate) const DC_INDUCTOR_CONDUCTANCE: f64 = 1e9;

/// Keep the quadratic allocations in TIARA's fallback solvers bounded even
/// when a deck is within the sparse solver's limit.
pub(crate) fn check_dense_size(size: usize) -> Result<(), Error> {
    if size > tiara_spice::MAX_DENSE_UNKNOWNS {
        return Err(tiara_spice::Error::TooLarge(size).into());
    }
    Ok(())
}

// Sparse solves still produce a dense result table, one row per sample.
pub(crate) fn check_table_size(kind: &str, rows: usize, columns: usize) -> Result<(), Error> {
    if rows.saturating_mul(columns) > crate::dc_sweep::MAX_RESULT_CELLS {
        return Err(Error::Beyond(format!(
            "{kind} result exceeds the table size limit"
        )));
    }
    Ok(())
}

/// Builds the linear circuit equations and solves for voltages and branch currents.
fn solve_once(parts: &[Part], measure_inductors: bool) -> Result<Table, Error> {
    let touches_ground = parts
        .iter()
        .flat_map(ends_of)
        .any(|name| name == crate::spice_netlist::GROUND);
    if !touches_ground {
        return Err(Error::NoGround);
    }

    let nodes = nodes_of(parts);
    let sources: Vec<&Part> = parts
        .iter()
        .filter(|part| matches!(part, Part::Voltage { .. }))
        .collect();
    let inductors: Vec<&Part> = parts
        .iter()
        .filter(|part| measure_inductors && matches!(part, Part::Inductor { .. }))
        .collect();
    // Append private branch currents after all visible measurements.
    let controlled = parts
        .iter()
        .filter(|part| matches!(part, Part::Vcvs { .. }));
    let size = nodes.len() + sources.len() + inductors.len() + controlled.clone().count();
    if size == 0 {
        return Err(Error::DoesNotSettle);
    }

    check_dense_size(size)?;
    let mut matrix = vec![vec![0.0_f64; size + 1]; size];
    let at = |name: &str| -> Option<usize> { nodes.get(name).copied() };

    stamp(parts, &nodes, size, &mut matrix, measure_inductors)?;

    for (which, branch) in sources
        .iter()
        .chain(&inductors)
        .copied()
        .chain(controlled)
        .enumerate()
    {
        let (voltage, resistance) = match branch {
            Part::Voltage { volts, .. } => (*volts, 0.0),
            Part::Vcvs {
                sense_from,
                sense_to,
                gain,
                ..
            } => {
                let row = &mut matrix[nodes.len() + which];
                if let Some(a) = at(sense_from) {
                    row[a] -= gain;
                }
                if let Some(b) = at(sense_to) {
                    row[b] += gain;
                }
                (0.0, 0.0)
            }
            // Stamp the same regularization as a branch equation so a small
            // current does not depend on subtracting two nearly equal voltages.
            Part::Inductor { .. } => (0.0, DC_INDUCTOR_CONDUCTANCE.recip()),
            _ => unreachable!("only voltage sources and inductors have branch equations"),
        };
        let [from, to] = ends_of(branch);
        let row = nodes.len() + which;
        if let Some(a) = at(from) {
            matrix[row][a] += 1.0;
            matrix[a][row] += 1.0;
        }
        if let Some(b) = at(to) {
            matrix[row][b] -= 1.0;
            matrix[b][row] -= 1.0;
        }
        matrix[row][row] = -resistance;
        matrix[row][size] = voltage;
    }

    let answer = eliminate(matrix, size, tiara_spice::Pivoting::default())?;

    let mut columns = Vec::with_capacity(size);
    let mut row = Vec::with_capacity(size);
    let mut by_number: Vec<(&String, &usize)> = nodes.iter().collect();
    by_number.sort_by_key(|(_, at)| **at);
    for (name, at) in by_number {
        columns.push(format!("V({name})"));
        row.push(answer[*at]);
    }
    for which in 0..sources.len() {
        columns.push(format!("I(V{})", which + 1));
        row.push(answer[nodes.len() + which]);
    }
    for which in 0..inductors.len() {
        columns.push(format!("I(L{})", which + 1));
        row.push(answer[nodes.len() + sources.len() + which]);
    }

    Ok(Table {
        columns,
        rows: vec![row],
    })
}

/// Solves the matrix by elimination with partial pivoting.
fn eliminate(
    mut matrix: Vec<Vec<f64>>,
    size: usize,
    pivoting: tiara_spice::Pivoting,
) -> Result<Vec<f64>, Error> {
    for column in 0..size {
        let biggest = column
            + pivoting.select(
                &format!("equation {}", column + 1),
                size - column,
                |i, j| matrix[column + i][column + j].abs(),
            )?;
        matrix.swap(column, biggest);

        let pivot = matrix[column][column];
        if pivoting == tiara_spice::Pivoting::default() && pivot.abs() < 1e-14 {
            return Err(Error::DoesNotSettle);
        }
        for row in column + 1..size {
            let factor = matrix[row][column] / pivot;
            if factor == 0.0 {
                continue;
            }
            // The pivot row is read while this one is written, so the two
            // are split apart rather than borrowed at once.
            let (above, below) = matrix.split_at_mut(row);
            let pivot_row = &above[column];
            for (taken, cell) in below[0].iter_mut().enumerate().skip(column) {
                *cell = factor.mul_add(-pivot_row[taken], *cell);
            }
        }
    }

    let mut answer = vec![0.0_f64; size];
    for row in (0..size).rev() {
        let mut left = matrix[row][size];
        for column in row + 1..size {
            left = matrix[row][column].mul_add(-answer[column], left);
        }
        answer[row] = left / matrix[row][row];
        if !answer[row].is_finite() {
            return Err(Error::DoesNotSettle);
        }
    }
    Ok(answer)
}

/// Works out where a circuit sits as one source is swept.
///
/// This is [`operating_point`] over and over with one value changed, which
/// is exactly what `.DC` means. The swept source's own name is the first
/// column, so a transfer characteristic reads as a curve against its input
/// the way [`crate::run_results`] expects.
///
/// Sweeping `TEMP` is refused rather than silently doing nothing: the
/// built-in solver has no temperature in it, so a temperature sweep is a
/// question for a real engine.
///
/// # Errors
///
/// The same as [`operating_point`], and [`Error::Beyond`] where the source
/// swept is not one the netlist has, or is the temperature. A repeated
/// element name makes a raw deck's sweep target ambiguous.
pub fn dc_sweep(
    netlist: &crate::spice_netlist::Netlist,
    source: &str,
    from: f64,
    to: f64,
    step: f64,
) -> Result<Table, Error> {
    if let Some(missing) = netlist.wanting.first() {
        return Err(Error::Beyond(missing.clone()));
    }
    if source.eq_ignore_ascii_case(crate::temperature::SWEPT) {
        return Err(Error::Beyond(source.to_owned()));
    }
    // Equal bounds with a positive increment request one DC point, the
    // same directive used by the external backend for explicit lists.
    let values = if (to - from) == 0.0 && step.is_finite() && step > 0.0 {
        vec![from]
    } else {
        crate::dc_sweep::linear_values(from, to, step).map_err(|_| Error::DoesNotSettle)?
    };

    // A compiled schematic has unique identifiers. A supplied deck can
    // still contain duplicates, so never select just the first match.
    let mut matches = netlist.lines.iter().enumerate().filter(|(_, line)| {
        line.split_whitespace()
            .next()
            .is_some_and(|name| name.eq_ignore_ascii_case(source))
    });
    let (which, _) = matches
        .next()
        .ok_or_else(|| Error::Beyond(source.to_owned()))?;
    if matches.next().is_some() {
        return Err(Error::DeviceConstraint {
            device: source.into(),
            detail: "ambiguous DC sweep target in the supplied netlist".into(),
        });
    }

    if !source.starts_with(['V', 'v', 'I', 'i', 'R', 'r']) {
        return Err(Error::Beyond(source.to_owned()));
    }
    let headings = std::sync::OnceLock::new();
    let rows = crate::parallel::map_with(
        &values,
        || netlist.clone(),
        |trial, value| {
            trial.lines[which] = swept(&netlist.lines[which], value)?;
            let mut table = operating_point(trial)?;
            check_table_size("DC", values.len(), table.columns.len() + 1)?;
            let mut row = Vec::with_capacity(table.columns.len() + 1);
            if value.to_bits() == values[0].to_bits() {
                table.columns.insert(0, source.to_owned());
                let _ = headings.set(table.columns);
            }
            row.push(value);
            row.extend(table.rows.into_iter().next().unwrap_or_default());
            Ok::<_, Error>(row)
        },
    )?;
    let columns = headings.into_inner().unwrap_or_default();
    Ok(Table { columns, rows })
}

/// One line of a netlist with its value changed.
fn swept(line: &str, value: f64) -> Result<String, Error> {
    let words: Vec<&str> = line.split_whitespace().collect();
    let (Some(name), Some(from), Some(to)) = (words.first(), words.get(1), words.get(2)) else {
        return Err(Error::Unreadable(line.to_owned()));
    };
    Ok(format!("{name} {from} {to} {value}"))
}

/// Works out how a circuit behaves over time.
///
/// Storage is turned into resistance and a source at each step - the
/// **companion model** every SPICE uses - and then each step is the same
/// linear problem [`operating_point`] already solves. This entry point
/// uses backward Euler.
///
/// At each step a capacitor of `C` farads over a step of `h` seconds is a
/// conductance of `C/h` with a current source of `C/h` times the voltage it
/// held last step; an inductor of `L` henries is a conductance of `h/L`
/// with a source of the current it carried.
///
/// # Errors
///
/// The same as [`operating_point`], and the first step is an operating
/// point with the storage held at whatever it starts from - zero.
pub fn transient(
    netlist: &crate::spice_netlist::Netlist,
    step: f64,
    until: f64,
) -> Result<Table, Error> {
    transient_with_initial_state(
        netlist,
        step,
        until,
        crate::spice_netlist::TransientInitialState::Zero,
    )
}

/// Runs a transient with the selected initial storage state.
///
/// # Errors
///
/// Returns the solver error for an invalid circuit or range. Runs that need
/// more than one million steps are refused before allocation.
pub fn transient_with_initial_state(
    netlist: &crate::spice_netlist::Netlist,
    step: f64,
    until: f64,
    initial_state: crate::spice_netlist::TransientInitialState,
) -> Result<Table, Error> {
    transient_with_integration(netlist, step, until, initial_state, None)
}

/// Runs a transient with the requested initial state and integration settings.
///
/// Trapezoidal order two and Gear start with backward Euler. Gear increases
/// the order up to the requested maximum as usable step history accumulates.
///
/// # Errors
/// Refuses unsupported integration settings, circuits and time ranges.
pub fn transient_with_integration(
    netlist: &crate::spice_netlist::Netlist,
    step: f64,
    until: f64,
    initial_state: crate::spice_netlist::TransientInitialState,
    integration: Option<TransientIntegration>,
) -> Result<Table, Error> {
    let rule = TransientRule::selected(integration)?;
    // A step or a window that is not a positive number - nothing, a
    // negative, or a step longer than the window - is no run at all.
    let sensible =
        step.is_finite() && until.is_finite() && step > 0.0 && until > 0.0 && step <= until;
    if !sensible {
        return Err(Error::DoesNotSettle);
    }
    if until / step > f64::from(MAX_TRANSIENT_STEPS) {
        return Err(transient_step_limit());
    }
    let circuit = transient_circuit(netlist)?;
    // Accumulating dt can leave a rounding-sized final integration interval.
    // Index the grid directly and include the requested end exactly once.
    let samples = (0..=MAX_TRANSIENT_STEPS)
        .map(|index| f64::from(index) * step)
        .take_while(|&at| at < (8. * f64::EPSILON).mul_add(-until, until))
        .chain(std::iter::once(until));
    fixed_grid::run(
        &circuit,
        initial_state,
        rule,
        samples,
        None,
        &mut Vec::new(),
    )
}

/// Integrates from time zero with a step ceiling and returns the requested display samples.
/// An interval of zero returns accepted integration steps.
///
/// # Errors
/// Refuses invalid timing, excessive sample counts and unsupported circuits.
pub fn transient_with_ceiling(
    netlist: &crate::spice_netlist::Netlist,
    interval: f64,
    start: f64,
    stop: f64,
    max_step: f64,
    initial_state: crate::spice_netlist::TransientInitialState,
    integration: Option<TransientIntegration>,
) -> Result<Table, Error> {
    let rule = TransientRule::selected(integration)?;
    let timing = TransientTiming::new(interval, start, stop, max_step).map_err(Error::Beyond)?;
    timed_run(
        &transient_circuit(netlist)?,
        timing,
        interval,
        initial_state,
        rule,
    )
}

pub(crate) struct EditedModels {
    pub tolerances: tiara_spice::Tolerances,
    pub pivoting: tiara_spice::Pivoting,
    pub iterations: IterationLimits,
    pub error_control: TransientTolerances,
    pub diodes: BTreeMap<usize, (String, tiara_spice::DiodeModel)>,
    pub jfets: Vec<BoundJfet>,
    pub mosfets: Vec<BoundMosfet>,
    pub bipolars: Vec<BoundBipolar>,
    pub switches: Vec<BoundSwitch>,
    pub lines: Vec<BoundLine>,
    pub couplings: tiara_spice::Couplings,
}

// Keep the schematic report layout while sharing the editor's typed device
// bindings. The plain reader must never see a semiconductor stripped of its model.
fn transient_circuit(netlist: &crate::spice_netlist::Netlist) -> Result<Circuit, Error> {
    if let Some(mut program) = crate::editable_netlist::schematic_models(netlist)? {
        let bindings = program.schematic_transient_models()?;
        return bind_models(&program.netlist, bindings);
    }
    pwl::read(netlist)
}

fn bind_models(
    netlist: &crate::spice_netlist::Netlist,
    bindings: EditedModels,
) -> Result<Circuit, Error> {
    let EditedModels {
        tolerances,
        pivoting,
        iterations,
        error_control,
        diodes: models,
        jfets,
        mosfets,
        bipolars,
        switches,
        lines,
        couplings,
    } = bindings;
    let mut circuit = Circuit::read(netlist)?;
    circuit.tolerances = tolerances;
    circuit.pivoting = pivoting;
    circuit.iterations = iterations;
    circuit.error_control = error_control;
    circuit.couplings = couplings;
    circuit.lines = lines;
    for (i, p) in circuit.parts.iter().enumerate() {
        if matches!(p, Part::Diode { .. }) != models.contains_key(&i) {
            return Err(Error::Unreadable(
                "Missing or mismatched transient diode model.".into(),
            ));
        }
    }
    circuit.diode_models = models;
    circuit.jfets = jfets;
    circuit.mosfets = mosfets;
    circuit.bipolars = bipolars;
    circuit.switches = switches;
    Ok(circuit)
}

pub(crate) fn edited_transient(
    netlist: &crate::spice_netlist::Netlist,
    request: &crate::spice_netlist::Analysis,
    bindings: EditedModels,
    omitted: &mut Vec<f64>,
) -> Result<Table, Error> {
    let crate::spice_netlist::Analysis::TransientConfigured {
        step,
        start,
        stop,
        max_step,
        initial_state,
        integration,
    } = request
    else {
        return Err(Error::Beyond("Expected a transient request".into()));
    };
    let parse = |text: &str| expression::evaluate(text).map_err(|_| Error::Unreadable(text.into()));
    let interval = parse(step)?;
    let timing = TransientTiming::new(
        interval,
        parse(start)?,
        parse(stop)?,
        max_step
            .as_deref()
            .map(parse)
            .transpose()?
            .unwrap_or(interval),
    )
    .map_err(Error::Beyond)?;
    let circuit = bind_models(netlist, bindings)?;
    timed_run_detailed(
        &circuit,
        timing,
        interval,
        *initial_state,
        TransientRule::selected(*integration)?,
        omitted,
    )
}

fn timed_run(
    circuit: &Circuit,
    timing: TransientTiming,
    interval: f64,
    initial_state: crate::spice_netlist::TransientInitialState,
    rule: TransientRule,
) -> Result<Table, Error> {
    timed_run_detailed(
        circuit,
        timing,
        interval,
        initial_state,
        rule,
        &mut Vec::new(),
    )
}

fn timed_run_detailed(
    circuit: &Circuit,
    timing: TransientTiming,
    interval: f64,
    initial_state: crate::spice_netlist::TransientInitialState,
    rule: TransientRule,
    omitted: &mut Vec<f64>,
) -> Result<Table, Error> {
    let samples = match timing.output {
        TransientOutput::FixedGrid(samples) if !circuit.error_control.configured() => samples,
        ref grid => {
            return transient_adaptive::run_counted(
                circuit,
                initial_state,
                rule,
                grid,
                timing.max_step,
                omitted,
            )
            .map(|p| p.0);
        }
    };
    let stop = *samples.last().ok_or(Error::DoesNotSettle)?;
    let integration_step = timing.max_step.min(interval);
    if crate::transient_timing::exceeds_step_limit(stop, integration_step) {
        return Err(transient_step_limit());
    }
    fixed_grid::run(
        circuit,
        initial_state,
        rule,
        samples.into_iter(),
        Some(integration_step),
        omitted,
    )
}

use tiara_spice::{GEAR_HISTORY, GearStep};

#[derive(Debug, Clone, Copy)]
enum TransientRule {
    BackwardEuler,
    Trapezoidal,
    Gear(u8),
}

impl TransientRule {
    fn selected(integration: Option<TransientIntegration>) -> Result<Self, Error> {
        let Some(integration) = integration else {
            return Ok(Self::BackwardEuler);
        };
        integration.validate().map_err(Error::Unreadable)?;
        match (integration.method, integration.order) {
            (_, 1) => Ok(Self::BackwardEuler),
            (TransientIntegrationMethod::Trapezoidal, 2) => Ok(Self::Trapezoidal),
            (TransientIntegrationMethod::Gear, order) => Ok(Self::Gear(order)),
            _ => Err(Error::Beyond(integration.to_string())),
        }
    }
}

#[derive(Debug, Default, Clone, Copy)]
struct StoredEnergy {
    /// Capacitor voltage, inductor current or semiconductor charge.
    value: f64,
    /// Capacitor or junction current, or inductor voltage.
    conjugate: f64,
}

#[derive(Debug, Clone)]
struct TransientHistory {
    waves: line::Waves,
    bipolar: BTreeMap<usize, tiara_spice::BipolarState>,
    switches: Option<tiara_spice::SwitchStates>,
    use_bipolar_ic: bool,
    mos_bias: BTreeMap<usize, [f64; 3]>,
    junction_voltages: BTreeMap<usize, f64>,
    ramp_caps: BTreeSet<usize>,
    segments: Vec<usize>,
    rule: TransientRule,
    has_step: bool,
    held: BTreeMap<usize, StoredEnergy>,
    gear: GearHistory,
}

impl TransientHistory {
    fn at(&self, part: usize) -> StoredEnergy {
        self.held.get(&part).copied().unwrap_or_default()
    }

    fn seed(&mut self, part: usize, value: f64) {
        self.held.insert(
            part,
            StoredEnergy {
                value,
                conjugate: 0.0,
            },
        );
    }

    fn integration(&self, elapsed: f64) -> Result<IntegrationStep, Error> {
        Ok(match self.rule {
            TransientRule::Gear(order) => {
                let step = GearStep::new(elapsed, &self.gear.intervals, order)?;
                IntegrationStep {
                    elapsed,
                    interval: step.interval(),
                    history: if step.order() == 1 {
                        StepHistory::Latest
                    } else {
                        StepHistory::Gear(step)
                    },
                }
            }
            // The first step establishes a consistent current and voltage history.
            TransientRule::Trapezoidal if self.has_step => IntegrationStep {
                elapsed,
                interval: elapsed * 0.5,
                history: StepHistory::Trapezoidal,
            },
            TransientRule::BackwardEuler | TransientRule::Trapezoidal => {
                IntegrationStep::backward_euler(elapsed)
            }
        })
    }

    fn restart(&mut self) {
        self.has_step = false;
        self.gear.intervals.fill(0.0);
    }
}

#[derive(Debug, Clone, Default)]
struct GearHistory {
    /// Previous interval lengths, most recent first. Zero marks unused entries.
    intervals: [f64; GEAR_HISTORY],
    /// Storage values preceding the latest value in `TransientHistory::held`.
    earlier: BTreeMap<usize, [f64; GEAR_HISTORY]>,
}

impl GearHistory {
    fn record_value(&mut self, part: usize, value: f64) {
        let earlier = self.earlier.entry(part).or_default();
        earlier.rotate_right(1);
        earlier[0] = value;
    }

    const fn record_interval(&mut self, elapsed: f64) {
        self.intervals.rotate_right(1);
        self.intervals[0] = elapsed;
    }
}

#[derive(Clone, Copy)]
enum StepHistory {
    Latest,
    Trapezoidal,
    Gear(GearStep),
}

#[derive(Clone, Copy)]
struct IntegrationStep {
    elapsed: f64,
    interval: f64,
    history: StepHistory,
}

impl IntegrationStep {
    const fn backward_euler(interval: f64) -> Self {
        Self {
            elapsed: interval,
            interval,
            history: StepHistory::Latest,
        }
    }

    fn held(self, history: &TransientHistory, part: usize) -> StoredEnergy {
        let mut held = history.at(part);
        if let StepHistory::Gear(step) = self.history
            && let Some(earlier) = history.gear.earlier.get(&part)
        {
            held.value = step.held(held.value, earlier);
        }
        held
    }

    // For imposed ramps, C ΔV/Δt is exact on each segment. Reusing the
    // old trapezoidal current after a slope change would alternate the
    // error indefinitely. Leave the other storage elements at full order.
    fn for_capacitor(self, history: &TransientHistory, which: usize) -> Self {
        if matches!(self.history, StepHistory::Trapezoidal) && history.ramp_caps.contains(&which) {
            Self::backward_euler(2. * self.interval)
        } else {
            self
        }
    }

    /// The conductance and history current of the capacitor companion.
    fn capacitor(self, farads: f64, held: StoredEnergy) -> (f64, f64) {
        let conductance = farads / self.interval;
        // The history source is oriented opposite to the capacitor voltage.
        let current = if matches!(self.history, StepHistory::Trapezoidal) {
            conductance.mul_add(held.value, held.conjugate)
        } else {
            conductance * held.value
        };
        (conductance, current)
    }

    /// The conductance and history current of the inductor companion.
    fn inductor(self, henries: f64, held: StoredEnergy) -> (f64, f64) {
        let conductance = self.interval / henries;
        let current = if matches!(self.history, StepHistory::Trapezoidal) {
            conductance.mul_add(held.conjugate, held.value)
        } else {
            held.value
        };
        (conductance, current)
    }
}

fn transient_step_limit() -> Error {
    Error::Beyond("a transient with more than one million steps".to_owned())
}

fn transient_boundary(circuit: &Circuit, at: f64, bound: f64, tolerance: f64) -> (f64, bool) {
    let next_corner = circuit
        .drives
        .iter()
        // An ordinary corner rounded to the previous report time has
        // already been integrated. Discontinuities are checked separately.
        .filter_map(|(_, wave)| wave.next_breakpoint(4.0_f64.mul_add(f64::EPSILON * at, at)))
        .filter(|corner| bound - corner > tolerance)
        .fold(bound, f64::min);
    // A discontinuity must still be honored when close to a report time.
    let next_jump = circuit
        .drives
        .iter()
        .filter_map(|(_, wave)| wave.next_jump(at))
        .fold(f64::INFINITY, f64::min);
    (next_corner.min(next_jump), next_jump <= next_corner)
}

/// Measure each step from the most recent report or waveform event.
/// Adding the limit to a rounded time repeatedly can create an extra
/// tiny step at every report, even when the ratio is an integer.
struct StepSpan {
    origin: f64,
    index: u32,
    limit: Option<f64>,
}

impl StepSpan {
    const fn new(origin: f64, limit: Option<f64>) -> Self {
        Self {
            origin,
            index: 0,
            limit,
        }
    }

    fn next(
        &mut self,
        circuit: &Circuit,
        at: f64,
        to: f64,
        steps: &mut u32,
    ) -> Result<(f64, bool), Error> {
        if *steps >= MAX_TRANSIENT_STEPS {
            return Err(transient_step_limit());
        }
        *steps += 1;
        self.index += 1;
        let bound = self.limit.map_or(to, |limit| {
            let candidate = f64::from(self.index).mul_add(limit, self.origin);
            if to - candidate <= 8.0 * f64::EPSILON * to {
                to
            } else {
                candidate
            }
        });
        // Only snap the integration ceiling. Always respect discontinuities.
        let (next, jump) = transient_boundary(circuit, at, bound, 4.0 * f64::EPSILON * bound);
        if next <= at {
            return Err(Error::DoesNotSettle);
        }
        if next < bound {
            *self = Self::new(next, self.limit);
        }
        if jump {
            cutset::check_jump(circuit, next)?;
        }
        Ok((next, jump))
    }
}

fn transient_step(
    circuit: &Circuit,
    history: &mut TransientHistory,
    at: f64,
    to: f64,
    max_step: Option<f64>,
    steps: &mut u32,
) -> Result<Table, Error> {
    fixed_grid::Grid {
        circuit,
        history,
        max_step,
        steps,
        cancelled: &|| false,
    }
    .advance(at, to)
}

#[derive(Clone, Copy)]
enum StepTarget {
    Exact(f64),
    Report(f64),
}

fn general_step(
    circuit: &Circuit,
    history: &mut TransientHistory,
    mut at: f64,
    target: StepTarget,
    max_step: Option<f64>,
    steps: &mut u32,
    cancelled: impl Fn() -> bool,
) -> Result<(f64, Table), Error> {
    let (StepTarget::Exact(to) | StepTarget::Report(to)) = target;
    let max_step = circuit.line_limit(max_step);
    let mut span = StepSpan::new(at, max_step);
    loop {
        if cancelled() {
            return Err(Error::Cancelled);
        }
        let (candidate, discontinuity) = span.next(circuit, at, to, steps)?;
        let (mut bound, mut discontinuity) = history.waves.limit(at, candidate, discontinuity);
        let endpoint = if discontinuity || bound < candidate {
            bound
        } else {
            to
        };
        let startup = history.waves.startup_boundary(endpoint, max_step)?;
        if startup < bound {
            bound = startup;
            discontinuity = false;
        }
        let (next, table) = if circuit.switches.is_empty() {
            (bound, integrate(circuit, history, at, bound)?)
        } else {
            switch::advance(
                circuit,
                history,
                at,
                bound,
                discontinuity,
                steps,
                &cancelled,
            )?
        };
        if next < candidate {
            span = StepSpan::new(next, max_step);
        }
        let jump = discontinuity && next >= bound;
        if jump {
            // Advance storage using the drive's left limit. At the edge the
            // drive changes immediately, while stored voltages and currents
            // carry over into the new integration history.
            history.restart();
            // Transistor storage can change distribution even when
            // no report coincides with the source jump.
            if next >= to
                || !circuit.bipolars.is_empty()
                || !circuit.mosfets.is_empty()
                || !circuit.clamps.is_empty()
                || !circuit.switches.is_empty()
                || !circuit.lines.is_empty()
            {
                let edge = solve_at_fixed_storage(circuit, history, next, &[])?;
                // Keep the finite left solution for adaptive error estimation.
                // A singular right limit has no publishable result row.
                if (next >= to && !history.waves.singular)
                    || (matches!(target, StepTarget::Report(_))
                        && history.waves.report_at_jump(circuit, to))
                {
                    return Ok((next, edge));
                }
            }
        }
        if next >= to {
            return Ok((next, table));
        }
        at = next;
    }
}

fn integrate(
    circuit: &Circuit,
    history: &mut TransientHistory,
    at: f64,
    next: f64,
) -> Result<Table, Error> {
    history.waves.prepare(circuit, at, next);
    let elapsed = next - at;
    let integration = history.integration(elapsed)?;
    if !circuit.mosfets.is_empty() && matches!(integration.history, StepHistory::Trapezoidal) {
        circuit.start_mos_segment(history, at)?;
    }
    let devices = companion(circuit, integration, history, next)?;
    let table = if circuit.has_models() {
        bound::solve(circuit, &devices, history, bound::Mode::Step(integration)).map_err(|why| {
            match why {
                Error::DoesNotSettle
                | Error::Newton { .. }
                | Error::StepResistance
                | Error::Pivot(_) => why,
                _ => Error::Unreadable(format!("At {next:e} s: {why}")),
            }
        })?
    } else {
        pwl::transient(circuit, devices, &mut history.segments, next)?
    };
    if !history.waves.diffusive() {
        remember(circuit, &table, integration, history)?;
    }
    if matches!(history.rule, TransientRule::Gear(_)) {
        history.gear.record_interval(elapsed);
    }
    history.has_step = true;
    // At a continuous corner an imposed line current or voltage can
    // change slope abruptly. Keep its value but discard the old slope.
    if history.waves.restart_derivatives() {
        history.restart();
    }
    Ok(table)
}

fn transient_start(
    circuit: &Circuit,
    initial_state: crate::spice_netlist::TransientInitialState,
    rule: TransientRule,
) -> Result<(TransientHistory, Table), Error> {
    let mut history = TransientHistory {
        waves: line::Waves::new(circuit)?,
        bipolar: BTreeMap::new(),
        switches: None,
        use_bipolar_ic: initial_state == crate::spice_netlist::TransientInitialState::Saved,
        mos_bias: BTreeMap::new(),
        junction_voltages: BTreeMap::new(),
        ramp_caps: initial_voltage::ramp_capacitors(circuit)?,
        segments: Vec::new(),
        rule,
        has_step: false,
        held: BTreeMap::new(),
        gear: GearHistory::default(),
    };
    let parts = &circuit.parts;
    let table = if initial_state == crate::spice_netlist::TransientInitialState::OperatingPoint {
        let table = if circuit.has_models() {
            bound::solve(circuit, parts, &mut history, bound::Mode::Bias)?
        } else if circuit.voltage_presets.is_empty() {
            pwl::initial(circuit, parts, &mut history.segments)?
        } else {
            let mut initial_parts = parts.clone();
            let mut forest = VoltageForest::default();
            forest.include_circuit_sources(parts, true)?;
            forest.append_presets(&circuit.voltage_presets, &mut initial_parts)?;
            pwl::initial(circuit, &initial_parts, &mut history.segments)?
        };
        let mut inductor = 0;
        for (which, (part, across)) in parts.iter().zip(across_each(parts, &table)).enumerate() {
            let value = match part {
                Part::Capacitor { .. } => across[0],
                Part::Inductor { .. } => {
                    inductor += 1;
                    table
                        .column(&format!("I(L{inductor})"))
                        .and_then(|current| current.first().copied())
                        .ok_or(Error::DoesNotSettle)?
                }
                _ => continue,
            };
            history.seed(which, value);
        }
        table
    } else {
        let presets = if initial_state == crate::spice_netlist::TransientInitialState::Saved {
            apply_saved_storage(circuit, &mut history)?;
            for (i, fet) in circuit.jfets.iter().enumerate() {
                fet.seed(circuit.parts.len() + 2 * i, &mut history)?;
            }
            for (index, fet) in circuit.mos_devices() {
                fet.seed(index, &mut history);
            }
            initial_voltage::seed_marked_capacitors(circuit, &mut history)?;
            circuit.voltage_presets.as_slice()
        } else {
            &[]
        };
        solve_at_fixed_storage(circuit, &mut history, 0.0, presets)?
    };
    // A nonzero source edge at t=0 launches a wave against the DC prehistory.
    let table = if initial_state == crate::spice_netlist::TransientInitialState::OperatingPoint
        && circuit.line_start_jump()?
    {
        solve_at_fixed_storage(circuit, &mut history, 0., &[])?
    } else {
        table
    };
    Ok((history, table))
}

fn apply_saved_storage(circuit: &Circuit, history: &mut TransientHistory) -> Result<(), Error> {
    let mut voltages = BTreeMap::new();
    for preset in &circuit.saved_storage {
        let part = &circuit.parts[preset.part];
        if matches!(part, Part::Capacitor { .. }) {
            let (pair, polarity) = oriented_pair(ends_of(part));
            let incoming = (preset.name.as_str(), preset.value * polarity);
            match voltages.entry(pair) {
                Entry::Vacant(entry) => {
                    entry.insert(incoming);
                }
                Entry::Occupied(entry) => {
                    check_parallel_presets(pair, *entry.get(), incoming)
                        .map_err(Error::ConflictingPresets)?;
                }
            }
        } else {
            history.seed(preset.part, preset.value);
        }
    }
    for (index, part) in circuit.parts.iter().enumerate() {
        if matches!(part, Part::Capacitor { .. }) {
            let (pair, polarity) = oriented_pair(ends_of(part));
            if let Some((_, voltage)) = voltages.get(&pair) {
                history.seed(index, voltage * polarity);
            }
        }
    }
    Ok(())
}

fn transient_sample(circuit: &Circuit, table: &Table, at: f64) -> Result<Table, Error> {
    let columns = transient_columns(circuit);
    let row = transient_row(&columns, table, at)?;
    Ok(Table {
        columns,
        rows: vec![row],
    })
}

fn transient_row(columns: &[String], table: &Table, at: f64) -> Result<Vec<f64>, Error> {
    let mut row = vec![at];
    for name in columns.iter().skip(1) {
        let value = table
            .column(name)
            .and_then(|values| values.first().copied())
            .filter(|value| value.is_finite())
            .ok_or(Error::DoesNotSettle)?;
        row.push(value);
    }
    Ok(row)
}

impl Circuit {
    // Interpolate only the added instrument samples, including on hidden
    // substeps. Structural edits and changed loads still require a restart.
    fn interpolate_drives(&mut self, previous: &Self, first: usize, at: f64, next: f64) -> bool {
        if self.parts.len() != previous.parts.len()
            || self.parts[..first] != previous.parts[..first]
            || self.clamps != previous.clamps
            || self.drives != previous.drives
            || self.nodesets != previous.nodesets
            || self.voltage_presets != previous.voltage_presets
            || self.saved_storage != previous.saved_storage
        {
            return false;
        }
        let mut samples = Vec::new();
        for (i, (old, new)) in previous
            .parts
            .iter()
            .zip(&self.parts)
            .enumerate()
            .skip(first)
        {
            if old == new {
                continue;
            }
            if ends_of(old) != ends_of(new) {
                return false;
            }
            let (start, end) = match (old, new) {
                (Part::Current { amps: a, .. }, Part::Current { amps: b, .. })
                | (Part::Voltage { volts: a, .. }, Part::Voltage { volts: b, .. }) => (*a, *b),
                _ => return false,
            };
            samples.push((i, Waveform::between((at, start), (next, end))));
        }
        self.drives.extend(samples);
        true
    }
}

/// State retained between continuous Transient updates.
#[derive(Debug, Clone)]
pub struct TransientState {
    topology: Vec<String>,
    history: TransientHistory,
    history_circuit: Option<Circuit>,
    sample: Table,
    time: f64,
    max_step: Option<f64>,
}

impl TransientState {
    /// Initialize stored energy once, using the selected initial-state policy.
    ///
    /// # Errors
    /// Returns the built-in solver's named refusal for an unsupported circuit.
    pub fn new(
        netlist: &crate::spice_netlist::Netlist,
        initial_state: crate::spice_netlist::TransientInitialState,
    ) -> Result<Self, Error> {
        Self::with_integration(netlist, initial_state, None)
    }

    /// Initializes a continuous transient with the requested integration settings.
    ///
    /// # Errors
    /// Refuses unsupported integration settings and circuits.
    pub fn with_integration(
        netlist: &crate::spice_netlist::Netlist,
        initial_state: crate::spice_netlist::TransientInitialState,
        integration: Option<TransientIntegration>,
    ) -> Result<Self, Error> {
        Self::with_step_limit(netlist, initial_state, integration, None)
    }

    pub(crate) fn with_step_limit(
        netlist: &crate::spice_netlist::Netlist,
        initial_state: crate::spice_netlist::TransientInitialState,
        integration: Option<TransientIntegration>,
        max_step: Option<f64>,
    ) -> Result<Self, Error> {
        Self::with_drives(netlist, initial_state, integration, max_step, Vec::new())
    }

    // Instrument branches follow the original parts, keeping every storage
    // index and schematic source ordinal stable as devices come and go.
    pub(crate) fn with_drives(
        netlist: &crate::spice_netlist::Netlist,
        initial_state: crate::spice_netlist::TransientInitialState,
        integration: Option<TransientIntegration>,
        max_step: Option<f64>,
        instruments: Vec<Part>,
    ) -> Result<Self, Error> {
        if max_step.is_some_and(|step| !step.is_finite() || step <= 0.0) {
            return Err(Error::Beyond(
                "a nonpositive or nonfinite transient maximum timestep".into(),
            ));
        }
        let rule = TransientRule::selected(integration)?;
        let mut circuit = transient_circuit(netlist)?;
        let retain_circuit =
            !instruments.is_empty() || !matches!(rule, TransientRule::BackwardEuler);
        circuit.parts.extend(instruments);
        let (history, table) = transient_start(&circuit, initial_state, rule)?;
        let sample = transient_sample(&circuit, &table, 0.0)?;
        Ok(Self {
            topology: transient_topology(netlist),
            history,
            history_circuit: retain_circuit.then_some(circuit),
            sample,
            time: 0.0,
            max_step,
        })
    }

    /// The most recent sample, including absolute simulation time.
    #[must_use]
    pub const fn sample(&self) -> &Table {
        &self.sample
    }

    /// Advance without resetting storage. Value changes apply at this step.
    ///
    /// # Errors
    /// Refuses topology changes, invalid steps and failed solves. A failed
    /// advance leaves the previous time and stored energy intact.
    pub fn advance(
        &mut self,
        netlist: &crate::spice_netlist::Netlist,
        step: f64,
    ) -> Result<&Table, Error> {
        self.advance_to(netlist, self.time + step, Vec::new(), None, || false)
    }

    pub(crate) fn advance_to(
        &mut self,
        netlist: &crate::spice_netlist::Netlist,
        next: f64,
        instruments: Vec<Part>,
        sampled: Option<usize>,
        cancelled: impl Fn() -> bool,
    ) -> Result<&Table, Error> {
        if transient_topology(netlist) != self.topology {
            return Err(Error::Beyond(
                "changed circuit topology; stop and start Transient again".to_owned(),
            ));
        }
        if !next.is_finite() || next <= self.time {
            return Err(Error::DoesNotSettle);
        }
        let mut circuit = transient_circuit(netlist)?;
        let first = circuit.parts.len();
        let native_drives = circuit.drives.len();
        circuit.parts.extend(instruments);
        let mut history = self.history.clone();
        if let Some(previous) = &self.history_circuit
            && *previous != circuit
            && !sampled.is_some_and(|offset| {
                offset <= circuit.parts.len() - first
                    && circuit.interpolate_drives(previous, first + offset, self.time, next)
            })
        {
            // Keep capacitor voltages and inductor currents across the edit.
            // Rebuild their companion history from the new component values.
            history.restart();
        }
        history.ramp_caps = initial_voltage::ramp_capacitors(&circuit)?;
        let mut steps = 0;
        let sample = fixed_grid::Grid {
            circuit: &circuit,
            history: &mut history,
            max_step: self.max_step,
            steps: &mut steps,
            cancelled: &cancelled,
        }
        .advance(self.time, next)?;
        self.history = history;
        if self.history_circuit.is_some() || circuit.parts.len() > first {
            circuit.drives.truncate(native_drives);
            self.history_circuit = Some(circuit);
        }
        self.sample = sample;
        self.time = next;
        Ok(&self.sample)
    }
}

fn transient_topology(netlist: &crate::spice_netlist::Netlist) -> Vec<String> {
    netlist
        .lines
        .iter()
        .map(|line| {
            let first = line
                .trim_start()
                .as_bytes()
                .first()
                .map(u8::to_ascii_uppercase);
            if matches!(first, Some(b'R' | b'V' | b'I' | b'C' | b'L')) {
                line.split_whitespace()
                    .take(3)
                    .collect::<Vec<_>>()
                    .join(" ")
            } else {
                line.clone()
            }
        })
        .collect()
}

fn transient_columns(circuit: &Circuit) -> Vec<String> {
    let parts = &circuit.parts;
    let mut indices = circuit.bound_nodes();
    for node in circuit.clamps.iter().flat_map(pwl::Branch::nodes) {
        if node != GROUND {
            let next = indices.len();
            indices.entry(node.to_owned()).or_insert(next);
        }
    }
    let mut nodes: Vec<_> = indices.into_iter().collect();
    nodes.sort_by_key(|(_, index)| *index);
    let mut columns = vec!["time".to_owned()];
    columns.extend(nodes.into_iter().map(|(name, _)| format!("V({name})")));
    let sources = parts
        .iter()
        .filter(|part| matches!(part, Part::Voltage { .. }))
        .count();
    columns.extend((1..=sources).map(|index| format!("I(V{index})")));
    columns
}

/// Lists the actual transient table columns without running a simulation.
/// # Errors
/// Returns the normal netlist reader's named unsupported/unreadable error.
pub fn transient_output_columns(
    netlist: &crate::spice_netlist::Netlist,
) -> Result<Vec<String>, Error> {
    Ok(transient_columns(&transient_circuit(netlist)?))
}

fn solve_at_fixed_storage(
    circuit: &Circuit,
    history: &mut TransientHistory,
    at: f64,
    presets: &[VoltagePreset],
) -> Result<Table, Error> {
    let mut parts = circuit.parts.clone();
    for (index, wave) in &circuit.drives {
        set_source_value(&mut parts[*index], wave.checked_at(at, true)?);
    }
    let mut edge = bound::Edge::default();
    let devices = fixed_storage(&parts, history, presets, circuit, &mut edge)?;
    if let Some(table) = cutset::resolve(circuit, &devices, history, at)? {
        return Ok(table);
    }
    if circuit.has_models() {
        if !history.bipolar.is_empty() {
            for (index, wave) in &circuit.drives {
                if let Some(&label) = edge.sources.get(index) {
                    // A programmed drive may have no analytic slope. Only
                    // fail if a shared branch actually depends on that slope.
                    edge.slopes.push((label, wave.right_slope(at).ok()));
                }
            }
        }
        return bound::solve_shared(circuit, &devices, history, bound::Mode::Edge, &edge).map_err(
            |why| match why {
                Error::Newton { device, .. } if at == 0. => Error::Newton {
                    device,
                    phase: NewtonPhase::Initial,
                },
                other => other,
            },
        );
    }
    pwl::transient(circuit, devices, &mut history.segments, at)
}

/// Hold independent capacitor voltages and inductor currents while a drive changes.
fn fixed_storage(
    parts: &[Part],
    history: &TransientHistory,
    presets: &[VoltagePreset],
    circuit: &Circuit,
    edge: &mut bound::Edge,
) -> Result<Vec<Part>, Error> {
    let has_clamps = !circuit.clamps.is_empty() || circuit.has_models();
    // Keep real source currents before temporary capacitor source currents.
    let mut standing = Vec::new();
    for (index, part) in parts.iter().enumerate() {
        if matches!(part, Part::Voltage { .. }) {
            edge.sources.insert(index, standing.len());
            standing.push(part.clone());
        }
    }
    let shared = circuit.shared_storage(history);
    let mut forest = VoltageForest::default();
    // A receiver pin capacitor can be directly across an ideal drive.
    // Avoid imposing its voltage twice when the constraints agree.
    let check_constraints = has_clamps || !history.ramp_caps.is_empty() || !presets.is_empty();
    if check_constraints {
        forest.include_circuit_sources(parts, false)?;
        forest.append_presets(presets, &mut standing)?;
    }
    let mut capacitor_pairs = BTreeSet::new();
    for (which, part) in parts.iter().enumerate() {
        if shared.contains(&which) {
            edge.storage.insert(which, standing.len());
            standing.push(part.clone());
            continue;
        }
        match part {
            Part::Capacitor { from, to, .. } => {
                let (pair, _) = oriented_pair(ends_of(part));
                let volts = history.at(which).value;
                if capacitor_pairs.insert(pair)
                    && (!check_constraints || forest.add(from, to, volts, "capacitor voltage")?)
                {
                    standing.push(Part::Voltage {
                        from: from.clone(),
                        to: to.clone(),
                        volts,
                    });
                }
            }
            Part::Inductor { from, to, .. } => standing.push(Part::Current {
                from: from.clone(),
                to: to.clone(),
                amps: history.at(which).value,
            }),
            Part::Voltage { .. } => {}
            Part::Current { .. } => {
                edge.sources.insert(which, standing.len());
                standing.push(part.clone());
            }
            other => standing.push(other.clone()),
        }
    }
    Ok(standing)
}

/// The circuit as it stands this step, with storage turned into parts the
/// linear solver already knows.
fn companion(
    circuit: &Circuit,
    integration: IntegrationStep,
    history: &TransientHistory,
    at: f64,
) -> Result<Vec<Part>, Error> {
    let mut standing = Vec::with_capacity(circuit.parts.len());
    let mut drives = circuit.drives.iter().peekable();
    for (which, part) in circuit.parts.iter().enumerate() {
        if let Some((_, wave)) = drives.next_if(|(index, _)| *index == which) {
            let mut active = part.clone();
            set_source_value(&mut active, wave.checked_at(at, false)?);
            standing.push(active);
            continue;
        }
        // Preserve storage identities so an imposed diffusion step can
        // balance charge and flux along the original paths. The bound
        // solve supplies the history offsets and saves point currents.
        if history.waves.diffusive() {
            standing.push(part.clone());
            continue;
        }
        match part {
            Part::Capacitor { from, to, farads } => {
                let integration = integration.for_capacitor(history, which);
                let (conductance, carried) =
                    integration.capacitor(*farads, integration.held(history, which));
                standing.push(Part::Resistor {
                    from: from.clone(),
                    to: to.clone(),
                    ohms: 1.0 / conductance,
                });
                // The source carries what the capacitor held, so that it
                // starts this step where it left off.
                standing.push(Part::Current {
                    from: to.clone(),
                    to: from.clone(),
                    amps: carried,
                });
            }
            Part::Inductor { .. } if !circuit.couplings.is_empty() => standing.push(part.clone()),
            Part::Inductor { from, to, henries } => {
                let (conductance, carried) =
                    integration.inductor(*henries, integration.held(history, which));
                standing.push(Part::Resistor {
                    from: from.clone(),
                    to: to.clone(),
                    ohms: 1.0 / conductance,
                });
                standing.push(Part::Current {
                    from: from.clone(),
                    to: to.clone(),
                    amps: carried,
                });
            }
            other => standing.push(other.clone()),
        }
    }
    Ok(standing)
}

fn set_source_value(part: &mut Part, value: f64) {
    match part {
        Part::Voltage { volts, .. } => *volts = value,
        Part::Current { amps, .. } => *amps = value,
        _ => unreachable!("only independent source cards carry transient drives"),
    }
}

/// Keeps the voltage and current computed using the same companions as the solve.
fn remember(
    circuit: &Circuit,
    table: &Table,
    integration: IntegrationStep,
    history: &mut TransientHistory,
) -> Result<(), Error> {
    let voltage = |name: &str| -> f64 {
        if name == crate::spice_netlist::GROUND {
            return 0.0;
        }
        table
            .column(&format!("V({name})"))
            .and_then(|it| it.first().copied())
            .unwrap_or_default()
    };

    let parts = &circuit.parts;
    let mut winding = 0;
    let keep_conjugate = matches!(history.rule, TransientRule::Trapezoidal);
    for (which, part) in parts.iter().enumerate() {
        let stored = match part {
            Part::Capacitor { from, to, farads } => {
                let value = voltage(from) - voltage(to);
                let previous = history.at(which);
                let integration = integration.for_capacitor(history, which);
                let conjugate = if keep_conjugate {
                    let past_current = if matches!(integration.history, StepHistory::Trapezoidal) {
                        previous.conjugate
                    } else {
                        0.0
                    };
                    (farads / integration.interval).mul_add(value - previous.value, -past_current)
                } else {
                    0.0
                };
                StoredEnergy { value, conjugate }
            }
            Part::Inductor { from, to, .. } if !circuit.couplings.is_empty() => {
                winding += 1;
                let value = table
                    .column(&format!("I(L{winding})"))
                    .and_then(|v| v.first().copied())
                    .ok_or(Error::DoesNotSettle)?;
                StoredEnergy {
                    value,
                    conjugate: voltage(from) - voltage(to),
                }
            }
            Part::Inductor { from, to, henries } => {
                let across = voltage(from) - voltage(to);
                let (conductance, carried) =
                    integration.inductor(*henries, integration.held(history, which));
                StoredEnergy {
                    value: conductance.mul_add(across, carried),
                    conjugate: across,
                }
            }
            _ => continue,
        };
        if !stored.value.is_finite() || !stored.conjugate.is_finite() {
            return Err(Error::DoesNotSettle);
        }
        if matches!(history.rule, TransientRule::Gear(_)) {
            history.gear.record_value(which, history.at(which).value);
        }
        history.held.insert(which, stored);
    }
    Ok(())
}

#[cfg(test)]
#[path = "dc_solver_tests.rs"]
mod dc_solver_tests;

#[cfg(test)]
#[path = "dc_solver_pwl_transient_tests.rs"]
mod pwl_transient_tests;
