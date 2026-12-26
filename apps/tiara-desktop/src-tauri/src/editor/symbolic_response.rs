use super::{
    CompletedSymbolic, Editor, PreparedSymbolic, Serialize, SymbolicEquation, SymbolicMode,
    SymbolicReport, SymbolicTerm, algebra,
};
use algebra::response;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ResponseKind {
    Dc,
    SemiDc,
    Transient,
}

#[derive(Clone, Debug, Serialize)]
pub struct TimeTerm {
    coefficient: f64,
    power: u8,
    rate: f64,
    frequency: f64,
    sine: bool,
}

impl Editor {
    /// Capture the driven linear DC voltage, retaining all resistor names.
    /// # Errors
    /// Refuses unbound circuits and absent independent sources.
    pub fn prepare_symbolic_dc(&self) -> Result<PreparedSymbolic, String> {
        self.prepare_symbolic_mode(SymbolicMode::Response(ResponseKind::Dc))
    }
    /// Capture the driven DC voltage with resistances substituted.
    /// # Errors
    /// Refuses unbound circuits and absent independent sources.
    pub fn prepare_semi_symbolic_dc(&self) -> Result<PreparedSymbolic, String> {
        self.prepare_symbolic_mode(SymbolicMode::Response(ResponseKind::SemiDc))
    }
    /// Capture a time-domain step response.
    /// # Errors
    /// Refuses unbound circuits and absent independent sources.
    pub fn prepare_symbolic_transient(&self) -> Result<PreparedSymbolic, String> {
        self.prepare_symbolic_mode(SymbolicMode::Response(ResponseKind::Transient))
    }
}

pub(super) fn multivariate(ratio: algebra::Ratio) -> SymbolicEquation {
    let mut symbols = ratio.above.symbols();
    symbols.extend(ratio.below.symbols());
    symbols.sort();
    symbols.dedup();
    let terms = |expression: algebra::Expression| {
        expression
            .0
            .into_iter()
            .map(|term| SymbolicTerm {
                factor: term.factor,
                powers: term.powers,
            })
            .collect()
    };
    SymbolicEquation::Multivariate {
        numerator: terms(ratio.above),
        denominator: terms(ratio.below),
        symbols,
    }
}

impl PreparedSymbolic {
    pub(super) fn response(self, kind: ResponseKind) -> Result<CompletedSymbolic, String> {
        let node = self.node;
        let (repeat, equation, expression, text) = match kind {
            ResponseKind::Dc | ResponseKind::SemiDc => {
                // SymbolicDCResult1 and SemisymbolicDCResult1 select
                // mode 0 and mode 1 of the same driven DC analysis.
                let semi = kind == ResponseKind::SemiDc;
                let result =
                    response::dc(&self.netlist, &node, semi).map_err(|why| why.to_string())?;
                let (title, command) = if semi {
                    ("Semi-symbolic DC Result", "semiSymbolicDc")
                } else {
                    ("DC Result", "symbolicDc")
                };
                let formula = if semi {
                    result.formula.above.written()
                } else {
                    result.formula.written()
                };
                let expression = format!("V({node}) = {}", formula.replace(" + -", " - "));
                let text = format!(
                    "{title}\n{expression}\n\nV({node}) = {} V at the saved source values.\nCapacitors are open and inductors are shorted.",
                    result.volts
                );
                (command, multivariate(result.formula), expression, text)
            }
            ResponseKind::Transient => {
                let response =
                    response::step(&self.netlist, &node).map_err(|why| why.to_string())?;
                let formula = response
                    .iter()
                    .map(|term| term.written())
                    .collect::<Vec<_>>()
                    .join(" + ")
                    .replace(" + -", " - ");
                let expression = format!("V({node}, t) = {formula}");
                let text = format!(
                    "TR Result\n{expression}\n\nTime t is in seconds for t ≥ 0. Sources step from zero to their DC values with zero initial energy."
                );
                let terms = response
                    .into_iter()
                    .map(|term| TimeTerm {
                        coefficient: term.coefficient,
                        power: term.power,
                        rate: term.rate,
                        frequency: term.frequency,
                        sine: term.sine,
                    })
                    .collect();
                (
                    "symbolicTransient",
                    SymbolicEquation::TimeResponse { terms },
                    expression,
                    text,
                )
            }
        };
        Ok(CompletedSymbolic {
            source: self.source,
            repeat: Some(repeat),
            report: SymbolicReport {
                node,
                excitation: self.excitation,
                suppressed_sources: Vec::new(),
                equation,
                expression,
                text,
                poles: None,
                zeros: None,
                root_match_tolerance: None,
            },
        })
    }
}
