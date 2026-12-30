use super::{
    Analysis, Document, Netlist, Part, VoltageOutput, compile_native_deck, native, native_deck,
    netlist, nodes_of, number_the_nodes, voltage_outputs,
};
use crate::schematic_file::{NativeLinearModel, parameter_steps};
use std::path::Path;

/// A native sweep and the terminal voltages used to calculate its transfer ratios.
#[derive(Debug)]
pub struct NativeVoltageTransfer {
    pub netlist: Netlist,
    pub input: VoltageOutput,
    pub outputs: Vec<VoltageOutput>,
}

/// A saved Parameter stepping transfer, with one labelled deck per case.
#[derive(Debug)]
pub struct NativeSteppedTransfer {
    pub cases: Vec<(String, Netlist)>,
    pub separate: bool,
    pub input: VoltageOutput,
    pub outputs: Vec<VoltageOutput>,
}

/// Apply a unit AC excitation at the explicitly selected native voltage source.
/// # Errors
/// Names unsupported input selections, missing probe connections and invalid native decks.
pub fn native_voltage_transfer(
    document: &Document,
    title: &str,
    analysis: Analysis,
) -> Result<NativeVoltageTransfer, String> {
    if !matches!(analysis, Analysis::Ac { .. }) {
        return Err("A native transfer deck requires an AC sweep.".into());
    }
    let part = selected_input(document)?;
    let deck = native_deck(document, title, analysis, Some(part.id))?;
    let (input, outputs) = probe_layout(document, part)?;
    Ok(NativeVoltageTransfer {
        netlist: deck,
        input,
        outputs,
    })
}

/// Prepares all saved nominal component and global parameter cases without editing the circuit.
/// # Errors
/// Reports unresolved axes, unsupported native models, invalid probes and oversized runs.
pub fn native_stepped_transfer(
    document: &Document,
    title: &str,
    analysis: &Analysis,
) -> Result<Option<NativeSteppedTransfer>, String> {
    let Some(steps) = parameter_steps::read(document)? else {
        return Ok(None);
    };
    let Analysis::Ac { points, .. } = analysis else {
        return Err("A native stepped transfer requires an AC sweep.".into());
    };
    let part = selected_input(document)?;
    let (input, outputs) = probe_layout(document, part)?;
    let per_case = (*points as usize).saturating_mul(outputs.len());
    check_size(document, &steps, per_case)?;
    let cases = compile_cases(document, title, analysis, &steps, Some(part.id), None)?;
    Ok(Some(NativeSteppedTransfer {
        cases,
        separate: steps.separate,
        input,
        outputs,
    }))
}

/// Prepare labelled DC operating point, AC nodal or transient cases with the
/// saved excitation. A transfer sweep instead uses a unit input.
///
/// # Errors
/// Rejects invalid axes, unsupported analyses, oversized plans and invalid decks.
pub fn native_stepped_analysis(
    document: &Document,
    title: &str,
    analysis: &Analysis,
    source_directory: Option<&Path>,
) -> Result<Option<Vec<(String, Netlist)>>, String> {
    let Some(steps) = parameter_steps::read(document)? else {
        return Ok(None);
    };
    check_size(document, &steps, 1)?;
    let request = match analysis {
        Analysis::OperatingPoint | Analysis::Ac { points: 1, .. } => analysis.clone(),
        Analysis::Transient { .. } | Analysis::TransientConfigured { .. } => {
            super::transient_request_with_max_step(
                analysis.clone(),
                steps.settings.transient_max_step,
            )?
        }
        _ => return Err(
            "Saved Parameter stepping requires DC operating point, AC nodal or transient analysis."
                .into(),
        ),
    };
    compile_cases(document, title, &request, &steps, None, source_directory).map(Some)
}

fn check_size(
    document: &Document,
    steps: &parameter_steps::Steps,
    samples: usize,
) -> Result<(), String> {
    let per_case = document.parts().len().max(samples);
    if steps.count.saturating_mul(per_case) > 1_000_000 {
        return Err("Saved Parameter stepping exceeds 1000000 component cards or output samples; reduce the number of cases or frequency points.".into());
    }
    Ok(())
}

