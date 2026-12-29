//! Read-only circuit and analysis snapshots for script adapters.
//!
//! The caller supplies one sheet and its matching run and owns the sample
//! table. The interface exposes no files, devices, editor or code execution.
//!
//! Identifiers are scoped to a sheet and run. Reordering nets or unrelated
//! columns does not change them. Capture a new snapshot after editing the sheet.
//! Page offsets are zero-based. An empty page means end of input.
//!
//! ```
//! use tiara_core::script_host::{Host, ReadError, Snapshot};
//! use tiara_core::{schematic_document::Document, simulator::Table};
//!
//! fn read_first_curve(host: &dyn Host) -> Result<(), ReadError> {
//!     if let Some(curve) = host.curves(0).first() {
//!         for point in host.samples(&curve.id, 0)?.into_iter().flatten() {
//!             println!("{} = {} at {}", curve.id.name, point.y, point.x);
//!         }
//!     }
//!     Ok(())
//! }
//! # fn main() -> Result<(), ReadError> {
//! let run = Table { columns: vec!["time".into(), "V(out)".into()], rows: vec![vec![0., 2.5]] };
//! let snapshot = Snapshot::capture(&Document::default(), Some(&run))?;
//! read_first_curve(&snapshot)
//! # }
//! ```

use crate::netlist::nets;
use crate::schematic_document::Document;
use crate::simulator::Table;
use std::collections::{BTreeMap, BTreeSet};

/// Maximum number of entries returned by a single read.
pub const PAGE_SIZE: usize = 256;
/// Maximum UTF-8 bytes per label. Reject oversize identifiers without truncation.
pub const LABEL_BYTES: usize = 256;

/// The lowest part ID and pin name on the net, or the lowest grid point
/// on an unpinned wire or bus. Changing that anchor changes the ID.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NodeId {
    Pin { part: u32, pin: String },
    Grid { x: i32, y: i32, bus: bool },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Node {
    pub id: NodeId,
    pub name: String,
    pub bus: bool,
    pub terminals: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Terminal {
    pub part: u32,
    pub reference: String,
    /// A part with no declared pins connects at its origin.
    pub pin: Option<String>,
}

/// Repeated column names are numbered from zero in their original order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CurveId {
    pub axis: String,
    pub name: String,
    pub occurrence: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Curve {
    pub id: CurveId,
    pub rows: usize,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReadError {
    LabelTooLong,
    AmbiguousNode,
    MissingNode,
    MissingCurve,
}

/// Adapters can use a borrowed trait object. Each method returns at most
/// [`PAGE_SIZE`] entries. An out-of-range offset returns an empty page.
pub trait Host {
    fn nodes(&self, offset: usize) -> &[Node];
    /// # Errors
    /// Returns [`ReadError::MissingNode`] for an unknown identifier.
    fn terminals(&self, node: &NodeId, offset: usize) -> Result<&[Terminal], ReadError>;
    fn curves(&self, offset: usize) -> &[Curve];
    /// A missing or non-finite coordinate produces a gap at the original row.
    /// # Errors
    /// Returns [`ReadError::MissingCurve`] for an unknown identifier.
    fn samples(&self, curve: &CurveId, offset: usize) -> Result<Vec<Option<Sample>>, ReadError>;
}

pub struct Snapshot<'a> {
    nodes: Vec<Node>,
    terminals: BTreeMap<NodeId, Vec<Terminal>>,
    curves: Vec<Curve>,
    rows: &'a [Vec<f64>],
}

fn label(value: &str) -> Result<String, ReadError> {
    if value.len() > LABEL_BYTES {
        return Err(ReadError::LabelTooLong);
    }
    Ok(value.to_owned())
}

impl<'a> Snapshot<'a> {
    /// Resolve connections once using the same model as the simulator.
    /// Pass `None` to inspect a sheet before running an analysis.
    /// # Errors
    /// Refuses unbounded labels and nets without a unique anchor.
    pub fn capture(sheet: &Document, run: Option<&'a Table>) -> Result<Self, ReadError> {
        let references: BTreeMap<_, _> = sheet
            .parts()
            .iter()
            .map(|p| (p.id, p.label.as_str()))
            .collect();
        let mut nodes = Vec::new();
        let mut terminals = BTreeMap::new();
        for net in nets(sheet) {
            let id = if let Some((part, pin)) = net.pins.iter().min() {
                NodeId::Pin {
                    part: part.number(),
                    pin: label(pin)?,
                }
            } else {
                let at = net.places.iter().min().ok_or(ReadError::AmbiguousNode)?;
                NodeId::Grid {
                    x: at.x,
                    y: at.y,
                    bus: net.is_a_bus,
                }
            };
            let pinned: BTreeSet<_> = net.pins.iter().map(|p| p.0).collect();
            let pins = net
                .pins
                .iter()
                .map(|(part, pin)| (*part, Some(pin.as_str())));
            let origins = net
                .parts
                .iter()
                .filter(|part| !pinned.contains(part))
                .map(|&part| (part, None));
            let connections = pins
                .chain(origins)
                .map(|(part, pin)| {
                    let reference = references.get(&part).ok_or(ReadError::MissingNode)?;
                    Ok(Terminal {
                        part: part.number(),
                        reference: label(reference)?,
                        pin: pin.map(label).transpose()?,
                    })
                })
                .collect::<Result<Vec<_>, ReadError>>()?;
            nodes.push(Node {
                id: id.clone(),
                name: net.name(),
                bus: net.is_a_bus,
                terminals: connections.len(),
            });
            if terminals.insert(id, connections).is_some() {
                return Err(ReadError::AmbiguousNode);
            }
        }
        let mut curves = Vec::new();
        let mut counts = BTreeMap::new();
        let rows = run.map_or(&[][..], |t| t.rows.as_slice());
        if let Some((axis, columns)) = run.and_then(|table| table.columns.split_first()) {
            let axis = label(axis)?;
            for name in columns {
                let occurrence = counts.entry(name).or_insert(0);
                curves.push(Curve {
                    id: CurveId {
                        axis: axis.clone(),
                        name: label(name)?,
                        occurrence: *occurrence,
                    },
                    rows: rows.len(),
                });
                *occurrence += 1;
            }
        }
        Ok(Self {
            nodes,
            terminals,
            curves,
            rows,
        })
    }
}

fn page<T>(items: &[T], offset: usize) -> &[T] {
    let tail = items.get(offset..).unwrap_or_default();
    &tail[..tail.len().min(PAGE_SIZE)]
}

impl Host for Snapshot<'_> {
    fn nodes(&self, offset: usize) -> &[Node] {
        page(&self.nodes, offset)
    }

    fn terminals(&self, node: &NodeId, offset: usize) -> Result<&[Terminal], ReadError> {
        let entries = self.terminals.get(node).ok_or(ReadError::MissingNode)?;
        Ok(page(entries, offset))
    }

    fn curves(&self, offset: usize) -> &[Curve] {
        page(&self.curves, offset)
    }

    fn samples(&self, curve: &CurveId, offset: usize) -> Result<Vec<Option<Sample>>, ReadError> {
        let column = self
            .curves
            .iter()
            .position(|c| c.id == *curve)
            .ok_or(ReadError::MissingCurve)?
            + 1;
        Ok(page(self.rows, offset)
            .iter()
            .map(|row| {
                let x = *row.first()?;
                let y = *row.get(column)?;
                (x.is_finite() && y.is_finite()).then_some(Sample { x, y })
            })
            .collect())
    }
}

#[cfg(test)]
mod tests;
