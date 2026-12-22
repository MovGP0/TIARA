//! Conversion of TIARA-owned stock symbols, without installed device guesses.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use crate::schematic_document::{Document, Part};
use crate::spice_netlist::{Analysis, DcSweepRange, TransientInitialState};
use crate::{dc_sweep, draft_symbols, expression, netlist, spice_netlist};

use super::{AnalysisDirectives, GeneratedNetlist, MacroMode, NetlistBackend, SpiceTarget};

mod dc_samples;
mod simetrix;
mod simplis;
mod xyce;

/// Only selected, validated requests belong here. Unselected groups stay absent.
#[derive(Debug, Clone, Default)]
pub struct StockExportAnalyses {
    pub transient: Option<Analysis>,
    pub dc_transfer: Option<dc_sweep::Request>,
    pub ac_transfer: Option<Analysis>,
}

/// Verified target converters for owned R/L/C/V/GND symbols.
///
/// Other dialects and installed/native/model/macro identities need their own
/// mappings. They are refused rather than sent through a generic SPICE alias.
#[derive(Debug, Default)]
pub struct StockCircuitExporter;

impl StockCircuitExporter {
    /// Dialects with implemented stock-device and analysis conversion.
    #[must_use]
    pub const fn supports(target: SpiceTarget) -> bool {
        matches!(
            target,
            SpiceTarget::Tina
                | SpiceTarget::PSpice
                | SpiceTarget::LtSpice
                | SpiceTarget::Simetrix
                | SpiceTarget::Simplis
                | SpiceTarget::Xyce
        )
    }
}

impl NetlistBackend for StockCircuitExporter {
    type Graph = Document;
    type AnalysisState = StockExportAnalyses;
    type ExportObject = String;

    fn validate(&mut self, graph: &Document) -> Result<(), String> {
        statements(graph, SpiceTarget::Tina).map(|_| ())
    }

    fn generate(
        &mut self,
        target: SpiceTarget,
        _macro_mode: MacroMode,
        graph: &Document,
        requests: &StockExportAnalyses,
        title: &String,
    ) -> Result<GeneratedNetlist, String> {
        if !Self::supports(target) {
            return Err(format!(
                "{target} device conversion is not implemented yet."
            ));
        }
        if let Some(integration) = requests
            .transient
            .as_ref()
            .and_then(Analysis::transient_integration)
        {
            integration.validate()?;
            return Err(format!(
                "{integration} has no verified {target} export mapping."
            ));
        }
        if matches!(
            requests.transient,
            Some(Analysis::TransientConfigured {
                initial_state: TransientInitialState::Saved,
                ..
            })
        ) {
            return Err(format!(
                "Saved transient initial conditions have no verified {target} export mapping."
            ));
        }
        if matches!(target, SpiceTarget::LtSpice | SpiceTarget::Xyce)
            && [
                requests.transient.is_some(),
                requests.dc_transfer.is_some(),
                requests.ac_transfer.is_some(),
            ]
            .into_iter()
            .filter(|selected| *selected)
            .count()
                > 1
        {
            return Err(format!(
                "{target} export permits at most one selected analysis. Clear the other analysis selections."
            ));
        }
        if title.is_empty() || title.len() > 256 || title.chars().any(char::is_control) {
            return Err("The export title must be one non-empty line of at most 256 bytes.".into());
        }
        let mut lines = statements(graph, target)?;
        if target == SpiceTarget::Simplis {
            return simplis::generate(&lines, requests, title);
        }
        let mut directives = analysis_directives(graph, requests, target)?;
        decorate_statements(graph, requests, target, &mut lines)?;
        if target == SpiceTarget::Xyce {
            xyce::add_prints(&mut directives, &lines)?;
        }
        Ok(GeneratedNetlist {
            title: title.clone(),
            statements: lines,
            analysis: directives,
            ..GeneratedNetlist::default()
        })
    }
}