fn compile_cases(
    document: &Document,
    title: &str,
    analysis: &Analysis,
    steps: &parameter_steps::Steps,
    transfer_input: Option<super::Id>,
    source_directory: Option<&Path>,
) -> Result<Vec<(String, Netlist)>, String> {
    (0..steps.count)
        .map(|index| {
            let case = steps.case(index)?;
            let deck = compile_native_deck(
                document,
                title,
                analysis.clone(),
                transfer_input,
                steps.settings.shunt_conductance,
                Some(&case),
                super::CompileOptions {
                    source_directory,
                    ..super::CompileOptions::default()
                },
            )
            .map_err(|why| format!("{}: {why}", case.label))?;
            Ok((case.label, deck))
        })
        .collect()
}

fn probe_layout(
    document: &Document,
    part: &Part,
) -> Result<(VoltageOutput, Vec<VoltageOutput>), String> {
    let nets = netlist::nets(document);
    let numbers = number_the_nodes(document, &nets);
    let (nodes, _) = nodes_of(part, &nets, &numbers);
    let [first, second] = nodes.as_slice() else {
        return Err(format!(
            "{}: the AC input needs two connected terminals.",
            part.label
        ));
    };
    let (positive, negative) = native::source_terminals('V', part, first, second)
        .ok_or_else(|| format!("{}: its AC input polarity is unresolved.", part.label))?;
    let input = VoltageOutput::named(&part.label, positive.to_owned(), negative.to_owned());
    let outputs = voltage_outputs(document)?;
    if outputs.is_empty() {
        return Err(
            "AC Transfer Characteristic needs an output marker, voltage pin, or voltmeter.".into(),
        );
    }
    Ok((input, outputs))
}

fn selected_sources(document: &Document) -> impl Iterator<Item = &Part> {
    document.parts().iter().filter(|part| {
        !part.hidden && matches!(part.native_linear_model.as_ref(),
            Some(Ok(NativeLinearModel::DcSource(model) | NativeLinearModel::Generator(model))) if model.analysis_input())
    })
}

/// Prepare the bias and unit excitation for a single schematic noise run.
/// Native generators use the saved I/O state independently of the waveform.
///
/// # Errors
/// Rejects ambiguous excitation, unsupported native models or saved stepping.
pub fn noise_deck(document: &Document) -> Result<(Netlist, Option<String>), String> {
    const TITLE: &str = "TIARA Noise Analysis";
    if document.native_source().is_none() {
        return Ok((super::of(document, TITLE), None));
    }
    let mut sources = selected_sources(document);
    let part = sources
        .next()
        .ok_or("Noise Analysis needs a native source or generator with I/O state Input.")?;
    if let Some(other) = sources.next() {
        return Err(format!(
            "{} and {} are both Noise Analysis inputs. Select one source.",
            part.label, other.label
        ));
    }
    let name = super::element_reference(document, part)
        .filter(|name| name.starts_with(['I', 'i', 'V', 'v']))
        .ok_or_else(|| {
            format!(
                "{} has no supported Noise Analysis source type.",
                part.label
            )
        })?;
    let deck = native_deck(document, TITLE, Analysis::OperatingPoint, Some(part.id))?;
    Ok((deck, Some(name)))
}

fn selected_input(document: &Document) -> Result<&Part, String> {
    let mut explicit = selected_sources(document);
    let part = explicit
        .next()
        .ok_or("AC Transfer Characteristic needs a native voltage source with I/O state Input.")?;
    if let Some(other) = explicit.next() {
        return Err(format!(
            "{} and {} are both AC inputs. Select one input source.",
            part.label, other.label
        ));
    }
    if !matches!(
        document.native_component_class(part.id),
        Some(0x020f | 0x0211)
    ) {
        return Err(format!(
            "{}: native AC transfer from a current input is unavailable.",
            part.label
        ));
    }
    Ok(part)
}
