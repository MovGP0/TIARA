use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::FRAC_1_SQRT_2;
use std::path::Path;

use super::{
    Analysis, NATIVE_INITIAL_VOLTAGE, NATIVE_NODESET, NATIVE_PULSE_CLAUSE, NATIVE_PWL_CLAUSE,
    NATIVE_TRAPEZOID_CLAUSE, NATIVE_UNIT_STEP_CLAUSE, Net, TransientInitialState, nodes_of,
};
use crate::global_parameters::Bindings;
use crate::schematic_document::{Document, Id, Part};
use crate::schematic_file::{GeneratorSignal, GeneratorWaveform, NativeLinearModel, sources};
use crate::stock_components::{
    CHARGED_CAPACITOR_TAG, ENERGY_STORING_INDUCTOR_TAG, INITIAL_CONDITION_1_TAG, NODESET_1_TAG,
};

#[derive(Clone, Copy)]
pub(super) enum Excitation<'a> {
    Saved(Option<&'a Analysis>),
    Transfer(Id),
}

impl<'a> Excitation<'a> {
    pub(super) const fn new(analysis: Option<&'a Analysis>, input: Option<Id>) -> Self {
        match input {
            Some(id) => Self::Transfer(id),
            None => Self::Saved(analysis),
        }
    }
}

pub(super) struct Environment<'a> {
    programs: BTreeMap<String, String>,
    instance: &'a str,
    pub(super) document: &'a Document,
    pub(super) references: BTreeMap<Id, String>,
    pub(super) ambient: f64,
    pub(super) excitation: Excitation<'a>,
    pub(super) bindings: &'a Bindings,
    pub(super) stepped: Option<&'a BTreeMap<Id, f64>>,
    pub(super) source_directory: Option<&'a Path>,
}

impl<'a> Environment<'a> {
    pub(super) fn new(
        document: &'a Document,
        excitation: Excitation<'a>,
        bindings: &'a Bindings,
        ambient: f64,
        case: Option<&'a crate::schematic_file::parameter_steps::Case>,
        source_directory: Option<&'a Path>,
    ) -> Self {
        Self {
            programs: BTreeMap::new(),
            instance: "",
            document,
            references: super::element_references(document),
            ambient,
            excitation,
            bindings,
            stepped: case.map(|case| &case.components),
            source_directory,
        }
    }

    /// Generated parasitics and internal nodes need the same instance
    /// isolation as the visible elements. A part ID is local to one sheet.
    pub(super) fn for_block(
        document: &'a Document,
        bindings: &'a Bindings,
        prefix: &'a str,
    ) -> Result<Self, String> {
        let ambient = crate::schematic_file::ambient_temperature(document)?;
        let mut env = Self::new(
            document,
            Excitation::Saved(None),
            bindings,
            ambient,
            None,
            None,
        );
        env.instance = prefix;
        for name in env.references.values_mut() {
            // element_references guarantees an ASCII SPICE designator.
            *name = format!(
                "{}{prefix}{name}",
                char::from(name.as_bytes()[0]).to_ascii_uppercase()
            );
        }
        Ok(env)
    }

    fn local_id(&self, part: &Part) -> String {
        format!("{}{}", self.instance, part.id.number())
    }

    pub(super) fn into_programs(self) -> Option<std::sync::Arc<super::NativePrograms>> {
        if self.programs.is_empty() {
            return None;
        }
        Some(std::sync::Arc::new(super::NativePrograms {
            sources: self.programs,
            inputs: crate::schematic_document::values::SignalInputs::capture(
                self.document,
                self.bindings,
                self.stepped,
            ),
        }))
    }

    fn element(&self, class: u16, part: &Part) -> Result<(char, &str), String> {
        let kind = element_kind(class).ok_or_else(|| format!(
            "{} is a native component (class 0x{class:04X}); its simulation and terminal mapping are not supported yet",
            part.label
        ))?;
        let name = self
            .references
            .get(&part.id)
            .ok_or_else(|| format!("{}: missing SPICE reference", part.label))?;
        Ok((kind, name))
    }

    fn passive_value(
        &self,
        part: &Part,
        model: &crate::schematic_file::passives::Model,
    ) -> Result<(f64, f64), String> {
        let nominal = model.value_with(&part.value, self.bindings, self.nominal(part.id))?;
        model.at_temperature(nominal, self.ambient, self.bindings)
    }

    fn nominal(&self, id: Id) -> Option<f64> {
        self.stepped?.get(&id).copied()
    }

    fn source_excitation(
        &self,
        id: Id,
        generator: bool,
        model: &sources::Model,
        dc: f64,
    ) -> Result<(String, Option<String>), String> {
        let waveform = || model.waveform(self.bindings);
        match (generator, self.excitation) {
            (_, Excitation::Transfer(input)) => {
                let amplitude = u8::from(id == input);
                Ok((format!("DC {dc:e} AC {amplitude}"), None))
            }
            (false, Excitation::Saved(_))
            | (_, Excitation::Saved(Some(Analysis::OperatingPoint))) => {
                Ok((format!("DC {dc:e} AC 0"), None))
            }
            (
                _,
                Excitation::Saved(Some(
                    Analysis::Transient { stop, .. } | Analysis::TransientConfigured { stop, .. },
                )),
            ) => {
                let waveform = waveform()?;
                if let GeneratorWaveform::Program(program) = waveform {
                    return Ok((
                        format!("DC {dc:e} AC 0 {}", super::NATIVE_SIGNAL_CLAUSE),
                        Some(program.source),
                    ));
                }
                let transient =
                    transient_clause(&waveform, dc, Some(stop), self.source_directory, id)?;
                Ok((format!("DC {dc:e} AC 0{transient}"), None))
            }
            (_, Excitation::Saved(Some(Analysis::Ac { .. }))) => {
                Ok((ac_excitation(&waveform()?, dc)?, None))
            }
            _ => Err("its native generator waveform is unsupported for this deck".into()),
        }
    }
}

