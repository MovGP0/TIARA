//! Writing a circuit out as a SPICE netlist.
//!
//! This is what every simulator is fed, whichever one is chosen, and it is
//! what `File > Export` and the netlist editor show. A sheet is a drawing
//! until this turns it into a list of parts and the nodes they join.
//!
//! The shape is the one every SPICE has read since Berkeley:
//!
//! ```text
//! Divider                 the title, which is the circuit's name
//! R1 1 2 1k               a part, its nodes, and what it is worth
//! R2 2 0 1k
//! V1 1 0 10
//! .END
//! ```
//!
//! **Node 0 is ground**, and that is the one node SPICE names for itself.
//! Every other node here is numbered from one in the order the nets were
//! found, which follows the order the wires were drawn, so the same sheet
//! always writes the same netlist.
//!
//! **The first letter of a part's label chooses the element**, which is how
//! SPICE has always worked - `R1` is a resistor because it begins with `R`.
//! Native passive classes supply the designator. [`element_references`]
//! disambiguates repeated captions without renaming parts on the sheet.
//!
//! Catalogue parts resolve their saved identity and pins against the installed
//! library, then reference that library from the netlist. Unsupported or
//! unavailable models are reported in [`Netlist::wanting`].

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::netlist::{self, Net};
use crate::schematic_document::{Document, Id, NoteKind, Part, Point, WireKind};
use crate::schematic_file::TransientIntegration;
use crate::stock_components::{
    AMMETER, IMPEDANCE_METER, OHMMETER, POWER_METER, VOLTAGE_PIN, VOLTMETER,
};

#[path = "spice_netlist_macros.rs"]
mod macros;
pub use macros::{
    expand_transient_subcircuits, has_transient_model, placed_macro_cards, standalone_model_cards,
    validate_linked_model, validate_linked_model_in, validate_macro_parameters,
};
#[path = "spice_netlist_markers.rs"]
mod markers;
#[path = "spice_netlist_probes.rs"]
mod probes;
#[path = "spice_netlist_table.rs"]
mod table;
pub use markers::{AnalysisMarkerNodes, analysis_marker_nodes};
pub use probes::{Probe, ProbeKind, schematic_probes};
pub use table::{ResultBranch, ResultNode, result_targets};
#[path = "spice_netlist_catalogue.rs"]
mod catalogue;
#[path = "spice_netlist_library.rs"]
mod library;
pub use catalogue::CatalogueBindings;
pub use library::{LocalModel, LocalSubcircuit};
#[path = "spice_netlist_registry.rs"]
mod registry;
#[path = "spice_netlist_resistive.rs"]
mod resistive;
pub use resistive::{
    draft_potentiometer_fields, is_potentiometer, potentiometer_legs, resistive_sweep_targets,
    validate_draft_potentiometer,
};
#[path = "spice_netlist_faults.rs"]
mod faults;
pub use faults::{FaultModel, fault_model};
#[path = "spice_netlist_native.rs"]
mod native;
pub(crate) use native::waveform_clause;
#[path = "spice_netlist_references.rs"]
mod references;
pub use references::{element_reference, element_references, unique_references};
#[path = "spice_netlist_transfer.rs"]
mod transfer;
pub use transfer::{
    NativeSteppedTransfer, NativeVoltageTransfer, native_stepped_analysis, native_stepped_transfer,
    native_voltage_transfer, noise_deck,
};

/// What SPICE calls ground.
pub const GROUND: &str = "0";

/// The part the sheet uses for ground, as [`crate::ltspice_schematic`] does.
pub const GROUND_PART: &str = "GND";

/// Passive value relative to its nominal value for a temperature difference
/// in kelvins. An explicit exponential coefficient in %/K takes precedence.
/// See the [DesignSoft R, C and L models](https://www.tina.com/free-spice-simulation-and-modeling-course/).
#[must_use]
pub fn passive_temperature_factor(delta: f64, tc1: f64, tc2: f64, tce: Option<f64>) -> f64 {
    tce.map_or_else(
        || tc2.mul_add(delta, tc1).mul_add(delta, 1.),
        |exponent| 1.01_f64.powf(exponent * delta),
    )
}

/// The line that ends a netlist.
pub use tiara_format_spice::END;

#[path = "spice_netlist_file.rs"]
mod file;
pub use file::Spice;

/// Built-in source clause for a native unit step with exact left and right limits.
pub const NATIVE_UNIT_STEP_CLAUSE: &str = "TIARA_STEP";
/// Built-in source clause for a single rectangular native pulse.
pub const NATIVE_PULSE_CLAUSE: &str = "TIARA_PULSE";
/// Built-in source clause for a delayed, repeating native general waveform.
pub const NATIVE_TRAPEZOID_CLAUSE: &str = "TIARA_TRAPEZOID";
/// Built-in PWL source clause for native jumps and shifted repeat cycles.
pub const NATIVE_PWL_CLAUSE: &str = "TIARA_PWL";
/// A reference to the deck's typed Interpreter inputs. The source text
/// never becomes executable SPICE, even if it contains newlines.
pub const NATIVE_SIGNAL_CLAUSE: &str = "TIARA_SIGNAL";
/// Internal startup-only voltage constraint used by native Initial Condition parts.
pub const NATIVE_INITIAL_VOLTAGE: &str = ".TIARA_INITIAL";
/// Internal convergence hint used by native Nodeset parts.
pub const NATIVE_NODESET: &str = ".TIARA_NODESET";

/// How a frequency sweep is spaced.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Sweep {
    /// So many points per decade, which is what a Bode plot wants.
    #[default]
    Decade,
    /// So many per octave.
    Octave,
    /// So many in all, evenly spaced.
    Linear,
}

impl Sweep {
    /// The word SPICE writes for it.
    #[must_use]
    pub const fn word(self) -> &'static str {
        match self {
            Self::Decade => "DEC",
            Self::Octave => "OCT",
            Self::Linear => "LIN",
        }
    }
}

/// How capacitor voltages and inductor currents start a transient run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransientInitialState {
    /// Solve the DC operating point before the first time step.
    OperatingPoint,
    /// Skip the operating point and use the initial values on capacitor and inductor cards.
    Saved,
    /// Start all storage at zero and skip the DC operating point.
    Zero,
}

/// One linear source range in a DC request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DcSweepRange {
    pub source: String,
    pub from: String,
    pub to: String,
    pub step: String,
}

impl DcSweepRange {
    /// The ordinary DC request for this range.
    #[must_use]
    pub fn analysis(&self) -> Analysis {
        Analysis::DcSweep {
            source: self.source.clone(),
            from: self.from.clone(),
            to: self.to.clone(),
            step: self.step.clone(),
        }
    }
}

/// What a simulator is being asked to work out.
///
/// One directive line each, in the form every SPICE has read since
/// Berkeley. The numbers are written as they are given - a value such as
/// `1meg` or `10u` is what the user typed, and SPICE reads the suffixes
/// itself, so nothing is converted on the way through and nothing is lost
/// to rounding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Analysis {
    /// Where the circuit settles with nothing changing. `.OP`
    OperatingPoint,
    /// How it behaves over time. `.TRAN <step> <stop> <start>`
    Transient {
        step: String,
        stop: String,
        start: String,
    },
    /// A transient with a storage initialization policy and optional integration choice.
    TransientConfigured {
        step: String,
        stop: String,
        start: String,
        max_step: Option<String>,
        initial_state: TransientInitialState,
        integration: Option<TransientIntegration>,
    },
    /// How it behaves with frequency. `.AC <sweep> <points> <from> <to>`
    Ac {
        sweep: Sweep,
        points: u32,
        from: String,
        to: String,
    },
    /// What happens as a source is swept. `.DC <source> <from> <to> <step>`
    DcSweep {
        source: String,
        from: String,
        to: String,
        step: String,
    },
    /// Repeat the main sweep at each value of a second source.
    DcNested {
        main: DcSweepRange,
        nested: DcSweepRange,
    },
}

