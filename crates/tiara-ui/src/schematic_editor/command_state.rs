//! Which commands the editor offers, which it greys, and which it shows at all.
//!
//! The resource carries a `Visible` and an `Enabled` flag, but those are only
//! the values the window starts with. The original keeps changing them as the
//! document and the hardware change, so a port that reads the resource alone
//! shows every command enabled for ever, and shows the wrong ones.
//!
//! What is here was read off both applications side by side, in the same
//! state: a new, empty, unsaved document, nothing selected, nothing run and no
//! measurement card, with the original's menus read out of the handles its
//! drop-downs hand over. So each rule below is a difference that was seen, not
//! one that was guessed from a caption.

use super::menu_tree::MenuEntry;

/// What the editor knows about itself when it decides what to offer.
///
/// These are conditions the original tests separately and combines differently
/// per command, so they stay separate rather than collapsing into one mode.
#[allow(clippy::struct_excessive_bools)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct EditorState {
    /// Whether the document holds anything at all.
    pub has_components: bool,
    /// Whether the document has unsaved changes.
    pub is_modified: bool,
    /// Whether the document has been saved somewhere, so it has a name.
    pub has_file: bool,
    /// Whether the editor is inside a macro.
    pub inside_macro: bool,
    /// Whether anything is selected.
    pub has_selection: bool,
    /// Whether a real-time measurement card was found.
    pub has_hardware: bool,
    /// Whether a simulator was found to hand a netlist to.
    ///
    /// The port writes the netlist and does not solve it; a simulator is a
    /// separate program. See `tiara_core::simulator`, which says why it is
    /// a program rather than a crate linked in.
    pub has_a_simulator: bool,
    /// Whether anything can be undone yet.
    pub can_undo: bool,
    /// Whether anything can be redone yet.
    pub can_redo: bool,
    /// Whether anything has been cut or copied yet.
    ///
    /// Separate from [`Self::has_selection`] because `Paste` follows the
    /// clipboard and not the sheet: the original greys it with a full sheet and
    /// an empty clipboard, and offers it with an empty sheet and a full one.
    pub clipboard_has_content: bool,
    /// Whether an analysis has been run, so there is a last one to repeat.
    pub has_run_a_simulation: bool,
    /// A live Interactive session owns the current simulation state.
    pub interactive_running: bool,
    /// Whether the original's help file was found on this machine.
    ///
    /// The port does not ship a copy - the help is the vendor's - so the two
    /// Help commands that open it are greyed where there is no installation
    /// to open it from.
    pub has_help: bool,
}

/// Whether an entry is drawn at all.
///
/// `the_resource_shows_it` is the resource's own `Visible` flag. It decides the
/// great majority; the names below are the six entries where the original does
/// something else, in both directions.
#[must_use]
pub fn is_shown(name: &str, the_resource_shows_it: bool, state: EditorState) -> bool {
    match name {
        "mnStartInteractive" => !state.interactive_running,
        "mnStopInteractive" => state.interactive_running,
        // Shown by the original, though the resource hides them. `Language`
        // brings ten entries of its own with it, which is most of the
        // difference between the two View menus.
        "mnLanguage" | "mn2DView" => true,

        // Never drawn. `3D View` is the other half of the pair above, and the
        // editor opens on a 2D sheet; the next three the original withholds
        // outright, as it does with `mnTIUtilities`, which the resource
        // already hides; and the last two are instruments the build compared
        // against does not offer.
        // The last six are TinaCloud and the `Open from the Web` that goes
        // with it, which are not wanted in this port: they talk to the
        // vendor's own subscription service, which a clean-room port has no
        // account with and no reason to reach. They are left in the recovered
        // menu above, because that records what the original has, and taken
        // out here, which is where the port decides what it offers - a
        // deliberate departure and not a fault. See TIARA-c5alqhq.
        "mn3DView"
        | "mnNodeNumbers"
        | "mnChangeBitmap"
        | "HelponSchematicEditor1"
        | "DCPowerSupply"
        | "ParameterAnalyzer"
        | "mnCloud"
        | "mnLoginToCloud"
        | "mnLogoutFromCloud"
        | "mnUploadToCloud"
        | "mnDownloadFromCloud"
        | "mnOpenFileFromWeb" => false,

        // `Leave Macro` is only offered inside a macro.
        "mnCloseMacro" => state.inside_macro,

        _ => the_resource_shows_it,
    }
}

/// The languages the original offers, in the order it lists them.
///
/// The resource stubs this submenu with two entries, `English` and `Other`;
/// the original throws the stub away and builds the list from the translations
/// it finds installed. These ten are what it showed. English keeps `mnNative`,
/// the name the resource gives it; the other nine have no resource name to
/// keep, since the original makes them as it goes, so they are named after the
/// language tag instead.
static LANGUAGES: &[MenuEntry] = &[
    language("English", "mnNative"),
    language("Chinese, Simplified", "mnLanguage.zh-Hans"),
    language("Chinese, Traditional", "mnLanguage.zh-Hant"),
    language("French", "mnLanguage.fr"),
    language("German", "mnLanguage.de"),
    language("Hungarian", "mnLanguage.hu"),
    language("Japanese", "mnLanguage.ja"),
    language("Portuguese", "mnLanguage.pt"),
    language("Russian", "mnLanguage.ru"),
    language("Spanish", "mnLanguage.es"),
];

/// One language entry, which carries nothing but its caption and its name.
const fn language(caption: &'static str, name: &'static str) -> MenuEntry {
    MenuEntry {
        caption,
        accelerator: None,
        name,
        shortcut: None,
        handler: None,
        visible: true,
        enabled: true,
        children: &[],
    }
}