pub(super) const fn element_kind(class: u16) -> Option<char> {
    match class {
        0x020a | crate::schematic_file::speaker::TAG => Some('R'),
        0x020b | CHARGED_CAPACITOR_TAG => Some('C'),
        0x020c | ENERGY_STORING_INDUCTOR_TAG => Some('L'),
        0x020e | 0x0210 => Some('I'),
        0x020f | 0x0211 => Some('V'),
        _ => None,
    }
}

fn validate_terminals(part: &Part, kind: char, name: &str, nets: &[Net]) -> Result<(), String> {
    if part.pins.len() != 2 {
        let reason = if matches!(kind, 'I' | 'V') {
            "it needs two verified native terminals to resolve its polarity"
        } else {
            "it needs two verified native terminals"
        };
        return Err(format!("{name}: {reason}"));
    }
    for (pin, at) in part.pin_places() {
        if nets.iter().any(|net| net.is_a_bus && net.holds(at)) {
            return Err(format!("{name}: native terminal {pin} connects to a bus"));
        }
    }
    Ok(())
}

pub(super) fn append(
    class: u16,
    part: &Part,
    nets: &[Net],
    numbers: &BTreeMap<u32, String>,
    names: &mut BTreeSet<String>,
    lines: &mut Vec<String>,
    environment: &mut Environment<'_>,
) -> Result<(), String> {
    if super::native_ground(class) {
        return if part.pins.len() == 1 {
            Ok(())
        } else {
            Err("Native Ground needs one verified terminal".to_owned())
        };
    }
    if matches!(class, INITIAL_CONDITION_1_TAG | NODESET_1_TAG) {
        return append_startup_voltage(class, part, nets, numbers, lines, environment);
    }
    if matches!(
        class,
        crate::schematic_file::adder::TAG | crate::schematic_file::multiplier::TAG
    ) {
        return append_arithmetic(class, part, nets, numbers, names, lines)
            .map_err(|why| format!("{}: {why}", part.label));
    }
    let (kind, name) = environment.element(class, part)?;
    let fail = |reason: &str| format!("{name}: {reason}");
    let model = part
        .native_linear_model
        .as_ref()
        .ok_or_else(|| {
            format!("{name} is a native component (class 0x{class:04X}); its electrical model record is unavailable")
        })?
        .as_ref()
        .map_err(|reason| fail(reason))?;
    validate_terminals(part, kind, name, nets)?;
    let (nodes, loose) = nodes_of(part, nets, numbers);
    let [first, second] = nodes.as_slice() else {
        return Err(format!(
            "{name}: native terminal(s) {} join nothing",
            loose.join(", ")
        ));
    };
    let key = name.to_ascii_uppercase();
    if names.contains(&key) {
        return Err(fail("the SPICE component name is already in use"));
    }
    let stepped = environment.nominal(part.id);
    if let Some(fault) = super::fault_model(environment.document, part) {
        let card = environment
            .fault_card(fault, part, (kind, name), (first, second), names)
            .map_err(|why| fail(&why))?;
        lines.push(card);
        return Ok(());
    }
    match (kind, model) {
        ('R' | 'C' | 'L', NativeLinearModel::Passive(model)) => {
            environment.append_passive((kind, name), part, model, (first, second), names, lines)?;
        }
        ('R', NativeLinearModel::Speaker(model)) => {
            let resistance = model
                .resistance(&part.value, environment.bindings)
                .map_err(|why| fail(&why))?;
            lines.push(format!("{name} {first} {second} {resistance:e}"));
        }
        ('V' | 'I', NativeLinearModel::DcSource(model) | NativeLinearModel::Generator(model)) => {
            let terminals = source_terminals(kind, part, first, second)
                .ok_or_else(|| fail("its native source terminal polarity is unresolved"))?;
            let dc = model
                .value_with(&part.value, environment.bindings, stepped)
                .map_err(|reason| fail(&reason))?;
            let (excitation, program) = environment
                .source_excitation(part.id, matches!(class, 0x0210 | 0x0211), model, dc)
                .map_err(|why| fail(&why))?;
            append_source(
                name,
                terminals,
                &excitation,
                model.resistance(),
                &environment.local_id(part),
                names,
                lines,
            )?;
            if let Some(source) = program {
                let reference = name.to_owned();
                environment.programs.insert(reference, source);
            }
        }
        _ => return Err(fail("its native class and electrical model disagree")),
    }
    names.insert(key);
    Ok(())
}