impl Analysis {
    /// Integration requested in addition to the time directive.
    #[must_use]
    pub const fn transient_integration(&self) -> Option<TransientIntegration> {
        match self {
            Self::TransientConfigured { integration, .. } => *integration,
            _ => None,
        }
    }

    /// The directive line, as a simulator reads it.
    #[must_use]
    pub fn directive(&self) -> String {
        tiara_format_spice::Analysis::from(self).to_string()
    }
}

/// One immutable circuit snapshot shared by all programmed sources in a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NativePrograms {
    pub sources: BTreeMap<String, String>,
    pub inputs: crate::schematic_document::values::SignalInputs,
}

/// A circuit as a simulator is given it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Netlist {
    /// The title line, which is what the circuit is called.
    pub title: String,
    /// Circuit cards, including auxiliary elements for component models.
    pub lines: Vec<String>,
    /// Runtime selection for catalogue includes generated by the compiler.
    pub catalogue: CatalogueBindings,
    /// Generated source references excluded from excitation plots. These
    /// sources remain present in both the electrical solve and SPICE export.
    pub hidden_excitations: BTreeSet<String>,
    pub programs: Option<std::sync::Arc<NativePrograms>>,
    /// The parts that were written without something they need.
    ///
    /// A netlist that is missing a value is still a netlist, and saying so
    /// is better than either inventing a value or refusing to write.
    pub wanting: Vec<String>,
    /// What the simulator is being asked for, where anything is.
    ///
    /// A netlist with none is a description of a circuit and not a request
    /// to work anything out, which is what `File > Export` wants and what
    /// a syntax check reads.
    pub asking: Option<Analysis>,
}

impl Netlist {
    fn refused(title: &str, asking: Option<Analysis>, error: String) -> Self {
        Self {
            title: title.to_owned(),
            wanting: vec![error],
            asking,
            ..Self::default()
        }
    }

    /// The whole netlist as text, ready to be written or handed on.
    #[must_use]
    pub fn to_text(&self) -> String {
        file::deck(self).render()
    }

    /// Whether anything was written at all.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.lines.is_empty()
    }
}

/// Writes a document out as a netlist.
#[must_use]
pub fn of(document: &Document, title: &str) -> Netlist {
    compile(document, title, None, None, None, CompileOptions::default())
}

/// Apply the active circuit's `TR_Mode` choice to a temporary transient deck.
/// The saved macro body and its declaration remain unchanged.
///
/// # Errors
/// Rejects selection without an explicit model parameter or invalid model bindings.
pub fn transient_model_deck(
    document: &Document,
    title: &str,
    switching: bool,
) -> Result<Netlist, String> {
    if switching && !has_transient_model(document) {
        return Err(
            "Use switch model requires a placed SPICE macro with a binary TR_Mode parameter."
                .into(),
        );
    }
    let options = CompileOptions {
        switching: Some(switching),
        ..CompileOptions::default()
    };
    let deck = compile(document, title, None, None, None, options);
    if !deck.wanting.is_empty() {
        return Err(deck.wanting.join("\n"));
    }
    Ok(deck)
}

/// Builds the circuit cards for the SPICE editor's validated command batch.
/// The caller supplies the analysis requests decoded from the editor rows.
#[must_use]
pub fn for_spice_command_execution(document: &Document, title: &str) -> Netlist {
    compile(
        document,
        title,
        None,
        None,
        None,
        CompileOptions::spice_editor(),
    )
}

/// Builds the SPICE editor deck with temporary global parameter values.
/// Keys in `globals` are the lowercase names of declared parameters.
#[must_use]
pub fn for_spice_command_case(
    document: &Document,
    title: &str,
    globals: BTreeMap<String, f64>,
) -> Netlist {
    let case = crate::schematic_file::parameter_steps::Case {
        globals,
        ..Default::default()
    };
    if document.native_source().is_some() {
        return native_command_case(document, title, Analysis::OperatingPoint, None, Some(&case))
            .unwrap_or_else(|error| Netlist {
                title: title.to_owned(),
                wanting: vec![error],
                ..Netlist::default()
            });
    }
    compile(
        document,
        title,
        None,
        None,
        Some(&case),
        CompileOptions::spice_editor(),
    )
}

/// Compiles one validated temporary command with the native model and source
/// settings for this analysis. DC sweeps and noise use the bias deck.
///
/// # Errors
/// Reports an unsupported native representation or unresolved electrical model.
pub fn native_command_deck(
    document: &Document,
    title: &str,
    analysis: Analysis,
    source_directory: Option<&Path>,
) -> Result<Netlist, String> {
    native_command_case(document, title, analysis, source_directory, None)
}

fn native_command_case(
    document: &Document,
    title: &str,
    analysis: Analysis,
    source_directory: Option<&Path>,
    case: Option<&crate::schematic_file::parameter_steps::Case>,
) -> Result<Netlist, String> {
    let settings = crate::schematic_file::spice_command_settings(document)?;
    let analysis = match analysis {
        Analysis::Transient { .. } | Analysis::TransientConfigured { .. } => {
            transient_request_with_max_step(analysis, settings.transient_max_step)?
        }
        Analysis::OperatingPoint | Analysis::Ac { .. } => analysis,
        Analysis::DcSweep { .. } | Analysis::DcNested { .. } => {
            return Err("Native DC command sweeps require a bias deck.".into());
        }
    };
    compile_native_deck(
        document,
        title,
        analysis,
        None,
        settings.shunt_conductance,
        case,
        CompileOptions {
            source_directory,
            ..CompileOptions::spice_editor()
        },
    )
}

#[derive(Clone, Copy, Default)]
struct CompileOptions<'a> {
    switching: Option<bool>,
    user_catalogue: Option<&'a Path>,
    source_directory: Option<&'a Path>,
    installation: Option<&'a Path>,
    editor_supplies_directives: bool,
}

impl CompileOptions<'_> {
    fn spice_editor() -> Self {
        Self {
            editor_supplies_directives: true,
            ..Self::default()
        }
    }
}

fn bindings_for_case(
    document: &Document,
    case: Option<&crate::schematic_file::parameter_steps::Case>,
) -> Result<crate::global_parameters::Bindings, String> {
    let mut bindings = crate::global_parameters::Bindings::new(&document.global_parameters().rows)
        .map_err(|why| why.to_string())?;
    if let Some(case) = case {
        bindings.apply_overrides(&case.globals);
    }
    Ok(bindings)
}

fn case_parameters(
    document: &Document,
    case: Option<&crate::schematic_file::parameter_steps::Case>,
) -> Result<(crate::global_parameters::Bindings, f64), String> {
    Ok((
        bindings_for_case(document, case)?,
        crate::schematic_file::ambient_temperature(document)?,
    ))
}

/// AC and operating point decks omit startup values. Check the original
/// document before a passive instrument assumes zero stored energy.
///
/// # Errors
/// Refuses unresolved startup expressions and nonzero stored voltage/current.
pub fn require_discharged(document: &Document) -> Result<(), String> {
    let bindings = bindings_for_case(document, None)?;
    for part in document.parts() {
        if fault_model(document, part).is_none()
            && part
                .saved_storage_initial_value(&bindings)?
                .is_some_and(|value| value != 0.0)
        {
            return Err(format!(
                "Clear the saved initial condition on {} before testing",
                part.label
            ));
        }
    }
    Ok(())
}

