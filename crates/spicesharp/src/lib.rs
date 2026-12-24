//! Programmatic circuit simulation ported from `SpiceSharp` 3.2.3.
//! Names are case-sensitive. Node "0" is ground. All quantities use SI units.
//!
//! ```
//! use spicesharp::{Circuit, Element::*, Sweep};
//! let divider = Circuit::new([
//!     ("V1", "in", "0", Voltage(0.0)),
//!     ("R1", "in", "out", Resistor(1e3)),
//!     ("R2", "out", "0", Resistor(2e3)),
//! ])?;
//! for sample in divider.dc("V1", Sweep::linear(0.0, 5.0, 0.001)?)? {
//!     let (input, point) = sample?;
//!     assert!((point.voltage("out")? - input * 2.0 / 3.0).abs() < 1e-12);
//! }
//! # Ok::<(), spicesharp::Error>(())
//! ```
#![forbid(unsafe_code)]

pub use num_complex::Complex64;
use std::collections::BTreeMap;
use std::fmt;
pub use sweep::Sweep;

mod analysis;
mod bipolar;
mod diode;
pub use analysis::MIN_RESISTANCE;
pub use analysis::transient::{Integration, Transient};
pub use bipolar::{BipolarDynamics, BipolarModel, BipolarSubstrate, Polarity};
pub use diode::{DiodeModel, Junction};
/// Maximum simultaneous equations, excluding the reference node.
pub const MAX_DENSE_UNKNOWNS: usize = 2048;

mod matrix;
mod sweep;
mod topology;
mod waveform;
pub use waveform::Waveform;

/// The two output terminals are supplied separately to [`Circuit::new`].
/// Independent sources specify DC bias here and AC excitation in [`Circuit::ac`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Element<'a> {
    Resistor(f64),
    /// A unit-area junction with optional series resistance.
    Diode(DiodeModel),
    /// BJT with optional series resistances. Supply collector and emitter as the two output
    /// terminals and the base node as the first argument here.
    Bipolar(&'a str, BipolarModel),
    Capacitor(f64),
    Inductor(f64),
    Voltage(f64),
    Current(f64),
    /// Voltage-controlled voltage source (positive control, negative control, gain).
    Vcvs(&'a str, &'a str, f64),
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
    InvalidExcitation(String),
    InvalidSweep,
    TooLarge(usize),
    Singular(String),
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
            Self::InvalidControl(s) => write!(f, "{s} has no sensing branch"),
            Self::InvalidExcitation(s) => write!(f, "{s} is not an independent source"),
            Self::InvalidSweep => f.write_str("Invalid sweep limits or spacing"),
            Self::TooLarge(n) => write!(f, "{n} unknowns exceed the dense solver limit"),
            Self::Singular(s) => write!(f, "Singular circuit at {s}"),
            Self::NoConvergence(name) => write!(f, "Diode iteration did not converge at {name}"),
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

/// Bound topology. Each analysis owns its numerical state.
#[derive(Debug)]
pub struct Circuit<'a> {
    devices: Vec<Device<'a>>,
    nodes: BTreeMap<&'a str, usize>,
    branches: BTreeMap<&'a str, usize>,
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
        for (name, positive, negative, element) in parts {
            if name.trim().is_empty() {
                return Err(Error::EmptyName);
            }
            if !names.insert(name) {
                return Err(Error::Duplicate(name.into()));
            }
            let valid = match element {
                Element::Diode(model) => model.valid(),
                Element::Bipolar(base, model) => {
                    node(base)?;
                    model.valid()
                }
                Resistor(v) | Capacitor(v) | Inductor(v) => v.is_finite() && v >= 0.0,
                Voltage(v) | Current(v) | Ccvs(_, v) | Cccs(_, v) => v.is_finite(),
                Vcvs(a, b, v) | Vccs(a, b, v) => {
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
        let mut bipolar_nodes = BTreeMap::new();
        let mut branches = BTreeMap::new();
        for device in &devices {
            if matches!(
                device.element,
                Voltage(_) | Inductor(_) | Vcvs(..) | Ccvs(..)
            ) {
                branches.insert(device.name, labels.len());
                labels.push(device.name);
            } else if let Element::Bipolar(base, model) = &device.element {
                // Private junctions consume matrix rows but never enter the
                // user-visible node or sensing-branch namespaces.
                let mut internal = [device.p, nodes[base], device.n];
                let series = [
                    model.collector_resistance,
                    model.base_resistance,
                    model.emitter_resistance,
                ];
                for (i, resistance) in internal.iter_mut().zip(series) {
                    if resistance > 0. {
                        *i = labels.len();
                        labels.push(device.name);
                    }
                }
                bipolar_nodes.insert(device.name, internal);
            }
        }
        for device in &devices {
            if let Ccvs(control, _) | Cccs(control, _) = device.element
                && !branches.contains_key(control)
            {
                return Err(Error::InvalidControl(control.into()));
            }
        }
        let dynamics = BTreeMap::new();
        let dc_issue = topology::problem(&devices, &nodes, &labels[..nodes.len()], None);
        let dynamic_issue =
            topology::problem(&devices, &nodes, &labels[..nodes.len()], Some(&dynamics));
        Ok(Self {
            devices,
            nodes,
            branches,
            bipolar_nodes,
            dynamics,
            labels,
            dc_issue,
            dynamic_issue,
        })
    }
}

/// A single solution. Current is positive from the positive terminal to the negative.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Point<'a, T> {
    voltages: BTreeMap<&'a str, T>,
    currents: BTreeMap<&'a str, T>,
    bipolar: BTreeMap<&'a str, [T; 4]>,
}

impl<T: Copy> Point<'_, T> {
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
    /// For bipolar transistors this returns the collector current.
    pub fn current(&self, name: &str) -> Result<T, Error> {
        self.currents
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