impl Environment<'_> {
    fn append_passive(
        &self,
        (kind, name): (char, &str),
        part: &Part,
        model: &crate::schematic_file::passives::Model,
        (first, second): (&str, &str),
        names: &mut BTreeSet<String>,
        lines: &mut Vec<String>,
    ) -> Result<(), String> {
        let fail = |reason: &str| format!("{name}: {reason}");
        let (value, celsius) = self
            .passive_value(part, model)
            .map_err(|reason| fail(&reason))?;
        let losses =
            Losses::new(&self.local_id(part), model, self.bindings).map_err(|why| fail(&why))?;
        losses
            .reserve(&name.to_ascii_uppercase(), names)
            .map_err(|why| fail(&why))?;
        // A series loss moves the storage element behind an internal node
        // so the saved startup value keeps the terminal orientation.
        let start = losses.start(first);
        let mut line = format!("{name} {start} {second} {value:e}");
        // R, L and C already include their value corrections. TEMP without
        // TC fields preserves the physical temperature for Johnson noise.
        if kind == 'R' {
            line.push_str(&temperature_clause(celsius));
        }
        if matches!(
            self.excitation,
            Excitation::Saved(Some(Analysis::TransientConfigured {
                initial_state: TransientInitialState::Saved,
                ..
            }))
        ) && let Some(initial) = part
            .saved_storage_initial_value(self.bindings)
            .map_err(|why| fail(&why))?
            .filter(|value| *value != 0.0)
        {
            // FUN_016f6940 applies the saved value in terminal order.
            use std::fmt::Write as _;
            write!(line, " IC={initial:e}").map_err(|why| fail(&why.to_string()))?;
        }
        lines.push(line);
        losses.append(first, second, celsius, names, lines);
        Ok(())
    }

    fn fault_card(
        &self,
        fault: super::FaultModel,
        part: &Part,
        (kind, name): (char, &str),
        (first, second): (&str, &str),
        names: &mut BTreeSet<String>,
    ) -> Result<String, String> {
        if matches!(self.excitation, Excitation::Transfer(id) if id == part.id) {
            return Err("a faulted source cannot supply the reference excitation".into());
        }
        let (from, to) = if matches!(kind, 'I' | 'V') {
            source_terminals(kind, part, first, second)
                .ok_or("its native source terminal polarity is unresolved")?
        } else {
            (first, second)
        };
        let branch = fault.branch(name);
        let card = match fault {
            super::FaultModel::Resistance(ohms) => {
                let Some(Ok(NativeLinearModel::Passive(resistor))) = &part.native_linear_model
                else {
                    return Err("its fault is missing a resistor model".into());
                };
                let temp = temperature_clause(resistor.celsius(self.ambient, self.bindings)?);
                format!("{branch} {from} {to} {ohms:e}{temp}")
            }
            // Both the stored energy and the losses (or source impedance)
            // are bypassed. The card's designator selects the constraint.
            super::FaultModel::Open | super::FaultModel::Short => {
                format!("{branch} {from} {to} DC 0 AC 0")
            }
        };
        if !names.insert(branch.to_ascii_uppercase()) {
            return Err("its fault branch name is already in use".into());
        }
        names.insert(name.to_ascii_uppercase());
        Ok(card)
    }
}

/// The internal resistor that models a passive's saved loss.
struct LossResistor {
    name: String,
    node: String,
    ohms: f64,
}

/// Capacitor leakage (`RPar`) across the terminals and inductor winding
/// resistance (`RSer`) between the first terminal and the storage element.
/// The original name identifies the storage element. Leakage current
/// flows through a separate branch and the names derive from the persistent component ID.
struct Losses {
    parallel: Option<LossResistor>,
    series: Option<LossResistor>,
}

fn append_arithmetic(
    class: u16,
    part: &Part,
    nets: &[Net],
    numbers: &BTreeMap<u32, String>,
    names: &mut BTreeSet<String>,
    lines: &mut Vec<String>,
) -> Result<(), &'static str> {
    use crate::schematic_file::{adder, multiplier};
    let model = part
        .native_linear_model
        .as_ref()
        .ok_or("its native arithmetic record is unavailable")?
        .as_ref()
        .map_err(|why| *why)?;
    let (designator, prefix, resistance, gain) = match (class, model) {
        (adder::TAG, NativeLinearModel::Adder(m)) => ('E', "ADD", m.resistance, m.gain),
        (multiplier::TAG, NativeLinearModel::Multiplier(m)) => ('B', "X", m.resistance, m.gain),
        _ => return Err("its model does not match the native arithmetic class"),
    };
    if crate::symbol_library::native_fallback(class).is_none_or(|d| d.pins != part.pins) {
        return Err("the arithmetic block needs three verified terminals");
    }
    if part
        .pin_places()
        .iter()
        .any(|(_, at)| nets.iter().any(|net| net.is_a_bus && net.holds(*at)))
    {
        return Err("an arithmetic terminal connects to a bus");
    }
    let (nodes, _) = nodes_of(part, nets, numbers);
    let [a, b, out] = nodes.as_slice() else {
        return Err("an arithmetic terminal joins nothing");
    };
    if out == "0" {
        return Err("the arithmetic output is grounded");
    }
    let id = part.id.number();
    let name = reference(part, designator);
    let key = name.to_ascii_uppercase();
    let stage = format!("E_TIARA_ADD_{id}");
    let loads = [
        format!("R_TIARA_{prefix}1_{id}"),
        format!("R_TIARA_{prefix}2_{id}"),
    ];
    if names.contains(&key)
        || loads.iter().any(|r| names.contains(r))
        || (class == adder::TAG && (key == stage || names.contains(&stage)))
    {
        return Err("an arithmetic SPICE component name is already in use");
    }
    for (node, resistor) in [a, b].into_iter().zip(loads) {
        if node != "0" {
            lines.push(format!("{resistor} {node} 0 {resistance:e}"));
            names.insert(resistor);
        }
    }
    names.insert(key);
    if class == adder::TAG {
        // The summing junction is a virtual ground. Two series VCVSs
        // reproduce the positive output Rv/Rin * (Va + Vb) at any load.
        let mid = format!("tiara_add_{id}");
        lines.push(format!("{stage} {mid} 0 {a} 0 {gain:e}"));
        lines.push(format!("{name} {out} {mid} {b} 0 {gain:e}"));
        names.insert(stage);
    } else {
        lines.push(format!("{name} {out} 0 V={gain:e}*V({a})*V({b})"));
    }
    Ok(())
}