fn skip_non_electrical(
    document: &Document,
    part: &Part,
    nets: &[Net],
    wanting: &mut Vec<String>,
) -> bool {
    if part.hidden || crate::draft_symbols::is_bench_instrument(part) {
        return true;
    }
    if document.is_jumper(part) || document.is_power_marker(part) {
        if let Err(reason) = netlist::validate_jumper(part, nets) {
            wanting.push(reason);
        }
        return true;
    }
    library::excluded(part)
}

fn compile(
    document: &Document,
    title: &str,
    analysis: Option<Analysis>,
    transfer_input: Option<Id>,
    case: Option<&crate::schematic_file::parameter_steps::Case>,
    options: CompileOptions<'_>,
) -> Netlist {
    let (bindings, ambient) = match case_parameters(document, case) {
        Ok(values) => values,
        Err(error) => return Netlist::refused(title, analysis, error),
    };
    let nets = netlist::nets(document);
    let numbers = number_the_nodes(document, &nets);

    let mut lines = Vec::new();
    let mut wanting = connection_errors(document, &nets, options.editor_supplies_directives);
    let excitation = native::Excitation::new(analysis.as_ref(), transfer_input);
    let mut environment = native::Environment::new(
        document,
        excitation,
        &bindings,
        ambient,
        case,
        options.source_directory,
    );
    let mut names = draft_references(document, &environment.references);
    let mut instances = Vec::new();

    let mut models = catalogue::Models::at(options.installation, options.user_catalogue);
    for part in document.parts() {
        if skip_non_electrical(document, part, &nets, &mut wanting) {
            continue;
        }
        if part.kind == "Macro" || document.macro_body(part.id).is_some() {
            match macros::expand(
                document,
                part,
                &nets,
                &numbers,
                &bindings,
                &mut names,
                options.switching,
            ) {
                Ok(cards) => instances.extend(cards),
                Err(why) => wanting.push(format!("{}: {why}", part.label)),
            }
            continue;
        }
        if append_measurement(
            document,
            part,
            &nets,
            &numbers,
            &mut names,
            &mut lines,
            &mut wanting,
        ) {
            continue;
        }
        if resistive::has_track(document, part) {
            match resistive::legs(part, &nets, &numbers, &mut names, &bindings) {
                Ok(legs) => lines.extend(legs),
                Err(why) => wanting.push(format!("{}: {why}", part.label)),
            }
            continue;
        }
        if let Some(class) = document.native_component_class(part.id) {
            if let Err(reason) = native::append(
                class,
                part,
                &nets,
                &numbers,
                &mut names,
                &mut lines,
                &mut environment,
            ) {
                wanting.push(reason);
            }
            continue;
        }
        if let Some(identity) = &part.catalogue {
            match models.cards(part, identity, &nets, &numbers, &mut names) {
                Ok(cards) => lines.extend(cards),
                Err(reason) => wanting.push(reason),
            }
            continue;
        }
        append_draft_part(
            part,
            &nets,
            &numbers,
            &mut lines,
            &mut wanting,
            &environment,
            &mut names,
        );
    }
    // Keep source current ordinals stable for sheet instruments.
    lines.extend(instances);
    draft_shunt(document, &mut lines, &mut wanting);
    let catalogue = models.prepend_includes(&mut lines);

    Netlist {
        title: title.to_owned(),
        lines,
        catalogue,
        hidden_excitations: hidden_excitations(document, &environment.references),
        programs: environment.into_programs(),
        wanting,
        asking: analysis,
    }
}

fn hidden_excitations(document: &Document, references: &BTreeMap<Id, String>) -> BTreeSet<String> {
    use crate::schematic_file::NativeLinearModel;
    document
        .parts()
        .iter()
        .filter_map(|part| {
            let Some(Ok(NativeLinearModel::Generator(model))) = &part.native_linear_model else {
                return None;
            };
            if part.hidden || model.display_signal {
                return None;
            }
            references.get(&part.id).cloned()
        })
        .collect()
}

fn draft_shunt(document: &Document, lines: &mut Vec<String>, wanting: &mut Vec<String>) {
    if let Some(parameters) = &document.draft_analysis_parameters {
        let shunt = parameters.shunt_conductance();
        if !(0.0..=1000.0).contains(&shunt) {
            wanting.push(format!("Saved Shunt conductance is not valid ({shunt} S)."));
        } else if shunt > 0.0 {
            native::append_shunt(lines, shunt);
        }
    }
}

fn connection_errors(
    document: &Document,
    nets: &[Net],
    editor_supplies_directives: bool,
) -> Vec<String> {
    let mut wanting = missing_supply_messages(document, nets);
    wanting.extend(document.virtual_connection_errors());
    if !editor_supplies_directives && document.has_spice_command_data() {
        wanting.push(crate::spice_commands::PROCESSING_UNSUPPORTED.to_owned());
    }
    wanting
}

fn missing_supply_messages(document: &Document, nets: &[Net]) -> Vec<String> {
    netlist::missing_supplies(document, nets)
        .into_iter()
        .filter(|(part, _)| !library::excluded(part))
        .map(|(part, pin)| {
            format!(
                "{} pad {} has no wired {} supply",
                part.label, pin.number, pin.name
            )
        })
        .collect()
}

fn draft_references(document: &Document, references: &BTreeMap<Id, String>) -> BTreeSet<String> {
    document
        .parts()
        .iter()
        .filter(|part| {
            !part.hidden
                && part.catalogue.is_none()
                && !document.is_jumper(part)
                && part
                    .registry
                    .as_ref()
                    .and_then(crate::component_registry::Identity::linear_model)
                    .is_none()
                && document.native_component_class(part.id).is_none()
        })
        .map(|part| {
            references
                .get(&part.id)
                .unwrap_or(&part.label)
                .to_ascii_uppercase()
        })
        .collect()
}

/// Independent DC sweep targets, named exactly as the netlist compiler names
/// their source cards. A meter or an unrelated part can also have a V/I label.
#[must_use]
pub fn independent_sources(document: &Document) -> Vec<String> {
    let references = element_references(document);
    let mut names = BTreeSet::new();
    for part in document.parts() {
        if part.hidden
            || document.is_jumper(part)
            || (part.catalogue.is_none() && part.pins.len() != 2)
            || document.macro_body(part.id).is_some()
        {
            continue;
        }
        if part.catalogue.is_some() {
            names.extend(library::target(part, &['V', 'I']));
            continue;
        }
        if let Some(name) = references.get(&part.id)
            && name.starts_with(['V', 'v', 'I', 'i'])
        {
            names.insert(name.clone());
        }
    }
    names.into_iter().collect()
}

