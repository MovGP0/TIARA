//! Programmatic circuit simulation ported from `SpiceSharp` 3.2.3.
//! Names are case-sensitive. Node "0" is ground. All quantities use SI units.
//!
//! ```
//! use tiara_spice::{Circuit, Element::*, Sweep};
//! let divider = Circuit::new([
//!     ("V1", "in", "0", Voltage(0.0)),
//!     ("R1", "in", "out", Resistor(1e3)),
//!     ("R2", "out", "0", Resistor(2e3)),
//! ])?;
//! for sample in divider.dc("V1", Sweep::linear(0.0, 5.0, 0.001)?)? {
//!     let (input, point) = sample?;
//!     assert!((point.voltage("out")? - input * 2.0 / 3.0).abs() < 1e-12);
//! }
//! # Ok::<(), tiara_spice::Error>(())
//! ```
#![forbid(unsafe_code)]

pub use num_complex::Complex64;
use std::collections::BTreeMap;
use std::fmt;
pub use sweep::Sweep;

mod hierarchy;
mod parameters;
pub use hierarchy::{Argument, Definition, Expanded, ModelContext};
pub use parameters::{ParameterValue, Parameters};

mod gear;
pub use gear::{GEAR_HISTORY, GearStep};
mod pivot;
mod thermal;
mod tolerances;
pub use pivot::Pivoting;
pub use tolerances::Tolerances;

mod analysis;
mod behavior;
pub use behavior::{Behavior, CustomDevice};
mod bipolar;
mod jfet;
mod mos1;
mod mos2;
mod mos3;
mod mos_channel;
pub use jfet::{Channel, JfetModel, JfetTemperature};
pub use mos_channel::{MosBias, MosBias as Mos2Bias, MosBias as Mos3Bias};
pub use mos_channel::{MosProcess, MosProcess as Mos2Process};
pub use mos1::{Mos1Capacitances, Mos1Flicker, Mos1Geometry, Mos1Model};
pub use mos2::Mos2Model;
pub use mos3::{Mos3Adjustment, Mos3Model};
mod line;
mod rlgc;
pub use line::{LineHistory, TransmissionLine};
use rlgc::dispersive::external::{Binding, Origin};
pub use rlgc::dispersive::external::{DispersiveHistory, LineLaunch};
pub use rlgc::{LumpedLine, Rlgc};
mod coupling;
pub mod cpl;
pub use coupling::Couplings;
mod diode;
pub use analysis::noise::{
    NoiseAnalysis, NoiseContribution, NoiseKind, NoisePoint, NoiseReference,
};
pub use analysis::simulation::{
    Action, Analysis, Control, Event, EventKind, Sampler, Simulation, SimulationStatus, TimeSweep,
    mask,
};
pub use analysis::transient::{
    BipolarState, BipolarStep, Integration, Mos1Step, Transient, TrialPoint,
};
pub use analysis::{DcOverride, MIN_RESISTANCE};
pub use bipolar::{
    BipolarDynamics, BipolarModel, BipolarParameters, BipolarSubstrate, BipolarTemperature,
    Polarity,
};
pub use diode::{DiodeModel, DiodeTemperature, GMIN as DEFAULT_JUNCTION_SHUNT, Junction};
/// Maximum dimension of dense-only auxiliary systems, excluding ground.
pub const MAX_DENSE_UNKNOWNS: usize = 2048;
/// Maximum circuit matrix dimension, excluding the reference node.
pub const MAX_SPARSE_UNKNOWNS: usize = 65_536;

mod matrix;
mod parallel;
pub use matrix::{LocalSolverStats, MatrixExecution, SparseStats};
mod sweep;
mod switch;
pub use switch::{Switch, SwitchControl, SwitchModel, SwitchStates};
mod topology;
pub use topology::connected::connected_storage;
mod waveform;
pub use waveform::{AdaptivePoint, TransientAccuracy, Waveform};

