//! Conversion of TIARA-owned stock symbols, without installed device guesses.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};

use crate::schematic_document::{Document, Part};
use crate::spice_netlist::{Analysis, DcSweepRange, TransientInitialState};
use crate::{dc_sweep, draft_symbols, expression, netlist, spice_netlist};

use super::{AnalysisDirectives, GeneratedNetlist, MacroMode, NetlistBackend, SpiceTarget};

mod dc_samples;
mod simplis;
mod xyce;

/// Only selected, validated requests belong here. Unselected groups stay absent.
#[derive(Debug, Clone, Default)]
pub struct StockExportAnalyses {
    pub transient: Option<Analysis>,
    pub dc_transfer: Option<dc_sweep::Request>,
    pub ac_transfer: Option<Analysis>,
}

/// Verified converters for stock devices and flattened SPICE components.
/// Editable blocks share the draft compiler. Native and installed models require separate mappings.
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
        statements(graph, SpiceTarget::Tina, MacroMode::Content).map(|_| ())
    }

    fn generate(
        &mut self,
        target: SpiceTarget,
        macro_mode: MacroMode,
        graph: &Document,
        requests: &StockExportAnalyses,
        title: &String,
    ) -> Result<GeneratedNetlist, String> {
        if !Self::supports(target) {
            return Err(format!(
                "{target} device conversion is not implemented yet."
            ));
        }
        let options = requests
            .transient
            .as_ref()
            .and_then(Analysis::transient_integration)
            .map(|choice| integration_options(target, choice))
            .transpose()?;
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
        let StockCards {
            mut lines,
            voltage_sources,
        } = statements(graph, target, macro_mode)?;
        if target == SpiceTarget::Simplis {
            return simplis::generate(&lines, requests, title);
        }
        let mut directives = analysis_directives(&voltage_sources, requests, target)?;
        if let (Some(transient), Some(options)) = (&mut directives.transient, options) {
            transient.push('\n');
            transient.push_str(&options);
        }
        decorate_statements(requests, target, &mut lines)?;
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

fn integration_options(
    target: SpiceTarget,
    choice: TransientIntegration,
) -> Result<String, String> {
    use TransientIntegrationMethod::{Gear, Trapezoidal};
    choice.validate()?;
    let unsupported = |why: &str| Err(format!("{target} cannot preserve {choice}. {why}"));
    let option = match (target, choice.method, choice.order) {
        (SpiceTarget::Simetrix, method, order) => {
            return Ok(tiara_format_simetrix::integration(method == Gear, order));
        }
        (SpiceTarget::Xyce, _, 1) => tiara_format_xyce::BACKWARD_EULER,
        (SpiceTarget::Xyce, Gear, 2) => tiara_format_xyce::GEAR,
        (SpiceTarget::Xyce, Trapezoidal, 2) => tiara_format_xyce::TRAPEZOIDAL,
        (SpiceTarget::LtSpice, Gear, 2) => tiara_format_ltspice::GEAR,
        (SpiceTarget::LtSpice, Trapezoidal, 2) => tiara_format_ltspice::TRAPEZOIDAL,
        (SpiceTarget::Xyce, ..) => return unsupported("The maximum Gear order is 2."),
        (SpiceTarget::LtSpice, ..) => {
            return unsupported("Only second-order methods are verified.");
        }
        // FUN_01a0bf10 emits METHOD=GEAR but does not establish a maximum order.
        (SpiceTarget::Tina, ..) => return unsupported("No order directive is verified."),
        (SpiceTarget::PSpice, ..) => {
            return unsupported("PSpice combines integration methods automatically.");
        }
        (SpiceTarget::Simplis, ..) => {
            return unsupported("SIMPLIS uses a piecewise-linear solver.");
        }
    };
    Ok(option.into())
}

fn decorate_statements(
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
    // A placed model may produce several cards. Apply target settings to
    // the emitted card itself, including storage inside the macro.
    for line in lines {
        let kind = line.as_bytes()[0].to_ascii_uppercase();
        // LTspice's default series resistance would change an ideal inductor.
        if target == SpiceTarget::LtSpice && kind == b'L' {
            line.push_str(tiara_format_ltspice::IDEAL_INDUCTOR);
        }
        if target == SpiceTarget::Simetrix && kind == b'C' {
            line.push_str(tiara_format_simetrix::IDEAL_CAPACITOR);
        }
        // SKIPBP/UIC take the initial values from the C/L cards.
        if zero_storage && matches!(kind, b'C' | b'L') {
            line.push_str(" IC=0");
        }
        // Match the owned draft solver: a scalar V source also supplies
        // its AC magnitude. Ordinary SPICE would otherwise assume zero.
        if requests.ac_transfer.is_some() && matches!(kind, b'V' | b'I') {
            let mut fields = line.split_whitespace();
            let label = fields.next().ok_or("Missing source name.")?;
            // Native DC supplies already carry their explicit small-signal
            // excitation. A second AC clause would change the exported model.
            if fields
                .clone()
                .skip(2)
                .any(|word| word.eq_ignore_ascii_case("AC"))
            {
                continue;
            }
            let value = fields
                .next_back()
                .ok_or("Missing source value.")?
                .parse::<f64>()
                .map_err(|_| format!("{label} needs a numeric AC value."))?;
            if target == SpiceTarget::LtSpice {
                // The documented AC scalar field retains a signed excitation
                // without reversing the source pins or its current direction.
                line.push_str(&tiara_format_ltspice::ac_excitation(value));
            } else if matches!(target, SpiceTarget::Simetrix | SpiceTarget::Xyce) {
                // A positive magnitude and half-turn phase retain a signed
                // scalar excitation without reversing DC polarity or pins.
                let phase = if value < 0.0 { 180 } else { 0 };
                let _ = write!(line, " AC {} {phase}", number(target, value.abs()));
            } else if value < 0.0 {
                return Err(format!(
                    "{label}: negative AC excitation conversion is not implemented yet."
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

struct StockCards {
    lines: Vec<String>,
    // Only top-level stock sources, never private cards from flattened blocks.
    voltage_sources: Vec<String>,
}

fn stock_reference(
    part: &Part,
    reference: Option<String>,
    names: &mut BTreeSet<String>,
) -> Result<String, String> {
    let valid = |name: &str| {
        name.len() <= 128
            && name.bytes().next().map(|byte| byte.to_ascii_uppercase()) == part.kind.bytes().next()
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    };
    reference
        .filter(|name| valid(&part.label) && valid(name) && names.insert(name.to_ascii_uppercase()))
        .ok_or_else(|| {
            format!(
                "{} needs a unique SPICE label starting with {}.",
                part.label, part.kind
            )
        })
}

fn statements(
    graph: &Document,
    target: SpiceTarget,
    macro_mode: MacroMode,
) -> Result<StockCards, String> {
    if graph.has_spice_command_data() {
        return Err(crate::spice_commands::PROCESSING_UNSUPPORTED.to_owned());
    }
    let nets = netlist::nets(graph);
    if nets.iter().any(|net| net.is_a_bus) {
        return Err("Bus conversion is not implemented for SPICE export yet.".into());
    }
    let mut macros = false;
    let mut ground = false;
    let mut names = BTreeSet::new();
    let mut references = spice_netlist::element_references(graph);
    let mut voltage_sources = Vec::new();
    let mut lines = Vec::new();
    for part in graph.parts().iter().filter(|part| !part.hidden) {
        if draft_symbols::is_bench_instrument(part) {
            continue;
        }
        if graph.is_power_marker(part) {
            netlist::validate_jumper(part, &nets)?;
            ground |= spice_netlist::is_reference(graph, part);
            continue;
        }
        if part.kind == "Macro"
            && part.registry.is_none()
            && part.catalogue.is_none()
            && graph.native_component_class(part.id).is_none()
        {
            if macro_mode != MacroMode::Content {
                return Err(format!(
                    "{}: choose Content to export a block or SPICE macro.",
                    part.label
                ));
            }
            macros = true;
            continue;
        }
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
        let reference = stock_reference(part, references.remove(&part.id), &mut names)?;
        let value = scalar(&part.label, &part.value)?;
        if part.kind != "V" && value <= 0.0 {
            return Err(format!("{} needs a positive value.", part.label));
        }
        lines.push(format!(
            "{reference} {} {}",
            nodes.join(" "),
            number(target, value)
        ));
        if part.kind == "V" {
            voltage_sources.push(reference);
        }
    }
    if macros {
        for card in spice_netlist::placed_macro_cards(graph)? {
            let kind = card.as_bytes()[0];
            if kind == b'B' || (target == SpiceTarget::Simplis && matches!(kind, b'G' | b'I')) {
                return Err(format!(
                    "{} macro cards have no verified {target} conversion.",
                    char::from(kind)
                ));
            }
            // The only ground can be inside an editable block. Inspect
            // electrode positions only, never the device value or name.
            ground |= card.split_whitespace().skip(1).take(2).any(|n| n == "0");
            lines.push(card);
        }
    }
    if lines.is_empty() {
        return Err("Add a supported electrical component before exporting a netlist.".into());
    }
    if !ground {
        return Err("The export circuit needs a connected GND symbol.".into());
    }
    Ok(StockCards {
        lines,
        voltage_sources,
    })
}

fn dc_range(
    sources: &[String],
    range: &DcSweepRange,
    target: SpiceTarget,
) -> Result<DcSweepRange, String> {
    let source = voltage_source_name(sources, &range.source)?;
    let from = scalar("DC start", &range.from)?;
    let to = scalar("DC end", &range.to)?;
    let increment = scalar("DC step", &range.step)?;
    if matches!(target, SpiceTarget::PSpice | SpiceTarget::LtSpice) {
        // Do not silently lose TIARA's shortened final interval when the
        // requested step does not divide the range in the target sweep.
        let intervals = (to - from) / increment;
        if (intervals - intervals.round()).abs() > 1e-9 {
            return Err(format!(
                "{source}: {target} DC export needs an increment that divides the range."
            ));
        }
    }
    Ok(DcSweepRange {
        source,
        from: number(target, from),
        to: number(target, to),
        step: number(target, increment),
    })
}

fn voltage_source_name(sources: &[String], source: &str) -> Result<String, String> {
    sources
        .iter()
        .find(|name| name.eq_ignore_ascii_case(source))
        .cloned()
        .ok_or_else(|| format!("{source} must name one exported voltage source."))
}

fn analysis_directives(
    sources: &[String],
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
                return Ok(tiara_format_simetrix::dc(&dc_samples::ranges(
                    sources, request,
                )?));
            }
            if target == SpiceTarget::Xyce {
                return Ok(tiara_format_xyce::dc(&dc_samples::ranges(
                    sources, request,
                )?));
            }
            request.validate()?;
            let main = dc_range(sources, &request.main, target)?;
            let nested = match &request.nested {
                None => None,
                Some(dc_sweep::NestedSweep::Linear(nested)) => Some(
                    tiara_format_spice::DcRange::from(&dc_range(sources, nested, target)?),
                ),
                Some(dc_sweep::NestedSweep::Logarithmic(_)) => {
                    return Err(format!(
                        "Logarithmic nested DC export is not implemented for {target} yet."
                    ));
                }
            };
            let main = tiara_format_spice::DcRange::from(&main);
            // FUN_01a1f1b0 chooses the dialect's linear sweep syntax.
            let directive = match target {
                SpiceTarget::Tina => tiara_format_tina_spice::dc(main, nested),
                SpiceTarget::PSpice => tiara_format_pspice::dc(main, nested),
                SpiceTarget::LtSpice => tiara_format_ltspice::dc(main, nested),
                _ => return Err(format!("Unsupported linear DC deck for {target}.")),
            };
            Ok::<_, String>(directive.to_string())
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
        let startup = (initial_state == TransientInitialState::Zero).then_some(
            if target == SpiceTarget::PSpice {
                tiara_format_pspice::STARTUP
            } else {
                tiara_format_spice::Startup::Uic
            },
        );
        let mut directive = tiara_format_spice::Analysis::Transient {
            step: number(target, increment),
            stop: number(target, finish),
            start: Some(number(target, begin)),
            max_step: Some(number(target, max_step.unwrap_or(increment))),
            startup,
        }
        .to_string();
        if target == SpiceTarget::Xyce {
            directive.push('\n');
            directive.push_str(&tiara_format_xyce::output_interval(increment, begin));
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