fn append_draft_part(
    part: &crate::schematic_document::Part,
    nets: &[Net],
    numbers: &BTreeMap<u32, String>,
    lines: &mut Vec<String>,
    wanting: &mut Vec<String>,
    environment: &native::Environment<'_>,
    names: &mut BTreeSet<String>,
) {
    let bindings = environment.bindings;
    let name = environment.references.get(&part.id).unwrap_or(&part.label);
    if let Some(identity) = &part.registry {
        match registry::card(part, identity, nets, numbers, bindings, names) {
            Ok(Some(line)) => lines.push(line),
            Ok(None) => {}
            Err(reason) => wanting.push(format!("{name}: {reason}")),
        }
        return;
    }
    if is_ground(&part.kind) || name.is_empty() {
        return;
    }
    if part.pins.is_empty() {
        wanting.push(format!("{name} has no verified pin geometry"));
        return;
    }

    let (nodes, loose) = nodes_of(part, nets, numbers);
    if nodes.is_empty() {
        wanting.push(format!("{name} joins nothing"));
        return;
    }
    for pin in loose {
        wanting.push(format!("{name} pin {pin} joins nothing"));
    }

    let mut line = name.clone();
    for node in &nodes {
        line.push(' ');
        line.push_str(node);
    }
    if part.value.is_empty() {
        wanting.push(format!("{name} has no value"));
    } else {
        if name.starts_with(['D', 'd']) {
            wanting.push(format!("{name}: diode model {} is not resolved; model-card simulation is not supported yet", part.value));
        }
        // Keep the unresolved card in the deck for editors and callers that
        // inspect or solve the raw SPICE text.
        let value = draft_value(part, bindings).unwrap_or_else(|error| {
            wanting.push(format!("{name}: {error}"));
            std::borrow::Cow::Borrowed(&part.value)
        });
        line.push(' ');
        line.push_str(&value);
    }
    lines.push(line);
}

fn draft_value<'a>(
    part: &'a crate::schematic_document::Part,
    bindings: &crate::global_parameters::Bindings,
) -> Result<std::borrow::Cow<'a, str>, String> {
    let text = part.value.trim();
    let source = matches!(part.kind.as_str(), "V" | "I" | "VS" | "IS" | "VG" | "IG");
    let nominal = source || matches!(part.kind.as_str(), "R" | "C" | "L");
    if !nominal
        || tiara_formats::numeric_format::parse_engineering_number(text).is_ok()
        || (source && is_source_clause(text))
    {
        return Ok(std::borrow::Cow::Borrowed(&part.value));
    }
    bindings
        .evaluate(text)
        .map(|value| std::borrow::Cow::Owned(format!("{value:e}")))
}

/// Whether a draft source value is a SPICE clause rather than a scalar expression.
#[must_use]
pub fn is_source_clause(text: &str) -> bool {
    let mut fields = text.split(|character: char| character.is_whitespace() || character == '(');
    let first = fields.next().unwrap_or_default();
    let Some(next) = fields.find(|field| !field.is_empty()) else {
        return false;
    };
    let keyword = if tiara_formats::numeric_format::parse_engineering_number(first).is_ok() {
        next
    } else {
        first
    };
    matches!(
        keyword.to_ascii_uppercase().as_str(),
        "AC" | "DC"
            | "PULSE"
            | "PWL"
            | "SIN"
            | "SINE"
            | "EXP"
            | "SFAM"
            | "SFFM"
            | "AM"
            | "TRNOISE"
            | "TRRANDOM"
    )
}

/// Prepares a DC operating-point deck from verified native linear parts and
/// the operating conditions saved with the TSC.
///
/// # Errors
/// Names unsupported saved settings, missing native classes or incomplete
/// electrical models before returning an executable deck.
pub fn native_operating_point(document: &Document, title: &str) -> Result<Netlist, String> {
    native_deck(document, title, Analysis::OperatingPoint, None)
}

/// Prepares a transient deck with verified native parts and source waveforms.
///
/// # Errors
/// Refuses a non-transient request or an unsupported native model or setting.
pub fn native_transient(
    document: &Document,
    title: &str,
    analysis: Analysis,
) -> Result<Netlist, String> {
    native_transient_in(document, title, analysis, None)
}

/// Prepares native transient analysis with the directory used for relative
/// waveform references. Byte-only circuits can supply no directory.
///
/// # Errors
/// Refuses a non-transient request or an unsupported native model or setting,
/// and names any source whose external waveform cannot be resolved.
pub fn native_transient_in(
    document: &Document,
    title: &str,
    analysis: Analysis,
    source_directory: Option<&Path>,
) -> Result<Netlist, String> {
    if !matches!(
        analysis,
        Analysis::Transient { .. } | Analysis::TransientConfigured { .. }
    ) {
        return Err("A native transient deck requires a transient request.".into());
    }
    let settings = crate::schematic_file::operating_point_settings(document)?;
    let analysis = transient_request_with_max_step(analysis, settings.transient_max_step)?;
    compile_native_deck(
        document,
        title,
        analysis,
        None,
        settings.shunt_conductance,
        None,
        CompileOptions {
            source_directory,
            ..CompileOptions::default()
        },
    )
}

/// Applies the current draft circuit's saved transient integration ceiling.
///
/// # Errors
/// Reports a malformed or non-positive saved ceiling.
pub fn draft_transient_request(
    document: &Document,
    analysis: Analysis,
) -> Result<Analysis, String> {
    let ceiling = document
        .draft_analysis_parameters
        .as_ref()
        .and_then(crate::schematic_file::NativeAnalysisParameterRecord::transient_max_step);
    transient_request_with_max_step(analysis, ceiling)
}

fn transient_request_with_max_step(
    analysis: Analysis,
    saved: Option<f64>,
) -> Result<Analysis, String> {
    // An explicit .TRAN ceiling overrides the parameter record (FUN_014e45d0).
    if matches!(
        analysis,
        Analysis::TransientConfigured {
            max_step: Some(_),
            ..
        }
    ) {
        return Ok(analysis);
    }
    let Some(ceiling) = saved.filter(|value| value.to_bits() != 1e10_f64.to_bits()) else {
        return Ok(analysis);
    };
    if !ceiling.is_finite() || ceiling <= 0.0 {
        return Err(format!(
            "Saved TR maximum time step must be finite and positive ({ceiling} s)."
        ));
    }
    let (interval, end_time, display_start, initial_state, integration) = match analysis {
        Analysis::Transient { step, stop, start } => (
            step,
            stop,
            start,
            TransientInitialState::OperatingPoint,
            None,
        ),
        Analysis::TransientConfigured {
            step,
            stop,
            start,
            initial_state,
            integration,
            ..
        } => (step, stop, start, initial_state, integration),
        _ => return Ok(analysis),
    };
    Ok(Analysis::TransientConfigured {
        step: interval,
        stop: end_time,
        start: display_start,
        max_step: Some(ceiling.to_string()),
        initial_state,
        integration,
    })
}

/// Prepares a native linear AC deck using TINA's default cosine phasor basis.
///
/// # Errors
/// Refuses a non-AC request or an unsupported native model, source or setting.
pub fn native_ac(document: &Document, title: &str, analysis: Analysis) -> Result<Netlist, String> {
    if !matches!(analysis, Analysis::Ac { .. }) {
        return Err("A native AC deck requires an AC request.".into());
    }
    native_deck(document, title, analysis, None)
}

/// Suggests a nodal test frequency when the saved harmonic sources agree.
#[must_use]
pub fn native_harmonic_frequency(document: &Document) -> Option<f64> {
    native_phasor_frequency(document).ok()
}

/// Prepares the edited generator as a transient source for the Properties preview.
///
/// The returned range covers the signal event or one period, and the unit is
/// the source's voltage or current unit.
///
/// # Errors
/// Reports an unavailable generator, unresolved assignments or invalid waveform.
pub fn native_generator_preview_source(
    document: &Document,
    id: Id,
    bias: &str,
    signal: &crate::schematic_file::GeneratorSignal,
) -> Result<(String, [f64; 2], &'static str), String> {
    native_generator_preview_source_in(document, id, bias, signal, None)
}

