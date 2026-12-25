//! Set Parameters uses its own settings and never changes the schematic.
use super::{
    NEXT_OPERATION, NetlistEditorInfo, NetlistEditorState, NetlistSelectionSource, Ordering,
};
use crate::{AnalysisParameterAction, AnalysisParametersInfo, AnalysisParametersState};
use tiara_core::{
    analysis_parameter_file::{
        ANALYSIS_PARAMETER_COUNT, NativeAnalysisParameterRecord,
        settings::{SETTINGS, Setting, default_record},
    },
    netlist_editor::{ParameterDirective, SimulationParameterSnapshot},
    netlist_parameters::{PRIORITY, commit_parameter_update},
};

// Source values use SPICE conventions. In particular TNOM is a model
// reference temperature and RELTOL is a fraction, even when the schematic
// dialog describes the same slots as ambient temperature and a percentage.
const NETLIST_SETTINGS: [Setting; ANALYSIS_PARAMETER_COUNT] = {
    use ParameterDirective as D;
    let mut settings = SETTINGS;
    let mut index = 0;
    while index < PRIORITY.len() {
        let (directive, slot) = PRIORITY[index];
        settings[slot].caption = match directive {
            D::Tnom => "TNOM · Nominal model temperature [°C]",
            D::Abstol => "ABSTOL · Absolute current tolerance [A]",
            D::Vntol => "VNTOL · Absolute voltage tolerance [V]",
            D::Reltol => {
                settings[slot].bounds[1] = 1_f64.next_down();
                "RELTOL · Relative tolerance [fraction]"
            }
            D::Pivrel => "PIVREL · Relative pivot tolerance",
            D::Pivtol => "PIVTOL · Absolute pivot tolerance",
            D::Itl1 => "ITL1 · DC iteration limit",
            D::Itl2 => "ITL2 · DC transfer iteration limit",
            D::Itl4 => "ITL4 · Transient iteration limit",
            D::Chgtol => "CHGTOL · Charge tolerance [C]",
            D::Tran => ".TRAN · Maximum time step [s]",
            D::Gmin => "GMIN · Minimum conductance [S]",
            D::Trtol => "TRTOL · Truncation error factor",
        };
        index += 1;
    }
    settings
};

#[derive(Debug, Default)]
pub(super) struct Parameters {
    dialog: AnalysisParametersState,
    accepted: Option<Box<NativeAnalysisParameterRecord>>,
    pub info: Option<Box<AnalysisParametersInfo>>,
}

fn snapshot(record: &NativeAnalysisParameterRecord) -> SimulationParameterSnapshot {
    let (slots, _) = record.configuration.as_chunks::<8>();
    SimulationParameterSnapshot {
        values: Box::new(std::array::from_fn(|i| f64::from_le_bytes(slots[i]))),
        text: record.comment.clone(),
    }
}

impl NetlistEditorState {
    pub(super) fn begin_parameters(
        &mut self,
        source: &NetlistSelectionSource,
    ) -> Result<(), String> {
        self.validate_source(source)?;
        let editor = &mut self.document.editor;
        if editor.read_only {
            return Err("This netlist source is read-only.".into());
        }
        let parameters = &mut self.parameters;
        let info =
            parameters
                .dialog
                .open_with_settings(Vec::new(), &NETLIST_SETTINGS, |defaults| {
                    Ok(parameters.accepted.as_deref().unwrap_or(defaults).clone())
                })?;
        editor.set_selection(
            source.selection.start..source.selection.end,
            editor.selection_mode,
        );
        parameters.info = Some(Box::new(info));
        self.pending_operation = Some(NEXT_OPERATION.fetch_add(1, Ordering::Relaxed));
        Ok(())
    }

    pub(super) fn finish_parameters(
        &mut self,
        session: &str,
        revision: u64,
        generation: u64,
        request: &str,
        action: AnalysisParameterAction,
    ) -> Result<Option<NetlistEditorInfo>, String> {
        if self.session.as_deref() != Some(session)
            || self.revision != revision
            || self.document.reset_generation != generation
            || self.pending_operation.is_none()
            || self.parameters.info.is_none()
        {
            return Err("This Set Parameters request is no longer current.".into());
        }
        let parameters = &mut self.parameters;
        parameters
            .dialog
            .change(request, action, &[], |previous, candidate| {
                commit_parameter_update(
                    &mut self.document.editor,
                    &snapshot(previous),
                    &snapshot(&default_record()),
                    Some(snapshot(&candidate)),
                )?;
                parameters.accepted = Some(Box::new(candidate));
                Ok(())
            })?;
        parameters.info = None;
        self.pending_operation = None;
        self.revision = self.revision.saturating_add(1);
        Ok(self.info())
    }
}
