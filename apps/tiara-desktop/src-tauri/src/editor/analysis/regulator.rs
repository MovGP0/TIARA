//! Explicit model selectors and series-injection AC measurements.

use super::{
    AcSweep, AcTransferSettings, AnalysisRequest, Document, Editor, NativeTransferRun, Netlist,
    Plan, PreparedAnalysis, TransientSettings, VoltageOutput, ac_solver, expression, spice_netlist,
};
use tiara_circuit::schematic_document::NoteKind;

const PROBE: &str = "Show Loop Gain output only requires a loop-gain probe. Connect a single AC voltage source in series between the feedback Input and the return Output, both measured to ground.";

impl Editor {
    // FUN_00f5cdb0 looks up the circuit-wide selector before scanning
    // placed macros. FUN_0198b850 and FUN_0198bbb0 bind that same list
    // (+0x438) to the second assignment list in 0x0200 revision 0x16+.
    fn native_mode_row(&self) -> Result<Option<(usize, bool)>, String> {
        if !self.native_file {
            return Ok(None);
        }
        let mut rows = self
            .sheet
            .document()
            .global_parameters()
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| row.name.trim().eq_ignore_ascii_case("TR_Mode"));
        let Some((index, row)) = rows.next() else {
            return Ok(None);
        };
        if rows.next().is_some() {
            return Err("The native circuit declares TR_Mode more than once.".into());
        }
        let enabled = match row.value.trim() {
            "0" => false,
            "1" => true,
            _ => return Err("The native TR_Mode selector must be a literal 0 or 1.".into()),
        };
        Ok(Some((index, enabled)))
    }

    pub(super) fn native_switch_mode(&self) -> Result<Option<bool>, String> {
        Ok(self.native_mode_row()?.map(|(_, enabled)| enabled))
    }

    pub(in crate::editor) fn apply_native_switch_mode(
        &mut self,
        enabled: bool,
    ) -> Result<(), String> {
        let Some((index, current)) = self.native_mode_row()? else {
            return Ok(());
        };
        if current == enabled {
            return Ok(());
        }
        let mut candidate = self.sheet.clone();
        let mut parameters = candidate.document().global_parameters().clone();
        parameters.rows[index].value = u8::from(enabled).to_string();
        candidate.set_global_parameters(parameters);
        tiara_circuit::schematic_file::validate_write(&candidate).map_err(|why| why.to_string())?;
        self.sheet = candidate;
        self.refresh_automatic_rules();
        Ok(())
    }

    // FUN_00f07ca0 defaults the switch on for the named regulator
    // output. Do not apply a saved choice to an unrelated AC circuit.
    #[cfg(any(feature = "desktop", test))]
    pub(crate) fn load_loop_gain_preference(&mut self, saved: Option<bool>) -> bool {
        use tiara_circuit::macro_interface::Source;
        let document = self.sheet.document();
        let named = document
            .parts()
            .iter()
            .filter(|part| !part.hidden)
            .filter_map(|part| document.macro_body(part.id)?.macro_interface())
            .any(|interface| {
                matches!(&interface.source, Source::Spice { embedded: Some(text), .. }
                if text.lines().any(|line| line.split_whitespace().next()
                    .is_some_and(|name| name.eq_ignore_ascii_case("RLoopGainOut"))))
            });
        let marked = document
            .notes()
            .iter()
            .any(|note| note.kind == NoteKind::Input);
        // FUN_016f1ea0 initializes the output index to -1. FUN_01394040
        // shows and honors the checkbox only when this index is valid.
        // Check the actual connections without executing the solver.
        let available = (named || marked)
            && self
                .prepare_loop_gain(&AcTransferSettings::default())
                .is_ok();
        self.analysis_settings.ac_transfer.loop_gain_only = available && saved.unwrap_or(named);
        available
    }

    // FUN_00F07E10 and FUN_00F5D4A0 write these individual choices once
    // the editors parse, before comparing the two endpoints. Neither a
    // rejected range nor Repeat should copy all the other fields back.
    pub(super) fn collect_model_options(
        &mut self,
        request: &AnalysisRequest,
        save_loop_gain: impl FnOnce(bool) -> Result<(), String>,
    ) -> Result<(), String> {
        let parsed =
            |text: &str| text.len() <= 256 && expression::evaluate(text).is_ok_and(f64::is_finite);
        match request {
            AnalysisRequest::Transient { settings }
                if parsed(&settings.start_display) && parsed(&settings.end_display) =>
            {
                if self.native_file {
                    self.apply_native_switch_mode(settings.use_switch_model)?;
                } else if spice_netlist::has_transient_model(self.sheet.document()) {
                    self.analysis_settings.transient.use_switch_model = settings.use_switch_model;
                }
            }
            AnalysisRequest::AcTransfer { settings }
                if parsed(&settings.start_frequency)
                    && parsed(&settings.end_frequency)
                    && settings.points.len() <= 256
                    && self.analysis_settings.ac_transfer.loop_gain_only
                        != settings.loop_gain_only =>
            {
                save_loop_gain(settings.loop_gain_only)?;
                self.analysis_settings.ac_transfer.loop_gain_only = settings.loop_gain_only;
            }
            _ => {}
        }
        Ok(())
    }

    pub(super) fn regulator_request(
        &mut self,
        request: &AnalysisRequest,
        selected: Option<&TransientSettings>,
        from_dialog: bool,
    ) -> Result<Option<PreparedAnalysis>, String> {
        let document = self.sheet.document();
        let prepared = match request {
            AnalysisRequest::Transient { settings }
                if !self.native_file
                    && (settings.use_switch_model
                        || spice_netlist::has_transient_model(document)) =>
            {
                let mut timing = settings.clone();
                // The selector is applied to macro expansion, not to the solver's time grid.
                timing.use_switch_model = false;
                let mut plan = Plan::transient(&timing, document)?;
                if let Plan::Transient { analysis, .. } = &mut plan {
                    *analysis = spice_netlist::draft_transient_request(document, analysis.clone())?;
                }
                let deck = spice_netlist::transient_model_deck(
                    document,
                    "TIARA circuit",
                    settings.use_switch_model,
                )?;
                let prepared = self.capture_plan(plan, "Transient Analysis", deck);
                if let Some(settings) = selected {
                    self.analysis_settings.transient.clone_from(settings);
                }
                prepared
            }
            AnalysisRequest::AcTransfer { settings } if settings.loop_gain_only => {
                let prepared = self.prepare_loop_gain(settings)?;
                if self.native_file {
                    return Ok(Some(prepared));
                }
                if from_dialog {
                    self.retain_draft_analysis_settings(request);
                }
                prepared
            }
            _ => return Ok(None),
        };
        self.remember_analysis_request(request.clone());
        Ok(Some(prepared))
    }

    fn prepare_loop_gain(&self, settings: &AcTransferSettings) -> Result<PreparedAnalysis, String> {
        let mut sweep = settings.clone();
        sweep.loop_gain_only = false;
        let document = self.sheet.document();
        if self.native_file {
            let mut prepared = self.prepare_native_transfer(&sweep)?;
            let run = prepared.native_transfer.as_mut().ok_or(PROBE)?;
            let (input, output) = probes(
                document,
                &prepared.netlist,
                &run.input.node,
                &run.input.reference,
            )?;
            run.input = input;
            run.outputs = vec![output];
            if let Plan::Ac(_, transfer) = &mut prepared.plan {
                transfer.loop_gain_only = true;
            }
            return Ok(prepared);
        }
        let plan = Plan::Ac(AcSweep::Directive(sweep.request()?), settings.clone());
        // A frequency sweep measures the averaged response even when
        // the transient dialog most recently selected switching mode.
        let deck = spice_netlist::transient_model_deck(document, "TIARA circuit", false)?;
        let (first, second) = series_source(&deck)?;
        let (input, output) = probes(document, &deck, first, second)?;
        let mut prepared = self.capture_plan(plan, "AC Transfer Characteristic", deck);
        prepared.native_transfer = Some(NativeTransferRun {
            input,
            outputs: vec![output],
            logarithmic_grid: None,
            edit: None,
            stepped: None,
        });
        Ok(prepared)
    }
}