/// Prepares a draft source preview, resolving files from the circuit directory.
///
/// # Errors
/// Reports an unavailable generator, unresolved assignments or invalid waveform.
pub fn native_generator_preview_source_in(
    document: &Document,
    id: Id,
    bias: &str,
    signal: &crate::schematic_file::GeneratorSignal,
    source_directory: Option<&Path>,
) -> Result<(String, [f64; 2], &'static str), String> {
    let preview = native_generator_preview(document, id, bias, signal, source_directory)?;
    if preview.program.is_some() {
        return Err("Signal(t) needs a bound Interpreter program.".into());
    }
    Ok((preview.line, preview.window, preview.unit))
}

/// Transient source and plotting range for a native generator draft.
pub struct NativeGeneratorPreview {
    pub line: String,
    pub window: [f64; 2],
    pub unit: &'static str,
    pub wav_channels: Option<u16>,
    /// Program source, DC level and requested preview interval count.
    pub program: Option<(String, f64, u32)>,
}

/// Prepares a draft source and any WAV channel metadata for a preview.
///
/// # Errors
/// Reports an unavailable generator, unresolved assignments or invalid waveform.
pub fn native_generator_preview(
    document: &Document,
    id: Id,
    bias: &str,
    signal: &crate::schematic_file::GeneratorSignal,
    source_directory: Option<&Path>,
) -> Result<NativeGeneratorPreview, String> {
    native::preview_source(document, id, bias, signal, source_directory)
}

/// Resolves the active schematic's common nonzero harmonic generator frequency.
///
/// # Errors
/// Names invalid harmonic fields, conflicting generators, or a missing frequency.
pub fn native_phasor_frequency(document: &Document) -> Result<f64, String> {
    use crate::global_parameters::Bindings;
    use crate::schematic_file::{GeneratorWaveform, NativeLinearModel};

    let bindings =
        Bindings::new(&document.global_parameters().rows).map_err(|why| why.to_string())?;
    let mut reference: Option<(&str, f64)> = None;
    for part in document.parts().iter().filter(|part| !part.hidden) {
        let Some(Ok(NativeLinearModel::Generator(model))) = &part.native_linear_model else {
            continue;
        };
        if !model.is_harmonic() || fault_model(document, part).is_some() {
            continue;
        }
        let GeneratorWaveform::Sinusoidal {
            frequency,
            amplitude,
            ..
        } = model
            .waveform(&bindings)
            .map_err(|why| format!("{}: {why}", part.label))?
        else {
            continue;
        };
        if amplitude == 0.0 {
            continue;
        }
        if let Some((source, first)) = reference {
            if frequency.to_bits() != first.to_bits() {
                return Err(format!(
                    "{}: generator frequency differs from {source}.",
                    part.label
                ));
            }
        } else {
            reference = Some((&part.label, frequency));
        }
    }
    reference
        .map(|(_, frequency)| frequency)
        .ok_or_else(|| "Phasor Diagram needs a sinusoidal generator with a saved frequency.".into())
}

fn native_deck(
    document: &Document,
    title: &str,
    analysis: Analysis,
    transfer_input: Option<Id>,
) -> Result<Netlist, String> {
    let settings = crate::schematic_file::operating_point_settings(document)?;
    compile_native_deck(
        document,
        title,
        analysis,
        transfer_input,
        settings.shunt_conductance,
        None,
        CompileOptions::default(),
    )
}

fn compile_native_deck(
    document: &Document,
    title: &str,
    analysis: Analysis,
    transfer_input: Option<Id>,
    shunt_conductance: f64,
    case: Option<&crate::schematic_file::parameter_steps::Case>,
    options: CompileOptions<'_>,
) -> Result<Netlist, String> {
    if let Some(part) = document.parts().iter().find(|part| {
        !part.hidden
            && part.catalogue.is_none()
            && !document.is_jumper(part)
            && document.native_component_class(part.id).is_none()
    }) {
        return Err(format!(
            "{} has no verified native simulation class.",
            part.label
        ));
    }
    let mut deck = compile(
        document,
        title,
        Some(analysis),
        transfer_input,
        case,
        options,
    );
    if !deck.wanting.is_empty() {
        return Err(deck.wanting.join("\n"));
    }
    if shunt_conductance > 0.0 {
        native::append_shunt(&mut deck.lines, shunt_conductance);
    }
    Ok(deck)
}

/// A voltage probe measures the positive node relative to its reference.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoltageOutput {
    pub name: String,
    pub node: String,
    pub reference: String,
}

impl VoltageOutput {
    fn named(label: &str, node: String, reference: String) -> Self {
        let mut output = Self {
            name: label.into(),
            node,
            reference,
        };
        if output.name.is_empty() {
            output.name = output.expression();
        }
        output
    }

    #[must_use]
    pub fn expression(&self) -> String {
        if self.reference == GROUND {
            format!("V({})", self.node)
        } else {
            format!("V({},{})", self.node, self.reference)
        }
    }
}

/// Resolves an explicit SPICE command's voltage terminals on the active sheet.
///
/// # Errors
/// Names unknown or ambiguous terminals.
pub fn command_voltage_output(
    document: &Document,
    positive: &str,
    reference: Option<&str>,
) -> Result<VoltageOutput, String> {
    let nets = netlist::nets(document);
    let numbers = number_the_nodes(document, &nets);
    let electrical_parts: BTreeSet<_> = document
        .parts()
        .iter()
        .filter(|part| {
            !part.hidden
                && !part.label.is_empty()
                && !document.is_power_marker(part)
                && !is_ground(&part.kind)
                && !matches!(
                    measurement_code(document, part),
                    Some(VOLTAGE_PIN | VOLTMETER | OHMMETER | IMPEDANCE_METER)
                )
        })
        .map(|part| part.id)
        .collect();
    let connected = nets.iter().filter(|net| {
        !net.is_a_bus
            && net
                .pins
                .iter()
                .any(|(part, _)| electrical_parts.contains(part))
    });
    let resolve = |terminal: &str| {
        if terminal == GROUND {
            return Ok(GROUND.to_owned());
        }
        let aliases: Vec<_> = document
            .wires()
            .iter()
            .filter(|wire| {
                wire.kind == WireKind::Wire
                    && wire
                        .identifier
                        .as_ref()
                        .is_some_and(|identifier| identifier.name.eq_ignore_ascii_case(terminal))
            })
            .map(|wire| wire.from)
            .collect();
        let mut matches = BTreeSet::new();
        for net in connected.clone() {
            let Some(number) = numbers.get(&net.number) else {
                continue;
            };
            if number == terminal {
                return Ok(number.clone());
            }
            if aliases.iter().any(|&point| net.holds(point)) {
                matches.insert(number);
            }
        }
        let mut matches = matches.into_iter();
        match (matches.next(), matches.next()) {
            (Some(number), None) => Ok(number.clone()),
            (None, _) => Err(format!(
                "Node {terminal:?} is not connected to the circuit."
            )),
            _ => Err(format!(
                "Node {terminal:?} matches more than one circuit net."
            )),
        }
    };
    let reference = reference.unwrap_or(GROUND);
    let label = if reference == GROUND {
        format!("V({positive})")
    } else {
        format!("V({positive},{reference})")
    };
    Ok(VoltageOutput {
        name: label,
        node: resolve(positive)?,
        reference: resolve(reference)?,
    })
}

enum VoltageProbe {
    Pin,
    Meter,
}

fn voltage_probe(
    document: &Document,
    part: &crate::schematic_document::Part,
) -> Option<VoltageProbe> {
    match measurement_code(document, part)? {
        VOLTAGE_PIN => Some(VoltageProbe::Pin),
        VOLTMETER => Some(VoltageProbe::Meter),
        _ => None,
    }
}

