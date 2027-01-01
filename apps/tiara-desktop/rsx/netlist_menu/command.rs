use serde::{Deserialize, Serialize};

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
#[allow(
    clippy::struct_excessive_bools,
    reason = "The editor exposes independent live permissions for each command."
)]
pub(super) struct MenuQuery {
    pub(super) available: bool,
    read_only: bool,
    can_undo: bool,
    pending_edits: usize,
    draft_changed: bool,
    cut: bool,
    copy: bool,
    paste: bool,
    paste_available: Option<bool>,
    delete: bool,
    close: bool,
    search_again: bool,
    printer_setup: bool,
    printer_setup_available: bool,
    print: bool,
    print_available: bool,
    help: bool,
    help_available: bool,
    warnings_visible: bool,
}

#[derive(Clone, Copy, Serialize)]
#[serde(tag = "type", content = "value", rename_all = "camelCase")]
pub(super) enum NetlistMenuCommand {
    Editor(EditorAction),
    Analyze(Analysis),
    Invoke(Workflow),
}

#[derive(Clone, Copy, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub(super) enum EditorAction {
    New,
    OpenFile,
    Save,
    SaveAs,
    Undo,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Workflow {
    PrinterSetup,
    Print,
    Close,
    Cut,
    Copy,
    Paste,
    DeleteSelection,
    AcNodal,
    Noise,
    Transient,
    AcTransfer,
    Temperature,
    DcTransfer,
    CalculateDcVoltages,
    CheckRules,
    OpenParameters,
    Compile,
    SelectAll,
    Find,
    Replace,
    SearchAgain,
    Mode,
    Options,
    ToggleWarnings,
    Help,
}

#[derive(Clone, Copy, Serialize)]
#[serde(tag = "family", content = "settings", rename_all = "camelCase")]
pub(super) enum Analysis {
    Harmonic(Harmonic),
    Periodic(Periodic),
    Digital(Digital),
    Symbolic(Symbolic),
}

#[derive(Clone, Copy, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(super) enum Harmonic {
    #[serde(rename = "acMultisine")]
    Multisine,
    #[serde(rename = "acVectorDiagram")]
    VectorDiagram,
    #[serde(rename = "acTimeFunction")]
    TimeFunction,
}

#[derive(Clone, Copy, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(super) enum Periodic {
    SteadyState,
    FourierSeries,
    FourierSpectrum,
}

#[derive(Clone, Copy, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(super) enum Digital {
    DigitalTransient,
}

#[derive(Clone, Copy, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(super) enum Symbolic {
    DcSymbolicResult,
    DcSemiSymbolicResult,
    AcSymbolicResult,
    AcSemiSymbolicResult,
    AcTransfer,
    AcSemiSymbolicTransfer,
    PolesAndZeros,
    SemiSymbolicTransient,
}

impl NetlistMenuCommand {
    pub(super) const fn enabled(self, query: &MenuQuery) -> bool {
        match self {
            Self::Editor(EditorAction::Undo) => {
                query.available
                    && !query.read_only
                    && (query.can_undo || query.pending_edits > 0 || query.draft_changed)
            }
            Self::Invoke(Workflow::PrinterSetup) => query.printer_setup,
            Self::Invoke(Workflow::Print) => query.print,
            Self::Invoke(Workflow::Close) => query.close,
            Self::Invoke(Workflow::Cut) => query.cut,
            Self::Invoke(Workflow::Copy) => query.copy,
            Self::Invoke(Workflow::Paste) => query.paste,
            Self::Invoke(Workflow::DeleteSelection) => query.delete,
            Self::Invoke(Workflow::OpenParameters) => query.available && !query.read_only,
            Self::Invoke(Workflow::SearchAgain) => query.search_again,
            Self::Invoke(Workflow::Help) => query.help,
            _ => query.available,
        }
    }

    pub(super) const fn checked(self, query: &MenuQuery) -> Option<bool> {
        match self {
            Self::Invoke(Workflow::ToggleWarnings) => Some(query.warnings_visible),
            _ => None,
        }
    }

    pub(super) const fn shortcut(self) -> Option<&'static str> {
        match self {
            Self::Invoke(Workflow::Close) => Some("Ctrl+F4"),
            _ => None,
        }
    }

    pub(super) const fn reason(self, query: &MenuQuery) -> Option<&'static str> {
        const BUSY: &str = "Finish the current editor operation first.";
        match self {
            Self::Invoke(Workflow::PrinterSetup) => Some(if query.printer_setup_available {
                BUSY
            } else {
                "Printer Setup requires Windows."
            }),
            Self::Invoke(Workflow::Print) => Some(if query.print_available {
                BUSY
            } else {
                "Netlist printing requires Windows."
            }),
            Self::Invoke(Workflow::Paste) => {
                Some(if matches!(query.paste_available, Some(false)) {
                    "The clipboard does not contain text."
                } else {
                    "Paste requires available text and editable source."
                })
            }
            Self::Invoke(Workflow::OpenParameters) => {
                Some("Set Parameters requires editable source.")
            }
            Self::Invoke(Workflow::Help) => Some(if query.help_available {
                BUSY
            } else {
                "Help is unavailable."
            }),
            _ => None,
        }
    }
}
