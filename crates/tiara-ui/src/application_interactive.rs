//! Interactive sessions owned by the application, separate from its dialogs.

use tiara_core::interactive::Session;
use tiara_core::schematic_document::{Part, Wire};
use tiara_core::simulator::Table;
use tiara_core::spice_netlist::{Analysis, Netlist};

use super::{TiaraApplication, WindowKind, schematic_editor};
use schematic_editor::{InteractiveMode, Message};

pub(super) struct InteractiveRun {
    session: Session,
    circuit: (usize, bool),
    parts: Vec<Part>,
    wires: Vec<Wire>,
    result_index: Option<usize>,
}

impl TiaraApplication {
    pub(super) fn prepare_interactive_message(&mut self, message: &Message) {
        let stop = match message {
            Message::SelectDocument(_) => true,
            Message::MenuCommand(name) => {
                InteractiveMode::of(name)
                    .is_some_and(|mode| mode != self.schematic_editor.interactive_mode())
                    || matches!(
                        *name,
                        "mnNew"
                            | "Open"
                            | "mnClose"
                            | "mnCloseAll"
                            | "mnOpenMacro"
                            | "mnCloseMacro"
                            | "mnExit"
                            | "Transient"
                            | "DCTransferCharacteristic"
                            | "ACTransferCharateristic"
                            | "SteadyStateSolver"
                            | "TemperatureAnalysis1"
                            | "CalculateNodalVoltages"
                            | "CalculateOperatingPoint"
                            | "DigitalTransient"
                            | "mnDigitalStepbyStep"
                            | "RunLastSimulation"
                    )
            }
            _ => false,
        };
        if stop {
            self.stop_interactive();
        }
    }

    pub(super) fn stop_interactive(&mut self) {
        self.interactive_run = None;
        self.schematic_editor.set_interactive_running(false);
    }

    pub(super) fn start_interactive(&mut self) {
        if self.interactive_run.is_some() {
            return;
        }
        if self.schematic_editor.interactive_mode() == InteractiveMode::TransientSingleShot {
            match self.transient_analysis.asking() {
                Ok(asking) => {
                    self.schematic_editor.run_asked(asking);
                }
                Err(why) => self.schematic_editor.say(format!("Cannot run: {why}")),
            }
            return;
        }
        match self.make_interactive_run() {
            Ok(mut run) => {
                self.publish_interactive(&mut run);
                self.schematic_editor.set_interactive_running(true);
                self.interactive_run = Some(run);
            }
            Err(why) => self
                .schematic_editor
                .say(if why.starts_with("Cannot run:") {
                    why
                } else {
                    format!("Cannot run: {why}")
                }),
        }
    }

    fn make_interactive_run(&self) -> Result<InteractiveRun, String> {
        let mode = self.schematic_editor.interactive_mode();
        let asking = match mode {
            InteractiveMode::Dc => Some(Analysis::OperatingPoint),
            InteractiveMode::Ac => Some(self.ac_transfer_analysis.asking()),
            InteractiveMode::Transient => Some(self.transient_analysis.asking()?),
            InteractiveMode::Digital => None,
            InteractiveMode::TransientSingleShot => {
                return Err("Single Shot does not create a live session".to_owned());
            }
        };
        let netlist = if mode == InteractiveMode::Digital {
            Netlist::default()
        } else {
            self.schematic_editor
                .netlist_for(asking.clone().ok_or("Missing Interactive request")?)
        };
        let session = Session::start(mode, asking, &netlist, |netlist| {
            self.solve_interactive(netlist, mode)
        })?;
        let document = self.schematic_editor.sheet().document();
        Ok(InteractiveRun {
            session,
            circuit: self.schematic_editor.circuit_key(),
            parts: document.parts().to_vec(),
            wires: document.wires().to_vec(),
            result_index: None,
        })
    }

    fn solve_interactive(&self, netlist: &Netlist, mode: InteractiveMode) -> Result<Table, String> {
        if mode == InteractiveMode::Digital {
            return self.schematic_editor.digital_table();
        }
        self.solve_live_netlist(netlist)
    }

    fn solve_live_netlist(&self, netlist: &Netlist) -> Result<Table, String> {
        if !netlist.wanting.is_empty() {
            return Err(format!(
                "Incomplete circuit: {}",
                netlist.wanting.join(", ")
            ));
        }
        self.schematic_editor.solve_netlist(netlist)
    }

    pub(super) fn refresh_interactive(&mut self, tick: bool) {
        let Some(mut run) = self.interactive_run.take() else {
            return;
        };
        let mode = run.session.mode();
        if self.schematic_editor.circuit_key() != run.circuit
            || self.schematic_editor.interactive_mode() != mode
        {
            self.stop_interactive();
            self.schematic_editor
                .say("Interactive stopped: the circuit or mode changed");
            return;
        }
        let document = self.schematic_editor.sheet().document();
        let changed = document.parts() != run.parts || document.wires() != run.wires;
        let advance = mode == InteractiveMode::Transient && tick;
        if !advance && (!changed || mode == InteractiveMode::Transient) {
            self.interactive_run = Some(run);
            return;
        }
        let netlist = if mode == InteractiveMode::Digital {
            Netlist::default()
        } else {
            self.schematic_editor.netlist_for(
                run.session
                    .analysis()
                    .cloned()
                    .unwrap_or(Analysis::OperatingPoint),
            )
        };
        let result = run.session.refresh(&netlist, changed, tick, |netlist| {
            self.solve_interactive(netlist, mode)
        });
        match result {
            Ok((session, _)) => {
                run.session = session;
                let document = self.schematic_editor.sheet().document();
                run.parts = document.parts().to_vec();
                run.wires = document.wires().to_vec();
                self.publish_interactive(&mut run);
                self.interactive_run = Some(run);
            }
            Err(why) => {
                self.stop_interactive();
                self.schematic_editor
                    .say(format!("Interactive stopped: {why}"));
            }
        }
    }

    fn publish_interactive(&mut self, run: &mut InteractiveRun) {
        if run.session.table().rows.is_empty() {
            self.schematic_editor
                .say("Interactive: Transient running; waiting for Start display");
            return;
        }
        self.schematic_editor
            .record_interactive_table(run.session.table().clone(), run.session.analysis().cloned());
        let curves = self.schematic_editor.last_curves();
        if let Some(index) = run.result_index {
            self.analysis_results
                .result_manager_mut()
                .replace_plot(index, &curves);
        } else if self.analysis_results.show_run(&curves) {
            run.result_index = self.analysis_results.result_count().checked_sub(1);
            self.dock.show(WindowKind::AnalysisResults);
        }
        self.schematic_editor.say(format!(
            "Interactive: {} running",
            run.session.mode().caption()
        ));
    }
}