fn series_source(deck: &Netlist) -> Result<(&str, &str), String> {
    let (source, _) = ac_solver::single_ac_reference(deck).ok_or(PROBE)?;
    if !source.starts_with(['V', 'v']) {
        return Err(PROBE.into());
    }
    deck.lines
        .iter()
        .find_map(|line| {
            let mut words = line.split_whitespace();
            if words.next()? != source {
                return None;
            }
            let terminals = (words.next()?, words.next()?);
            words
                .any(|word| word.eq_ignore_ascii_case("AC"))
                .then_some(terminals)
        })
        .ok_or_else(|| PROBE.to_owned())
}

fn is_macro_prefix(prefix: &str) -> bool {
    let Some(rest) = prefix.strip_prefix("RXM") else {
        return false;
    };
    let number = |word: &str| !word.is_empty() && word.bytes().all(|byte| byte.is_ascii_digit());
    rest.split_once("_X").map_or_else(
        || number(rest),
        |(instance, call)| number(instance) && number(call),
    )
}

// FUN_017c5f00 and FUN_017c6ab0 distinguish the two resistor roles.
// The macro compiler qualifies each original card with its placement
// and invocation prefix. Never pair two different macro instances.
fn named_probes(
    deck: &Netlist,
    first: &str,
    second: &str,
) -> Result<Option<(VoltageOutput, VoltageOutput)>, String> {
    let mut input = None;
    let mut output = None;
    for line in &deck.lines {
        let mut words = line.split_whitespace();
        let Some(name) = words.next() else { continue };
        if !name.starts_with(['R', 'r']) {
            continue;
        }
        let (prefix, role) = name.rsplit_once('_').unwrap_or(("", name));
        if !prefix.is_empty() && !is_macro_prefix(prefix) {
            continue;
        }
        let target = if role.eq_ignore_ascii_case("RLoopGainIn") {
            &mut input
        } else if role.eq_ignore_ascii_case("RLoopGainOut") {
            &mut output
        } else {
            continue;
        };
        if target.is_some() {
            return Err("Multiple loop-gain probes found. Keep one matched pair.".into());
        }
        *target = Some((
            prefix,
            words.next().ok_or(PROBE)?,
            words.next().ok_or(PROBE)?,
        ));
    }
    let (Some((owner, feedback, reference)), Some((other, returned, common))) = (input, output)
    else {
        return if input.is_none() && output.is_none() {
            Ok(None)
        } else {
            Err(PROBE.into())
        };
    };
    if owner != other
        || reference != common
        || feedback == returned
        || [feedback, returned].contains(&reference)
        || ([feedback, returned] != [first, second] && [feedback, returned] != [second, first])
    {
        return Err(PROBE.into());
    }
    let voltage = |name: &str, node: &str| VoltageOutput {
        name: name.into(),
        node: node.into(),
        reference: reference.into(),
    };
    Ok(Some((
        voltage("LoopGainIn", feedback),
        voltage("Loop Gain", returned),
    )))
}