fn measurement_code(document: &Document, part: &crate::schematic_document::Part) -> Option<u16> {
    use crate::stock_components::{
        CURRENT_ARROW, VOLTAGE_TAP, code_for_draft, code_for_native_tag,
    };

    if part.catalogue.is_some() {
        return None;
    }
    let code = if let Some(tag) = document.native_component_class(part.id) {
        code_for_native_tag(tag)
    } else if let Some(registry) = &part.registry {
        // Stock voltmeters and pins are the AnaComps registry handlers.
        let code = u16::try_from(registry.code).ok()?;
        let expected = match code {
            VOLTAGE_TAP => "TVoltageTap",
            CURRENT_ARROW => "TCurrentArrow",
            VOLTAGE_PIN => "TVoltagePin",
            VOLTMETER => "TVoltageMeter",
            AMMETER => "TAmperMeter",
            POWER_METER => "TPowerMeter",
            OHMMETER | IMPEDANCE_METER => "TImpedanceMeter",
            _ => return None,
        };
        if !registry.handler.eq_ignore_ascii_case(expected)
            || !registry
                .library
                .rsplit(['/', '\\'])
                .next()
                .is_some_and(|library| library.eq_ignore_ascii_case("AnaComps.dll"))
        {
            return None;
        }
        Some(code)
    } else {
        code_for_draft(&part.kind)
    }?;
    // The open tap never loads its two nodes. The current arrow is a
    // series branch from terminal 1 to terminal 2. Require the actual
    // terminal identities before reusing the existing meter equations.
    let names = || part.pins.iter().map(|pin| pin.name.as_str());
    match code {
        VOLTAGE_TAP => (names().eq(["+", "-"]) || names().eq(["-", "+"])).then_some(VOLTMETER),
        CURRENT_ARROW => names().eq(["1", "2"]).then_some(AMMETER),
        other => Some(other),
    }
}

/// Whether draft component identities allow entering nodal analysis.
/// Wiring and values are still validated by the solver at execution.
#[must_use]
pub fn supports_draft_nodal(document: &Document) -> bool {
    document
        .parts()
        .iter()
        .filter(|part| !part.hidden)
        .all(|part| {
            document.native_component_class(part.id).is_none()
                && part.catalogue.as_ref().is_none_or(|identity| {
                    matches!(
                        identity.kind,
                        crate::device_catalogue::Kind::Model
                            | crate::device_catalogue::Kind::Subcircuit
                    )
                })
                && (part.registry.is_none() || measurement_code(document, part).is_some())
        })
}

/// Electrical quantity selected by clicking a stock meter.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MeterBinding {
    Voltage(VoltageOutput),
    Current {
        name: String,
        branch: String,
    },
    Power {
        voltage: VoltageOutput,
        branch: String,
    },
    Impedance(ImpedancePort),
}

/// Resolves a picked stock meter using the same terminal order and
/// electrical numbering as the solver deck.
#[must_use]
pub fn meter_at(document: &Document, id: Id) -> Option<Result<MeterBinding, String>> {
    let part = document
        .parts()
        .iter()
        .find(|part| part.id == id && !part.hidden)?;
    let kind = measurement_code(document, part)?;
    if !matches!(
        kind,
        VOLTAGE_PIN | VOLTMETER | AMMETER | POWER_METER | OHMMETER | IMPEDANCE_METER
    ) {
        return None;
    }
    let nets = netlist::nets(document);
    let numbers = number_the_nodes(document, &nets);
    Some(meter_binding(part, kind, &nets, &numbers))
}

fn meter_binding(
    part: &Part,
    kind: u16,
    nets: &[Net],
    numbers: &BTreeMap<u32, String>,
) -> Result<MeterBinding, String> {
    match kind {
        AMMETER => match meter_branch(part, false, nets, numbers) {
            Ok(Some((branch, _))) => Ok(MeterBinding::Current {
                name: part.label.clone(),
                branch,
            }),
            Ok(None) => Err(format!("Ammeter {} is bypassed by its wiring.", part.label)),
            Err(reason) => Err(reason),
        },
        POWER_METER => power_binding(part, nets, numbers),
        OHMMETER | IMPEDANCE_METER => {
            impedance_port(part, kind, nets, numbers).map(MeterBinding::Impedance)
        }
        _ => voltage_output(part, kind == VOLTAGE_PIN, nets, numbers).map(MeterBinding::Voltage),
    }
}

/// Resolves the schematic's named voltage, current, power and impedance phasors.
///
/// # Errors
/// Names malformed or disconnected measurement outputs.
pub fn phasor_meters(document: &Document) -> Result<Vec<MeterBinding>, String> {
    let nets = netlist::nets(document);
    let numbers = number_the_nodes(document, &nets);
    let mut meters: Vec<_> = marker_voltage_outputs(document, &nets, &numbers)?
        .into_iter()
        .map(MeterBinding::Voltage)
        .collect();
    for part in document.parts().iter().filter(|part| !part.hidden) {
        if let Some(
            kind @ (VOLTAGE_PIN | VOLTMETER | AMMETER | POWER_METER | OHMMETER | IMPEDANCE_METER),
        ) = measurement_code(document, part)
        {
            meters.push(meter_binding(part, kind, &nets, &numbers)?);
        }
    }
    Ok(meters)
}

/// A paired impedance port. A verified terminal without a wire has no node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImpedancePort {
    pub name: String,
    pub terminals: [Option<String>; 2],
    /// Only the ohmmeter supplies a DC resistance test.
    pub supports_dc: bool,
}

/// Valid impedance ports in the same electrical numbering as the deck.
#[must_use]
pub fn impedance_ports(document: &Document) -> Vec<(Id, ImpedancePort)> {
    impedance_candidates(document)
        .into_iter()
        .flatten()
        .collect()
}

/// Resolve every impedance meter before driving a shared circuit.
///
/// # Errors
/// Refuses unverifiable terminals so a competing test source cannot be omitted.
pub fn checked_impedance_ports(document: &Document) -> Result<Vec<(Id, ImpedancePort)>, String> {
    impedance_candidates(document).into_iter().collect()
}

fn impedance_candidates(document: &Document) -> Vec<Result<(Id, ImpedancePort), String>> {
    let meters: Vec<_> = document
        .parts()
        .iter()
        .filter(|part| !part.hidden)
        .filter_map(|part| match measurement_code(document, part)? {
            kind @ (OHMMETER | IMPEDANCE_METER) => Some((part, kind)),
            _ => None,
        })
        .collect();
    if meters.is_empty() {
        return Vec::new();
    }
    let nets = netlist::nets(document);
    let numbers = number_the_nodes(document, &nets);
    meters
        .into_iter()
        .map(|(part, kind)| impedance_port(part, kind, &nets, &numbers).map(|port| (part.id, port)))
        .collect()
}

fn impedance_port(
    part: &crate::schematic_document::Part,
    kind: u16,
    nets: &[Net],
    numbers: &BTreeMap<u32, String>,
) -> Result<ImpedancePort, String> {
    let name = if part.label.is_empty() {
        "Impedance meter"
    } else {
        &part.label
    };
    let places = part.pin_places();
    let [(first, a), (second, b)] = places.as_slice() else {
        return Err(format!("{name} needs two verified terminals."));
    };
    let terminal = |label, at| {
        let net = nets.iter().find(|net| net.holds_pin(at, part.id, label));
        if net.is_some_and(|net| net.is_a_bus) {
            return Err(format!("{name} terminal {label} connects to a bus."));
        }
        Ok(net.and_then(|net| numbers.get(&net.number)).cloned())
    };
    let mut terminals = [terminal(first, *a)?, terminal(second, *b)?];
    if *first == "-" && *second == "+" {
        terminals.swap(0, 1);
    }
    Ok(ImpedancePort {
        name: name.to_owned(),
        terminals,
        supports_dc: kind == OHMMETER,
    })
}

