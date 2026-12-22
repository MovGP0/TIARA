//! Iced state for the recovered Schematic Editor instrument commands.
//!
//! The T&M menu opens one virtual instrument at a time. Every entry reaches the
//! same routine with two recovered numbers: which instrument, and whether it is
//! the simulated one or the real-time one driven by hardware.

/// The form the recovered handlers belong to.
pub const FORM_RESOURCE: &str = "SchematicEditor";

/// The instruments the T&M menu opens.
///
/// The discriminants are the recovered instrument codes, which is what makes
/// the gaps between them visible: the codes are not contiguous, and two
/// instruments sit well past the rest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Instrument {
    /// `mnTM.Voltmeter` ("&Multimeter").
    Multimeter = 1,
    /// `mnTM.Oscilloscope` ("&Oscilloscope").
    Oscilloscope = 2,
    /// `mnTM.FunctionGenerator` ("&Function Generator").
    FunctionGenerator = 3,
    /// `mnTM.SignalAnalyzer` ("&Signal Analyzer").
    SignalAnalyzer = 4,
    /// `mnTM.LogicAnalyzer` ("&Logic Analyzer").
    LogicAnalyzer = 5,
    /// `mnTM.DigitalSignalGenerator` ("&Digital Signal Generator").
    DigitalSignalGenerator = 6,
    /// `mnTM.XYRecorder` ("&XY Recorder").
    XyRecorder = 7,
    /// `mnTM.NetworkAnalyzer` ("&Network Analyzer").
    NetworkAnalyzer = 8,
    /// `mnTM.DCPowerSupply` ("DC &Power Supply").
    DcPowerSupply = 0x0E,
    /// `mnTM.SpectrumAnalyzer` ("S&pectrum Analyzer").
    SpectrumAnalyzer = 0x0F,
    /// `mnTM.ParameterAnalyzer` ("Pa&rameter Analyzer").
    ParameterAnalyzer = 0x10,
}

/// Which of the two instruments behind one menu entry is opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstrumentSource {
    /// The "Simulated" submenu entry, and the parent entry itself — clicking
    /// the parent opens the simulated instrument rather than the submenu's
    /// default.
    Simulated,
    /// The "Real-time" submenu entry, driven by attached hardware.
    RealTime,
}

pub trait InstrumentHost {
    /// Opens one instrument.
    fn open_instrument(&mut self, instrument: Instrument, source: InstrumentSource);
}

/// Opens one virtual instrument.
///
/// Implements Ghidra functions `FUN_01c903d0` at `0x01C903D0`, `FUN_01c903f0`
/// at `0x01C903F0`, `FUN_01c90410` at `0x01C90410`, `FUN_01c90430` at
/// `0x01C90430`, `FUN_01c90450` at `0x01C90450`, `FUN_01c90470` at
/// `0x01C90470`, `FUN_01c90490` at `0x01C90490`, `FUN_01c904b0` at
/// `0x01C904B0`, `FUN_01c904d0` at `0x01C904D0`, `FUN_01c904f0` at
/// `0x01C904F0`, `FUN_01c905f0` at `0x01C905F0`, `FUN_01c90610` at
/// `0x01C90610`, `FUN_01c90630` at `0x01C90630`, `FUN_01c90650` at
/// `0x01C90650`, `FUN_01c90670` at `0x01C90670`, `FUN_01c90690` at
/// `0x01C90690`, `FUN_01c906b0` at `0x01C906B0`, `FUN_01c906d0` at
/// `0x01C906D0`, `FUN_01c906f0` at `0x01C906F0`, and `FUN_01c9c390` at
/// `0x01C9C390`.
///
/// Every T&M entry is a one-line call into the same routine, so all twenty
/// share this flow. The parent menu entries are wired to the simulated handler
/// rather than to a chooser, which is why clicking "Oscilloscope" opens the
/// simulated one without asking.
///
/// The DC power supply and the parameter analyzer have no simulated/real-time
/// pair; the recovered handlers still pass the real-time flag for both.
pub fn open_instrument(
    instrument: Instrument,
    source: InstrumentSource,
    host: &mut impl InstrumentHost,
) {
    host.open_instrument(instrument, source);
}