fn decorate_statements(
    graph: &Document,
    requests: &StockExportAnalyses,
    target: SpiceTarget,
    lines: &mut [String],
) -> Result<(), String> {
    let zero_storage = matches!(
        target,
        SpiceTarget::PSpice | SpiceTarget::LtSpice | SpiceTarget::Simetrix | SpiceTarget::Xyce
    ) && matches!(
        requests.transient,
        Some(Analysis::TransientConfigured {
            initial_state: TransientInitialState::Zero,
            ..
        })
    );
    for (part, line) in graph
        .parts()
        .iter()
        .filter(|part| !part.hidden && part.kind != "GND")
        .zip(lines)
    {
        // LTspice's default series resistance would change an ideal inductor.
        if target == SpiceTarget::LtSpice && part.kind == "L" {
            line.push_str(" Rser=0");
        }
        if target == SpiceTarget::Simetrix && part.kind == "C" {
            line.push_str(" ESR=0");
        }
        // SKIPBP/UIC take the initial values from the C/L cards.
        if zero_storage && matches!(part.kind.as_str(), "C" | "L") {
            line.push_str(" IC=0");
        }
        // Match the owned draft solver: a scalar V source also supplies
        // its AC magnitude. Ordinary SPICE would otherwise assume zero.
        if requests.ac_transfer.is_some() && part.kind == "V" {
            let value = scalar(&part.label, &part.value)?;
            if target == SpiceTarget::LtSpice {
                // The documented AC scalar field retains a signed excitation
                // without reversing the source pins or its current direction.
                let _ = write!(line, " AC={}", number(target, value));
            } else if matches!(target, SpiceTarget::Simetrix | SpiceTarget::Xyce) {
                // A positive magnitude and half-turn phase retain a signed
                // scalar excitation without reversing DC polarity or pins.
                let phase = if value < 0.0 { 180 } else { 0 };
                let _ = write!(line, " AC {} {phase}", number(target, value.abs()));
            } else if value < 0.0 {
                return Err(format!(
                    "{}: negative AC excitation conversion is not implemented yet.",
                    part.label
                ));
            } else {
                let _ = write!(line, " AC {}", number(target, value));
            }
        }
    }
    Ok(())
}

fn number(target: SpiceTarget, value: f64) -> String {
    if matches!(
        target,
        SpiceTarget::PSpice | SpiceTarget::LtSpice | SpiceTarget::Simetrix | SpiceTarget::Xyce
    ) {
        // Standard floating-point notation; no ambiguous engineering suffixes
        // or hundreds of decimal places for very small/large finite values.
        format!("{value:e}")
    } else {
        value.to_string()
    }
}

fn scalar(field: &str, text: &str) -> Result<f64, String> {
    if text.len() <= 256
        && let Ok(value) = expression::evaluate(text)
        && value.is_finite()
    {
        return Ok(value);
    }
    Err(format!("{field} needs a finite scalar value."))
}

fn definition(graph: &Document, part: &Part) -> Result<&'static draft_symbols::Definition, String> {
    if let Some(class) = graph.native_component_class(part.id) {
        return Err(format!(
            "{}: native class 0x{class:04X} export is not implemented yet.",
            part.label
        ));
    }
    if part.registry.is_some() || part.catalogue.is_some() {
        return Err(format!(
            "{}: installed device/model export is not implemented yet.",
            part.label
        ));
    }
    if graph.macro_body(part.id).is_some() {
        return Err(format!(
            "{}: macro export conversion is not implemented yet.",
            part.label
        ));
    }
    if !matches!(part.kind.as_str(), "R" | "L" | "C" | "V" | "GND") {
        return Err(format!(
            "{}: {} export is not implemented yet.",
            part.label, part.kind
        ));
    }
    draft_symbols::definition(&part.kind)
        .filter(|definition| definition.matches(part))
        .ok_or_else(|| format!("{} has no verified stock terminal mapping.", part.label))
}