/// The entries a submenu holds, where the original does not use the resource's.
///
/// Only `Language` differs, but reading children through this rather than
/// through the field keeps that in one place.
#[must_use]
pub fn children_of(entry: &'static MenuEntry) -> &'static [MenuEntry] {
    if entry.name == "mnLanguage" {
        LANGUAGES
    } else {
        entry.children
    }
}

/// Whether a command is offered rather than greyed.
///
/// Anything not named here is offered, which is what the original does with the
/// great majority of its commands.
#[must_use]
pub fn is_enabled(name: &str, state: EditorState) -> bool {
    // Grouped by what each one waits for rather than by the menu it sits in,
    // because that is how the original groups them: the same condition turns
    // up in three different menus.
    match name {
        "mnStartInteractive" => state.has_components && !state.interactive_running,
        "mnStopInteractive" => state.interactive_running,
        // Nothing to write out, print, or fit a page to until the document
        // holds something.
        //
        // The `Export` and `Import` groups only, not their members: the
        // original greys the group and leaves every member of it offered, the
        // same shape it uses for `Arrange`. Greying the members as well would
        // say the rule twice, and nothing is reachable through a greyed
        // parent anyway.
        "Save" | "SaveAs" | "mnSaveAll" | "Export" | "Import" | "PrintSetup" | "mnPrintPreview"
        | "Print" | "PageWidth" | "WholePage"
        // Built-in analyses need a circuit, and do not require an external engine.
        | "CalculateNodalVoltages"
        | "CalculateOperatingPoint"
        | "ACTransferCharateristic"
        | "DCTransferCharacteristic"
        | "TemperatureAnalysis1"
        | "DigitalTransient"
        | "mnDigitalStepbyStep"
        | "SteadyStateSolver" => state.has_components,

        // Everything that acts on the selection, and a macro is entered from
        // one. `Arrange` is greyed as a group while its four members stay
        // offered, which is what the original does.
        "mnOpenMacro" | "Cut" | "Copy" | "mnDelete" | "mnRotateLeft" | "mnRotateRight"
        | "mnMirror" | "mnEditAttributes" | "mnEditSymbol" | "mnLock" | "mnUnlock"
        | "mnClearLock" | "mnArrange" => state.has_selection,

        // Paste follows the clipboard instead.
        "Paste" => state.clipboard_has_content,

        // The history commands follow the history.
        "mnUndo" => state.can_undo,
        "mnRedo" => state.can_redo,

        // Nothing to repeat until something has been run.
        // Nothing to repeat and nothing to show until something has been
        // run. The two tables show a run rather than starting one, so they
        // need no simulator - only a result.
        "RunLastSimulation" | "mnTableofACresults" | "mnTableofDCresults" => {
            state.has_run_a_simulation
        }

        // The macro commands need a macro open.
        "mnEditMacroProperties" | "mnExportMacro" => state.inside_macro,

        // The help commands need the original's help file, which only an
        // installation has. See TIARA-c5alqhq for why the port opens the
        // installed one rather than shipping or replacing it.
        "Contents" | "HelpOnComponents" => state.has_help,

        // The measurement card commands need a card. `mnOpenTestcard`
        // (01c77340) is a stub in this build like the imports below, but
        // the rule is the same either way and the card is the honest
        // reason; the other two are real handlers.
        "mnOpenTestcard" | "mnCloseTestcard" | "mnConfigFPGA" => state.has_hardware,


        // Never offered, and none of them because of a licence. Each one's
        // handler in the original is a stub: it takes no Sender - which
        // every live handler takes - and does nothing.
        //
        //   mnAIAssistant         01ca4da0   finalises a local string
        //   ImportTINA            01c83490   void f(void) { return; }
        //   ImportPalmtopCircuit  01c834a0   the same
        //   ImportPSpice          01c834b0   the same
        //   ImportDigit           01c92b60   the same
        //   ImportEDIF            01c834c0   clears three locals, returns
        //
        // The contrast with a command the licence really does stop settles
        // it: `ACVectorDiagramClick` at 01c97cf0 is a real handler that calls
        // the check at 0152b4a0 and does its work only when that check
        // passes. These have nothing to stop.
        //
        // The original leaves the five imports offered and they do nothing
        // when pressed, which is worse than saying so; the port has no
        // reader for any of those formats either, so it greys them. A
        // command that is offered should do something. See TIARA-rfa0uy5
        // and TIARA-uffopye.
        "mnAIAssistant"
        | "ImportTINA"
        | "ImportPalmtopCircuit"
        | "ImportPSpice"
        | "ImportEDIF"
        | "ImportDigit"
        // The breadboard view is not a second way of drawing the sheet, as
        // it looked from outside: it is a conversation with another
        // program. Both handlers call FUN_01ca13b0 - `New` with 0 and
        // `Continue` with 1 - and that one
        //
        //   asks FUN_01b1d9d0(L"pcbviewer.exe", 0) whether the viewer is
        //   running, launches it out of the install folder if it is not,
        //   and spins until it answers;
        //   reads ReadString("ComponentButtons", "BBoard") for the
        //   breadboard to open, and then sends the viewer two lines:
        //     NewBreadBoard(<that board>, <this circuit>)
        //     BreadBoardComplete(0|1)     <- the New/Continue difference
        //
        // So the picture of a breadboard is drawn by pcbviewer.exe and
        // never by TINA. The port does not launch the original's PCB
        // program - the same call already made for `Backannotate`, which
        // reads the board's file directly instead - and it has no
        // breadboard view of its own, so the pair is greyed rather than
        // offered and silent. A breadboard view of the port's own is a
        // feature in its own right, not a command on the sheet.
        | "mnBreadBoardViewNew"
        | "mnBreadBoardViewContinue" => false,

        _ => true,
    }
}

#[cfg(test)]
#[path = "command_state_tests.rs"]
mod command_state_tests;