fn temperature_clause(celsius: f64) -> String {
    if celsius.to_bits() == 27.0_f64.to_bits() {
        String::new()
    } else {
        format!(" TEMP={celsius:e}")
    }
}

impl Losses {
    fn new(
        id: &str,
        model: &crate::schematic_file::passives::Model,
        bindings: &Bindings,
    ) -> Result<Self, String> {
        Ok(Self {
            parallel: model
                .parallel_resistance(bindings)?
                .map(|ohms| LossResistor {
                    name: format!("R_TIARA_RPAR_{id}"),
                    node: String::new(),
                    ohms,
                }),
            series: model.series_resistance(bindings)?.map(|ohms| LossResistor {
                name: format!("R_TIARA_RSER_{id}"),
                node: format!("tiara_rser_{id}"),
                ohms,
            }),
        })
    }

    fn start<'a>(&'a self, first: &'a str) -> &'a str {
        self.series
            .as_ref()
            .map_or(first, |series| series.node.as_str())
    }

    fn resistors(&self) -> impl Iterator<Item = &LossResistor> {
        self.parallel.iter().chain(&self.series)
    }

    fn reserve(&self, element: &str, names: &BTreeSet<String>) -> Result<(), String> {
        if self
            .resistors()
            .any(|resistor| resistor.name == element || names.contains(&resistor.name))
        {
            return Err("its internal loss resistance name is already in use".into());
        }
        Ok(())
    }

    fn append(
        &self,
        first: &str,
        second: &str,
        celsius: f64,
        names: &mut BTreeSet<String>,
        lines: &mut Vec<String>,
    ) {
        if let Some(LossResistor { name, ohms, .. }) = &self.parallel {
            lines.push(format!(
                "{name} {first} {second} {ohms:e}{}",
                temperature_clause(celsius)
            ));
        }
        if let Some(LossResistor { name, node, ohms }) = &self.series {
            lines.push(format!(
                "{name} {first} {node} {ohms:e}{}",
                temperature_clause(celsius)
            ));
        }
        names.extend(self.resistors().map(|resistor| resistor.name.clone()));
    }
}

fn append_startup_voltage(
    class: u16,
    part: &Part,
    nets: &[Net],
    numbers: &BTreeMap<u32, String>,
    lines: &mut Vec<String>,
    environment: &Environment<'_>,
) -> Result<(), String> {
    let Excitation::Saved(Some(analysis)) = environment.excitation else {
        return Ok(());
    };
    let (directive, prefix) = match (class, analysis) {
        (
            INITIAL_CONDITION_1_TAG,
            Analysis::Transient { .. }
            | Analysis::TransientConfigured {
                initial_state: TransientInitialState::Saved | TransientInitialState::OperatingPoint,
                ..
            },
        ) => (NATIVE_INITIAL_VOLTAGE, 'I'),
        (
            NODESET_1_TAG,
            Analysis::OperatingPoint
            | Analysis::DcSweep { .. }
            | Analysis::DcNested { .. }
            | Analysis::Transient { .. }
            | Analysis::TransientConfigured {
                initial_state: TransientInitialState::OperatingPoint,
                ..
            },
        ) => (NATIVE_NODESET, 'N'),
        _ => return Ok(()),
    };
    let name = reference(part, prefix);
    let Some(Ok(NativeLinearModel::InitialVoltage(model))) = &part.native_linear_model else {
        let detail = part
            .native_linear_model
            .as_ref()
            .and_then(|model| model.as_ref().err())
            .copied();
        return Err(format!(
            "{name}: {}",
            detail.unwrap_or("its native startup voltage is unavailable")
        ));
    };
    if !matches!(part.pins.as_slice(), [pin] if pin.name == "+") {
        return Err(format!(
            "{name}: its positive startup-voltage pin could not be verified"
        ));
    }
    let (nodes, _) = nodes_of(part, nets, numbers);
    let [node] = nodes.as_slice() else {
        return Err(format!(
            "{name}: its positive startup-voltage pin joins nothing"
        ));
    };
    let voltage = model
        .value(&part.value, environment.bindings)
        .map_err(|why| format!("{name}: {why}"))?;
    lines.push(format!("{directive} {name} {node} 0 {voltage:e}"));
    Ok(())
}

fn ac_excitation(waveform: &GeneratorWaveform, dc: f64) -> Result<String, &'static str> {
    let GeneratorWaveform::Sinusoidal {
        amplitude,
        phase,
        cosine,
        ..
    } = *waveform
    else {
        return Err("its native waveform is unsupported for AC analysis");
    };
    // The Signal Editor stores peak amplitude and waveform phase.
    // Nodal AC reports RMS using the default cosine reference.
    let magnitude = amplitude.abs() * FRAC_1_SQRT_2;
    let basis_offset = if cosine { 0.0 } else { -90.0 };
    let sign_offset = if amplitude < 0.0 { 180.0 } else { 0.0 };
    let phase = phase % 360.0 + basis_offset + sign_offset;
    Ok(format!("DC {dc:e} AC {magnitude:e} {phase:e}"))
}

