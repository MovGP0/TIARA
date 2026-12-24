//! Adapt the compiled terminals of one flat draft to the shared ERC engine.
//! No schematic state or solver results participate in source navigation.
use super::{EditorCompileKind, EditorCompileRequest};
use crate::analysis_options::{ErcOptions, ErcRule};
use crate::editable_netlist::{self, Diagnostic, Name};
use crate::electrical_rules::{
    ElectricalRulesSettings, ErcNode, ErcPin, ErcSchematic, FindingSeverity, ObjectId, PageId,
    PinElectricalType, ResultTarget, check_with_findings,
};
use std::collections::BTreeMap;
use std::ops::Range;

#[derive(Debug)]
pub struct EditorErcReport {
    pub summary: String,
    pub findings: Vec<EditorFinding>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct EditorFinding {
    pub severity: String,
    pub message: String,
    pub targets: Vec<Range<usize>>,
}

#[derive(Default)]
struct Connectivity {
    nodes: BTreeMap<String, ErcNode>,
    spans: BTreeMap<u64, Range<usize>>,
    grounded: bool,
}

impl Connectivity {
    fn terminal(&mut self, reference: &str, position: usize, token: &Name) {
        // Node 0 is an implicit connection to the reference, even if it
        // occurs only once. There is no physical ground symbol to check.
        if token.text == "0" {
            self.grounded = true;
            return;
        }
        let node = self
            .nodes
            .entry(token.text.to_ascii_uppercase())
            .or_insert_with(|| ErcNode {
                name: token.text.clone(),
                pins: Vec::new(),
                floating: false,
                grounded: false,
            });
        let index = self.spans.len() as u64;
        self.spans.insert(index, token.bytes.clone());
        node.pins.push(ErcPin {
            name: format!("{reference}.{position}"),
            // Flat SPICE has no library pad types. Use the same fallback
            // as schematic ERC for untyped terminals.
            electrical_type: PinElectricalType::Passive,
            target: ResultTarget {
                page: PageId(0),
                object: ObjectId(index),
                text_identifier: None,
            },
        });
        node.floating = node.pins.len() == 1;
    }

    fn check(self, mut rules: ErcOptions) -> Result<EditorErcReport, Diagnostic> {
        // Avoid a quadratic walk on common rails with no applicable rule.
        let passive = PinElectricalType::Passive as usize;
        rules.apply_rules &= rules.matrix.rule(passive, passive) != Some(ErcRule::Blank);
        let mut budget = 4096;
        for node in self.nodes.values() {
            let n = node.pins.len();
            let cost = if n == 1 {
                2
            } else if rules.apply_rules {
                n.saturating_mul(n - 1) / 2
            } else {
                0
            };
            if cost > budget {
                return Err(Diagnostic {
                    bytes: self.spans[&node.pins[0].target.object.0].clone(),
                    message: "Too many ERC candidates (limit 4096). Check a smaller deck.".into(),
                });
            }
            budget -= cost;
        }
        let missing_ground = (!self.grounded).then(|| {
            (
                FindingSeverity::Error,
                "Missing reference node 0.".to_owned(),
                self.nodes
                    .values()
                    .flat_map(|node| &node.pins)
                    .min_by_key(|pin| pin.target.object.0)
                    .map(|pin| pin.target.clone())
                    .into_iter()
                    .collect(),
            )
        });
        let mut schematic = ErcSchematic {
            detailed_checks_available: true,
            connectivity_source: self.nodes.into_values().collect(),
            ..ErcSchematic::default()
        };
        let report = check_with_findings(
            &mut schematic,
            &ElectricalRulesSettings {
                rules,
                ..ElectricalRulesSettings::default()
            },
            missing_ground,
        );
        let mut findings = Vec::new();
        let mut summary = String::new();
        for row in report.rows {
            match row.metadata.as_deref() {
                Some(severity @ ("warning" | "error")) => findings.push(EditorFinding {
                    severity: severity.to_owned(),
                    message: row.message,
                    targets: row
                        .targets
                        .iter()
                        .map(|t| self.spans[&t.object.0].clone())
                        .collect(),
                }),
                Some("summary") => summary = row.message,
                _ => {}
            }
        }
        Ok(EditorErcReport { summary, findings })
    }
}

impl EditorCompileRequest {
    /// Check the immutable snapshot. The host must verify ownership again
    /// with `is_current` before publishing its byte ranges.
    ///
    /// # Errors
    /// Refuse other command modes, invalid decks and oversized reports.
    pub fn check_rules(&self, rules: ErcOptions) -> Result<EditorErcReport, Diagnostic> {
        if self.kind != EditorCompileKind::ElectricalRulesCheck
            || self.compile_mode != 0
            || !self.bind_message_locations
        {
            return Err(Diagnostic {
                bytes: 0..0,
                message: "Expected a source-bound ERC request.".into(),
            });
        }
        let program = editable_netlist::compile(&self.source)?;
        let mut graph = Connectivity::default();
        for element in program.elements {
            for (index, node) in element.nodes.iter().enumerate() {
                graph.terminal(&element.reference.text, index + 1, node);
            }
        }
        graph.check(rules)
    }
}

#[cfg(test)]
#[path = "erc_tests.rs"]
mod tests;