fn statements(graph: &Document, target: SpiceTarget) -> Result<Vec<String>, String> {
    if graph.has_spice_command_data() {
        return Err(crate::spice_commands::PROCESSING_UNSUPPORTED.to_owned());
    }
    if netlist::nets(graph).iter().any(|net| net.is_a_bus) {
        return Err("Bus conversion is not implemented for SPICE export yet.".into());
    }
    let mut ground = false;
    let mut names = BTreeSet::new();
    let mut lines = Vec::new();
    for part in graph.parts().iter().filter(|part| !part.hidden) {
        let definition = definition(graph, part)?;
        let pins = part.pin_places();
        let nodes = definition
            .pins
            .iter()
            .map(|pin| {
                pins.iter()
                    .find(|(name, _)| *name == pin.name)
                    .and_then(|(_, at)| spice_netlist::node_at(graph, *at))
                    .ok_or_else(|| format!("{} pin {} joins nothing.", part.label, pin.name))
            })
            .collect::<Result<Vec<_>, _>>()?;
        if part.kind == "GND" {
            ground = true;
            continue;
        }
        if part.label.len() > 128
            || part
                .label
                .bytes()
                .next()
                .map(|byte| byte.to_ascii_uppercase())
                != part.kind.bytes().next()
            || !part
                .label
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
            || !names.insert(part.label.to_ascii_uppercase())
        {
            return Err(format!(
                "{} needs a unique SPICE label starting with {}.",
                part.label, part.kind
            ));
        }
        let value = scalar(&part.label, &part.value)?;
        if part.kind != "V" && value <= 0.0 {
            return Err(format!("{} needs a positive value.", part.label));
        }
        lines.push(format!(
            "{} {} {}",
            part.label,
            nodes.join(" "),
            number(target, value)
        ));
    }
    if lines.is_empty() {
        return Err("Add a supported electrical component before exporting a netlist.".into());
    }
    if !ground {
        return Err("The export circuit needs a connected GND symbol.".into());
    }
    Ok(lines)
}

fn dc_range(
    graph: &Document,
    range: &DcSweepRange,
    target: SpiceTarget,
) -> Result<DcSweepRange, String> {
    let source = voltage_source_name(graph, &range.source)?;
    let from = scalar("DC start", &range.from)?;
    let to = scalar("DC end", &range.to)?;
    let mut increment = scalar("DC step", &range.step)?;
    if matches!(target, SpiceTarget::PSpice | SpiceTarget::LtSpice) {
        // Do not silently lose TIARA's shortened final interval when the
        // requested step does not divide the range in the target sweep.
        let intervals = (to - from) / increment;
        if (intervals - intervals.round()).abs() > 1e-9 {
            return Err(format!(
                "{source}: {target} DC export needs an increment that divides the range."
            ));
        }
        if target == SpiceTarget::PSpice {
            increment = increment.abs();
        }
    }
    Ok(DcSweepRange {
        source,
        from: number(target, from),
        to: number(target, to),
        step: number(target, increment),
    })
}

fn voltage_source_name(graph: &Document, source: &str) -> Result<String, String> {
    graph
        .parts()
        .iter()
        .find(|part| !part.hidden && part.kind == "V" && part.label.eq_ignore_ascii_case(source))
        .map(|part| part.label.clone())
        .ok_or_else(|| format!("{source} must name one exported voltage source."))
}

fn analysis_directives(
    graph: &Document,
    requests: &StockExportAnalyses,
    target: SpiceTarget,
) -> Result<AnalysisDirectives, String> {
    let transient = requests
        .transient
        .as_ref()
        .map(|request| transient(request, target))
        .transpose()?;
    let ac_transfer = requests
        .ac_transfer
        .as_ref()
        .map(|request| ac(request, target))
        .transpose()?;
    let dc_transfer = requests
        .dc_transfer
        .as_ref()
        .map(|request| {
            if target == SpiceTarget::Simetrix {
                return simetrix::dc(graph, request);
            }
            if target == SpiceTarget::Xyce {
                return xyce::dc(graph, request);
            }
            request.validate()?;
            let main = dc_range(graph, &request.main, target)?;
            // FUN_01a1f1b0 writes the linear-mode token for target 0 (TINA).
            // The generic simulator directive has a different spelling.
            let mode = if target == SpiceTarget::LtSpice {
                ""
            } else {
                "LIN "
            };
            let mut directive = format!(
                ".DC {mode}{} {} {} {}",
                main.source, main.from, main.to, main.step
            );
            match &request.nested {
                None => {}
                Some(dc_sweep::NestedSweep::Linear(nested)) => {
                    let nested = dc_range(graph, nested, target)?;
                    let _ = write!(
                        directive,
                        " {} {} {} {}",
                        nested.source, nested.from, nested.to, nested.step
                    );
                }
                Some(dc_sweep::NestedSweep::Logarithmic(_)) => {
                    return Err(format!(
                        "Logarithmic nested DC export is not implemented for {target} yet."
                    ));
                }
            }
            Ok::<_, String>(directive)
        })
        .transpose()?;
    Ok(AnalysisDirectives {
        transient,
        dc_transfer,
        ac_transfer,
    })
}