pub(super) fn preview_source(
    document: &Document,
    id: Id,
    bias: &str,
    signal: &GeneratorSignal,
    source_directory: Option<&Path>,
) -> Result<super::NativeGeneratorPreview, String> {
    let part = document
        .parts()
        .iter()
        .find(|part| part.id == id)
        .ok_or("The native generator is unavailable.")?;
    let (source, unit) = match document.native_component_class(id) {
        Some(0x0210) => ("Ipreview", "A"),
        Some(0x0211) => ("Vpreview", "V"),
        _ => return Err(format!("{} is not a native generator.", part.label)),
    };
    let Some(Ok(NativeLinearModel::Generator(model))) = &part.native_linear_model else {
        return Err(format!("{} has no editable native signal.", part.label));
    };
    let rows = &document.global_parameters().rows;
    let bindings = Bindings::new(rows).map_err(|why| why.to_string())?;
    let annotate = |why: String| format!("{}: {why}", part.label);
    let dc = model
        .value_with(bias, &bindings, None)
        .map_err(|why| annotate(format!("DC level: {why}")))?;
    let waveform = model
        .with_signal(signal, rows, source_directory)
        .and_then(|model| model.waveform(&bindings))
        .map_err(annotate)?;
    if let GeneratorWaveform::Program(program) = waveform {
        let source = reference(part, if unit == "V" { 'V' } else { 'I' });
        return Ok(super::NativeGeneratorPreview {
            line: format!(
                "{source} preview 0 DC {dc:e} {}",
                super::NATIVE_SIGNAL_CLAUSE
            ),
            window: [0.0, program.duration],
            unit,
            wav_channels: None,
            program: Some((program.source, dc, program.subdivisions)),
        });
    }
    let (window, transient, wav_channels) = if let GeneratorWaveform::Wav(wav) = &waveform {
        let (clause, duration, channels) =
            wav.preview_clause(source_directory, dc).map_err(annotate)?;
        ([0.0, duration], clause, Some(channels))
    } else if let GeneratorWaveform::PiecewiseLinear(pwl) = &waveform {
        let knots = pwl
            .program(source_directory)
            .and_then(|program| program.preview_knots())
            .map_err(annotate)?;
        let end = knots.points.last().map_or(0.0, |&(time, _)| time);
        let window = [0.0, if end > 0.0 { end } else { 0.02 }];
        let clause =
            piecewise_linear_points_clause(knots.points, knots.repeat_at, dc).map_err(annotate)?;
        (window, clause, None)
    } else {
        let window = preview_window(&waveform);
        let clause =
            transient_clause(&waveform, dc, None, source_directory, id).map_err(annotate)?;
        (window, clause, None)
    };
    if window[1] <= window[0] || !(window[1] - window[0]).is_finite() {
        return Err(annotate("the signal time range cannot be plotted".into()));
    }
    Ok(super::NativeGeneratorPreview {
        line: format!("{source} preview 0 DC {dc:e}{transient}"),
        window,
        unit,
        wav_channels,
        program: None,
    })
}

fn preview_window(waveform: &GeneratorWaveform) -> [f64; 2] {
    const DEFAULT_SPAN: f64 = 0.02;
    match waveform {
        GeneratorWaveform::Sinusoidal { frequency, .. }
        | GeneratorWaveform::Square { frequency, .. }
        | GeneratorWaveform::Triangle { frequency, .. } => [0.0, frequency.recip()],
        GeneratorWaveform::Pulse { width, .. } if *width > 0.0 => [-width * 0.25, width * 1.25],
        GeneratorWaveform::UnitStep { shift, .. } if *shift > 0.0 => [0.0, shift * 1.5],
        GeneratorWaveform::UnitStep { shift, .. } => {
            let interval = if *shift == 0.0 {
                DEFAULT_SPAN / 2.0
            } else {
                shift.abs() / 2.0
            };
            [shift - interval, shift + interval]
        }
        GeneratorWaveform::Trapezoidal {
            intervals, shift, ..
        } => {
            let period = intervals.iter().sum::<f64>();
            [
                0.0,
                shift + if period > 0.0 { period } else { DEFAULT_SPAN },
            ]
        }
        GeneratorWaveform::Noise(noise) => noise.preview_window(),
        GeneratorWaveform::Program(program) => [0.0, program.duration],
        GeneratorWaveform::Pulse { .. }
        | GeneratorWaveform::PiecewiseLinear(_)
        | GeneratorWaveform::Wav(_) => [0.0, DEFAULT_SPAN],
    }
}

