//! Symbolic results are derived from the compiled editor snapshot. No
//! schematic, output probe or previously compiled circuit is consulted.
use serde::{Deserialize, Serialize};
use std::fmt::Write as _;
use tiara_core::{
    editable_netlist::{Diagnostic, Program},
    netlist_editor::{AnalysisCommand, AnalysisRun},
};
use tiara_simulation::{algebra, symbolic};

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
enum Kind {
    DcSymbolicResult,
    DcSemiSymbolicResult,
    AcSymbolicResult,
    AcSemiSymbolicResult,
    AcTransfer,
    AcSemiSymbolicTransfer,
    PolesAndZeros,
    SemiSymbolicTransient,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Settings {
    kind: Kind,
    node: Option<String>,
    source: Option<String>,
}

impl Settings {
    pub(super) const fn command(&self) -> AnalysisCommand {
        match self.kind {
            Kind::DcSymbolicResult => AnalysisCommand::DcSymbolicResult,
            Kind::DcSemiSymbolicResult => AnalysisCommand::DcSemiSymbolicResult,
            Kind::AcSymbolicResult => AnalysisCommand::AcSymbolicResult,
            Kind::AcSemiSymbolicResult => AnalysisCommand::AcSemiSymbolicResult,
            Kind::AcTransfer => AnalysisCommand::AcTransfer,
            Kind::AcSemiSymbolicTransfer => AnalysisCommand::AcSemiSymbolicTransfer,
            Kind::PolesAndZeros => AnalysisCommand::PolesAndZeros,
            Kind::SemiSymbolicTransient => AnalysisCommand::SemiSymbolicTransient,
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct Report {
    kind: Kind,
    node: String,
    nodes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<String>,
    sources: Vec<String>,
    expression: String,
    text: String,
    drives: Vec<Drive>,
    #[serde(skip_serializing_if = "Option::is_none")]
    roots: Option<Roots>,
}

#[derive(Debug, Clone, Serialize)]
struct Drive {
    name: String,
    magnitude: f64,
    degrees: f64,
}

#[derive(Debug, Clone, Serialize)]
struct Roots {
    poles: Vec<[f64; 2]>,
    zeros: Vec<[f64; 2]>,
}

fn diagnostic(reason: impl Into<String>) -> Diagnostic {
    Diagnostic {
        bytes: 0..0,
        message: reason.into(),
    }
}

fn select(options: &[String], name: &str) -> Result<String, Diagnostic> {
    options
        .iter()
        .find(|item| item.eq_ignore_ascii_case(name))
        .cloned()
        .ok_or_else(|| diagnostic(format!("Unknown symbolic selection “{name}”.")))
}

impl Report {
    fn prepare(program: &Program, settings: &Settings) -> Result<Self, Diagnostic> {
        if let Some(card) = program.coupling_cards.first() {
            return Err(Diagnostic {
                bytes: card.reference.bytes.clone(),
                message: format!(
                    "Symbolic analysis does not support coupled inductors ({}).",
                    card.reference.text
                ),
            });
        }
        let mut nodes = Vec::new();
        let mut sources = Vec::new();
        for element in &program.elements {
            let name = &element.reference.text;
            match name.as_bytes()[0].to_ascii_uppercase() {
                b'V' | b'I' => sources.push(name.clone()),
                b'R' | b'L' | b'C' => {}
                _ => {
                    return Err(Diagnostic {
                        bytes: element.reference.bytes.clone(),
                        message: format!(
                            "{name} is unsupported in symbolic analysis. Use uncoupled R, L, C and independent V or I sources."
                        ),
                    });
                }
            }
            for terminal in &element.nodes {
                if terminal.text != "0"
                    && !nodes
                        .iter()
                        .any(|n: &String| n.eq_ignore_ascii_case(&terminal.text))
                {
                    nodes.push(terminal.text.clone());
                }
            }
        }
        if let Some(model) = program.models.first() {
            return Err(Diagnostic {
                bytes: model.bytes.clone(),
                message: format!(
                    "Symbolic analysis does not support model declarations ({}).",
                    model.name.text
                ),
            });
        }
        let output = nodes
            .iter()
            .find(|name| name.eq_ignore_ascii_case("out"))
            .or_else(|| nodes.last())
            .ok_or_else(|| diagnostic("Select a non-ground output node."))?;
        let input = sources
            .first()
            .ok_or_else(|| diagnostic("An independent voltage or current source is required."))?;
        let node = select(&nodes, settings.node.as_ref().unwrap_or(output))?;
        let source = if matches!(
            settings.kind,
            Kind::AcTransfer | Kind::AcSemiSymbolicTransfer | Kind::PolesAndZeros
        ) {
            Some(select(&sources, settings.source.as_ref().unwrap_or(input))?)
        } else if settings.source.is_some() {
            return Err(diagnostic(
                "A driven response uses all independent sources.",
            ));
        } else {
            None
        };
        Ok(Self {
            kind: settings.kind,
            node,
            nodes,
            source,
            sources,
            expression: String::new(),
            text: String::new(),
            drives: Vec::new(),
            roots: None,
        })
    }

    fn ac(&mut self, program: Program) -> Result<(), Diagnostic> {
        let substitute = matches!(
            self.kind,
            Kind::AcSemiSymbolicResult | Kind::AcSemiSymbolicTransfer | Kind::PolesAndZeros
        );
        let result = program.symbolic_ac(&self.node, self.source.as_deref(), substitute)?;
        let formula = result.formula;
        if let Some(source) = &self.source {
            self.expression = format!("V({}) / {source} = {}", self.node, formula.written());
            self.text =
                format!("{source} is set to unity. All other independent sources are zero.");
        } else {
            self.expression = format!("V({}) = {}", self.node, formula.written());
            self.text =
                "Source names represent the AC phasors below. Voltages are relative to ground."
                    .into();
            self.drives = result
                .drives
                .into_iter()
                .map(|d| Drive {
                    name: d.name,
                    magnitude: d.magnitude,
                    degrees: d.degrees,
                })
                .collect();
        }
        self.text.push_str(" Evaluate at s = j·2πf, with f in Hz.");
        if self.kind == Kind::PolesAndZeros {
            if formula.above.is_zero() {
                self.text
                    .push_str(" This transfer is identically zero. Its zeros are not isolated.");
            } else {
                self.roots = Some(roots(&formula)?);
                let _ = write!(
                    self.text,
                    " Common roots cancel within a relative tolerance of {}%. Nearby roots may merge.",
                    100. * symbolic::ROOT_MATCH_TOLERANCE
                );
            }
        }
        Ok(())
    }
}

fn roots(formula: &algebra::Ratio) -> Result<Roots, Diagnostic> {
    let polynomial = |expression: &algebra::Expression| {
        let mut coefficients = Vec::new();
        for term in &expression.0 {
            let power = term.powers.get(algebra::FREQUENCY).copied().unwrap_or(0) as usize;
            if coefficients.len() <= power {
                coefficients.resize(power + 1, 0.);
            }
            coefficients[power] += term.factor;
        }
        symbolic::Polynomial(coefficients)
    };
    let ratio = symbolic::Ratio {
        above: polynomial(&formula.above),
        below: polynomial(&formula.below),
    };
    let (poles, zeros) =
        symbolic::poles_and_zeros(&ratio).map_err(|error| diagnostic(error.to_string()))?;
    let pairs =
        |entries: Vec<symbolic::Root>| entries.into_iter().map(|r| [r.real, r.imaginary]).collect();
    Ok(Roots {
        poles: pairs(poles),
        zeros: pairs(zeros),
    })
}

pub(super) fn solve(
    run: &AnalysisRun,
    settings: &Settings,
) -> Result<(String, Report), Diagnostic> {
    if run.request().command != settings.command() {
        return Err(diagnostic(
            "The captured analysis does not match the symbolic command.",
        ));
    }
    let program = run.compile()?;
    let mut report = Report::prepare(&program, settings)?;
    match settings.kind {
        Kind::DcSymbolicResult | Kind::DcSemiSymbolicResult => {
            let semi = settings.kind == Kind::DcSemiSymbolicResult;
            let result = algebra::response::dc(&program.netlist, &report.node, semi)
                .map_err(|error| diagnostic(error.to_string()))?;
            let formula = if semi {
                result.formula.above.written()
            } else {
                result.formula.written()
            };
            report.expression = format!("V({}) = {formula}", report.node);
            report.text = format!(
                "V({}) = {} V at the authored DC values. Capacitors are open and inductors are shorted.",
                report.node, result.volts
            );
        }
        Kind::SemiSymbolicTransient => {
            let terms = algebra::response::step(&program.netlist, &report.node)
                .map_err(|error| diagnostic(error.to_string()))?;
            let formula = terms
                .into_iter()
                .map(algebra::response::TimeTerm::written)
                .collect::<Vec<_>>()
                .join(" + ");
            report.expression = format!("V({}, t) = {formula}", report.node);
            report.text = "For t ≥ 0 in seconds. All sources step from zero to their DC values with zero initial energy.".into();
        }
        _ => report.ac(program)?,
    }
    report.expression = report.expression.replace(" + -", " - ");
    Ok((format!("Symbolic result for V({}).", report.node), report))
}