/// The FPGA tool chains the download submenu exports to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum FpgaToolchain {
    /// `mnExportToISE` ("Xilinx ISE..."), recovered code `0`.
    XilinxIse = 0,
    /// `mnExportToVivado` ("Xilinx Vivado..."), recovered code `1`.
    XilinxVivado = 1,
    /// `mnExportToQuartus` ("Intel Quartus..."), recovered code `2`.
    IntelQuartus = 2,
}

pub trait FpgaExportHost {
    /// Exports the circuit for one tool chain.
    fn export_to_fpga(&mut self, toolchain: FpgaToolchain);
}

/// Implements Ghidra functions `FUN_01c9b0c0` at `0x01C9B0C0`, `FUN_01c9b0f0`
/// at `0x01C9B0F0`, and `FUN_01c9b0d0` at `0x01C9B0D0`.
///
/// Exports the circuit to one FPGA tool chain.
///
/// The three entries differ only in the recovered code they pass, and the codes
/// do not follow the menu order — Vivado is `1` while Quartus, listed above it,
/// is `2`.
pub fn export_to_fpga(toolchain: FpgaToolchain, host: &mut impl FpgaExportHost) {
    host.export_to_fpga(toolchain);
}

/// How the breadboard view is opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BreadboardStart {
    /// `mnBreadBoardViewNew` ("New"), recovered code `0`.
    New,
    /// `mnBreadBoardViewContinue` ("Continue"), recovered code `1`.
    Continue,
}

pub trait BreadboardHost {
    /// Opens the breadboard view.
    fn open_breadboard(&mut self, start: BreadboardStart);
}

/// Implements Ghidra functions `FUN_01ca19d0` at `0x01CA19D0` and
/// `FUN_01ca19e0` at `0x01CA19E0`.
///
/// Opens the breadboard view, either fresh or on the layout already built.
///
/// The two entries pass nothing but the flag, so what "continue" restores is
/// decided entirely by the breadboard view rather than by the menu.
pub fn open_breadboard(start: BreadboardStart, host: &mut impl BreadboardHost) {
    host.open_breadboard(start);
}

pub trait LabExplorerHost {
    /// Starts the `LabExplorer` download for one menu entry.
    fn download_to_lab_explorer(&mut self);
}

/// Implements Ghidra function `FUN_01ca3ac0` at `0x01CA3AC0`.
///
/// Handles `MainMenu.mnTM.DownloadtoLabExplorer1.OnClick`
/// ("Download to `LabExplorer`...").
///
/// Starts the download. The recovered handler forwards its `Sender` rather than
/// the form, so the shared routine reads the entry that was clicked and not the
/// editor's state.
pub fn download_to_lab_explorer(host: &mut impl LabExplorerHost) {
    host.download_to_lab_explorer();
}

#[cfg(test)]
mod schematic_editor_instruments_tests;

/// How far apart one instrument's slots sit in the open-window table.
///
/// Part of Ghidra function `FUN_01c8f600` at `0x01C8F600`.
pub const INSTRUMENT_SLOT_STRIDE: usize = 0x40;

/// How far apart the two sources sit within one instrument's slots.
pub const SOURCE_SLOT_STRIDE: usize = 0x20;

/// How far apart one source's windows sit.
pub const WINDOW_SLOT_STRIDE: usize = 8;

/// The offset the table is indexed from.
///
/// The instrument codes start at one rather than zero and the table has a
/// header, and this bias absorbs both — which is why the arithmetic is worth
/// keeping literally rather than being rewritten as a clean index.
pub const SLOT_TABLE_BIAS: usize = 0x38;

impl InstrumentSource {
    /// The index the recovered table is built around.
    ///
    /// Part of Ghidra function `FUN_01c8f600` at `0x01C8F600`.
    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Simulated => 0,
            Self::RealTime => 1,
        }
    }
}

/// Where one instrument window's slot sits in the open-window table.
///
/// Part of Ghidra function `FUN_01c8f600` at `0x01C8F600`.
///
/// The table is two-dimensional — instrument by source — with room for
/// several windows of each, so one instrument can have a simulated and a
/// real-time window open at once without either standing in for the other.
#[must_use]
pub const fn preset_slot_offset(
    instrument: Instrument,
    source: InstrumentSource,
    window: usize,
) -> usize {
    (instrument as usize) * INSTRUMENT_SLOT_STRIDE
        + source.index() * SOURCE_SLOT_STRIDE
        + window * WINDOW_SLOT_STRIDE
        - SLOT_TABLE_BIAS
}