fn transient_clause(
    waveform: &GeneratorWaveform,
    dc: f64,
    stop: Option<&str>,
    source_directory: Option<&Path>,
    id: Id,
) -> Result<String, String> {
    let (clause, amplitude, seconds, overflow) = match *waveform {
        GeneratorWaveform::Program(_) => {
            return Err("Signal(t) needs a bound Interpreter program".into());
        }
        GeneratorWaveform::Sinusoidal {
            amplitude,
            frequency,
            phase,
            cosine,
        } => {
            if !(dc.abs() + amplitude.abs()).is_finite() {
                return Err("its sinusoidal amplitude and DC bias overflow".into());
            }
            let phase = phase % 360.0 + if cosine { 90.0 } else { 0.0 };
            return Ok(format!(
                " SIN({dc:e} {amplitude:e} {frequency:e} 0 0 {phase:e})"
            ));
        }
        GeneratorWaveform::Square {
            amplitude,
            frequency,
            edge,
        } => {
            return square_clause(amplitude, frequency, edge, dc).map_err(str::to_owned);
        }
        GeneratorWaveform::Triangle {
            amplitude,
            frequency,
        } => {
            return triangle_clause(amplitude, frequency, dc).map_err(str::to_owned);
        }
        GeneratorWaveform::Pulse { amplitude, width } => (
            NATIVE_PULSE_CLAUSE,
            amplitude,
            width,
            "its pulse amplitude and DC bias overflow",
        ),
        GeneratorWaveform::UnitStep { amplitude, shift } => (
            NATIVE_UNIT_STEP_CLAUSE,
            amplitude,
            shift,
            "its unit step amplitude and DC bias overflow",
        ),
        GeneratorWaveform::Trapezoidal {
            amplitudes,
            intervals,
            shift,
        } => {
            let [first, second] = amplitudes.map(|amplitude| dc + amplitude);
            if !first.is_finite() {
                return Err("its general waveform amplitude #1 and DC bias overflow".into());
            }
            if !second.is_finite() {
                return Err("its general waveform amplitude #2 and DC bias overflow".into());
            }
            let [t1, t2, t3, t4, t5, t6] = intervals;
            return Ok(format!(
                " {NATIVE_TRAPEZOID_CLAUSE}({shift:e} {dc:e} {first:e} {second:e} {t1:e} {t2:e} {t3:e} {t4:e} {t5:e} {t6:e})"
            ));
        }
        GeneratorWaveform::PiecewiseLinear(ref pwl) => {
            return piecewise_linear_clause(pwl, dc, stop, source_directory);
        }
        GeneratorWaveform::Wav(ref wave) => {
            let stop = transient_stop(stop, "WAV")?;
            return wave.transient_clause(source_directory, dc, stop);
        }
        GeneratorWaveform::Noise(noise) => {
            let stop = match stop {
                Some(stop) => transient_stop(Some(stop), "noise")?,
                None => noise.preview_window()[1],
            };
            // Use each source's persistent ID so preview and repeat runs are reproducible.
            return noise.transient_clause(dc, stop, id.number());
        }
    };
    let high = dc + amplitude;
    if !high.is_finite() {
        return Err(overflow.into());
    }
    Ok(format!(" {clause}({seconds:e} {dc:e} {high:e})"))
}

fn piecewise_linear_clause(
    pwl: &sources::SavedPwl,
    dc: f64,
    stop: Option<&str>,
    source_directory: Option<&Path>,
) -> Result<String, String> {
    let stop = transient_stop(stop, "piecewise-linear")?;
    let knots = pwl.program(source_directory)?.knots(stop)?;
    piecewise_linear_points_clause(knots.points, knots.repeat_at, dc)
}

fn piecewise_linear_points_clause(
    points: Vec<(f64, f64)>,
    repeat_at: Option<f64>,
    dc: f64,
) -> Result<String, String> {
    let extended = repeat_at.map_or_else(
        || points.windows(2).any(|pair| (pair[0].0 - pair[1].0) == 0.0),
        |repeat_at| repeat_at != 0.0,
    );
    let name = if extended { NATIVE_PWL_CLAUSE } else { "PWL" };
    waveform_clause(name, points, dc, repeat_at).map_err(|why| format!("piecewise-linear {why}"))
}

fn transient_stop(stop: Option<&str>, shape: &str) -> Result<f64, String> {
    stop.and_then(|text| crate::expression::evaluate(text).ok())
        .filter(|stop| stop.is_finite())
        .ok_or_else(|| format!("{shape} signals need a finite transient end time"))
}

pub fn waveform_clause(
    name: &str,
    knots: impl IntoIterator<Item = (f64, f64)>,
    dc: f64,
    repeat_at: Option<f64>,
) -> Result<String, String> {
    use std::fmt::Write as _;

    let mut clause = format!(" {name}(");
    for (index, (time, value)) in knots.into_iter().enumerate() {
        let level = dc + value;
        if !level.is_finite() {
            return Err("signal level and DC bias overflow".into());
        }
        if index > 0 {
            clause.push(' ');
        }
        write!(&mut clause, "{time:e} {level:e}").map_err(|why| why.to_string())?;
    }
    clause.push(')');
    if let Some(repeat) = repeat_at {
        write!(&mut clause, " R={repeat:e}").map_err(|why| why.to_string())?;
    }
    Ok(clause)
}

fn square_clause(
    amplitude: f64,
    frequency: f64,
    edge: f64,
    dc: f64,
) -> Result<String, &'static str> {
    let period = frequency.recip();
    let half = period / 2.0;
    if !period.is_finite() || half == 0.0 {
        return Err("its square wave frequency does not give a representable period");
    }
    let positive = dc + amplitude;
    let negative = dc - amplitude;
    if !positive.is_finite() || !negative.is_finite() {
        return Err("its square wave amplitude and DC bias overflow");
    }
    if edge == 0.0 {
        // Duplicate points supply the two limits at each ideal edge. Include
        // both limits at the seam so repeat-aware engines publish the rising edge.
        return Ok(format!(
            " PWL(0 {positive:e} {half:e} {positive:e} {half:e} {negative:e} {period:e} {negative:e} {period:e} {positive:e}) R=0"
        ));
    }
    let fall_start = half - edge;
    let fall_end = half + edge;
    let rise_start = period - edge;
    if edge > half / 2.0 {
        return Err("its square wave rise/fall time exceeds a quarter of the period");
    }
    if fall_start >= half || fall_end <= half || rise_start >= period {
        return Err("its square wave rise/fall time is too short to represent at its frequency");
    }
    // FUN_014504c0 places the linear ramps around the two half-cycle boundaries.
    Ok(format!(
        " PWL(0 {dc:e} {edge:e} {positive:e} {fall_start:e} {positive:e} {fall_end:e} {negative:e} {rise_start:e} {negative:e} {period:e} {dc:e}) R=0"
    ))
}