/// The two output terminals are supplied separately to [`Circuit::new`].
/// Independent sources specify DC bias here and AC excitation in [`Circuit::ac`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Element<'a> {
    /// Resistance in ohms. Low-resistance leads can use a private current
    /// unknown. Zero retains the numerical short model.
    Resistor(f64),
    /// Two-terminal behavior defined by the caller.
    Custom(CustomDevice<'a>),
    Switch(Switch<'a>),
    /// A unit-area junction with optional series resistance.
    Diode(DiodeModel),
    /// BJT with optional series resistances. Supply collector and emitter as the two output
    /// terminals and the base node as the first argument here.
    Bipolar(&'a str, BipolarModel),
    /// Unit-area junction FET. Use drain and source as the two output
    /// terminals and supply the gate node here.
    Jfet(&'a str, JfetModel),
    /// Level 1 MOSFET. External terminals are drain and source.
    /// The variant takes gate, bulk and the instance model.
    Mos1(&'a str, &'a str, Mos1Model),
    /// Level 2 MOSFET with gate, bulk and instance parameters.
    /// External terminals are drain and source, as for [`Self::Mos1`].
    Mos2(&'a str, &'a str, Mos2Model),
    /// Level 3 MOSFET with gate, bulk and instance parameters.
    /// External terminals are drain and source, as for [`Self::Mos1`].
    Mos3(&'a str, &'a str, Mos3Model),
    Capacitor(f64),
    Inductor(f64),
    /// A lossless differential line. The first terminal pair forms port one.
    Line(TransmissionLine<'a>),
    /// Uniform line with distributed series and shunt parameters. The
    /// far port is [positive, negative]. Supports DC and AC analyses, plus
    /// transients for finite-speed waves, diffusive lines and exact lumped limits.
    DistributedLine([&'a str; 2], Rlgc),
    Voltage(f64),
    Current(f64),
    /// Voltage-controlled voltage source (positive control, negative control, gain).
    Vcvs(&'a str, &'a str, f64),
    /// Ideal transformer with a signed, nonzero secondary-to-primary turns ratio.
    /// The supplied positive and negative terminals are the secondary. The two
    /// named primary terminals carry minus the ratio times the secondary current.
    Transformer(&'a str, &'a str, f64),
    /// Voltage-controlled current source (positive control, negative control, siemens).
    Vccs(&'a str, &'a str, f64),
    /// Current-controlled voltage source (sensing branch, transresistance in ohms).
    Ccvs(&'a str, f64),
    /// Current-controlled current source (sensing branch, current gain).
    Cccs(&'a str, f64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    EmptyName,
    MissingGround,
    Duplicate(String),
    Unknown(String),
    InvalidValue(String),
    InvalidControl(String),
    NonPassiveCoupling(String),
    InvalidExcitation(String),
    NotResistor(String),
    UnsupportedNoise(String, &'static str),
    InvalidSweep,
    TooLarge(usize),
    /// Sparse coefficient storage or elimination fill reached its entry limit.
    SparseFill(usize),
    /// Internal equations of this instance cannot be reduced to its pins.
    NoEquivalent(String),
    Singular(String),
    /// A nonzero column failed an explicitly requested absolute pivot limit.
    Pivot(String),
    NonFinite,
    NoConvergence(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyName => f.write_str("Component and node names must be nonempty"),
            Self::MissingGround => f.write_str("Circuit needs a connection to node 0"),
            Self::Duplicate(s) => write!(f, "Duplicate component or excitation {s}"),
            Self::Unknown(s) => write!(f, "Unknown node or component {s}"),
            Self::InvalidValue(s) => write!(f, "Invalid value for {s}"),
            Self::NonPassiveCoupling(s) => {
                write!(f, "Winding group at {s} permits negative magnetic energy")
            }
            Self::InvalidControl(s) => write!(f, "{s} has no sensing branch"),
            Self::UnsupportedNoise(s, reason) => {
                write!(f, "Unsupported noise model for {s} ({reason})")
            }
            Self::NotResistor(s) => write!(f, "{s} is not a resistor"),
            Self::InvalidExcitation(s) => write!(f, "{s} is not an independent source"),
            Self::InvalidSweep => f.write_str("Invalid sweep limits or spacing"),
            Self::TooLarge(n) if *n > MAX_SPARSE_UNKNOWNS => write!(
                f,
                "{n} unknowns exceed the sparse solver limit of {MAX_SPARSE_UNKNOWNS}"
            ),
            Self::TooLarge(n) => write!(f, "{n} unknowns exceed the dense solver limit"),
            Self::SparseFill(n) => write!(
                f,
                "Sparse matrix exceeds the limit of {n} coefficients including fill-in"
            ),
            Self::Pivot(detail) => write!(f, "PIVTOL rejected {detail}"),
            Self::NoEquivalent(path) => {
                write!(f, "No equivalent pin equations for subcircuit {path}")
            }
            Self::Singular(s) => write!(f, "Singular circuit at {s}"),
            Self::NoConvergence(name) => {
                write!(f, "Nonlinear iteration did not converge at {name}")
            }
            Self::NonFinite => f.write_str("Non-finite simulation result"),
        }
    }
}

impl std::error::Error for Error {}

#[derive(Debug)]
struct Device<'a> {
    name: &'a str,
    p: usize,
    n: usize,
    element: Element<'a>,
}

// Retain the current when a lead's voltage drop can round away. A
// conductance sum with a ratio above 1e6 can lose six digits of precision.
// Include the 1 nΩ winding used for TIARA's initial inductor current even
// when its load is an active device. Grounded shunts have no subtraction
// in V/R, so keep their diagonal stamp unless 1/R risks overflow.
fn resistor_branches<'a>(
    devices: &[Device<'a>],
    nodes: usize,
    overrides: &BTreeMap<&str, f64>,
) -> Vec<&'a str> {
    let values = devices.iter().filter_map(|d| {
        let Element::Resistor(r) = d.element else {
            return None;
        };
        let ohms = overrides.get(d.name).copied().unwrap_or(r);
        (ohms > 0.).then_some((d, ohms))
    });
    let mut largest = vec![0_f64; nodes];
    // An ideal current source has infinite output resistance. Its entire
    // current can be lost when a lead drops less than one voltage ulp.
    for d in devices {
        if matches!(
            d.element,
            Element::Current(_) | Element::Vccs(..) | Element::Cccs(..)
        ) {
            largest[d.p] = f64::INFINITY;
            largest[d.n] = f64::INFINITY;
        }
    }
    for (d, ohms) in values.clone() {
        largest[d.p] = largest[d.p].max(ohms);
        largest[d.n] = largest[d.n].max(ohms);
    }
    values
        .filter_map(|(d, ohms)| {
            let floating = d.p != 0 && d.n != 0;
            let load = largest[d.p].max(largest[d.n]);
            let branch = ohms < 1e-300 || (floating && (ohms <= 1e-9 || ohms < load * 1e-6));
            branch.then_some(d.name)
        })
        .collect()
}

/// Bound topology. Each analysis owns its numerical state.
#[derive(Debug)]
pub struct Circuit<'a> {
    tolerances: Tolerances,
    pivoting: Pivoting,
    matrix_execution: Option<MatrixExecution>,
    local: Option<std::sync::Arc<matrix::Layout>>,
    groups: parallel::Groups<'a>,
    iteration_limit: u32,
    devices: Vec<Device<'a>>,
    line_inputs: BTreeMap<&'a str, [f64; 2]>,
    dispersion: Option<Binding<'a>>,
    mutual: Vec<coupling::Pair<'a>>,
    initial_switches: SwitchStates,
    nodes: BTreeMap<&'a str, usize>,
    branches: BTreeMap<&'a str, usize>,
    mos1_nodes: BTreeMap<&'a str, [usize; 4]>,
    jfet_nodes: BTreeMap<&'a str, [usize; 3]>,
    bipolar_nodes: BTreeMap<&'a str, [usize; 3]>,
    dynamics: BTreeMap<&'a str, bipolar::Binding>,
    labels: Vec<&'a str>,
    dc_issue: Option<&'a str>,
    dynamic_issue: Option<&'a str>,
}

impl<'a> Circuit<'a> {
    /// Bind (name, positive terminal, negative terminal, element) tuples.
    /// Control branches can be declared after the device that references them.
    ///
    /// # Errors
    /// Reports invalid parameters, names, references or missing ground.
    pub fn new(
        parts: impl IntoIterator<Item = (&'a str, &'a str, &'a str, Element<'a>)>,
    ) -> Result<Self, Error> {
        use Element::{Capacitor, Cccs, Ccvs, Current, Inductor, Resistor, Vccs, Vcvs, Voltage};
        let mut nodes = BTreeMap::new();
        let mut labels = vec!["0"];
        let mut devices = Vec::new();
        let mut names = std::collections::BTreeSet::new();
        let mut node = |name: &'a str| -> Result<usize, Error> {
            if name.trim().is_empty() {
                return Err(Error::EmptyName);
            }
            Ok(*nodes.entry(name).or_insert_with(|| {
                if name == "0" {
                    return 0;
                }
                labels.push(name);
                labels.len() - 1
            }))
        };
        for (name, positive, negative, mut element) in parts {
            if name.trim().is_empty() {
                return Err(Error::EmptyName);
            }
            if !names.insert(name) {
                return Err(Error::Duplicate(name.into()));
            }
            let valid = match element {
                Element::DistributedLine(far, model) => {
                    node(far[0])?;
                    node(far[1])?;
                    model.is_valid()
                }
                Element::Line(line) => {
                    node(line.far[0])?;
                    node(line.far[1])?;
                    line.valid()
                }
                Element::Switch(part) => {
                    if let SwitchControl::Voltage(p, n) = part.control {
                        node(p)?;
                        node(n)?;
                    }
                    part.model.valid()
                }
                Element::Custom(model) => {
                    model.validate(name)?;
                    true
                }
                Element::Diode(model) => model.valid(),
                Element::Mos1(gate, bulk, model) => {
                    node(gate)?;
                    node(bulk)?;
                    model.valid()
                }
                Element::Mos2(gate, bulk, ref mut model) => {
                    node(gate)?;
                    node(bulk)?;
                    model.common = model.effective_common();
                    model.valid()
                }
                Element::Mos3(gate, bulk, ref mut model) => {
                    node(gate)?;
                    node(bulk)?;
                    model.common = model.effective_common();
                    model.valid()
                }
                Element::Jfet(gate, model) => {
                    node(gate)?;
                    model.valid()
                }
                Element::Bipolar(base, model) => {
                    node(base)?;
                    model.valid()
                }
                Resistor(v) | Capacitor(v) | Inductor(v) => v.is_finite() && v >= 0.0,
                Voltage(v) | Current(v) | Ccvs(_, v) | Cccs(_, v) => v.is_finite(),
                Element::Transformer(_, _, 0.) => false,
                Vcvs(a, b, v) | Vccs(a, b, v) | Element::Transformer(a, b, v) => {
                    node(a)?;
                    node(b)?;
                    v.is_finite()
                }
            };
            if !valid {
                return Err(Error::InvalidValue(name.into()));
            }
            devices.push(Device {
                name,
                p: node(positive)?,
                n: node(negative)?,
                element,
            });
        }
        if !nodes.contains_key("0") {
            return Err(Error::MissingGround);
        }
        Self::bind(devices, nodes, labels)
    }

    fn bind(
        devices: Vec<Device<'a>>,
        nodes: BTreeMap<&'a str, usize>,
        mut labels: Vec<&'a str>,
    ) -> Result<Self, Error> {
        use Element::{Cccs, Ccvs, Inductor, Vcvs, Voltage};
        let mut mos1_nodes = BTreeMap::new();
        let mut jfet_nodes = BTreeMap::new();
        let mut bipolar_nodes = BTreeMap::new();
        let mut branches = BTreeMap::new();
        for device in &devices {
            if matches!(
                device.element,
                Voltage(_)
                    | Inductor(_)
                    | Vcvs(..)
                    | Element::Transformer(..)
                    | Ccvs(..)
                    | Element::Line(_)
                    | Element::DistributedLine(..)
            ) {
                branches.insert(device.name, labels.len());
                labels.push(device.name);
                if matches!(
                    device.element,
                    Element::Line(_) | Element::DistributedLine(..)
                ) {
                    labels.push(device.name);
                }
            } else if let Element::Mos1(gate, bulk, model)
            | Element::Mos2(gate, bulk, Mos2Model { common: model, .. })
            | Element::Mos3(gate, bulk, Mos3Model { common: model, .. }) = &device.element
            {
                let [rd, rs] = model.series();
                mos1_nodes.insert(
                    device.name,
                    private_nodes(
                        &mut labels,
                        device.name,
                        [device.p, nodes[gate], device.n, nodes[bulk]],
                        [rd, 0., rs, 0.],
                    ),
                );
            } else if let Element::Jfet(gate, model) = &device.element {
                jfet_nodes.insert(
                    device.name,
                    private_nodes(
                        &mut labels,
                        device.name,
                        [device.p, nodes[gate], device.n],
                        [model.rd, 0., model.rs],
                    ),
                );
            } else if let Element::Bipolar(base, model) = &device.element {
                let external = [device.p, nodes[base], device.n];
                let series = [
                    model.collector_resistance,
                    model.base_resistance,
                    model.emitter_resistance,
                ];
                bipolar_nodes.insert(
                    device.name,
                    private_nodes(&mut labels, device.name, external, series),
                );
            }
        }
        for device in &devices {
            if let Ccvs(control, _) | Cccs(control, _) = device.element
                && !branches.contains_key(control)
            {
                return Err(Error::InvalidControl(control.into()));
            }
        }
        let initial_switches = switch::bind(&devices)?;
        // Allocate these after checking controls. An internal resistor
        // current must not become a legal sensor just because R is small.
        for name in resistor_branches(&devices, nodes.len(), &BTreeMap::new()) {
            branches.insert(name, labels.len());
            labels.push(name);
        }
        let dynamics = BTreeMap::new();
        let dc_issue = topology::problem(&devices, &nodes, &labels[..nodes.len()], None);
        let dynamic_issue =
            topology::problem(&devices, &nodes, &labels[..nodes.len()], Some(&dynamics));
        Ok(Self {
            tolerances: Tolerances::default(),
            pivoting: Pivoting::default(),
            matrix_execution: matrix::use_sparse(labels.len()).then(|| MatrixExecution::new(false)),
            local: None,
            groups: parallel::Groups::default(),
            iteration_limit: 150,
            dispersion: Binding::new(&devices),
            devices,
            line_inputs: BTreeMap::new(),
            mutual: Vec::new(),
            initial_switches,
            nodes,
            branches,
            mos1_nodes,
            jfet_nodes,
            bipolar_nodes,
            dynamics,
            labels,
            dc_issue,
            dynamic_issue,
        })
    }
}

// Series drops require private matrix rows outside both the public node
// namespace and the current-sensing branch namespace.
fn private_nodes<'a, const N: usize>(
    labels: &mut Vec<&'a str>,
    name: &'a str,
    mut nodes: [usize; N],
    series: [f64; N],
) -> [usize; N] {
    for (node, r) in nodes.iter_mut().zip(series) {
        if r > 0. {
            *node = labels.len();
            labels.push(name);
        }
    }
    nodes
}

/// A single solution. Current is positive from the positive terminal to the negative.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Point<'a, T> {
    origin: Option<Origin>,
    switches: SwitchStates,
    voltages: BTreeMap<&'a str, T>,
    currents: BTreeMap<&'a str, T>,
    lines: BTreeMap<&'a str, [T; 2]>,
    diffusion_past: BTreeMap<&'a str, [T; 2]>,
    bipolar: BTreeMap<&'a str, [T; 4]>,
    mos1: BTreeMap<&'a str, [T; 4]>,
    jfet: BTreeMap<&'a str, [T; 3]>,
}

impl<T: Copy> Point<'_, T> {
    /// Currents entering the positive terminals of both ports, in card order.
    /// `current` on a transmission line returns the first of these.
    ///
    /// # Errors
    /// Returns an error if `name` does not identify a line.
    pub fn line_currents(&self, name: &str) -> Result<[T; 2], Error> {
        self.lines
            .get(name)
            .copied()
            .ok_or_else(|| Error::Unknown(name.into()))
    }
    /// Switch states at this DC or transient point, or at the bias used for AC.
    #[must_use]
    pub const fn switches(&self) -> &SwitchStates {
        &self.switches
    }

    /// Currents entering drain, gate, source and bulk in that order.
    /// `current` returns just the drain value.
    ///
    /// # Errors
    /// Returns an error for an unknown name or a non-MOSFET device.
    pub fn mos_currents(&self, name: &str) -> Result<[T; 4], Error> {
        self.mos1
            .get(name)
            .copied()
            .ok_or_else(|| Error::Unknown(name.into()))
    }

    /// Compatibility spelling of [`Self::mos_currents`].
    ///
    /// # Errors
    /// Returns an error for an unknown name or a non-MOSFET device.
    pub fn mos1_currents(&self, name: &str) -> Result<[T; 4], Error> {
        self.mos_currents(name)
    }

    /// # Errors
    /// Returns an error when the node is absent.
    pub fn voltage(&self, name: &str) -> Result<T, Error> {
        self.voltages
            .get(name)
            .copied()
            .ok_or_else(|| Error::Unknown(name.into()))
    }

    /// # Errors
    /// Returns an error when the component is absent.
    /// Returns the collector current for a BJT and the drain current for a JFET.
    pub fn current(&self, name: &str) -> Result<T, Error> {
        self.currents
            .get(name)
            .copied()
            .ok_or_else(|| Error::Unknown(name.into()))
    }

    /// Currents entering the drain, gate and source of a JFET, in that order.
    ///
    /// # Errors
    /// Returns an error for an unknown name or a device other than a JFET.
    pub fn jfet_currents(&self, name: &str) -> Result<[T; 3], Error> {
        self.jfet
            .get(name)
            .copied()
            .ok_or_else(|| Error::Unknown(name.into()))
    }

    /// Currents entering a bipolar transistor in collector, base, emitter order.
    ///
    /// # Errors
    /// Returns an error for an unknown name or a non-bipolar device.
    pub fn bipolar_currents(&self, name: &str) -> Result<[T; 3], Error> {
        let [c, b, e, _] = self.bipolar_terminal_currents(name)?;
        Ok([c, b, e])
    }

    /// Currents entering collector, base, emitter and substrate, respectively.
    /// The last current is zero for a three-terminal device.
    ///
    /// # Errors
    /// Returns an error for an unknown name or a non-bipolar device.
    pub fn bipolar_terminal_currents(&self, name: &str) -> Result<[T; 4], Error> {
        self.bipolar
            .get(name)
            .copied()
            .ok_or_else(|| Error::Unknown(name.into()))
    }
}