// DesignSoft's TPS61000 AC example places VAC between the return pin
// and the feedback Input. Measure the signed voltage ratio at the two
// pins, never the voltage across VAC or an arbitrarily named trace.
fn probes(
    document: &Document,
    deck: &Netlist,
    first: &str,
    second: &str,
) -> Result<(VoltageOutput, VoltageOutput), String> {
    if let Some(pair) = named_probes(deck, first, second)? {
        return Ok(pair);
    }
    let markers = spice_netlist::analysis_marker_nodes(document, NoteKind::Input)?;
    let [marker] = markers.as_slice() else {
        return Err(PROBE.into());
    };
    if first == second
        || [first, second].contains(&spice_netlist::GROUND)
        || marker.reference != spice_netlist::GROUND
    {
        return Err(PROBE.into());
    }
    let returned = if marker.signal == first {
        second
    } else if marker.signal == second {
        first
    } else {
        return Err(PROBE.into());
    };
    let outputs = spice_netlist::voltage_outputs(document)?;
    let mut matching = outputs
        .into_iter()
        .filter(|output| output.node == returned && output.reference == marker.reference);
    let mut output = matching.next().ok_or(PROBE)?;
    if matching.next().is_some() {
        return Err("Multiple outputs measure the loop return. Keep one loop-gain probe.".into());
    }
    "Loop Gain".clone_into(&mut output.name);
    let input = VoltageOutput {
        name: marker.note.text.clone(),
        node: marker.signal.clone(),
        reference: marker.reference.clone(),
    };
    Ok((input, output))
}

#[cfg(test)]
mod tests {
    use super::{Netlist, named_probes};

    #[test]
    fn loop_probes_require_the_same_instance_and_invocation() {
        let mut deck = Netlist::default();
        for other in ["RXM1_X2", "RXM2_X1", "RXM1", "RXM1_X1_sample"] {
            deck.lines = vec![
                "RXM1_X1_RLoopGainIn a ref 1k".into(),
                format!("{other}_RLoopGainOut b ref 2k"),
            ];
            assert!(named_probes(&deck, "a", "b").is_err());
        }
        deck.lines = vec![
            "RXM1_X1_RLoopGainIn a ref 1k".into(),
            "RXM1_X1_RLoopGainOut b ref 2k".into(),
        ];
        assert!(matches!(named_probes(&deck, "b", "a"), Ok(Some(_))));
        deck.lines.push("RXM2_RLoopGainOut b ref 3k".into());
        assert!(named_probes(&deck, "a", "b").is_err());
    }
}
