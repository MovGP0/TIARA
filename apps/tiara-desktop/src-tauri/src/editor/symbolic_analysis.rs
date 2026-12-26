use serde::Serialize;
use tiara_circuit::schematic_document::{Document, ScopeStep};
use tiara_circuit::spice_netlist::{self, Netlist};
use tiara_simulation::algebra;
use tiara_simulation::symbolic::{self, Polynomial, Ratio};

use super::Editor;

#[path = "symbolic_response.rs"]
mod response;
use response::ResponseKind;

#[derive(Debug, Default)]
pub(super) struct SymbolicState {
    last: Option<CompletedSymbolic>,
    pub(super) repeat: Option<&'static str>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SymbolicReport {
    pub node: String,
    pub excitation: String,
    pub suppressed_sources: Vec<String>,
    #[serde(flatten)]
    pub equation: SymbolicEquation,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub poles: Option<Vec<SymbolicRoot>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub zeros: Option<Vec<SymbolicRoot>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub root_match_tolerance: Option<f64>,
    pub expression: String,
    pub text: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "equationType", rename_all = "camelCase")]
pub enum SymbolicEquation {
    /// Coefficients in ascending powers of s; component values are substituted.
    Polynomial {
        numerator: Vec<f64>,
        denominator: Vec<f64>,
    },
    /// Sums of terms that retain the emitted component names and s.
    Multivariate {
        numerator: Vec<SymbolicTerm>,
        denominator: Vec<SymbolicTerm>,
        symbols: Vec<String>,
    },
    TimeResponse {
        terms: Vec<response::TimeTerm>,
    },
}