fn triangle_clause(amplitude: f64, frequency: f64, dc: f64) -> Result<String, &'static str> {
    let period = frequency.recip();
    let quarter = period / 4.0;
    if !period.is_finite() || quarter == 0.0 {
        return Err("its triangle wave frequency does not give a representable period");
    }
    let positive = dc + amplitude;
    let negative = dc - amplitude;
    if !positive.is_finite() || !negative.is_finite() {
        return Err("its triangle wave amplitude and DC bias overflow");
    }
    let three_quarters = period - quarter;
    // FUN_0144dfd0 splits the triangle at the two signed peaks.
    Ok(format!(
        " PWL(0 {dc:e} {quarter:e} {positive:e} {three_quarters:e} {negative:e} {period:e} {dc:e}) R=0"
    ))
}

pub(super) fn source_terminals<'a>(
    kind: char,
    part: &Part,
    first: &'a str,
    second: &'a str,
) -> Option<(&'a str, &'a str)> {
    let [a, b] = part.pins.as_slice() else {
        return None;
    };
    match (kind, a.name.as_str(), b.name.as_str()) {
        // The current-source arrow points from pin 1 to pin 2. The
        // current-generator arrow points from + to - in the installed drawing.
        (_, "+", "-") | ('I', "1", "2") => Some((first, second)),
        (_, "-", "+") | ('I', "2", "1") => Some((second, first)),
        _ => None,
    }
}

fn append_source(
    name: &str,
    (from, to): (&str, &str),
    excitation: &str,
    resistance: Option<f64>,
    id: &str,
    names: &mut BTreeSet<String>,
    lines: &mut Vec<String>,
) -> Result<(), String> {
    let Some(ohms) = resistance else {
        lines.push(format!("{name} {from} {to} {excitation}"));
        return Ok(());
    };
    let resistor = format!("R_TIARA_SOURCE_{id}");
    if !names.insert(resistor.clone()) {
        return Err(format!(
            "{name}: its internal resistance name is already in use"
        ));
    }
    if name.starts_with(['V', 'v']) {
        let internal = format!("tiara_source_{id}");
        lines.push(format!("{name} {internal} {to} {excitation}"));
        lines.push(format!("{resistor} {from} {internal} {ohms:e}"));
    } else {
        lines.push(format!("{name} {from} {to} {excitation}"));
        lines.push(format!("{resistor} {from} {to} {ohms:e}"));
    }
    Ok(())
}

pub(super) fn reference(part: &Part, designator: char) -> String {
    let reference = part
        .label
        .split([',', '='])
        .next()
        .unwrap_or_default()
        .trim();
    if reference.is_empty()
        || !reference
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || character == '_')
    {
        return format!("{designator}_{}", part.id.number());
    }
    if reference.starts_with([designator, designator.to_ascii_lowercase()]) {
        reference.to_owned()
    } else {
        format!("{designator}_{reference}")
    }
}

pub(super) fn append_shunt(lines: &mut Vec<String>, conductance: f64) {
    // Every electrical node represented on the schematic receives a branch
    // to ground. Native node numbers identify those nets. The adapter's
    // internal source nodes are not terminals in the native circuit.
    let nodes: BTreeSet<u32> = lines
        .iter()
        .flat_map(|line| line.split_whitespace().skip(1).take(2))
        .filter_map(|node| node.parse().ok())
        .filter(|node| *node != 0)
        .collect();
    // A voltage-controlled current source stamps the saved conductance
    // directly, with no reciprocal rounding or overflow at small values.
    lines.extend(
        nodes
            .into_iter()
            .map(|node| format!("G_TIARA_SHUNT_{node} {node} 0 {node} 0 {conductance:e}")),
    );
}

#[cfg(test)]
mod tests {
    use super::{
        BTreeSet, GeneratorWaveform, LossResistor, Losses, ac_excitation, append_shunt,
        append_source, square_clause, transient_clause, triangle_clause,
    };
    use crate::schematic_document::{Point, Sheet};

    #[test]
    fn loss_resistors_refuse_name_collisions_and_keep_the_terminals() {
        let losses = Losses {
            parallel: Some(LossResistor {
                name: "R_TIARA_RPAR_7".into(),
                node: String::new(),
                ohms: 2200.0,
            }),
            series: Some(LossResistor {
                name: "R_TIARA_RSER_7".into(),
                node: "tiara_rser_7".into(),
                ohms: 4.7,
            }),
        };
        for taken in ["R_TIARA_RPAR_7", "R_TIARA_RSER_7"] {
            let names = BTreeSet::from([taken.to_owned()]);
            assert!(losses.reserve("C1", &names).is_err(), "{taken}");
            assert!(losses.reserve(taken, &BTreeSet::new()).is_err(), "{taken}");
        }
        let mut names = BTreeSet::from(["C1".to_owned()]);
        assert!(losses.reserve("C1", &names).is_ok());
        let mut lines = Vec::new();
        losses.append("3", "0", 27., &mut names, &mut lines);
        assert_eq!(
            lines,
            [
                "R_TIARA_RPAR_7 3 0 2.2e3",
                "R_TIARA_RSER_7 3 tiara_rser_7 4.7e0"
            ]
        );
        assert!(names.contains("R_TIARA_RPAR_7") && names.contains("R_TIARA_RSER_7"));
        let mut hot = Vec::new();
        losses.append("3", "0", 75., &mut BTreeSet::new(), &mut hot);
        assert!(hot.iter().all(|line| line.ends_with(" TEMP=7.5e1")));
        // A second element with the same identity cannot reuse the names.
        assert!(losses.reserve("C2", &names).is_err());
    }