fn append_measurement(
    document: &Document,
    part: &Part,
    nets: &[Net],
    numbers: &BTreeMap<u32, String>,
    names: &mut BTreeSet<String>,
    lines: &mut Vec<String>,
    wanting: &mut Vec<String>,
) -> bool {
    // Voltage inputs leave the circuit open. A meter's current
    // path is a zero-volt branch in the circuit equations.
    match measurement_code(document, part) {
        Some(VOLTAGE_PIN | VOLTMETER | OHMMETER | IMPEDANCE_METER) => true,
        Some(meter @ (AMMETER | POWER_METER)) => {
            if let Err(reason) =
                append_meter_branch(part, meter == POWER_METER, nets, numbers, names, lines)
            {
                wanting.push(reason);
            }
            true
        }
        _ => false,
    }
}

fn append_meter_branch(
    part: &crate::schematic_document::Part,
    power: bool,
    nets: &[Net],
    numbers: &BTreeMap<u32, String>,
    names: &mut BTreeSet<String>,
    lines: &mut Vec<String>,
) -> Result<(), String> {
    if let Some((name, card)) = meter_branch(part, power, nets, numbers)? {
        if !names.insert(name.to_ascii_uppercase()) {
            return Err(format!("{name}: SPICE name is already in use"));
        }
        lines.push(card);
    }
    Ok(())
}

fn meter_branch(
    part: &crate::schematic_document::Part,
    power: bool,
    nets: &[Net],
    numbers: &BTreeMap<u32, String>,
) -> Result<Option<(String, String)>, String> {
    let [positive, negative] = if power {
        power_pair(part, ["3", "4"], nets, numbers)?
    } else {
        meter_nodes(part, nets, numbers)
            .try_into()
            .map_err(|_| format!("Ammeter {} needs two connected terminals.", part.label))?
    };
    if positive == negative {
        return Ok(None);
    }
    let branch = meter_branch_name(part.id);
    let card = format!("{branch} {positive} {negative} DC 0 AC 0");
    Ok(Some((branch, card)))
}

fn meter_branch_name(id: Id) -> String {
    format!("V_TIARA_METER_{}", id.number())
}

fn power_binding(
    part: &crate::schematic_document::Part,
    nets: &[Net],
    numbers: &BTreeMap<u32, String>,
) -> Result<MeterBinding, String> {
    // The POWER and ACPOWER examples wire 1/2 across the load and
    // carry the load current from 3 to 4.
    let [positive, negative] = power_pair(part, ["1", "2"], nets, numbers)?;
    let [from, to] = power_pair(part, ["3", "4"], nets, numbers)?;
    if from == to {
        return Err(format!(
            "Power meter {} has a bypassed current path.",
            part.label
        ));
    }
    Ok(MeterBinding::Power {
        voltage: VoltageOutput::named(&part.label, positive, negative),
        branch: meter_branch_name(part.id),
    })
}

fn power_pair(
    part: &crate::schematic_document::Part,
    [first, second]: [&str; 2],
    nets: &[Net],
    numbers: &BTreeMap<u32, String>,
) -> Result<[String; 2], String> {
    let places = part.pin_places();
    let locate = |terminal| {
        let (_, at) = places.iter().find(|(name, _)| *name == terminal)?;
        let net = nets
            .iter()
            .find(|net| !net.is_a_bus && net.holds_pin(*at, part.id, terminal))?;
        numbers.get(&net.number).cloned()
    };
    match (locate(first), locate(second)) {
        (Some(a), Some(b)) => Ok([a, b]),
        _ => Err(format!(
            "Power meter {} needs terminals {first} and {second} connected.",
            part.label
        )),
    }
}

fn meter_nodes(
    part: &crate::schematic_document::Part,
    nets: &[Net],
    numbers: &BTreeMap<u32, String>,
) -> Vec<String> {
    let places = part.pin_places();
    if places.iter().any(|(pin, at)| {
        nets.iter()
            .any(|net| net.is_a_bus && net.holds_pin(*at, part.id, pin))
    }) {
        return Vec::new();
    }
    let (mut nodes, loose) = nodes_of(part, nets, numbers);
    if !loose.is_empty() {
        return Vec::new();
    }
    if let [("-", _), ("+", _)] = places.as_slice() {
        nodes.reverse();
    }
    nodes
}

fn voltage_output(
    part: &crate::schematic_document::Part,
    pin: bool,
    nets: &[Net],
    numbers: &BTreeMap<u32, String>,
) -> Result<VoltageOutput, String> {
    let nodes = meter_nodes(part, nets, numbers);
    let (node, reference) = match (pin, nodes.as_slice()) {
        (true, [node]) => (node.as_str(), GROUND),
        (false, [node, reference]) => (node.as_str(), reference.as_str()),
        (true, _) => {
            return Err(format!(
                "Voltage output {} needs one connected pin.",
                part.label
            ));
        }
        (false, _) => {
            return Err(format!(
                "Voltmeter {} needs two connected pins.",
                part.label
            ));
        }
    };
    Ok(VoltageOutput::named(
        &part.label,
        node.to_owned(),
        reference.to_owned(),
    ))
}

/// Resolves only explicit two-terminal Output markers, in sheet order.
///
/// # Errors
/// Names a disconnected or ambiguous terminal.
pub fn output_markers(document: &Document) -> Result<Vec<VoltageOutput>, String> {
    if !document
        .notes()
        .iter()
        .any(|note| note.kind == NoteKind::Output)
    {
        return Ok(Vec::new());
    }
    let nets = netlist::nets(document);
    marker_voltage_outputs(document, &nets, &number_the_nodes(document, &nets))
}

/// Resolves output markers, voltage pins, and meters in the netlist's node numbering.
///
/// # Errors
/// Names disconnected or malformed voltage probes and markers.
pub fn voltage_outputs(document: &Document) -> Result<Vec<VoltageOutput>, String> {
    let nets = netlist::nets(document);
    let numbers = number_the_nodes(document, &nets);
    // FUN_016F1EA0 enumerates output markers in sheet order before meters.
    let mut outputs = marker_voltage_outputs(document, &nets, &numbers)?;
    for (part, probe) in document
        .parts()
        .iter()
        .filter(|part| !part.hidden)
        .filter_map(|part| voltage_probe(document, part).map(|probe| (part, probe)))
    {
        outputs.push(voltage_output(
            part,
            matches!(probe, VoltageProbe::Pin),
            &nets,
            &numbers,
        )?);
    }
    Ok(outputs)
}

/// Resolves the terminal voltages of speakers with an active audio channel.
///
/// # Errors
/// Names any active speaker with missing or disconnected terminals.
pub fn speaker_outputs(document: &Document) -> Result<Vec<SpeakerOutput>, String> {
    use crate::schematic_file::NativeLinearModel;

    let active = document
        .parts()
        .iter()
        .filter(|part| !part.hidden)
        .filter_map(|part| {
            let Some(Ok(NativeLinearModel::Speaker(model))) = &part.native_linear_model else {
                return None;
            };
            Some((part, model.channel?))
        });
    let mut active = active.peekable();
    if active.peek().is_none() {
        return Ok(Vec::new());
    }
    let nets = netlist::nets(document);
    let numbers = number_the_nodes(document, &nets);
    active
        .map(|(part, channel)| {
            let nodes = meter_nodes(part, &nets, &numbers);
            let [node, reference] = nodes.try_into().map_err(|_: Vec<String>| {
                format!("Speaker {} needs two connected pins.", part.label)
            })?;
            Ok(SpeakerOutput {
                voltage: VoltageOutput::named(&part.label, node, reference),
                channel,
            })
        })
        .collect()
}