fn transient(request: &Analysis, target: SpiceTarget) -> Result<String, String> {
    let (increment, finish, begin, initial_state, max_step) = match request {
        Analysis::Transient {
            step: increment,
            stop: finish,
            start: begin,
        } => (
            increment,
            finish,
            begin,
            TransientInitialState::OperatingPoint,
            None,
        ),
        Analysis::TransientConfigured {
            step: increment,
            stop: finish,
            start: begin,
            max_step,
            initial_state,
            ..
        } => (
            increment,
            finish,
            begin,
            *initial_state,
            max_step.as_deref(),
        ),
        _ => return Err("The transient export request has the wrong analysis type.".into()),
    };
    let increment = scalar("Transient step", increment)?;
    let finish = scalar("Transient stop", finish)?;
    let begin = scalar("Transient start", begin)?;
    let max_step = max_step
        .map(|text| scalar("Transient maximum timestep", text))
        .transpose()?;
    if max_step.is_some_and(|step| step <= 0.0) {
        return Err("Transient export needs a positive maximum timestep.".into());
    }
    if increment <= 0.0 || begin < 0.0 || finish <= begin {
        return Err(
            "Transient export needs a positive step and increasing non-negative times.".into(),
        );
    }
    if matches!(
        target,
        SpiceTarget::PSpice | SpiceTarget::LtSpice | SpiceTarget::Simetrix | SpiceTarget::Xyce
    ) {
        let mut directive = format!(
            ".TRAN {} {} {} {}{}",
            number(target, increment),
            number(target, finish),
            number(target, begin),
            number(target, max_step.unwrap_or(increment)),
            if initial_state == TransientInitialState::Zero {
                if target == SpiceTarget::PSpice {
                    " SKIPBP"
                } else {
                    " UIC"
                }
            } else {
                ""
            }
        );
        if target == SpiceTarget::Xyce {
            // Xyce's first TRAN field is an initial integration step. Output
            // timing needs a separate interval with an explicit start anchor.
            let _ = write!(
                directive,
                "\n.OPTIONS OUTPUT INITIAL_INTERVAL={} {} {}",
                number(target, increment),
                number(target, begin),
                number(target, increment)
            );
        }
        return Ok(directive);
    }
    Ok(Analysis::TransientConfigured {
        step: increment.to_string(),
        stop: finish.to_string(),
        start: begin.to_string(),
        max_step: max_step.map(|step| step.to_string()),
        initial_state,
        integration: None,
    }
    .directive())
}

fn ac(request: &Analysis, target: SpiceTarget) -> Result<String, String> {
    let Analysis::Ac {
        sweep,
        points,
        from,
        to,
    } = request
    else {
        return Err("The AC export request has the wrong analysis type.".into());
    };
    let from = scalar("AC start", from)?;
    let to = scalar("AC end", to)?;
    if from <= 0.0 || to <= from || !(1..=100_000).contains(points) {
        return Err(
            "AC export needs increasing positive frequencies and 1 through 100000 points.".into(),
        );
    }
    Ok(Analysis::Ac {
        sweep: *sweep,
        points: *points,
        from: number(target, from),
        to: number(target, to),
    }
    .directive())
}

#[cfg(test)]
mod tests;