/// Pulls one numbered section out of the saved-settings blob.
///
/// Part of Ghidra function `FUN_01c8f600` at `0x01C8F600`.
///
/// The blob holds every preset run together, each opened by its own number
/// followed by a separator, so a section runs from its own marker to the
/// marker of the one after it — and the last section runs to the end because
/// there is no next marker to stop at. Numbering the markers rather than
/// counting separators is what lets a preset's own text contain the
/// separator.
#[must_use]
pub fn preset_section(blob: &str, index: usize, separator: &str) -> Option<String> {
    let marker = format!("{index}{separator}");
    let start = blob.find(&marker)? + marker.len();

    let next = format!("{}{separator}", index + 1);
    let end = blob[start..]
        .find(&next)
        .map_or(blob.len(), |offset| start + offset);

    Some(blob[start..end].to_owned())
}

/// What opening a saved instrument preset needs from the editor.
pub trait InstrumentPresetHost {
    /// The saved settings for one instrument and source, and how many presets
    /// they hold.
    fn saved_presets(
        &mut self,
        instrument: Instrument,
        source: InstrumentSource,
    ) -> Option<(String, usize)>;

    /// The separator the blob's markers use.
    fn preset_separator(&mut self) -> String;

    /// Which preset is currently in force.
    fn current_preset(&mut self, instrument: Instrument, source: InstrumentSource) -> usize;

    /// The instrument's own menu caption, which the picker is titled with.
    fn instrument_caption(&mut self, instrument: Instrument) -> Option<String>;

    /// Shows the picker and returns what the user chose.
    fn choose_preset(
        &mut self,
        caption: Option<&str>,
        presets: &[String],
        current: usize,
    ) -> Option<usize>;

    /// Whether the instrument already has a window open for this source.
    fn window_open(&mut self, instrument: Instrument, source: InstrumentSource) -> bool;

    /// Opens one, under the chosen preset.
    fn open_window(&mut self, instrument: Instrument, source: InstrumentSource, preset: usize);
}

/// What opening a preset came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresetOutcome {
    /// There were no saved presets at all.
    NoPresets,
    /// The user closed the picker.
    Cancelled,
    /// A preset was chosen and a window opened for it.
    Opened(usize),
    /// A preset was chosen, but a window was already open.
    AlreadyOpen(usize),
}

/// Implements Ghidra function `FUN_01c8f600` at `0x01C8F600`.
///
/// Opens one of an instrument's saved presets.
///
/// The picker is titled with the instrument's own menu caption rather than a
/// caption of its own, so the dialog says what the user clicked to get there.
/// An instrument the recovered switch does not name gets no caption at all
/// and the picker still opens — the caption is a nicety, not a requirement.
///
/// A chosen preset only opens a window when one is not already open for that
/// instrument *and that source*: the simulated and real-time windows are
/// separate slots, so opening a preset for one does not disturb the other.
///
/// The chosen index is recorded before the window is opened, so the window
/// finds the preset already in force rather than being told about it
/// afterwards.
pub fn open_instrument_preset(
    host: &mut impl InstrumentPresetHost,
    instrument: Instrument,
    source: InstrumentSource,
) -> PresetOutcome {
    let Some((blob, count)) = host.saved_presets(instrument, source) else {
        return PresetOutcome::NoPresets;
    };
    if count == 0 {
        return PresetOutcome::NoPresets;
    }

    let separator = host.preset_separator();
    let presets: Vec<String> = (0..count)
        .map(|index| preset_section(&blob, index, &separator).unwrap_or_default())
        .collect();

    let current = host.current_preset(instrument, source);
    let caption = host.instrument_caption(instrument);

    let Some(chosen) = host.choose_preset(caption.as_deref(), &presets, current) else {
        return PresetOutcome::Cancelled;
    };
    if chosen >= count {
        return PresetOutcome::Cancelled;
    }

    if host.window_open(instrument, source) {
        return PresetOutcome::AlreadyOpen(chosen);
    }

    host.open_window(instrument, source, chosen);
    PresetOutcome::Opened(chosen)
}
