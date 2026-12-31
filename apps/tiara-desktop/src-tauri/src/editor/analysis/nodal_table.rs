//! The table is a projection of a single accepted nodal solution. Selection
//! and export use that snapshot, including the actual stepped case and basis.
use super::{
    AcBaseFunction, Editor, Id, Netlist, NodalCurrents, PreparedAnalysis, Table, spice_netlist,
};
use crate::editor::nodal_probe::signed_phase;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;
use tiara_circuit::{schematic_document::Point, spice_netlist::ResultBranch};
use tiara_simulation::instrument::{NodalPoint, result_currents, result_currents_external};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, Eq, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Category {
    Node,
    Voltage,
    Current,
    Output,
}

impl Category {
    const fn title(self) -> &'static str {
        match self {
            Self::Node => "Nodal voltages",
            Self::Voltage => "Other voltages",
            Self::Current => "Currents",
            Self::Output => "Outputs",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
struct Row {
    category: Category,
    name: String,
    positive: String,
    negative: String,
    unit: &'static str,
    value: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    phase: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    part: Option<Id>,
    wires: Vec<Id>,
    pins: Vec<Point>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    #[serde(skip_serializing_if = "Option::is_none")]
    frequency: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    basis: Option<AcBaseFunction>,
    rows: Vec<Row>,
}

impl Report {
    fn reading(&self, (re, im): (f64, f64)) -> Result<(f64, Option<f64>), String> {
        if self.frequency.is_none() {
            return Ok((re, None));
        }
        let rms = re.hypot(im);
        if !rms.is_finite() {
            return Err("AC reading exceeds the display range.".into());
        }
        Ok((
            rms,
            (rms != 0.0).then(|| signed_phase(im.atan2(re).to_degrees())),
        ))
    }

    fn component(
        &mut self,
        item: &ResultBranch,
        name: &str,
        quantity: Category,
        sample: (f64, f64),
    ) -> Result<(), String> {
        let (value, phase) = self.reading(sample)?;
        self.rows.push(Row {
            category: if item.output {
                Category::Output
            } else {
                quantity
            },
            name: name.into(),
            positive: item.terminals.node.clone(),
            negative: item.terminals.reference.clone(),
            unit: if quantity == Category::Current {
                "A"
            } else {
                "V"
            },
            value,
            phase,
            part: Some(item.id),
            wires: vec![],
            pins: vec![],
        });
        Ok(())
    }

    fn text(&self, categories: &[Category]) -> Result<String, String> {
        let mut lines = self
            .rows
            .iter()
            .filter(|row| categories.contains(&row.category))
            .peekable();
        if lines.peek().is_none() {
            return Err("Select at least one category with results.".into());
        }
        let mut out = String::new();
        if let (Some(hz), Some(basis)) = (self.frequency, self.basis) {
            let _ = writeln!(out, "Table of AC results\t{hz} Hz\t{} basis", basis.name());
            out.push_str("Category\tName\tPositive\tNegative\tRMS\tUnit\tPhase (deg)\n");
        } else {
            out.push_str("Table of DC results\nCategory\tName\tPositive\tNegative\tValue\tUnit\n");
        }
        for row in lines {
            let name = row.name.replace(['\n', '\r', '\t'], " ");
            let _ = write!(
                out,
                "{}\t{name}\t{}\t{}\t{}\t{}",
                row.category.title(),
                row.positive,
                row.negative,
                row.value,
                row.unit
            );
            if self.frequency.is_some() {
                out.push('\t');
                if let Some(angle) = row.phase {
                    let _ = write!(out, "{angle}");
                }
            }
            out.push('\n');
        }
        Ok(out)
    }
}

impl Editor {
    /// Export only the rows visible on the selected page, without solving again.
    ///
    /// # Errors
    /// Rejects stale page identities, unrelated analyses and empty selections.
    pub fn nodal_table_text(&self, id: &str, categories: &[Category]) -> Result<String, String> {
        self.result_pages
            .current()
            .filter(|page| page.id == id)
            .and_then(|page| page.nodal.table.as_ref())
            .ok_or("Select the original AC or DC results table again.")?
            .text(categories)
    }
}

impl PreparedAnalysis {
    pub(super) fn complete_currents(
        &self,
        deck: &Netlist,
        table: &Table,
        currents: &mut NodalCurrents,
        frequency: Option<f64>,
        external: bool,
    ) -> Result<(), String> {
        let point = NodalPoint::new(self.source.circuit(), &table.columns, &table.rows, currents)?;
        let extra = if external {
            result_currents_external(deck, &point, frequency)
        } else {
            result_currents(deck, &point, frequency)
        };
        currents.extend(extra);
        Ok(())
    }

    pub(super) fn nodal_report(
        &self,
        deck: &Netlist,
        table: &Table,
        currents: &NodalCurrents,
        frequency: Option<f64>,
    ) -> Result<Report, String> {
        let doc = self.source.document();
        let point = NodalPoint::new(self.source.circuit(), &table.columns, &table.rows, currents)?;
        let (nodes, branches) = spice_netlist::result_targets(doc)?;
        let mut report = Report {
            frequency,
            basis: frequency.map(|_| self.ac_base_function),
            rows: Vec::new(),
        };
        for node in nodes {
            let Ok(voltage) = point.voltage(&node.number, "0") else {
                continue;
            };
            let (value, phase) = report.reading(voltage)?;
            let name = if node.names.is_empty() {
                node.number.clone()
            } else {
                node.names.into_iter().collect::<Vec<_>>().join(" / ")
            };
            report.rows.push(Row {
                category: Category::Node,
                name,
                positive: node.number,
                negative: "0".into(),
                unit: "V",
                value,
                phase,
                part: None,
                wires: node.wires,
                pins: node.places.into_iter().collect(),
            });
        }
        let mut captions: BTreeMap<_, _> = branches
            .iter()
            .map(|b| (b.id, b.terminals.name.clone()))
            .collect();
        spice_netlist::unique_references(&mut captions, &BTreeSet::new());
        let cards: BTreeSet<_> = deck
            .lines
            .iter()
            .filter_map(|line| line.split_whitespace().next())
            .collect();
        for item in branches {
            let name = &captions[&item.id];
            let v = &item.terminals;
            if (!item.output || item.branch.is_none())
                && let Ok(voltage) = point.voltage(&v.node, &v.reference)
            {
                report.component(&item, name, Category::Voltage, voltage)?;
            }
            if let Some(branch) = &item.branch
                && let Ok((mut re, mut im)) = point.current(branch)
            {
                // In native C/L models leakage bypasses the storage element.
                // A finite current source has a similar parallel resistance.
                if let Some(shunt) = item
                    .parallel_branch
                    .as_deref()
                    .filter(|s| cards.contains(s))
                {
                    let Ok((a, b)) = point.current(shunt) else {
                        continue;
                    };
                    re += a;
                    im += b;
                }
                report.component(&item, name, Category::Current, (re, im))?;
            }
        }
        if report.rows.is_empty() {
            return Err("No schematic voltages or currents are available.".into());
        }
        report.rows.sort_by_key(|r| r.category as u8);
        Ok(report)
    }
}

#[cfg(test)]
mod tests;