#[derive(Debug, Clone, Serialize)]
pub struct SymbolicTerm {
    pub factor: f64,
    pub powers: std::collections::BTreeMap<String, u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct SymbolicRoot {
    pub real: f64,
    pub imaginary: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SymbolicMode {
    Response(ResponseKind),
    Transfer,
    PolesAndZeros,
    AlgebraicTransfer,
}

#[derive(Debug)]
struct EquationSource {
    generation: u64,
    project: Document,
    scope: Document,
    path: Vec<ScopeStep>,
    target: Option<u32>,
}

impl EquationSource {
    fn is_current(&self, editor: &Editor) -> bool {
        editor.document_generation == self.generation
            && editor.sheet.scope_path() == self.path
            && editor.optimization_target().map(|target| target.id) == self.target
            && editor.sheet.document().same_contents(&self.scope)
            && editor.sheet.project_document().same_contents(&self.project)
    }
}

#[derive(Debug)]
pub struct PreparedSymbolic {
    mode: SymbolicMode,
    source: EquationSource,
    netlist: Netlist,
    node: String,
    excitation: String,
    suppressed_sources: Vec<String>,
}

#[derive(Debug)]
pub struct CompletedSymbolic {
    source: EquationSource,
    report: SymbolicReport,
    repeat: Option<&'static str>,
}

impl Editor {
    /// Captures the circuit, scope and output choice for a symbolic worker.
    /// # Errors
    /// Refuses unsupported circuits, missing nodes and unsupported excitation.
    pub fn prepare_symbolic_transfer(&self) -> Result<PreparedSymbolic, String> {
        self.prepare_symbolic_mode(SymbolicMode::Transfer)
    }

    fn prepare_symbolic_mode(&self, mode: SymbolicMode) -> Result<PreparedSymbolic, String> {
        if self.native_file {
            return Err("Native circuit solving remains disabled in this draft".into());
        }
        let netlist = spice_netlist::of(self.sheet.document(), "TIARA circuit");
        if !netlist.wanting.is_empty() {
            return Err(netlist.wanting.join("\n"));
        }
        let nodes: std::collections::BTreeSet<_> = netlist
            .lines
            .iter()
            .flat_map(|line| line.split_whitespace().skip(1).take(2))
            .collect();
        let target = self.optimization_target();
        let node = target
            .as_ref()
            .and_then(|target| target.node.clone())
            .filter(|node| nodes.contains(node.as_str()))
            .or_else(|| {
                nodes
                    .iter()
                    .filter(|node| **node != spice_netlist::GROUND)
                    .filter_map(|node| node.parse::<u32>().ok())
                    .max()
                    .map(|node| node.to_string())
            })
            .ok_or("The circuit has no signal node to work out.")?;
        let sources = netlist
            .lines
            .iter()
            .filter_map(|line| line.split_whitespace().next())
            .filter(|name| {
                matches!(
                    name.as_bytes().first().map(u8::to_ascii_uppercase),
                    Some(b'V' | b'I')
                )
            })
            .map(str::to_owned)
            .collect::<Vec<_>>();
        let (excitation, suppressed_sources) = if matches!(mode, SymbolicMode::Response(_)) {
            if sources.is_empty() {
                return Err(
                    "Symbolic response needs an independent voltage or current source.".into(),
                );
            }
            (sources.join(", "), Vec::new())
        } else {
            let excitation=sources.iter().find(|name|name.starts_with(['V','v']))
                .ok_or("Symbolic transfer needs a voltage source; current-source excitation is not supported.")?.clone();
            let suppressed = sources
                .into_iter()
                .filter(|name| *name != excitation)
                .collect();
            (excitation, suppressed)
        };
        Ok(PreparedSymbolic {
            mode,
            source: EquationSource {
                generation: self.document_generation,
                project: self.sheet.project_document(),
                scope: self.sheet.document().clone(),
                path: self.sheet.scope_path(),
                target: target.map(|target| target.id),
            },
            netlist,
            node,
            excitation,
            suppressed_sources,
        })
    }

    /// Captures the same transfer circuit for pole/zero calculation.
    /// # Errors
    /// Uses the transfer engine's circuit and excitation checks.
    pub fn prepare_poles_and_zeros(&self) -> Result<PreparedSymbolic, String> {
        let mut prepared = self.prepare_symbolic_transfer()?;
        prepared.mode = SymbolicMode::PolesAndZeros;
        Ok(prepared)
    }

    /// Captures a fully symbolic transfer with component names retained.
    /// # Errors
    /// Uses the same circuit, node and excitation checks as semi-symbolic transfer.
    pub fn prepare_algebraic_transfer(&self) -> Result<PreparedSymbolic, String> {
        let mut prepared = self.prepare_symbolic_transfer()?;
        prepared.mode = SymbolicMode::AlgebraicTransfer;
        Ok(prepared)
    }

    /// Publishes only a result owned by the unchanged current circuit and target.
    /// # Errors
    /// A stale completion retains the previous successful symbolic result.
    pub fn finish_symbolic_transfer(
        &mut self,
        result: CompletedSymbolic,
    ) -> Result<SymbolicReport, String> {
        if !result.source.is_current(self) {
            return Err(
                "The circuit, scope or optimization target changed. Run the symbolic analysis again."
                    .into(),
            );
        }
        let report = result.report.clone();
        if result.repeat.is_some() {
            self.series.repeat = None;
            self.spectrum.repeat = false;
            self.digital_repeat = false;
            self.last_request = None;
        }
        self.symbolic.repeat = result.repeat;
        self.symbolic.last = Some(result);
        Ok(report)
    }

    #[must_use]
    pub fn symbolic_result(&self) -> Option<&SymbolicReport> {
        self.symbolic.last.as_ref().map(|last| &last.report)
    }

    pub(super) fn symbolic_repeat(&self) -> Option<&'static str> {
        let last = self.symbolic.last.as_ref()?;
        self.symbolic.repeat.filter(|_| {
            last.source.generation == self.document_generation
                && last.source.path == self.sheet.scope_path()
        })
    }

    #[must_use]
    pub fn symbolic_result_is_current(&self) -> bool {
        self.symbolic
            .last
            .as_ref()
            .is_some_and(|last| last.source.is_current(self))
    }

    /// Copies an equation only when its circuit, scope and target are current.
    #[must_use]
    pub fn current_symbolic_expression(&self) -> Option<String> {
        self.symbolic_result()
            .filter(|_| self.symbolic_result_is_current())
            .map(|report| report.expression.clone())
    }
}

impl PreparedSymbolic {
    /// Runs the selected symbolic engine without holding the editor lock.
    /// # Errors
    /// Returns the engine's named refusal or a non-finite result error.
    pub fn execute(self) -> Result<CompletedSymbolic, String> {
        if let SymbolicMode::Response(kind) = self.mode {
            return self.response(kind);
        }
        if self.mode == SymbolicMode::AlgebraicTransfer {
            let ratio =
                algebra::transfer(&self.netlist, &self.node).map_err(|error| error.to_string())?;
            return Ok(CompletedSymbolic {
                repeat: None,
                source: self.source,
                report: algebraic_report_of(
                    self.node,
                    self.excitation,
                    self.suppressed_sources,
                    ratio,
                )?,
            });
        }
        let ratio =
            symbolic::transfer(&self.netlist, &self.node).map_err(|error| error.to_string())?;
        let mut report = report_of(self.node, self.excitation, self.suppressed_sources, ratio)?;
        if self.mode == SymbolicMode::PolesAndZeros {
            let SymbolicEquation::Polynomial {
                numerator,
                denominator,
            } = &report.equation
            else {
                return Err("Pole/zero calculation needs a polynomial ratio.".into());
            };
            let ratio = Ratio {
                above: Polynomial(numerator.clone()),
                below: Polynomial(denominator.clone()),
            };
            let (poles, zeros) =
                symbolic::poles_and_zeros(&ratio).map_err(|error| error.to_string())?;
            let poles = root_values(poles)?;
            let zeros = root_values(zeros)?;
            report.text = format!(
                "Poles and Zeros\n\n{}\n\nApproximate s-plane roots [1/s], after common-root cancellation:\n{}\n{}\nRoot matching tolerance: {}% relative; close roots may merge.",
                report.text,
                root_text("Poles", &poles),
                root_text("Zeros", &zeros),
                symbolic::ROOT_MATCH_TOLERANCE * 100.0
            );
            report.poles = Some(poles);
            report.zeros = Some(zeros);
            report.root_match_tolerance = Some(symbolic::ROOT_MATCH_TOLERANCE);
        }
        Ok(CompletedSymbolic {
            repeat: None,
            source: self.source,
            report,
        })
    }
}

fn report_of(
    node: String,
    excitation: String,
    suppressed_sources: Vec<String>,
    ratio: Ratio,
) -> Result<SymbolicReport, String> {
    if ratio
        .above
        .0
        .iter()
        .chain(&ratio.below.0)
        .any(|value| !value.is_finite())
        || ratio.below.is_zero()
    {
        return Err("Symbolic transfer did not yield a finite polynomial ratio.".into());
    }
    let expression = format!(
        "V({node}) / {excitation} = ({}) / ({})",
        polynomial_text(&ratio.above),
        polynomial_text(&ratio.below)
    );
    let text = format!(
        "Semi-symbolic AC transfer\n{expression}\n\nExcitation: {excitation} = 1. Other independent sources are set to 0.\nCoefficients are in ascending powers of s; common polynomial factors may remain."
    );
    Ok(SymbolicReport {
        node,
        excitation,
        suppressed_sources,
        equation: SymbolicEquation::Polynomial {
            numerator: ratio.above.0,
            denominator: ratio.below.0,
        },
        poles: None,
        zeros: None,
        root_match_tolerance: None,
        expression,
        text,
    })
}

fn algebraic_report_of(
    node: String,
    excitation: String,
    suppressed_sources: Vec<String>,
    ratio: algebra::Ratio,
) -> Result<SymbolicReport, String> {
    if ratio.below.is_zero()
        || ratio
            .above
            .0
            .iter()
            .chain(&ratio.below.0)
            .any(|term| !term.factor.is_finite())
    {
        return Err("Fully symbolic transfer did not yield a finite expression ratio.".into());
    }
    let expression = format!("V({node}) / {excitation} = {}", ratio.written());
    let text = format!(
        "Fully symbolic AC transfer\n{expression}\n\nExcitation: {excitation} = 1. Other independent sources are set to 0.\nComponent names are formal symbols; values are not substituted.\nEach expression is a sum of products; common factors may remain."
    );
    Ok(SymbolicReport {
        node,
        excitation,
        suppressed_sources,
        equation: response::multivariate(ratio),
        poles: None,
        zeros: None,
        root_match_tolerance: None,
        expression,
        text,
    })
}

fn root_values(roots: Vec<symbolic::Root>) -> Result<Vec<SymbolicRoot>, String> {
    roots
        .into_iter()
        .map(|root| {
            if !root.real.is_finite() || !root.imaginary.is_finite() {
                return Err("Pole/zero calculation did not yield finite roots.".into());
            }
            Ok(SymbolicRoot {
                real: root.real,
                imaginary: root.imaginary,
            })
        })
        .collect()
}

fn root_text(label: &str, roots: &[SymbolicRoot]) -> String {
    if roots.is_empty() {
        return format!("{label}: none");
    }
    let values = roots
        .iter()
        .enumerate()
        .map(|(index, root)| {
            format!(
                "  {}: {:.6e} {:+.6e} i",
                index + 1,
                root.real,
                root.imaginary
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    format!("{label}:\n{values}")
}

fn polynomial_text(polynomial: &Polynomial) -> String {
    let terms: Vec<_> = polynomial
        .0
        .iter()
        .enumerate()
        .filter(|(_, value)| **value != 0.0)
        .map(|(power, value)| match power {
            0 => value.to_string(),
            1 => format!("{value} * s"),
            _ => format!("{value} * s^{power}"),
        })
        .collect();
    if terms.is_empty() {
        "0".into()
    } else {
        terms.join(" + ")
    }
}

#[cfg(test)]
#[path = "symbolic_analysis_tests.rs"]
mod symbolic_analysis_tests;
