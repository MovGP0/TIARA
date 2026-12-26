use super::{
    Analysis, AnalysisRequest, Calculation, ComponentLibrary, DocumentContext, Frame,
    InteractiveJob, Live, LiveCalculation, Mode, NEXT_JOB, Netlist, Ordering, Owner, Pending,
    Workspace,
};
use crate::Editor;

impl Workspace {
    pub(super) fn prepare_interactive_job(
        &mut self,
        mode: Mode,
        previous: Option<Live>,
        library: &ComponentLibrary,
        width: u8,
        once: bool,
    ) -> Result<InteractiveJob, String> {
        let owner = Owner::capture(self);
        let editor = &mut self.open[self.active].editor;
        let meters = editor.native_file
            && mode == Mode::Ac
            && super::impedance::has_meters(editor.sheet.document());
        validate(editor, previous.as_ref(), meters)?;
        let repeat = if meters {
            None
        } else {
            repeat_request(editor, previous.as_ref(), mode)
        };
        let ticket = NEXT_JOB.fetch_add(1, Ordering::Relaxed);
        let identity = previous.as_ref().map_or_else(
            || format!("interactive-{}-{ticket}", std::process::id()),
            |live| live.identity.clone(),
        );
        let work = if meters {
            Calculation::Meters(
                tiara_simulation::instrument::CircuitId(editor.document_generation),
                Box::new(editor.sheet.document().clone()),
            )
        } else if mode == Mode::TransientSingleShot {
            Calculation::SingleShot(Box::new(editor.prepare_captured_analysis(
                repeat.clone().ok_or("Missing Single Shot request")?,
            )?))
        } else {
            let frame = Frame {
                id: previous
                    .as_ref()
                    .and_then(|live| live.page.clone())
                    .unwrap_or_else(|| {
                        format!("interactive-result-{}-{ticket}", std::process::id())
                    }),
                mode,
                width,
                ac: match &repeat {
                    Some(AnalysisRequest::AcTransfer { settings }) => Some(settings.clone()),
                    _ => None,
                },
            };
            live_calculation(
                editor,
                previous.as_ref(),
                repeat.as_ref(),
                library,
                frame,
                once,
            )?
        };
        self.interactive.notice = None;
        self.interactive.pending = Some(Pending {
            ticket,
            identity,
            owner,
            context: DocumentContext::capture(editor),
            previous,
            mode,
            width,
            repeat,
        });
        Ok(InteractiveJob { ticket, work })
    }
}

fn validate(editor: &Editor, previous: Option<&Live>, meters: bool) -> Result<(), String> {
    if editor.native_file && !meters {
        return Err("Native circuit solving remains disabled in this draft".into());
    }
    if editor.sheet.document().has_spice_command_data() {
        return Err(tiara_circuit::spice_commands::PROCESSING_UNSUPPORTED.into());
    }
    if previous
        .as_ref()
        .and_then(|live| live.page.as_ref())
        .is_some_and(|page| editor.result_pages.by_id(page).is_none())
    {
        return Err("The Interactive result page no longer exists".into());
    }
    Ok(())
}

fn repeat_request(editor: &Editor, previous: Option<&Live>, mode: Mode) -> Option<AnalysisRequest> {
    if let Some(live) = previous {
        return live.repeat.clone();
    }
    match mode {
        Mode::Dc => Some(AnalysisRequest::OperatingPoint),
        Mode::Ac => Some(AnalysisRequest::AcTransfer {
            settings: editor.analysis_settings.ac_transfer.clone(),
        }),
        Mode::Transient | Mode::TransientSingleShot => {
            Some(editor.transient_request(&editor.analysis_settings.transient))
        }
        Mode::Digital => None,
    }
}

fn live_calculation(
    editor: &Editor,
    previous: Option<&Live>,
    repeat: Option<&AnalysisRequest>,
    library: &ComponentLibrary,
    frame: Frame,
    once: bool,
) -> Result<Calculation, String> {
    let analysis = match repeat {
        Some(AnalysisRequest::OperatingPoint) => Some(Analysis::OperatingPoint),
        Some(AnalysisRequest::AcTransfer { settings }) => Some(settings.request()?),
        Some(AnalysisRequest::Transient { settings }) => {
            Some(tiara_circuit::spice_netlist::draft_transient_request(
                editor.sheet.document(),
                settings.request()?,
            )?)
        }
        None if frame.mode == Mode::Digital => None,
        _ => return Err("The Interactive mode and repeat request do not match".into()),
    };
    let (netlist, digital) = if frame.mode == Mode::Digital {
        (
            Netlist::default(),
            Some((
                editor.sheet.document().clone(),
                library.logic_classes(editor.sheet.document())?,
            )),
        )
    } else {
        crate::analysis_parameters::check_run(
            editor.sheet.document(),
            editor.native_file,
            matches!(repeat, Some(AnalysisRequest::Transient { .. })),
        )?;
        (
            tiara_circuit::spice_netlist::of(editor.sheet.document(), "TIARA circuit"),
            None,
        )
    };
    if !netlist.wanting.is_empty() {
        return Err(netlist.wanting.join("\n"));
    }
    Ok(Calculation::Live(Box::new(LiveCalculation {
        prior: previous.and_then(|live| match &live.session {
            super::LiveSession::Analysis(session) => Some(session.as_ref().clone()),
            super::LiveSession::Meters(_) => None,
        }),
        mode: frame.mode,
        analysis,
        netlist,
        digital,
        frame,
        once,
    })))
}