pub use crate::schematic_file::speaker::SpeakerChannel;

/// A solved speaker voltage and its saved audio channel assignment.
#[derive(Debug, Clone)]
pub struct SpeakerOutput {
    pub voltage: VoltageOutput,
    pub channel: SpeakerChannel,
}

fn marker_voltage_outputs(
    document: &Document,
    nets: &[Net],
    numbers: &BTreeMap<u32, String>,
) -> Result<Vec<VoltageOutput>, String> {
    Ok(
        markers::resolve_marker_nodes(document, NoteKind::Output, nets, numbers)?
            .into_iter()
            .map(|pair| VoltageOutput::named(&pair.note.text, pair.signal, pair.reference))
            .collect(),
    )
}

impl Netlist {
    /// The same netlist, asking for an analysis.
    #[must_use]
    pub fn asking_for(mut self, analysis: Analysis) -> Self {
        self.asking = Some(analysis);
        self
    }
}

/// Whether a part is the ground symbol.
#[must_use]
pub const fn is_ground(kind: &str) -> bool {
    kind.eq_ignore_ascii_case(GROUND_PART)
}

/// Whether this part designates SPICE node zero. An editable ground symbol
/// labelled AGND is a named rail until it is explicitly joined to ground.
#[must_use]
pub fn is_reference(document: &Document, part: &Part) -> bool {
    if let Some(class) = document.native_component_class(part.id) {
        return native_ground(class);
    }
    if document.macro_body(part.id).is_some() {
        return false;
    }
    if crate::library_symbol::power_marker(part) {
        return crate::library_symbol::power_ground(part);
    }
    registry::ground(part)
        || (part.catalogue.is_none() && part.registry.is_none() && is_ground(&part.kind))
}

/// Resolves a schematic position with the same node numbering as [`of`].
#[must_use]
pub fn node_at(document: &Document, at: crate::schematic_document::Point) -> Option<String> {
    let nets = netlist::nets(document);
    let net = nets.iter().find(|net| net.holds(at))?;
    number_the_nodes(document, &nets).get(&net.number).cloned()
}

/// Resolves a probe on a terminal, junction or drawn wire. The wire identity
/// distinguishes crossing segments that are electrically separate.
#[must_use]
pub fn probe_node(document: &Document, at: Point, wire: Option<Id>) -> Option<String> {
    let at = match wire {
        Some(id) => {
            document
                .wires()
                .iter()
                .find(|wire| wire.id == id && wire.kind == WireKind::Wire)?
                .from
        }
        None => at,
    };
    let nets = netlist::nets(document);
    let net = nets.iter().find(|net| !net.is_a_bus && net.holds(at))?;
    number_the_nodes(document, &nets).get(&net.number).cloned()
}

/// What each net is called: `0` for ground and a number for the rest.
///
/// A net is ground when a ground part sits on it. Where a sheet has none,
/// nothing is node 0 - which is a circuit SPICE will refuse, and rightly:
/// it is the mistake, not the netlist's reading of it.
fn number_the_nodes(document: &Document, nets: &[Net]) -> BTreeMap<u32, String> {
    let grounded: Vec<u32> = document
        .parts()
        .iter()
        .filter(|part| !part.hidden && is_reference(document, part))
        .flat_map(|part| {
            nets.iter()
                .filter(|net| net.parts.contains(&part.id))
                .map(|net| net.number)
        })
        .collect();

    let mut numbers = BTreeMap::new();
    let mut next = 1;
    for net in nets {
        if grounded.contains(&net.number) {
            numbers.insert(net.number, GROUND.to_owned());
        } else {
            numbers.insert(net.number, next.to_string());
            next += 1;
        }
    }
    numbers
}

fn native_ground(class: u16) -> bool {
    crate::stock_components::kind_for_native_tag(class) == Some(GROUND_PART)
}

/// The nodes one part joins, in the order its own pins are drawn.
///
/// The order matters and is the part's, not the nets': SPICE reads a
/// resistor's two nodes in the order the part lists its terminals, so they
/// are taken from [`crate::schematic_document::Part::pin_places`] rather
/// than from whichever net happened to be found first.
///
/// A pin on no net gives nothing, so a chip with a loose pin is written
/// short rather than wrong, and [`Netlist::wanting`] says which. A part
/// without pin geometry is refused before this mapping; its anchor is not
/// substituted for an electrical terminal.
fn nodes_of(
    part: &crate::schematic_document::Part,
    nets: &[Net],
    numbers: &BTreeMap<u32, String>,
) -> (Vec<String>, Vec<String>) {
    let node_at = |name, at| -> Option<String> {
        nets.iter()
            .find(|net| net.holds_pin(at, part.id, name))
            .and_then(|net| numbers.get(&net.number).cloned())
    };

    let mut nodes = Vec::new();
    let mut loose = Vec::new();
    for (name, at) in part.pin_places() {
        match node_at(name, at) {
            Some(node) => nodes.push(node),
            None => loose.push(name.to_owned()),
        }
    }
    for pin in crate::library_symbol::supplies(part) {
        if let Some(node) = nets
            .iter()
            .find(|net| {
                net.pins
                    .iter()
                    .any(|(id, name)| *id == part.id && name == &pin.number)
            })
            .and_then(|net| numbers.get(&net.number))
        {
            nodes.push(node.clone());
        } else {
            loose.push(format!("{} ({})", pin.number, pin.name));
        }
    }
    (nodes, loose)
}

/// Resolve the A/K order of isolated draft diodes using the same node map
/// as the bench leads.
///
/// An empty model or D selects the built-in junction
/// only in this test fixture. Never substitute it for a named vendor part.
///
/// # Errors
/// Refuses powered, mixed, custom-model and unverified devices.
pub fn diode_test_ports(document: &Document) -> Result<Vec<[String; 2]>, String> {
    let nets = netlist::nets(document);
    let numbers = number_the_nodes(document, &nets);
    let mut ports = Vec::new();
    for part in document.parts() {
        if part.hidden
            || crate::draft_symbols::is_bench_instrument(part)
            || document.is_power_marker(part)
            || is_reference(document, part)
        {
            continue;
        }
        if part.kind != "D"
            || part.registry.is_some()
            || part.catalogue.is_some()
            || document.native_component_class(part.id).is_some()
            || !matches!(part.value.trim(), "" | "D" | "d")
        {
            return Err(format!(
                "{}: diode test requires isolated, unpowered generic diodes",
                part.label
            ));
        }
        let (nodes, loose) = nodes_of(part, &nets, &numbers);
        let [a, k] = &part.pins[..] else {
            return Err("Use a two-terminal diode".into());
        };
        if !loose.is_empty() || a.name != "A" || k.name != "K" {
            return Err(format!("Connect the A and K pins of {}", part.label));
        }
        ports.push(nodes.try_into().map_err(|_| "Invalid diode terminals")?);
    }
    Ok(ports)
}

#[cfg(test)]
#[path = "spice_netlist_tests.rs"]
mod spice_netlist_tests;