    #[test]
    fn triangle_wave_card_returns_to_its_bias_at_each_period() {
        assert_eq!(
            triangle_clause(-2.0, 1.0, 3.0),
            Ok(" PWL(0 3e0 2.5e-1 1e0 7.5e-1 5e0 1e0 3e0) R=0".into())
        );
        assert!(
            triangle_clause(2.0, f64::MIN_POSITIVE / 8.0, 3.0)
                .unwrap_err()
                .contains("frequency")
        );
    }

    #[test]
    fn cosine_wave_card_adds_a_quarter_turn_to_the_saved_phase() {
        let waveform = GeneratorWaveform::Sinusoidal {
            amplitude: 1.0,
            frequency: 50.0,
            phase: 30.0,
            cosine: true,
        };
        assert_eq!(
            transient_clause(&waveform, 2.0, None, None, super::Id::none()),
            Ok(" SIN(2e0 1e0 5e1 0 0 1.2e2)".into())
        );
        let rms = 2.0_f64.sqrt().recip();
        let ac = ac_excitation(&waveform, 2.0).unwrap();
        let words: Vec<_> = ac.split_whitespace().collect();
        assert_eq!(&words[..3], &["DC", "2e0", "AC"]);
        assert!((words[3].parse::<f64>().unwrap() - rms).abs() < 1e-14);
        assert_eq!(words[4], "3e1");
    }

    #[test]
    fn square_wave_cards_encode_the_exact_repeating_cycle() {
        assert_eq!(
            square_clause(2.0, 1.0, 0.125, 3.0),
            Ok(" PWL(0 3e0 1.25e-1 5e0 3.75e-1 5e0 6.25e-1 1e0 8.75e-1 1e0 1e0 3e0) R=0".into())
        );
        assert_eq!(
            square_clause(-2.0, 1.0, 0.0, 3.0),
            Ok(" PWL(0 1e0 5e-1 1e0 5e-1 5e0 1e0 5e0 1e0 1e0) R=0".into())
        );
        assert!(square_clause(2.0, 1.0, 0.25, 3.0).is_ok());
        for (amplitude, frequency, edge, dc, field) in [
            (2.0, 1.0, 0.26, 3.0, "rise/fall time"),
            (2.0, 1.0, 1e-30, 3.0, "rise/fall time"),
            (2.0, f64::MIN_POSITIVE / 8.0, 0.0, 3.0, "frequency"),
            (f64::MAX, 1.0, 0.0, f64::MAX, "amplitude"),
        ] {
            assert!(
                square_clause(amplitude, frequency, edge, dc)
                    .unwrap_err()
                    .contains(field)
            );
        }
    }

    #[test]
    fn shunt_is_stamped_once_per_schematic_node_and_skips_source_internal_nodes() {
        let mut lines = vec![
            "V1 tiara_source_1 0 DC 10 AC 0".to_owned(),
            "R_TIARA_SOURCE_1 1 tiara_source_1 2".to_owned(),
            "R2 1 4 2".to_owned(),
            "R3 4 0 8".to_owned(),
        ];
        append_shunt(&mut lines, 0.125);
        assert_eq!(
            &lines[4..],
            [
                "G_TIARA_SHUNT_1 1 0 1 0 1.25e-1",
                "G_TIARA_SHUNT_4 4 0 4 0 1.25e-1"
            ]
        );
    }

    #[test]
    fn finite_source_resistances_are_series_for_voltage_and_parallel_for_current() {
        let mut sheet = Sheet::default();
        let id = sheet.place("VS", Point::new(0, 0));
        let mut names = BTreeSet::new();
        let mut lines = Vec::new();
        append_source(
            "VS1",
            ("1", "0"),
            "DC 5e0 AC 0",
            Some(10.0),
            &id.number().to_string(),
            &mut names,
            &mut lines,
        )
        .unwrap();
        assert_eq!(
            lines,
            [
                format!("VS1 tiara_source_{} 0 DC 5e0 AC 0", id.number()),
                format!(
                    "R_TIARA_SOURCE_{} 1 tiara_source_{} 1e1",
                    id.number(),
                    id.number()
                ),
            ]
        );

        let mut names = BTreeSet::new();
        let mut lines = Vec::new();
        append_source(
            "IS1",
            ("0", "1"),
            "DC 2e0 AC 0",
            Some(20.0),
            &id.number().to_string(),
            &mut names,
            &mut lines,
        )
        .unwrap();
        assert_eq!(
            lines,
            [
                "IS1 0 1 DC 2e0 AC 0".into(),
                format!("R_TIARA_SOURCE_{} 0 1 2e1", id.number()),
            ]
        );
    }
}
