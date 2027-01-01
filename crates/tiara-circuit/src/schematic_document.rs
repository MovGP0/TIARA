//! What is on the sheet, and what the editor can do to it.
//!
//! The editor has had a menu, a toolbar and a palette for some time and
//! nothing to point them at: the commands that cut, rotate, mirror, arrange or
//! undo had no document to act on, and the conditions that decide whether they
//! are offered - whether anything is drawn, whether anything is selected -
//! could never turn true. This is that document.
//!
//! Positions are in the whole grid units the editor counts in and reports in
//! its status bar, not in pixels: the sheet is a grid and everything on it
//! sits on it.
//!
//! Undo is kept by snapshot rather than by recording each change and its
//! inverse. A schematic small enough to edit by hand is small enough to copy,
//! and a snapshot cannot disagree with the change it was taken before, which
//! an inverse can.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::equation_text::{self, TextError, TextFormat};
use crate::schematic_file::{
    ComponentFault, Error as SchematicError, NativeLinearModel, digital, speaker, texts,
};
use serde::{Deserialize, Serialize};

#[cfg(test)]
#[path = "schematic_catalogue_tests.rs"]
mod catalogue_tests;

#[path = "schematic_digital_bindings.rs"]
mod digital_bindings;
#[path = "schematic_packages.rs"]
mod packages;
#[path = "schematic_renumber.rs"]
mod renumber;
pub use digital_bindings::{DigitalBinding, DigitalModel};
pub use packages::{FootprintChange, FootprintReplacement, FootprintRow};

#[path = "schematic_block.rs"]
pub mod block;
#[path = "schematic_bom.rs"]
mod bom;
pub mod exam;
pub mod macro_properties;
pub mod reconciliation;
#[path = "schematic_symbol_edit.rs"]
mod symbol_edit;
#[path = "schematic_text_appearance.rs"]
mod text_appearance;
mod xml_translation;
pub use text_appearance::{TextAppearance, TextBorder, TextProperties};
pub use xml_translation::{XmlTextChange, XmlTranslation};

#[path = "schematic_clipboard.rs"]
mod clipboard;
pub use clipboard::{PasteLabels, SchematicClipboard};
#[path = "schematic_groups.rs"]
mod groups;
pub use groups::{Group, GroupPort, GroupView};
#[path = "schematic_auto_move.rs"]
mod auto_move;
#[path = "schematic_auto_wire.rs"]
mod auto_wire;
pub mod design;
#[path = "schematic_focus.rs"]
mod focus;
#[path = "kicad_project.rs"]
pub mod kicad_project;
pub mod values;
#[path = "virtual_connections.rs"]
pub mod virtual_connections;
#[path = "schematic_wire_crossing.rs"]
mod wire_crossing;

/// How many states back the editor can go.
///
/// The original offers an unbounded undo in its options; this keeps a bound so
/// a long session cannot grow without limit, and the bound is large enough
/// that reaching it takes deliberate work.
pub const HISTORY_DEPTH: usize = 128;

/// A place on the sheet, in whole grid units.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Hash, Serialize, Deserialize,
)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

impl Point {
    #[must_use]
    pub const fn new(x: i32, y: i32) -> Self {
        Self { x, y }
    }

    /// The same place moved by `dx` and `dy`, which cannot run off the end of
    /// the range: a sheet never reaches it, and a drag that somehow did should
    /// stop rather than wrap.
    #[must_use]
    pub const fn moved(self, dx: i32, dy: i32) -> Self {
        Self {
            x: self.x.saturating_add(dx),
            y: self.y.saturating_add(dy),
        }
    }
}

/// How far a part is turned from the way it was drawn.
///
/// The original turns parts in quarter turns and nothing finer, which is why
/// `Rotate Left` and `Rotate Right` are commands rather than an angle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Rotation {
    #[default]
    None,
    Quarter,
    Half,
    ThreeQuarters,
}

impl Rotation {
    /// The four, in the order a right turn visits them.
    pub const ALL: [Self; 4] = [Self::None, Self::Quarter, Self::Half, Self::ThreeQuarters];

    #[must_use]
    pub const fn right(self) -> Self {
        match self {
            Self::None => Self::Quarter,
            Self::Quarter => Self::Half,
            Self::Half => Self::ThreeQuarters,
            Self::ThreeQuarters => Self::None,
        }
    }

    #[must_use]
    pub const fn left(self) -> Self {
        match self {
            Self::None => Self::ThreeQuarters,
            Self::Quarter => Self::None,
            Self::Half => Self::Quarter,
            Self::ThreeQuarters => Self::Half,
        }
    }

    /// The turn a number of degrees names, to the nearest quarter.
    ///
    /// Reading a sheet written by something else brings a turn as a number,
    /// and anything that is not a quarter is rounded to one - this editor
    /// turns parts in quarters and nothing else.
    #[must_use]
    pub const fn from_degrees(degrees: u32) -> Self {
        match (degrees % 360) / 90 {
            1 => Self::Quarter,
            2 => Self::Half,
            3 => Self::ThreeQuarters,
            _ => Self::None,
        }
    }

    /// The turn in degrees, which is what a drawing needs.
    #[must_use]
    pub const fn degrees(self) -> u16 {
        match self {
            Self::None => 0,
            Self::Quarter => 90,
            Self::Half => 180,
            Self::ThreeQuarters => 270,
        }
    }
}

/// What identifies one thing on the sheet.
///
/// Parts and wires are numbered from the same counter, so an identifier says
/// which thing it is without saying which kind, and a selection can hold both.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Id(u32);

impl Id {
    #[must_use]
    pub const fn number(self) -> u32 {
        self.0
    }

    /// An id that stands for no part.
    ///
    /// A sheet never hands one of these out - it numbers from one - so it
    /// is only useful for naming a part that is not on a sheet at all.
    #[must_use]
    pub const fn none() -> Self {
        Self(0)
    }
}

/// One part on the sheet.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Part {
    pub id: Id,
    /// What the palette called it, which is how it is drawn.
    pub kind: String,
    pub at: Point,
    pub rotation: Rotation,
    pub mirrored: bool,
    /// What the original prints beside it, such as `R1`.
    pub label: String,
    /// Whether the part is drawn but left out of the circuit.
    ///
    /// `Edit > Hide/Reconnect` is one command that does both: it takes a part
    /// out of the circuit without taking it off the sheet, and puts it back.
    pub hidden: bool,
    /// Whether the part is locked against being changed.
    ///
    /// The `Edit > Sharing` group locks parts so that someone else working on
    /// the same schematic cannot move or alter them.
    pub locked: bool,
    /// Where a wire may be joined to it.
    ///
    /// Empty where the symbol is not known, and then the part joins a net at
    /// its own place instead. See [`crate::netlist`].
    #[serde(default)]
    pub pins: Vec<Pin>,
    /// What the part is worth, as it is written beside it - `1k`, `10n`,
    /// `2N2222`.
    ///
    /// Empty until someone says, because nothing in the catalogue says for
    /// them: a `.tld` entry carries a part's pins and its symbol and no
    /// value. A netlist leaves the value off a part that has none rather
    /// than inventing one. See [`crate::spice_netlist`].
    #[serde(default)]
    pub value: String,
    /// Exact catalogue and symbol identity for an installed model.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub catalogue: Option<crate::device_catalogue::Identity>,
    /// Exact installed registry identity, independent of display names.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registry: Option<crate::component_registry::Identity>,
    /// Electrical model evidence bound to a native record at import.
    #[serde(skip)]
    pub(crate) native_linear_model:
        Option<Result<crate::schematic_file::NativeLinearModel, &'static str>>,
    /// A lossless display annotation. Never used as evidence for simulation.
    #[serde(
        default,
        rename = "tolerancePercent",
        skip_serializing_if = "Option::is_none"
    )]
    native_tolerance: Option<crate::schematic_file::passives::Tolerance>,
    /// A TIARA stock header whose placeholder can be replaced on first assignment.
    #[serde(skip)]
    stock_footprint: Option<&'static str>,
    /// User-selected or source-derived package. Physical assignments come from the user's library.
    #[serde(skip)]
    native_package: Option<Arc<crate::package::PackageSelection>>,
    /// Four keyed values from the native common property table, independent
    /// of any model-specific parameters or footprint pin swaps.
    #[serde(skip)]
    native_bom: Option<Arc<[String; 4]>>,
    /// Full native module identity, even when it is not a routable package.
    #[serde(skip)]
    native_module: Option<Arc<crate::schematic_file::module_name::Module>>,
    /// Saved capacitor voltage or inductor current from the native property record.
    #[serde(skip)]
    native_startup_field: Option<crate::schematic_file::passives::StartupField>,
    /// Digital records follow edits and undo, including before the first save.
    #[serde(skip)]
    pub(crate) native_digital: Option<Result<Arc<digital::Device>, &'static str>>,
    /// The imported origin can be represented exactly on the connectivity grid.
    #[serde(skip)]
    native_origin: NativeOrigin,
    /// The drawing belongs to this instance, independent of its body parts.
    #[serde(skip)]
    pub(crate) native_macro: Option<Arc<crate::schematic_file::native_macro::Instance>>,
}

// Most electrical evidence is derived from the native source. The editable
// values are compared because they participate in history and save checkpoints.
impl PartialEq for Part {
    fn eq(&self, other: &Self) -> bool {
        self.id == other.id
            && self.kind == other.kind
            && self.at == other.at
            && self.rotation == other.rotation
            && self.mirrored == other.mirrored
            && self.label == other.label
            && self.hidden == other.hidden
            && self.locked == other.locked
            && self.pins == other.pins
            && self.value == other.value
            && self.catalogue == other.catalogue
            && self.registry == other.registry
            && self.native_tolerance == other.native_tolerance
            && self.native_package == other.native_package
            && self.unmapped_module_name() == other.unmapped_module_name()
            // A draft round trip can discard the native editor capability.
            // Only populated values and actual faults are persistent changes.
            && self.populated_bom_parameters() == other.populated_bom_parameters()
            && self.native_generator_signal_bytes() == other.native_generator_signal_bytes()
            && self.native_storage_startup_bytes() == other.native_storage_startup_bytes()
            && self.editable_fault().unwrap_or(ComponentFault::Normal)
                == other.editable_fault().unwrap_or(ComponentFault::Normal)
            && self.native_speaker_channel() == other.native_speaker_channel()
            && self.mcu_program() == other.mcu_program()
            && self.native_digital == other.native_digital
    }
}

impl Eq for Part {}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum NativeOrigin {
    #[default]
    Unverified,
    GridPoint,
}

impl Part {
    fn reference_prefix(&self) -> &str {
        if let Some(crate::device_catalogue::Symbol::Library { fields, .. }) =
            self.catalogue.as_ref().map(|identity| &identity.symbol)
        {
            return renumber::library_prefix(fields);
        }
        if self.kind == "Macro" && self.registry.is_none() {
            return "U";
        }
        if self.native_speaker_channel().is_some() {
            return "SP";
        }
        if let Some(identity) = &self.registry {
            return match identity.designator.as_str() {
                "" | "Label" => "U",
                prefix => prefix,
            };
        }
        if self.catalogue.is_none()
            && let Some(device) =
                crate::draft_symbols::for_part(self).and_then(|symbol| symbol.instrument.as_ref())
        {
            return &device.designator;
        }
        &self.kind
    }

    fn loaded(
        id: Id,
        kind: impl Into<String>,
        at: Point,
        rotation: Rotation,
        mirrored: bool,
        label: impl Into<String>,
        value: impl Into<String>,
    ) -> Self {
        Self {
            id,
            kind: kind.into(),
            at,
            rotation,
            mirrored,
            label: label.into(),
            hidden: false,
            locked: false,
            pins: Vec::new(),
            value: value.into(),
            catalogue: None,
            registry: None,
            native_linear_model: None,
            native_startup_field: None,
            native_tolerance: None,
            stock_footprint: None,
            native_package: None,
            native_bom: None,
            native_module: None,
            native_digital: None,
            native_origin: NativeOrigin::Unverified,
            native_macro: None,
        }
    }

    /// Why an imported pulse generator cannot expose a sequence editor.
    #[must_use]
    pub fn native_pulse_error(&self) -> Option<&'static str> {
        match self.native_digital.as_ref()? {
            Err(reason) if self.kind == "PSG" => Some(reason),
            _ => None,
        }
    }

    /// Verified absolute times in seconds and the level held from each time.
    #[must_use]
    pub fn native_pulse(&self) -> Option<&[(f64, digital::PulseLevel)]> {
        Some(&self.native_pulse_sequence()?.rows)
    }

    /// Editable native pulse settings including the one-based repeat point.
    #[must_use]
    pub fn native_pulse_sequence(&self) -> Option<&digital::PulseSequence> {
        match self.native_digital.as_ref()?.as_ref().ok()?.as_ref() {
            digital::Device::Pulse(sequence) | digital::Device::ReferencedPulse(sequence, _) => {
                Some(sequence)
            }
            _ => None,
        }
    }

    /// Settings for the native built-in signal editor, when available.
    #[must_use]
    pub fn native_generator_signal(&self) -> Option<crate::schematic_file::GeneratorSignal> {
        self.native_generator()?.editable_signal()
    }

    /// Reads the selected WAV file or the generator's saved embedded audio for audition.
    ///
    /// # Errors
    /// Reports an unavailable generator, unresolved file, or invalid PCM WAV.
    pub fn native_generator_wav_audio(
        &self,
        path: &str,
        absolute: bool,
        directory: Option<&std::path::Path>,
    ) -> Result<Vec<u8>, String> {
        self.native_generator()
            .ok_or("Select an editable native generator to play a WAV file.")?
            .wav_audio(path, absolute, directory)
    }

    /// Fault property of a decoded passive, independent source or generator.
    /// Unknown or unsupported records retain their original model error.
    #[must_use]
    pub const fn component_fault(&self) -> Option<crate::schematic_file::ComponentFault> {
        use crate::schematic_file::NativeLinearModel;
        match &self.native_linear_model {
            Some(Ok(NativeLinearModel::Passive(model))) => Some(model.fault()),
            Some(Ok(NativeLinearModel::DcSource(model) | NativeLinearModel::Generator(model))) => {
                Some(model.fault())
            }
            _ => None,
        }
    }

    /// Only a fully decoded native passive has a writable fault property.
    /// Sources may have a known fault for simulation without an editable one.
    #[must_use]
    pub const fn editable_fault(&self) -> Option<ComponentFault> {
        match &self.native_linear_model {
            Some(Ok(NativeLinearModel::Passive(model))) => Some(model.fault()),
            _ => None,
        }
    }

    fn native_generator(&self) -> Option<&crate::schematic_file::sources::Model> {
        match self.native_linear_model.as_ref()? {
            Ok(crate::schematic_file::NativeLinearModel::Generator(model)) => Some(model),
            _ => None,
        }
    }

    pub(crate) fn native_generator_signal_bytes(&self) -> Option<&[u8]> {
        self.native_generator()?.editable_signal_bytes()
    }

    /// Outer None means no editable speaker. Some(None) is a speaker load
    /// with its audio output turned off.
    #[must_use]
    pub const fn native_speaker_channel(&self) -> Option<Option<speaker::SpeakerChannel>> {
        match &self.native_linear_model {
            Some(Ok(NativeLinearModel::Speaker(model))) => Some(model.channel),
            _ => None,
        }
    }

    /// Package selected in the native component header, if it has no pin overrides.
    #[must_use]
    pub fn native_package(&self) -> Option<&crate::package::PackageId> {
        self.native_package_selection()
            .filter(|s| s.permutations.is_empty())
            .map(|s| &s.id)
    }

    /// The original footprint and all decoded overrides. Apply these together.
    #[must_use]
    pub fn native_package_selection(&self) -> Option<&crate::package::PackageSelection> {
        self.native_package.as_deref()
    }

    /// Symmetric relative tolerance, in percentage points, from a verified
    /// passive record. Zero and unsupported distributions have no annotation.
    #[must_use]
    pub fn native_tolerance_percent(&self) -> Option<f32> {
        self.native_tolerance.map(f32::from)
    }

    /// The editable initial voltage or current of a verified native storage record.
    #[must_use]
    pub fn native_storage_startup(&self) -> Option<crate::schematic_file::StorageStartup> {
        self.native_startup_field.as_ref()?.properties()
    }

    /// Whether the native startup record stores an enable/disable option.
    #[must_use]
    pub fn native_storage_startup_can_disable(&self) -> bool {
        self.native_startup_field
            .as_ref()
            .is_some_and(crate::schematic_file::passives::StartupField::can_disable)
    }

    pub(crate) fn saved_storage_initial_value(
        &self,
        bindings: &crate::global_parameters::Bindings,
    ) -> Result<Option<f64>, String> {
        self.native_startup_field
            .as_ref()
            .map_or(Ok(None), |startup| startup.initial_value(bindings))
    }

    pub(crate) fn native_storage_startup_bytes(&self) -> Option<&[u8]> {
        Some(self.native_startup_field.as_ref()?.bytes())
    }

    pub(crate) fn has_verified_grid_origin(&self) -> bool {
        self.native_origin == NativeOrigin::GridPoint
    }

    /// Where each of this part's pins is on the sheet, turned as it sits.
    #[must_use]
    pub fn pin_places(&self) -> Vec<(&str, Point)> {
        self.pins
            .iter()
            .map(|pin| {
                (
                    pin.name.as_str(),
                    pin.at(self.at, self.rotation, self.mirrored),
                )
            })
            .collect()
    }

    /// Legacy parts without a resolved pinout use their origin as a contact.
    /// Explicit mechanical artwork never creates a connection.
    pub(crate) fn joins_at_origin(&self) -> bool {
        self.pins.is_empty()
            && !self
                .catalogue
                .as_ref()
                .is_some_and(|id| crate::library_symbol::is_mechanical(&id.symbol))
    }

    /// Everywhere a wire may join this part.
    ///
    /// Its pins where it has them, and otherwise its own place - which is
    /// all that could be said before symbols carried pins.
    #[must_use]
    pub fn joins(&self) -> Vec<Point> {
        if self.joins_at_origin() {
            return vec![self.at];
        }
        self.pin_places().into_iter().map(|(_, at)| at).collect()
    }
}

/// One place on a part that a wire can be joined to.
///
/// The offset is in whole grid squares from the part's own place, as the
/// symbol draws it before it is turned or mirrored. Where the symbol comes
/// from a device library it is [`crate::ddb_device::Place::in_squares`] of
/// the pin's place; a part whose symbol is not known carries none, and then
/// the part joins a net at its own place as it always did.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pin {
    /// What the pin is called on the symbol, such as `IN` or `GPMC_A0`.
    pub name: String,
    /// How far from the part's place it sits, unturned.
    pub offset: Point,
    /// Which way it points away from the symbol, unturned.
    ///
    /// On a gate this says which pins are inputs and which is the output:
    /// exactly one faces the odd way. See
    /// [`crate::logic_gate::output_pin`], which was measured across every
    /// gate the component bar offers.
    #[serde(default)]
    pub facing: crate::ddb_device::Facing,
}

impl Pin {
    /// A pin at an offset.
    pub fn new(name: impl Into<String>, offset: Point) -> Self {
        Self {
            name: name.into(),
            offset,
            facing: crate::ddb_device::Facing::default(),
        }
    }

    /// The same pin, facing a given way.
    #[must_use]
    pub const fn facing(mut self, facing: crate::ddb_device::Facing) -> Self {
        self.facing = facing;
        self
    }

    /// Where this pin is on the sheet, for a part placed and turned so.
    ///
    /// Mirroring is across the upright, which is what `Edit > Mirror` does,
    /// and it is applied before the turn - the same order the drawing uses,
    /// so a pin lands where it is drawn.
    #[must_use]
    pub const fn at(&self, place: Point, rotation: Rotation, mirrored: bool) -> Point {
        let x = if mirrored {
            -self.offset.x
        } else {
            self.offset.x
        };
        let y = self.offset.y;
        let (x, y) = match rotation {
            Rotation::None => (x, y),
            Rotation::Quarter => (-y, x),
            Rotation::Half => (-x, -y),
            Rotation::ThreeQuarters => (y, -x),
        };
        Point::new(place.x + x, place.y + y)
    }
}

/// What a line between two places carries.
///
/// The original draws a bus with the same two clicks as a wire and tells them
/// apart by how it is drawn and what may connect to it, so they are one thing
/// here with a mark saying which.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum WireKind {
    #[default]
    Wire,
    Bus,
}

/// One wire or bus, between two places on the grid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wire {
    pub id: Id,
    pub from: Point,
    pub to: Point,
    pub kind: WireKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub identifier: Option<WireIdentifier>,
}

impl Wire {
    /// Named wire ID, excluding anonymous groups used to retain bends.
    #[must_use]
    pub fn named_identifier(&self) -> Option<&WireIdentifier> {
        self.identifier.as_ref().filter(|id| !id.name.is_empty())
    }
}

/// A stored wire ID shared by the projected segments of a native wire.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireIdentifier {
    pub group: Id,
    /// Empty for a native polyline with no user-assigned name.
    pub name: String,
    pub visible: bool,
}

/// What a drawn shape is.
///
/// The Insert > Shape tools use two grid anchors or a polygon vertex list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ShapeKind {
    #[default]
    Line,
    ArrowLinear,
    ArrowRoundedCorner,
    ArrowCircular,
    Polygon,
    Rectangle,
    Ellipse,
    Arc,
}

impl ShapeKind {
    /// The eight the resource offers, in the order it lists them.
    pub const ALL: [Self; 8] = [
        Self::Line,
        Self::ArrowLinear,
        Self::ArrowRoundedCorner,
        Self::ArrowCircular,
        Self::Polygon,
        Self::Rectangle,
        Self::Ellipse,
        Self::Arc,
    ];

    /// The name the resource gives the command that draws it.
    #[must_use]
    pub const fn command(self) -> &'static str {
        match self {
            Self::Line => "mnLine",
            Self::ArrowLinear => "mnArrowLinear",
            Self::ArrowRoundedCorner => "mnArrowRoundedCorner",
            Self::ArrowCircular => "mnArrowCircular",
            Self::Polygon => "mnPolygon",
            Self::Rectangle => "mnRectangle",
            Self::Ellipse => "mnEllipse",
            Self::Arc => "mnArc",
        }
    }

    /// Which shape that command draws, if it draws one.
    #[must_use]
    pub fn from_command(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.command() == name)
    }
}

/// What a piece of writing on the sheet is for.
///
/// The original puts three things down that are a place and some text: a note,
/// and the two terminals an analysis measures between. They differ in what
/// they mean to a run rather than in what they are, so they are one thing here
/// with a mark saying which.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum NoteKind {
    /// `Insert > Text`, which says something to a reader and nothing to a run.
    #[default]
    Text,
    /// `Insert > Input`.
    Input,
    /// `Insert > Output`.
    Output,
}

impl NoteKind {
    /// The three, in the order the resource lists them.
    pub const ALL: [Self; 3] = [Self::Text, Self::Input, Self::Output];

    /// The name the resource gives the command that puts one down.
    #[must_use]
    pub const fn command(self) -> &'static str {
        match self {
            Self::Text => "mnText",
            Self::Input => "mnInput",
            Self::Output => "mnOutput",
        }
    }

    /// Which one that command puts down, if it puts one down.
    #[must_use]
    pub fn from_command(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.command() == name)
    }

    /// What one is called before it is given a name of its own.
    #[must_use]
    pub const fn default_text(self) -> &'static str {
        match self {
            Self::Text => "Text",
            Self::Input => "IN",
            Self::Output => "OUT",
        }
    }
}

/// One piece of writing on the sheet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Note {
    pub id: Id,
    pub kind: NoteKind,
    pub at: Point,
    pub text: String,
    /// The reference terminal of an analysis marker. The first terminal is `at`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub marker: Option<AnalysisMarker>,
    #[serde(default, skip_serializing_if = "NotePurpose::is_plain")]
    pub purpose: NotePurpose,
    #[serde(
        default,
        rename = "textFormat",
        skip_serializing_if = "TextFormat::is_plain"
    )]
    pub text_format: TextFormat,
    #[serde(
        default,
        rename = "nativeText",
        skip_serializing_if = "Option::is_none"
    )]
    pub native_text: Option<NativeText>,
    /// Draft overrides. Native notes keep their appearance in the native object.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub appearance: Option<TextAppearance>,
    /// The original TSC terminal coordinates hold sub-grid offsets.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub(crate) rounded_native_terminals: bool,
    /// An older native marker may lack the entire caption block, even when
    /// its subtype would normally allow a label. An empty string is distinct.
    #[serde(
        default,
        rename = "nativeCaptionAbsent",
        skip_serializing_if = "std::ops::Not::not"
    )]
    pub(crate) native_caption_absent: bool,
}

/// Presentation of a native schematic text object. The original record also
/// retains the embedded drawing state and the original encoded strings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NativeText {
    /// Eighth-grid offsets from the note's integer grid point.
    pub sub_grid: [u8; 2],
    pub font_family: String,
    pub font_color: u32,
    pub font_size: u32,
    pub font_style: u32,
    pub symbol_font: String,
    pub mode: u8,
    pub background: Option<u32>,
    pub border: bool,
    #[serde(default)]
    pub border_style: TextBorder,
    #[serde(default = "text_appearance::native_ratios")]
    pub ratios: [u16; 6],
    #[serde(default)]
    pub(crate) supports_popup: bool,
    pub line_attributes: Vec<i32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnalysisMarker {
    pub reference: Point,
    /// Native analysis subtype. Negative values identify input markers.
    pub subtype: i16,
}

/// A text object's semantic role, separate from its Insert-menu kind.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum NotePurpose {
    #[default]
    Plain,
    /// The recovered type-8/state-2 global parameter text.
    GlobalParameters,
    /// The recovered type-8/state-4 SPICE command text.
    SpiceCommands,
    /// Python Shell's subtype-7 text. Always inert when a schematic is loaded.
    PythonScript,
}

impl NotePurpose {
    #[must_use]
    pub const fn is_plain(&self) -> bool {
        matches!(self, Self::Plain)
    }
}

impl Note {
    /// Whether Set Label can edit this two-terminal analysis marker.
    #[must_use]
    pub const fn can_set_marker_label(&self) -> bool {
        // FUN_017BD8B0 checks the signed subtype. FUN_017BD8C0 and the
        // native reader FUN_017BDED0 both gate caption access at slot 0x278.
        matches!(
            (self.kind, self.marker),
            (NoteKind::Input, Some(AnalysisMarker { subtype: -1, .. }))
                | (NoteKind::Output, Some(AnalysisMarker { subtype: 0.., .. }))
        ) && !self.native_caption_absent
            && self.purpose.is_plain()
            && self.text_format.is_plain()
            && self.native_text.is_none()
    }

    /// Ordinary text uses the memo editor. Other notes have their own dialogs.
    #[must_use]
    pub fn is_editable_text(&self) -> bool {
        self.kind == NoteKind::Text
            && self.purpose.is_plain()
            && self.marker.is_none()
            && self
                .native_text
                .as_ref()
                .is_none_or(|native| matches!(native.mode, 0 | 3))
    }

    /// Literal-only renderers must not display equation source as mathematics.
    #[must_use]
    pub fn literal_display_text(&self) -> &str {
        match self.text_format {
            TextFormat::Plain => &self.text,
            TextFormat::Tina => "Formatted text renderer required.",
        }
    }

    #[must_use]
    pub const fn is_parameter_text(&self) -> bool {
        matches!(self.kind, NoteKind::Text) && matches!(self.purpose, NotePurpose::GlobalParameters)
    }

    #[must_use]
    pub const fn is_spice_command_text(&self) -> bool {
        matches!(self.kind, NoteKind::Text) && matches!(self.purpose, NotePurpose::SpiceCommands)
    }

    #[must_use]
    pub const fn is_python_script(&self) -> bool {
        matches!(self.kind, NoteKind::Text) && matches!(self.purpose, NotePurpose::PythonScript)
    }
}

#[path = "schematic_parameter_text.rs"]
mod parameter_text;
pub use parameter_text::{ParameterTextAction, ParameterTextChange, ParameterTextError};

#[path = "schematic_spice_commands.rs"]
mod spice_commands;
pub use spice_commands::{SpiceTextAction, SpiceTextChange, SpiceTextError};

#[path = "schematic_shapes.rs"]
mod shapes;

/// Polygon anchors are the minimum and maximum corners of its vertex bounds.
/// Other tools store their two clicks in drawing order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "shapes::StoredShape")]
pub struct Shape {
    pub id: Id,
    pub kind: ShapeKind,
    pub from: Point,
    pub to: Point,
    /// An implicit closing edge joins the last vertex to the first.
    /// Legacy two-anchor polygons omit this field.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub points: Vec<Point>,
}

/// A sheet-owned title block keeps its template and numbered overrides together.
/// Unchanged field order and sub-grid placement survive native saves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TitleBlock {
    pub id: Id,
    pub data: TitleData,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TitleData {
    pub anchor: [i16; 2],
    pub template: Vec<String>,
    pub fields: Vec<(u16, String)>,
    pub alignment: u8,
}

impl TitleData {
    fn moved_anchor(&self, dx: i32, dy: i32) -> Option<[i16; 2]> {
        offset_anchor(self.anchor, dx, dy)
    }
}

fn offset_anchor([x, y]: [i16; 2], dx: i32, dy: i32) -> Option<[i16; 2]> {
    let units = crate::schematic_file::NATIVE_UNITS_PER_GRID_SQUARE;
    let moved = |value, delta: i32| {
        i16::try_from(i32::from(value).checked_add(delta.checked_mul(units)?)?).ok()
    };
    Some([moved(x, dx)?, moved(y, dy)?])
}

/// One picture on a native schematic. Its anchor keeps the original
/// one-eighth-grid coordinates used in the TSC record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Picture {
    pub id: Id,
    anchor: [i16; 2],
    image: crate::schematic_file::EmbeddedPicture,
}

impl Picture {
    #[must_use]
    pub const fn native_anchor(&self) -> [i16; 2] {
        self.anchor
    }

    /// The exact anchor in schematic grid squares.
    #[must_use]
    pub fn grid_anchor(&self) -> [f64; 2] {
        self.anchor.map(|value| {
            f64::from(value) / f64::from(crate::schematic_file::NATIVE_UNITS_PER_GRID_SQUARE)
        })
    }

    #[must_use]
    pub const fn image(&self) -> &crate::schematic_file::EmbeddedPicture {
        &self.image
    }

    fn moved_anchor(&self, dx: i32, dy: i32) -> Option<[i16; 2]> {
        offset_anchor(self.anchor, dx, dy)
    }
}

/// A project-owned result expression, independent of any captured sample table.
/// Input labels preserve the original meaning of positional references.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SavedCurve {
    pub name: String,
    pub expression: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub x_expression: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub inputs: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum FaultPolicy {
    #[default]
    Nominal,
    ApplySaved,
}

/// The sheet, and everything the editor can do to it.
/// Every field stands on its own, so a file written before one of them
/// existed still reads back - it simply has none of that thing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Document {
    /// Analysis preference captured with this circuit. Excluded from file
    /// formats and `same_contents`, just like selection and save state.
    #[serde(skip)]
    fault_policy: FaultPolicy,
    /// One imported `KiCad` hierarchy occupies one draft. Native macro bodies
    /// are independent documents even when placed on an imported project.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    kicad_project: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    generator_matching: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    exam: Option<Arc<exam::Exam>>,
    #[serde(skip_serializing_if = "crate::global_parameters::GlobalParameters::is_empty")]
    global_parameters: crate::global_parameters::GlobalParameters,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    spice_commands: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) draft_sequence: Option<Arc<crate::schematic_file::SerialSequence>>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) saved_curves: BTreeMap<String, Vec<SavedCurve>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    virtual_labels: Vec<virtual_connections::VirtualLabel>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    groups: Vec<Group>,
    #[serde(skip)]
    active_group: Option<Id>,
    parts: Vec<Part>,
    wires: Vec<Wire>,
    shapes: Vec<Shape>,
    notes: Vec<Note>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pictures: Vec<Picture>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    title_blocks: Vec<TitleBlock>,
    #[serde(skip_serializing_if = "Option::is_none")]
    macro_interface: Option<Arc<crate::macro_interface::Interface>>,
    /// Advisory revision of this owned schematic. Exclude it from structural
    /// equality in `same_contents`, just like the saved checkpoint.
    #[serde(skip_serializing_if = "Option::is_none")]
    block_modified_ms: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    macro_defaults: Option<Arc<macro_properties::Defaults>>,
    /// Each instance owns its circuit. Copies must not share editable bodies.
    #[serde(
        serialize_with = "serialize_macro_bodies",
        deserialize_with = "deserialize_macro_bodies",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    macro_bodies: BTreeMap<Id, Self>,
    /// What is picked out, which is about the moment rather than about the
    /// circuit, so it is not written to a file and a sheet read back starts
    /// with nothing picked out.
    #[serde(skip)]
    selection: BTreeSet<Id>,
    next_id: u32,
    /// Whether there is anything to save. A sheet just read from a file has
    /// nothing to save, so this is not written either.
    #[serde(skip)]
    modified: bool,
    /// Original native TSC bytes, retained for an exact lossless write.
    ///
    /// An `Arc` keeps undo snapshots cheap. Editing support must encode the
    /// changed native records before this source can be used for a save.
    #[serde(skip)]
    native_source: Option<Arc<[u8]>>,
    /// Original wizard input, never a template for native writes. The editable
    /// projection can diverge from this snapshot after placement.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) native_macro_archive: Option<crate::macro_interface::NativeArchive>,
    /// Stable editor IDs in native decode order. Native record numbers can
    /// change after a deletion or insertion without changing editor IDs.
    #[serde(skip)]
    native_ids: Vec<u32>,
    #[serde(skip)]
    pub(crate) native_analysis_records: Vec<crate::schematic_file::NativeRecord>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) draft_design: Option<Arc<design::DesignProcedure>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) draft_analysis_parameters:
        Option<crate::schematic_file::NativeAnalysisParameterRecord>,
    #[serde(skip)]
    pub(crate) opaque_native_text_records: usize,
    /// Verified source class for each imported part. A label is not a class.
    #[serde(
        serialize_with = "serialize_native_classes",
        deserialize_with = "deserialize_native_classes",
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    native_classes: BTreeMap<Id, u16>,
    /// Source records for pasted objects awaiting their first native save.
    #[serde(skip)]
    native_paste_records: BTreeMap<Id, Arc<crate::schematic_file::NativeRecord>>,
}

/// A sheet and its selection, kept so the editor can go back to it.
type Snapshot = Document;

// Store IDs as values, not JSON object keys. Macro files flatten their
// envelope, whose buffered deserializer cannot recover numeric newtype keys.
fn serialize_macro_bodies<S: serde::Serializer>(
    bodies: &BTreeMap<Id, Document>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    bodies.iter().collect::<Vec<_>>().serialize(serializer)
}

fn deserialize_macro_bodies<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<BTreeMap<Id, Document>, D::Error> {
    let entries = Vec::<(Id, Document)>::deserialize(deserializer)?;
    let count = entries.len();
    let bodies: BTreeMap<_, _> = entries.into_iter().collect();
    if bodies.len() != count {
        return Err(serde::de::Error::custom("Duplicate macro body identity"));
    }
    Ok(bodies)
}

fn serialize_native_classes<S: serde::Serializer>(
    classes: &BTreeMap<Id, u16>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    classes.iter().collect::<Vec<_>>().serialize(serializer)
}

fn deserialize_native_classes<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<BTreeMap<Id, u16>, D::Error> {
    let entries = Vec::<(Id, u16)>::deserialize(deserializer)?;
    let count = entries.len();
    let classes: BTreeMap<_, _> = entries.into_iter().collect();
    if classes.len() != count {
        return Err(serde::de::Error::custom(
            "Duplicate native component identity",
        ));
    }
    Ok(classes)
}

/// One macro instance or selected-part level in an editing scope path.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ScopeStep {
    Macro(Id),
    Selection(Vec<Id>),
}

/// A sheet set aside while another is being worked on, with its own history.
#[derive(Debug, Clone, Default)]
struct Frame {
    document: Document,
    behind: Vec<Snapshot>,
    ahead: Vec<Snapshot>,
    scope: Document,
    instance: Option<Id>,
    /// A selected subset has no macro interface of its own. Capture its
    /// edit time independently of when the user projects or leaves it.
    selection_changed_ms: Option<u64>,
}

#[derive(Default)]
struct NativeProperties<'a> {
    signal: Option<&'a crate::schematic_file::GeneratorSignal>,
    source_directory: Option<&'a std::path::Path>,
    startup: Option<&'a crate::schematic_file::StorageStartup>,
    fault: Option<ComponentFault>,
}

/// The sheet the editor is working on, with where it has been.
#[derive(Debug, Clone, Default)]
pub struct Sheet {
    document: Document,
    /// States to go back to, most recent last.
    behind: Vec<Snapshot>,
    /// States to go forward to, most recent last.
    ahead: Vec<Snapshot>,
    /// What was last cut or copied.
    clipboard: SchematicClipboard,
    /// The sheets left behind on the way into a macro, outermost first.
    ///
    /// A macro is edited on a sheet of its own, with its own undo: going back
    /// inside a macro must not undo what was done outside it.
    outer: Vec<Frame>,
    /// Complete project content at the last successful save. It is outside
    /// undo history, so restoring a snapshot cannot restore an old checkpoint.
    saved: Option<Document>,
}

impl Document {
    /// Enables the saved electrical faults for simulation only.
    pub const fn set_faults_enabled(&mut self, enabled: bool) {
        self.fault_policy = if enabled {
            FaultPolicy::ApplySaved
        } else {
            FaultPolicy::Nominal
        };
    }

    #[must_use]
    pub const fn faults_enabled(&self) -> bool {
        matches!(self.fault_policy, FaultPolicy::ApplySaved)
    }

    fn editing_scope(&self) -> Option<Self> {
        let parts: Vec<_> = self.selected_parts().into_iter().cloned().collect();
        if parts.is_empty() {
            return None;
        }
        let selected: BTreeSet<_> = parts.iter().map(|part| part.id).collect();
        let outside: BTreeSet<_> = self
            .parts
            .iter()
            .filter(|part| !selected.contains(&part.id))
            .flat_map(Part::joins)
            .chain(
                self.notes
                    .iter()
                    .filter(|note| {
                        note.kind != NoteKind::Text && !self.selection.contains(&note.id)
                    })
                    .map(|note| note.at),
            )
            .collect();
        let internal: Vec<_> = crate::netlist::nets(self)
            .into_iter()
            .filter(|net| {
                net.parts.iter().any(|id| selected.contains(id))
                    && net.places.iter().all(|place| !outside.contains(place))
            })
            .collect();
        let mut scope = Self {
            parts,
            global_parameters: self.global_parameters.clone(),
            spice_commands: self.spice_commands.clone(),
            native_classes: self
                .native_classes
                .iter()
                .filter(|(id, _)| selected.contains(id))
                .map(|(id, class)| (*id, *class))
                .collect(),
            macro_bodies: self
                .macro_bodies
                .iter()
                .filter(|(id, _)| selected.contains(id))
                .map(|(id, body)| (*id, body.clone()))
                .collect(),
            native_paste_records: self
                .native_paste_records
                .iter()
                .filter(|(id, _)| self.selection.contains(id))
                .map(|(id, record)| (*id, record.clone()))
                .collect(),
            wires: self
                .wires
                .iter()
                .filter(|wire| {
                    self.selection.contains(&wire.id)
                        || internal.iter().any(|net| {
                            net.is_a_bus == (wire.kind == WireKind::Bus)
                                && net.holds(wire.from)
                                && net.holds(wire.to)
                        })
                })
                .cloned()
                .collect(),
            shapes: self
                .shapes
                .iter()
                .filter(|shape| self.selection.contains(&shape.id))
                .cloned()
                .collect(),
            notes: self
                .notes
                .iter()
                .filter(|note| self.selection.contains(&note.id))
                .cloned()
                .collect(),
            title_blocks: self
                .title_blocks
                .iter()
                .filter(|block| self.selection.contains(&block.id))
                .cloned()
                .collect(),
            pictures: self
                .pictures
                .iter()
                .filter(|picture| self.selection.contains(&picture.id))
                .cloned()
                .collect(),
            next_id: self.next_id,
            ..Self::default()
        };
        scope.copy_virtual_labels(self, &scope.element_ids());
        scope.groups = self.complete_groups(&scope.element_ids());
        Some(scope)
    }

    /// Compares circuit content while ignoring selection and save state.
    #[must_use]
    pub fn same_contents(&self, other: &Self) -> bool {
        self.parts == other.parts
            && self.macro_interface == other.macro_interface
            && self.macro_defaults == other.macro_defaults
            && self.generator_matching == other.generator_matching
            && self.exam == other.exam
            && self.global_parameters == other.global_parameters
            && self.spice_commands == other.spice_commands
            && self.draft_sequence == other.draft_sequence
            && self.saved_curves == other.saved_curves
            && self.virtual_labels == other.virtual_labels
            && self.groups == other.groups
            && self.native_classes == other.native_classes
            && self.native_macro_archive == other.native_macro_archive
            && self.native_analysis_records == other.native_analysis_records
            && self.draft_design == other.draft_design
            && self.draft_analysis_parameters == other.draft_analysis_parameters
            && self.wires == other.wires
            && self.shapes == other.shapes
            && self.notes == other.notes
            && self.pictures == other.pictures
            && self.title_blocks == other.title_blocks
            && self.macro_bodies.len() == other.macro_bodies.len()
            && self.macro_bodies.iter().all(|(id, body)| {
                other
                    .macro_bodies
                    .get(id)
                    .is_some_and(|other_body| body.same_block(other_body))
            })
    }

    /// Embedded records can differ even if every projected part is identical.
    #[must_use]
    pub fn same_block(&self, other: &Self) -> bool {
        self.native_source == other.native_source && self.same_contents(other)
    }

    fn element_ids(&self) -> BTreeSet<Id> {
        let mut ids = self.physical_element_ids();
        ids.extend(self.virtual_labels.iter().map(|label| label.id));
        ids
    }

    fn physical_element_ids(&self) -> BTreeSet<Id> {
        self.parts
            .iter()
            .map(|part| part.id)
            .chain(self.wires.iter().map(|wire| wire.id))
            .chain(self.shapes.iter().map(|shape| shape.id))
            .chain(self.notes.iter().map(|note| note.id))
            .chain(self.pictures.iter().map(|picture| picture.id))
            .chain(self.title_blocks.iter().map(|block| block.id))
            .collect()
    }

    fn apply_scope(&mut self, before: &Self, edited: &Self) {
        if before.global_parameters != edited.global_parameters {
            self.global_parameters.clone_from(&edited.global_parameters);
        }
        if before.spice_commands != edited.spice_commands {
            self.spice_commands.clone_from(&edited.spice_commands);
        }
        let owned = before.element_ids();
        self.virtual_labels
            .retain(|label| !owned.contains(&label.end.id));
        self.virtual_labels
            .extend_from_slice(&edited.virtual_labels);
        merge_scope_items(&mut self.parts, &edited.parts, &owned, |part| part.id);
        self.prune_exam_faults();
        merge_scope_items(&mut self.wires, &edited.wires, &owned, |wire| wire.id);
        merge_scope_items(&mut self.shapes, &edited.shapes, &owned, |shape| shape.id);
        merge_scope_items(&mut self.notes, &edited.notes, &owned, |note| note.id);
        merge_scope_items(
            &mut self.title_blocks,
            &edited.title_blocks,
            &owned,
            |block| block.id,
        );
        merge_scope_items(&mut self.pictures, &edited.pictures, &owned, |picture| {
            picture.id
        });
        self.macro_bodies.retain(|id, _| !owned.contains(id));
        self.macro_bodies.extend(edited.macro_bodies.clone());
        self.native_classes.retain(|id, _| !owned.contains(id));
        self.native_classes.extend(edited.native_classes.clone());
        self.native_paste_records
            .retain(|id, _| !owned.contains(id));
        self.native_paste_records
            .extend(edited.native_paste_records.clone());
        self.next_id = self.next_id.max(edited.next_id);
        let existing = self.element_ids();
        self.merge_groups(before, edited, &existing);
        self.selection.retain(|id| existing.contains(id));
        self.selection.extend(
            edited
                .selection
                .iter()
                .filter(|id| existing.contains(id))
                .copied(),
        );
    }

    /// Whether anything at all is drawn.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.parts.is_empty()
            && self.wires.is_empty()
            && self.shapes.is_empty()
            && self.notes.is_empty()
            && self.pictures.is_empty()
            && self.title_blocks.is_empty()
            && self.groups.is_empty()
    }

    #[must_use]
    pub fn parts(&self) -> &[Part] {
        &self.parts
    }

    /// Saved Test and Measurement option for this circuit.
    #[must_use]
    pub const fn generator_matching(&self) -> bool {
        self.generator_matching
    }

    #[must_use]
    pub const fn global_parameters(&self) -> &crate::global_parameters::GlobalParameters {
        &self.global_parameters
    }

    pub(crate) fn load_global_parameter_rows(
        &mut self,
        rows: Vec<crate::global_parameters::GlobalParameterRow>,
    ) {
        self.global_parameters.rows = rows;
    }

    #[must_use]
    pub fn spice_commands(&self) -> &[String] {
        &self.spice_commands
    }

    /// Definitions in evaluation order, scoped to a single analysis.
    #[must_use]
    pub fn saved_curves(&self, key: &str) -> &[SavedCurve] {
        self.saved_curves.get(key).map_or(&[], Vec::as_slice)
    }

    /// The source form looks backward for the last subtype-4 text object,
    /// independently of selection (`FUN_0198c540` at `0x0198C540`).
    #[must_use]
    pub fn last_spice_command_text(&self) -> Option<Id> {
        self.notes
            .iter()
            .rev()
            .find(|note| note.is_spice_command_text())
            .map(|note| note.id)
    }

    /// Includes retained text after the command list has been cleared.
    #[must_use]
    pub fn has_spice_command_data(&self) -> bool {
        !self.spice_commands.is_empty()
            || self
                .notes
                .iter()
                .any(|note| matches!(note.purpose, NotePurpose::SpiceCommands))
    }

    #[must_use]
    pub fn macro_interface(&self) -> Option<&crate::macro_interface::Interface> {
        self.macro_interface.as_deref()
    }

    /// Attach the wizard mapping to a detached copy of the source sheet.
    /// # Errors
    /// Refuses a mapping that does not describe the body.
    pub fn with_macro_interface(
        mut self,
        interface: crate::macro_interface::Interface,
    ) -> Result<Self, &'static str> {
        interface.validate(&self)?;
        let new_body = self.macro_interface.is_none();
        self.macro_interface = Some(Arc::new(interface));
        if new_body {
            self.touch_block();
        }
        Ok(self)
    }

    /// Check all saved interfaces and their owning symbols recursively.
    /// # Errors
    /// Reports invalid terminal assignments or a symbol with mismatched pins.
    pub fn validate_macro_interfaces(&self) -> Result<(), &'static str> {
        self.validate_block_revision()?;
        if let Some(defaults) = &self.macro_defaults {
            defaults.validate(self)?;
        }
        if let Some(interface) = self.macro_interface() {
            interface.validate(self)?;
        }
        for part in self.parts().iter().filter(|p| p.native_tolerance.is_some()) {
            if !self.native_component_class(part.id).is_some_and(|tag| {
                crate::schematic_file::passives::is_passive(tag)
                    && crate::stock_components::kind_for_native_tag(tag) == Some(part.kind.as_str())
            }) {
                return Err("A saved tolerance requires a matching native passive.");
            }
        }
        for (id, body) in &self.macro_bodies {
            if let Some(interface) = body.macro_interface()
                && !self.parts.iter().any(|part| {
                    part.id == *id && part.kind == "Macro" && interface.matches_pins(&part.pins)
                })
            {
                return Err("A macro symbol no longer matches its saved pin list.");
            }
            body.validate_macro_interfaces()?;
        }
        Ok(())
    }

    /// The circuit owned by one macro instance, if it has a schematic body.
    #[must_use]
    pub fn macro_body(&self, id: Id) -> Option<&Self> {
        self.macro_bodies.get(&id)
    }

    /// Native record class retained at import, independent of its label.
    /// This is absent for parts created without native source evidence.
    #[must_use]
    pub fn native_component_class(&self, id: Id) -> Option<u16> {
        self.native_classes.get(&id).copied()
    }

    /// Imported jumpers can have any label (even "GND") as their display kind.
    #[must_use]
    pub fn is_jumper(&self, part: &Part) -> bool {
        use crate::stock_components::{JUMPER, JUMPER_TAG};
        if part.catalogue.is_some() {
            return false;
        }
        if let Some(tag) = self.native_component_class(part.id) {
            return tag == JUMPER_TAG;
        }
        part.registry.as_ref().is_some_and(|entry| {
            entry.code == i32::from(JUMPER)
                && entry.handler.eq_ignore_ascii_case("TJumper")
                && entry
                    .library
                    .rsplit(['/', '\\'])
                    .next()
                    .is_some_and(|name| name.eq_ignore_ascii_case("AnaComps.dll"))
        })
    }

    #[must_use]
    pub fn wires(&self) -> &[Wire] {
        &self.wires
    }

    #[must_use]
    pub fn shapes(&self) -> &[Shape] {
        &self.shapes
    }

    #[must_use]
    pub fn notes(&self) -> &[Note] {
        &self.notes
    }

    /// Native text records preserved in the source without an editor projection.
    #[must_use]
    pub const fn opaque_native_text_records(&self) -> usize {
        self.opaque_native_text_records
    }

    #[must_use]
    pub fn pictures(&self) -> &[Picture] {
        &self.pictures
    }

    #[must_use]
    pub fn title_blocks(&self) -> &[TitleBlock] {
        &self.title_blocks
    }

    /// Whether anything is selected.
    #[must_use]
    pub const fn has_selection(&self) -> bool {
        !self.selection.is_empty()
    }

    #[must_use]
    pub const fn is_modified(&self) -> bool {
        self.modified
    }

    /// The native file this document was read from, when there is one.
    pub(crate) fn native_source(&self) -> Option<&[u8]> {
        self.native_source.as_deref()
    }

    pub(crate) fn archive_macro_source(&mut self) {
        self.detach_native_metadata();
        self.native_macro_archive = self
            .native_source
            .take()
            .map(crate::macro_interface::NativeArchive);
    }

    fn detach_native_metadata(&mut self) {
        // The complete source retains the native-only BOM and module fields.
        // Keep structured package selections and never discard a fault here.
        for part in &mut self.parts {
            part.native_bom = None;
            part.native_module = None;
        }
        for body in self.macro_bodies.values_mut() {
            body.detach_native_metadata();
        }
    }

    pub(crate) fn native_ids(&self) -> &[u32] {
        &self.native_ids
    }

    pub(crate) fn native_id(&self, index: u32) -> u32 {
        self.native_ids
            .get(usize::try_from(index.saturating_sub(1)).unwrap_or(usize::MAX))
            .copied()
            .unwrap_or(index)
    }

    /// Keeps the native source for an exact read-then-write round trip.
    pub(crate) fn retain_native_source(&mut self, source: &[u8]) {
        self.native_source = Some(Arc::from(source));
        self.native_paste_records.clear();
    }

    pub(crate) fn native_paste_record(
        &self,
        id: Id,
    ) -> Option<&crate::schematic_file::NativeRecord> {
        self.native_paste_records.get(&id).map(AsRef::as_ref)
    }

    /// Whether one thing is selected.
    #[must_use]
    pub fn is_selected(&self, id: Id) -> bool {
        self.selection.contains(&id)
    }

    /// The parts that are selected, in the order they are drawn.
    #[must_use]
    pub fn selected_parts(&self) -> Vec<&Part> {
        self.parts
            .iter()
            .filter(|part| self.selection.contains(&part.id))
            .collect()
    }

    /// Build a separate native projection, preserving the original object IDs
    /// and sheet metadata. The caller has resolved labels against the draft.
    pub(crate) fn for_tsc_export(
        &self,
        parts: Vec<Part>,
        classes: BTreeMap<Id, u16>,
        wires: &[(Point, Point)],
    ) -> Result<Self, String> {
        let n = u32::try_from(wires.len()).map_err(|why| why.to_string())?;
        self.next_id
            .checked_add(n)
            .ok_or("Too many wires for TSC export.")?;
        let mut copy = self.clone();
        copy.parts = parts;
        copy.native_classes = classes;
        copy.virtual_labels.clear();
        copy.groups.clear();
        copy.active_group = None;
        for note in &mut copy.notes {
            if note.is_python_script() && note.native_text.is_none() {
                let (record, native) =
                    texts::python_script(note.at, &note.text, note.text_appearance())
                        .map_err(|why| why.to_string())?;
                note.native_text = Some(native);
                note.appearance = None;
                copy.native_paste_records.insert(note.id, Arc::new(record));
            }
        }
        copy.modified = true;
        for &(from, to) in wires {
            let id = copy.take_id();
            copy.wires.push(Wire {
                id,
                from,
                to,
                kind: WireKind::Wire,
                identifier: None,
            });
        }
        Ok(copy)
    }

    const fn take_id(&mut self) -> Id {
        self.next_id += 1;
        Id(self.next_id)
    }
}

impl Sheet {
    #[must_use]
    pub const fn document(&self) -> &Document {
        &self.document
    }

    /// Change the runtime switch without recording a schematic edit.
    pub fn set_faults_enabled(&mut self, enabled: bool) {
        self.document.set_faults_enabled(enabled);
        for frame in &mut self.outer {
            frame.document.set_faults_enabled(enabled);
        }
    }

    /// The project owns Generator matching, even while editing a macro body.
    #[must_use]
    pub fn generator_matching(&self) -> bool {
        self.outer
            .first()
            .map_or(&self.document, |frame| &frame.document)
            .generator_matching()
    }

    /// Reports why the current scope cannot store Generator matching.
    #[must_use]
    pub const fn generator_matching_unavailable(&self) -> Option<&'static str> {
        if self.inside_macro() {
            Some("Generator matching can only be changed on the top-level sheet.")
        } else if self.document.native_source.is_some() {
            Some("Generator matching is unavailable for native TSC files.")
        } else {
            None
        }
    }

    /// Commit one project option without disturbing selection or part data.
    ///
    /// # Errors
    /// Only top-level TIARA drafts have a verified storage location.
    pub fn set_generator_matching(&mut self, enabled: bool) -> Result<(), String> {
        if let Some(reason) = self.generator_matching_unavailable() {
            return Err(reason.into());
        }
        if self.document.generator_matching != enabled {
            self.remember();
            self.document.generator_matching = enabled;
        }
        Ok(())
    }

    /// Replace the ordered formula list for one analysis in a single undo step.
    ///
    /// # Errors
    /// The project must be at its root and the analysis key must be nonempty.
    pub fn set_saved_curves(&mut self, key: &str, curves: Vec<SavedCurve>) -> Result<(), String> {
        if !self.outer.is_empty() {
            return Err("Return to the main circuit to save result formulas.".into());
        }
        if key.trim().is_empty() {
            return Err("Select an analysis for the result formulas.".into());
        }
        if self.document.saved_curves(key) != curves {
            self.remember();
            if curves.is_empty() {
                self.document.saved_curves.remove(key);
            } else {
                self.document.saved_curves.insert(key.to_owned(), curves);
            }
        }
        Ok(())
    }

    pub(crate) fn set_draft_sequence(&mut self, sequence: crate::schematic_file::SerialSequence) {
        let next = (sequence.enabled || !sequence.text.is_empty()).then_some(sequence);
        if self.document.draft_sequence.as_deref() != next.as_ref() {
            self.remember();
            self.document.draft_sequence = next.map(Arc::new);
        }
    }

    pub(crate) fn set_native_analysis_records(
        &mut self,
        updates: impl IntoIterator<Item = crate::schematic_file::NativeRecord>,
    ) {
        let mut records = self.document.native_analysis_records.clone();
        for update in updates {
            if let Some(existing) = records.iter_mut().find(|old| old.tag == update.tag) {
                *existing = update;
            } else {
                records.push(update);
            }
        }
        if records != self.document.native_analysis_records {
            self.remember();
            self.document.native_analysis_records = records;
        }
    }

    pub(crate) fn set_draft_analysis_parameters(
        &mut self,
        parameters: crate::schematic_file::NativeAnalysisParameterRecord,
    ) {
        if self.document.draft_analysis_parameters.as_ref() != Some(&parameters) {
            self.remember();
            self.document.draft_analysis_parameters = Some(parameters);
        }
    }

    /// Complete project with pending inner edits applied, without leaving
    /// the current scope or changing its selection and undo history.
    #[must_use]
    pub fn project_document(&self) -> Document {
        let mut project = self.document.clone();
        for frame in self.outer.iter().rev() {
            let mut parent = frame.document.clone();
            if !frame.scope.same_contents(&project) {
                parent.modified = true;
                parent.inherit_block_revision(
                    project.block_modified_ms.or(frame.selection_changed_ms),
                );
                if let Some(id) = frame.instance {
                    parent.macro_bodies.insert(id, project);
                } else {
                    parent.apply_scope(&frame.scope, &project);
                }
            }
            project = parent;
        }
        project.modified = self
            .saved
            .as_ref()
            .map_or(project.modified, |saved| !project.same_contents(saved));
        project
    }

    /// Whether the complete project differs from its saved checkpoint.
    #[must_use]
    pub fn is_modified(&self) -> bool {
        if self.outer.is_empty() {
            self.saved.as_ref().map_or(self.document.modified, |saved| {
                !self.document.same_contents(saved)
            })
        } else {
            self.project_document().modified
        }
    }

    /// Keeps the bytes that were written as the base for a later native save.
    pub(crate) fn retain_native_source(&mut self, source: &[u8], ids: &[u32]) {
        if let Some(root) = self.outer.first_mut() {
            root.document.retain_native_source(source);
            root.document.native_ids = ids.to_vec();
        } else {
            self.document.retain_native_source(source);
            self.document.native_ids = ids.to_vec();
        }
    }

    /// Whether there is a state to go back to.
    #[must_use]
    pub const fn can_undo(&self) -> bool {
        !self.behind.is_empty()
    }

    /// Whether there is a state to go forward to.
    #[must_use]
    pub const fn can_redo(&self) -> bool {
        !self.ahead.is_empty()
    }

    /// Whether the editor is inside a macro.
    #[must_use]
    pub const fn inside_macro(&self) -> bool {
        !self.outer.is_empty()
    }

    /// How deep in, which is what tells one macro inside another apart.
    #[must_use]
    pub const fn macro_depth(&self) -> usize {
        self.outer.len()
    }

    /// Concrete macro instances from the project root to the active sheet.
    #[must_use]
    pub fn macro_path(&self) -> Vec<Id> {
        self.outer
            .iter()
            .filter_map(|frame| frame.instance)
            .collect()
    }

    /// Stable scope ownership, including selected-part editing scopes.
    #[must_use]
    pub fn scope_path(&self) -> Vec<ScopeStep> {
        self.outer
            .iter()
            .map(|frame| {
                frame.instance.map_or_else(
                    || {
                        let mut ids: Vec<_> =
                            frame.scope.parts.iter().map(|part| part.id).collect();
                        ids.sort_unstable();
                        ScopeStep::Selection(ids)
                    },
                    ScopeStep::Macro,
                )
            })
            .collect()
    }

    /// Opens the selected parts on a sheet of their own.
    ///
    /// The original enters a macro to edit what is inside it, and leaves the
    /// rest of the schematic alone while that goes on. Nothing is entered
    /// without a selection, which is why the command is greyed without one.
    pub fn enter_macro(&mut self) -> bool {
        let instance = (self.document.selection.len() == 1)
            .then(|| self.document.selection.first().copied())
            .flatten()
            .filter(|id| self.document.macro_bodies.contains_key(id));
        if instance
            .and_then(|id| self.document.macro_body(id))
            .and_then(Document::macro_interface)
            .is_some_and(|interface| {
                matches!(
                    interface.source,
                    crate::macro_interface::Source::Spice { .. }
                        | crate::macro_interface::Source::Vhdl { .. }
                        | crate::macro_interface::Source::Verilog { .. }
                )
            })
        {
            return false;
        }
        let Some(mut scope) = instance
            .and_then(|id| self.document.macro_body(id).cloned())
            .or_else(|| self.document.editing_scope())
        else {
            return false;
        };

        scope.set_faults_enabled(self.document.faults_enabled());
        self.outer.push(Frame {
            document: std::mem::take(&mut self.document),
            behind: std::mem::take(&mut self.behind),
            ahead: std::mem::take(&mut self.ahead),
            scope: scope.clone(),
            instance,
            selection_changed_ms: None,
        });
        self.document = scope;
        true
    }

    /// Goes back out to the sheet the macro was entered from.
    ///
    /// Merge final scope edits as one outer undo transaction. An unchanged
    /// scope preserves the outer history, redo branch and modified flag.
    pub fn leave_macro(&mut self) -> bool {
        let Some(frame) = self.outer.pop() else {
            return false;
        };
        let edited = std::mem::replace(&mut self.document, frame.document);
        self.behind = frame.behind;
        self.ahead = frame.ahead;
        if !frame.scope.same_contents(&edited) {
            self.save_history();
            self.document
                .inherit_block_revision(edited.block_modified_ms.or(frame.selection_changed_ms));
            if let Some(id) = frame.instance {
                self.document.macro_bodies.insert(id, edited);
            } else {
                self.document.apply_scope(&frame.scope, &edited);
            }
        }
        true
    }

    /// Replaces one instance's schematic body as one undo transaction.
    /// Its outer symbol, pins and connections keep their existing identities.
    pub fn set_macro_body(&mut self, id: Id, mut body: Document) -> bool {
        if !self
            .document
            .parts
            .iter()
            .any(|part| part.id == id && !part.locked)
        {
            return false;
        }
        if self
            .document
            .macro_body(id)
            .is_some_and(|before| before.same_contents(&body))
        {
            return false;
        }
        body.touch_block();
        self.remember();
        self.document.macro_bodies.insert(id, body);
        true
    }

    /// Attaches a decoded native body without adding an editor undo step.
    pub(crate) fn load_macro_body(&mut self, id: Id, body: Document) {
        self.document.macro_bodies.insert(id, body);
    }

    /// Replaces one circuit's definitions as one undo step. An unchanged set
    /// does not alter history, selection or the saved checkpoint.
    pub fn set_global_parameters(
        &mut self,
        parameters: crate::global_parameters::GlobalParameters,
    ) -> bool {
        if self.document.global_parameters == parameters {
            return false;
        }
        self.remember();
        self.document.global_parameters = parameters;
        true
    }

    /// Apply a codec-validated MCU program to one selected instance in one undo step.
    ///
    /// # Errors
    /// Rejects stale snapshots, empty programs and unavailable or ambiguous owners.
    pub fn replace_native_mcu(
        &mut self,
        id: Id,
        expected: &crate::schematic_file::NativeMcu,
        replacement: &[u8],
    ) -> Result<(), String> {
        if self.document.selection.len() != 1 || !self.document.is_selected(id) {
            return Err("Select only the MCU being edited.".into());
        }
        if &self.document.native_mcu(id)? != expected {
            return Err("The MCU instance or its program changed. Reopen its flowchart.".into());
        }
        if replacement.is_empty() || u32::try_from(replacement.len()).is_err() {
            return Err("Invalid MCU program length.".into());
        }
        if expected.payload() == replacement {
            return Ok(());
        }
        let index = self
            .document
            .parts
            .iter()
            .position(|p| p.id == id)
            .ok_or("Missing MCU.")?;
        let mut instance = self.document.parts[index]
            .native_macro
            .clone()
            .ok_or("Missing MCU wrapper.")?;
        Arc::make_mut(&mut instance).mcu = Some(expected.updated(replacement));
        self.remember();
        self.document.parts[index].native_macro = Some(instance);
        Ok(())
    }

    /// Keeps where the sheet is, before changing it.
    ///
    /// Going forward is given up here rather than when the change is made: a
    /// change made after going back is a new branch, and the states that were
    /// ahead of it are no longer reachable.
    fn remember(&mut self) {
        self.save_history();
        self.document.touch_block();
        for frame in &mut self.outer {
            if frame.instance.is_none() && frame.document.macro_interface.is_some() {
                frame.selection_changed_ms = reconciliation::now_ms();
            }
        }
    }

    fn save_history(&mut self) {
        self.behind.push(self.document.clone());
        if self.behind.len() > HISTORY_DEPTH {
            self.behind.remove(0);
        }
        self.ahead.clear();
        self.document.modified = true;
    }

    /// Puts a part on the sheet, and selects it as the original does.
    pub fn place(&mut self, kind: impl Into<String>, at: Point) -> Id {
        let kind = kind.into();
        let label = self.next_label(&kind);
        self.place_as(kind, at, Rotation::default(), false, label)
    }

    /// Puts a part down as it already is, rather than as a new one.
    ///
    /// Reading a sheet written by something else brings the part's own name
    /// and the way round it sits, and neither should be thrown away and made
    /// up again: a resistor that was `R7` stays `R7`.
    pub fn place_as(
        &mut self,
        kind: impl Into<String>,
        at: Point,
        rotation: Rotation,
        mirrored: bool,
        label: impl Into<String>,
    ) -> Id {
        self.place_with_pins(kind, at, rotation, mirrored, label, Vec::new())
    }

    /// Says what a part is worth.
    ///
    /// One undo step, like renaming one.
    pub fn set_value(&mut self, id: Id, value: impl Into<String>) {
        let value = value.into();
        let Some(part) = self.document.parts.iter().find(|part| part.id == id) else {
            return;
        };
        if part.value == value {
            return;
        }
        self.remember();
        if let Some(part) = self.document.parts.iter_mut().find(|part| part.id == id) {
            part.value = value;
        }
    }

    /// Change one embedded pin role without replacing the part or its wired endpoints.
    ///
    /// # Errors
    /// Rejects missing or locked parts, stale selections, and undefined functions.
    pub fn set_pin_function(
        &mut self,
        id: Id,
        number: &str,
        previous: u16,
        choice: u16,
    ) -> Result<(), &'static str> {
        use crate::device_catalogue::Symbol;
        let index = self
            .document
            .parts
            .iter()
            .position(|part| part.id == id && !part.locked)
            .ok_or("Select an unlocked component.")?;
        let mut identity = self.document.parts[index]
            .catalogue
            .clone()
            .ok_or("Select a library symbol.")?;
        let Symbol::Library {
            drawing: Some(body),
            pin_names,
            ..
        } = &mut identity.symbol
        else {
            return Err("Select a library symbol with embedded pins.");
        };
        if !body
            .pins
            .iter()
            .any(|p| p.number == number && p.function == previous)
        {
            return Err("The pin function changed. Check its current assignment.");
        }
        tiara_parts::select_function(&mut body.pins, number, choice)?;
        if previous != choice {
            *pin_names = body
                .pins
                .iter()
                .chain(&body.supplies)
                .map(|p| p.name.clone())
                .collect();
            self.remember();
            self.document.parts[index].catalogue = Some(identity);
        }
        Ok(())
    }

    /// Moves and turns one component as a single undo step.
    pub fn set_component_placement(&mut self, id: Id, at: Point, rotation: Rotation) {
        let Some(index) = self.document.parts.iter().position(|part| part.id == id) else {
            return;
        };
        let part = &self.document.parts[index];
        if part.locked || (part.at == at && part.rotation == rotation) {
            return;
        }
        self.remember();
        let part = &mut self.document.parts[index];
        part.at = at;
        part.rotation = rotation;
    }

    /// Applies the Properties dialog as one undo step. No change creates no
    /// history entry. Missing and locked components are left unchanged.
    pub fn set_properties(&mut self, id: Id, label: String, value: String) -> bool {
        self.set_properties_with_signal(id, label, value, None)
            .unwrap_or(false)
    }

    /// Change resistance, caption and audio routing in a single undo step.
    /// Missing and locked components are left unchanged.
    ///
    /// # Errors
    /// Refuses unverified speaker records and non-positive or invalid loads.
    pub fn set_speaker_properties(
        &mut self,
        id: Id,
        label: String,
        value: String,
        channel: Option<speaker::SpeakerChannel>,
    ) -> Result<bool, String> {
        let Some(index) = self
            .document
            .parts
            .iter()
            .position(|p| p.id == id && !p.locked)
        else {
            return Ok(false);
        };
        let part = &self.document.parts[index];
        let previous = part
            .native_speaker_channel()
            .ok_or_else(|| format!("{} has no editable native speaker properties.", part.label))?;
        if previous == channel && part.label == label && part.value == value {
            return Ok(true);
        }
        speaker::validate(&value, &self.document)
            .map_err(|why| format!("{}: {why}", part.label))?;
        self.remember();
        let part = &mut self.document.parts[index];
        part.label = label;
        part.value = value;
        if let Some(Ok(NativeLinearModel::Speaker(model))) = &mut part.native_linear_model {
            model.channel = channel;
        }
        self.refresh_virtual_paths();
        Ok(true)
    }

    /// Change the caption and digital pulse sequence in one history entry.
    ///
    /// # Errors
    /// Rejects missing, locked or unsupported sources and invalid pulse times.
    pub fn set_pulse_properties(
        &mut self,
        id: Id,
        label: String,
        rows: Vec<(f64, digital::PulseLevel)>,
    ) -> Result<(), String> {
        let repeat_from = self
            .document
            .parts
            .iter()
            .find(|p| p.id == id)
            .and_then(Part::native_pulse_sequence)
            .map_or(0, |source| source.repeat_from);
        self.set_pulse_sequence(id, label, digital::PulseSequence { rows, repeat_from })
    }

    /// Change the label, points and repeat setting as a single operation.
    ///
    /// # Errors
    /// Rejects missing or locked pulse sources, invalid times and repeat indices.
    pub fn set_pulse_sequence(
        &mut self,
        id: Id,
        label: String,
        sequence: digital::PulseSequence,
    ) -> Result<(), String> {
        let index = self
            .document
            .parts
            .iter()
            .position(|part| part.id == id && !part.locked)
            .ok_or("Select an unlocked digital pulse source.")?;
        let part = &self.document.parts[index];
        let original = part
            .native_pulse_sequence()
            .ok_or("This component has no editable native digital pulse sequence.")?;
        digital::validate_sequence(&sequence)?;
        if part.label == label && *original == sequence {
            return Ok(());
        }
        let reference = part
            .native_digital
            .as_ref()
            .and_then(|m| m.as_ref().ok())
            .and_then(|d| d.reference());
        self.remember();
        let part = &mut self.document.parts[index];
        part.label = label;
        part.native_digital = Some(Ok(Arc::new(digital::Device::pulse(sequence, reference))));
        self.refresh_virtual_paths();
        Ok(())
    }

    /// Applies label, value and a native signal edit as one undo step.
    ///
    /// # Errors
    /// Refuses invalid signal fields and signals without an editable native representation.
    pub fn set_properties_with_signal(
        &mut self,
        id: Id,
        label: String,
        value: String,
        signal: Option<&crate::schematic_file::GeneratorSignal>,
    ) -> Result<bool, String> {
        self.set_properties_with_signal_in(id, label, value, signal, None)
    }

    /// Applies a native signal edit with the owning circuit's file directory.
    ///
    /// # Errors
    /// Refuses invalid signals and unresolved waveform file references.
    pub fn set_properties_with_signal_in(
        &mut self,
        id: Id,
        label: String,
        value: String,
        signal: Option<&crate::schematic_file::GeneratorSignal>,
        source_directory: Option<&std::path::Path>,
    ) -> Result<bool, String> {
        self.set_properties_with_parameters_in(id, label, value, signal, None, source_directory)
    }

    /// Applies a Properties edit, including a native startup value, as one undo step.
    ///
    /// # Errors
    /// Refuses unverified storage records, invalid parameters and unavailable signals.
    pub fn set_properties_with_parameters_in(
        &mut self,
        id: Id,
        label: String,
        value: String,
        signal: Option<&crate::schematic_file::GeneratorSignal>,
        startup: Option<&crate::schematic_file::StorageStartup>,
        source_directory: Option<&std::path::Path>,
    ) -> Result<bool, String> {
        self.apply_native_properties(
            id,
            label,
            value,
            NativeProperties {
                signal,
                startup,
                source_directory,
                fault: None,
            },
        )
    }

    /// Change a native passive's label, nominal, startup and fault in one undo step.
    /// Missing and locked components return false. Omit startup to preserve it.
    ///
    /// # Errors
    /// Refuses unverified passive fault fields and invalid startup settings.
    pub fn set_passive_properties(
        &mut self,
        id: Id,
        label: String,
        value: String,
        startup: Option<&crate::schematic_file::StorageStartup>,
        fault: ComponentFault,
    ) -> Result<bool, String> {
        self.apply_native_properties(
            id,
            label,
            value,
            NativeProperties {
                startup,
                fault: Some(fault),
                ..NativeProperties::default()
            },
        )
    }

    fn apply_native_properties(
        &mut self,
        id: Id,
        label: String,
        value: String,
        NativeProperties {
            signal,
            startup,
            source_directory,
            fault,
        }: NativeProperties<'_>,
    ) -> Result<bool, String> {
        let Some(part) = self.document.parts.iter().find(|part| part.id == id) else {
            return Ok(false);
        };
        if part.locked {
            return Ok(false);
        }
        let fault_changed = if let Some(fault) = fault {
            let previous = part.editable_fault().ok_or_else(|| {
                format!("{} has no editable native passive fault state.", part.label)
            })?;
            previous != fault
        } else {
            false
        };
        if signal.is_none()
            && startup.is_none()
            && self.document.native_component_class(id) == Some(speaker::TAG)
        {
            return self.set_speaker_properties(
                id,
                label,
                value,
                part.native_speaker_channel().flatten(),
            );
        }
        let edited = signal
            .map(|signal| {
                part.native_generator()
                    .ok_or_else(|| {
                        format!("{} has no editable native generator signal.", part.label)
                    })?
                    .with_signal(
                        signal,
                        &self.document.global_parameters().rows,
                        source_directory,
                    )
                    .map_err(|why| format!("{}: {why}", part.label))
            })
            .transpose()?;
        let signal_changed = edited.as_ref().is_some_and(|model| {
            model.editable_signal_bytes() != part.native_generator_signal_bytes()
        });
        if let Some(model) = edited.as_ref().filter(|_| signal_changed) {
            model
                .validate_file_signal(source_directory)
                .map_err(|why| format!("{}: {why}", part.label))?;
        }
        let edited_startup = startup
            .map(|startup| {
                let field = part.native_startup_field.as_ref().ok_or_else(|| {
                    format!("{} has no editable native startup value.", part.label)
                })?;
                let bindings = crate::global_parameters::Bindings::new(
                    &self.document.global_parameters().rows,
                )
                .map_err(|why| why.to_string())?;
                field
                    .with_startup(startup, &bindings)
                    .map_err(|why| format!("{}: {why}", part.label))
            })
            .transpose()?;
        let startup_changed = edited_startup
            .as_ref()
            .is_some_and(|field| Some(field.bytes()) != part.native_storage_startup_bytes());
        if part.label == label
            && part.value == value
            && !signal_changed
            && !startup_changed
            && !fault_changed
        {
            return Ok(true);
        }
        self.remember();
        if let Some(part) = self.document.parts.iter_mut().find(|part| part.id == id) {
            part.label = label;
            part.value = value;
            if let Some(model) = edited {
                part.native_linear_model = Some(Ok(
                    crate::schematic_file::NativeLinearModel::Generator(model),
                ));
            }
            if let Some(field) = edited_startup {
                part.native_startup_field = Some(field);
            }
            if let Some(fault) = fault
                && let Some(Ok(NativeLinearModel::Passive(model))) = &mut part.native_linear_model
            {
                model.set_fault(fault);
            }
        }
        self.refresh_virtual_paths();
        Ok(true)
    }

    /// Puts a new part down with the pins its symbol draws.
    ///
    /// [`Self::place`] with pins: the part is named the same way, so a
    /// resistor is still the next `R`.
    pub fn place_pinned(&mut self, kind: impl Into<String>, at: Point, pins: Vec<Pin>) -> Id {
        self.place_pinned_with_value(kind, at, pins, String::new())
    }

    /// Puts a new part down with its pins and initial value as one edit.
    ///
    /// A palette command supplies both at placement time. They must share one
    /// undo step so Undo removes the new part instead of only clearing its
    /// default value.
    pub fn place_pinned_with_value(
        &mut self,
        kind: impl Into<String>,
        at: Point,
        pins: Vec<Pin>,
        value: impl Into<String>,
    ) -> Id {
        self.place_pinned_with_designator(kind, at, pins, value, None)
    }

    /// Place a component with a reference prefix independent of its model kind.
    pub fn place_pinned_with_designator(
        &mut self,
        kind: impl Into<String>,
        at: Point,
        pins: Vec<Pin>,
        value: impl Into<String>,
        designator: Option<&str>,
    ) -> Id {
        let kind = kind.into();
        let label = self.next_label(designator.unwrap_or(&kind));
        let id = self.place_with_pins(kind, at, Rotation::default(), false, label, pins);
        let value = value.into();
        if let Some(part) = self.document.parts.iter_mut().find(|part| part.id == id) {
            part.value = value;
        }
        id
    }

    /// Place the validated pins and the entire body as one undoable edit.
    /// # Errors
    /// The caller must resolve the chosen symbol before changing the sheet.
    pub fn place_macro(
        &mut self,
        body: Document,
        pins: Vec<Pin>,
        at: Point,
    ) -> Result<Id, &'static str> {
        body.validate_macro_interfaces()?;
        let interface = body
            .macro_interface()
            .ok_or("Missing macro terminal mapping.")?;
        if !interface.matches_pins(&pins) {
            return Err("The macro pins do not match the selected symbol.");
        }
        let id = self.place_pinned_with_designator(
            "Macro",
            at,
            pins,
            interface.name.clone(),
            Some(body.macro_label()),
        );
        self.document.macro_bodies.insert(id, body);
        Ok(id)
    }

    /// Places one catalogue model with the exact pins read from its symbol.
    pub fn place_catalogue(
        &mut self,
        identity: crate::device_catalogue::Identity,
        at: Point,
        pins: Vec<Pin>,
    ) -> Id {
        let id = if let crate::device_catalogue::Symbol::Library { fields, .. } = &identity.symbol {
            let field = |key| {
                fields
                    .iter()
                    .find(|(k, _)| k == key)
                    .map(|(_, v)| v.as_str())
            };
            let prefix = renumber::library_prefix(fields);
            let value = field("Value")
                .filter(|s| !s.is_empty() && !s.contains("${"))
                .unwrap_or(&identity.name);
            self.place_pinned_with_designator(identity.name.clone(), at, pins, value, Some(prefix))
        } else {
            self.place_pinned(identity.name.clone(), at, pins)
        };
        if let Some(part) = self.document.parts.iter_mut().find(|part| part.id == id) {
            part.catalogue = Some(identity);
            if let Some(package) = crate::library_symbol::package_mut(part)
                && package.instance == 0
            {
                package.instance = id.number();
            }
        }
        id
    }

    /// Places a registry component as one undoable action with its actual pins.
    pub fn place_registry(
        &mut self,
        identity: crate::component_registry::Identity,
        at: Point,
        pins: Vec<Pin>,
    ) -> Id {
        let prefix = if identity.designator.is_empty() || identity.designator == "Label" {
            "U"
        } else {
            &identity.designator
        };
        let label = self.next_label(prefix);
        let id = self.place_with_pins(
            identity.name.clone(),
            at,
            Rotation::default(),
            false,
            label,
            pins,
        );
        if let Some(part) = self.document.parts.iter_mut().find(|part| part.id == id) {
            if let Some(model) = identity.linear_model() {
                part.value = model.initial_value().into();
            }
            part.registry = Some(identity);
        }
        id
    }

    /// Puts a part down with the pins its symbol draws.
    ///
    /// This is what the palette uses once the library has been read: a part
    /// that knows its pins joins a net at each of them rather than at its
    /// own place. See [`crate::netlist`].
    pub fn place_with_pins(
        &mut self,
        kind: impl Into<String>,
        at: Point,
        rotation: Rotation,
        mirrored: bool,
        label: impl Into<String>,
        pins: Vec<Pin>,
    ) -> Id {
        self.remember();
        let id = self.document.take_id();
        self.document.parts.push(Part {
            id,
            kind: kind.into(),
            at,
            rotation,
            mirrored,
            label: label.into(),
            hidden: false,
            locked: false,
            pins,
            value: String::new(),
            catalogue: None,
            registry: None,
            native_linear_model: None,
            native_startup_field: None,
            native_tolerance: None,
            stock_footprint: None,
            native_package: None,
            native_bom: None,
            native_module: None,
            native_digital: None,
            native_origin: NativeOrigin::Unverified,
            native_macro: None,
        });
        self.document.selection.clear();
        self.document.selection.insert(id);
        id
    }

    /// Adds a part read from a circuit file without making an editor action.
    pub(crate) fn load_part(
        &mut self,
        kind: impl Into<String>,
        at: Point,
        rotation: Rotation,
        mirrored: bool,
        label: impl Into<String>,
        value: impl Into<String>,
    ) -> Id {
        let id = self.document.take_id();
        self.document
            .parts
            .push(Part::loaded(id, kind, at, rotation, mirrored, label, value));
        id
    }

    /// Load a logical component with explicit pins and no native symbol identity.
    pub(crate) fn load_pinned_part(
        &mut self,
        kind: &str,
        at: Point,
        label: &str,
        value: &str,
        pins: Vec<Pin>,
    ) -> Id {
        let id = self.load_part(kind, at, Rotation::default(), false, label, value);
        self.load_grid_pins(id, pins, false);
        id
    }

    /// Palette pins only join wire ends. Loading a draft must not turn
    /// coincident, unwired terminals into a native direct connection.
    pub(crate) fn load_draft_pins(&mut self, id: Id, pins: Vec<Pin>) {
        if let Some(part) = self.document.parts.iter_mut().rev().find(|p| p.id == id) {
            part.pins = pins;
        }
    }

    /// Imported pins with exact grid coordinates can make direct contacts.
    pub(crate) fn load_grid_pins(&mut self, id: Id, pins: Vec<Pin>, hidden: bool) {
        if let Some(part) = self.document.parts.iter_mut().rev().find(|p| p.id == id) {
            part.pins = pins;
            part.hidden = hidden;
            part.native_origin = NativeOrigin::GridPoint;
        }
    }

    /// Attaches source evidence while loading, without an editor action.
    pub(crate) fn load_native_identity(
        &mut self,
        id: Id,
        class: u16,
        pins: Vec<Pin>,
        grid_origin: bool,
    ) {
        if let Some(part) = self.document.parts.iter_mut().find(|part| part.id == id) {
            part.pins = pins;
            part.native_origin = if grid_origin {
                NativeOrigin::GridPoint
            } else {
                NativeOrigin::Unverified
            };
            self.document.native_classes.insert(id, class);
        }
    }

    pub(crate) fn load_native_macro(
        &mut self,
        id: Id,
        instance: crate::schematic_file::native_macro::Instance,
    ) {
        if let Some(part) = self.document.parts.iter_mut().rev().find(|p| p.id == id) {
            part.pins.clone_from(&instance.drawing.pins);
            part.native_package.clone_from(&instance.package);
            part.native_macro = Some(Arc::new(instance));
        }
    }

    pub(crate) fn load_native_package(
        &mut self,
        id: Id,
        package: crate::package::PackageSelection,
    ) {
        if let Some(part) = self.document.parts.iter_mut().find(|p| p.id == id) {
            part.native_package = Some(Arc::new(package));
        }
    }

    pub(crate) fn load_native_digital(
        &mut self,
        id: Id,
        model: Result<digital::Device, &'static str>,
    ) {
        if let Some(part) = self.document.parts.iter_mut().find(|part| part.id == id) {
            part.native_digital = Some(model.map(Arc::new));
        }
    }

    pub(crate) fn load_native_properties(
        &mut self,
        id: Id,
        model: Result<crate::schematic_file::NativeLinearModel, &'static str>,
        fields: crate::schematic_file::passives::Fields,
    ) {
        if let Some(part) = self.document.parts.iter_mut().find(|part| part.id == id) {
            part.native_linear_model = Some(model);
            part.native_startup_field = fields.startup;
            part.native_tolerance = fields.tolerance;
        }
    }

    /// Loads a polyline without creating history and assigns one ID to its display label.
    pub(crate) fn load_wire(&mut self, points: &[Point], name: Option<(String, bool)>) {
        self.load_path(points, name, WireKind::Wire);
    }

    pub(crate) fn load_path(
        &mut self,
        points: &[Point],
        name: Option<(String, bool)>,
        kind: WireKind,
    ) {
        let group = Id(self.document.next_id + 1);
        let identifier = name.map(|(name, visible)| WireIdentifier {
            group,
            name,
            visible,
        });
        let segments = points.windows(2).filter(|segment| segment[0] != segment[1]);
        for segment in segments {
            let id = self.document.take_id();
            self.document.wires.push(Wire {
                id,
                from: segment[0],
                to: segment[1],
                kind,
                identifier: identifier.clone(),
            });
        }
    }

    /// Adds an analysis marker read from a circuit file without an editor action.
    pub(crate) fn load_analysis_marker(
        &mut self,
        kind: NoteKind,
        at: Point,
        text: String,
        marker: AnalysisMarker,
        grid_marker: bool,
        has_caption: bool,
    ) {
        self.push_note(kind, at, text, TextFormat::Plain, Some(marker));
        if let Some(note) = self.document.notes.last_mut() {
            note.rounded_native_terminals = !grid_marker;
            note.native_caption_absent = !has_caption;
        }
    }

    pub(crate) fn load_native_text(
        &mut self,
        at: Point,
        text: String,
        format: TextFormat,
        native: NativeText,
    ) {
        self.push_note(NoteKind::Text, at, text, format, None);
        if let Some(note) = self.document.notes.last_mut() {
            note.purpose = match native.mode {
                texts::PYTHON_SCRIPT => NotePurpose::PythonScript,
                texts::SPICE_COMMAND => NotePurpose::SpiceCommands,
                texts::GLOBAL_PARAMETERS
                    if note.text_format.is_plain()
                        && crate::global_parameters::is_native_parameter_text(&note.text) =>
                {
                    NotePurpose::GlobalParameters
                }
                _ => NotePurpose::Plain,
            };
            note.native_text = Some(native);
        }
    }

    /// Takes the selected parts out of the circuit, or puts them back.
    ///
    /// One command for both directions, as the original has it: a part that is
    /// hidden is reconnected, and one that is not is hidden.
    pub fn hide_or_reconnect_selection(&mut self) {
        if !self.document.has_selection() {
            return;
        }
        self.remember();
        let selected = self.document.selection.clone();
        for part in &mut self.document.parts {
            if selected.contains(&part.id) && !part.locked {
                part.hidden = !part.hidden;
            }
        }
    }

    /// Locks or unlocks the selected parts.
    pub fn set_selection_locked(&mut self, locked: bool) {
        if !self.document.has_selection() {
            return;
        }
        self.remember();
        let selected = self.document.selection.clone();
        for part in &mut self.document.parts {
            if selected.contains(&part.id) {
                part.locked = locked;
            }
        }
    }

    /// Unlocks everything, whatever is selected.
    ///
    /// `Clear lock` is not the same as unlocking a selection: it takes every
    /// lock off the sheet, which is what makes it worth its own command.
    pub fn clear_locks(&mut self) {
        if !self.document.parts.iter().any(|part| part.locked) {
            return;
        }
        self.remember();
        for part in &mut self.document.parts {
            part.locked = false;
        }
    }

    /// Puts a piece of writing down, and selects it as the original does.
    pub fn write(&mut self, kind: NoteKind, at: Point) -> Id {
        self.add_note(kind, at, kind.default_text().to_owned(), TextFormat::Plain)
    }

    /// Inserts and selects an input or output marker with ordered terminals.
    pub fn place_analysis_marker(
        &mut self,
        kind: NoteKind,
        at: Point,
        reference: Point,
    ) -> Option<Id> {
        if at == reference {
            return None;
        }
        let (prefix, subtype) = match kind {
            NoteKind::Input => ("In", -1),
            NoteKind::Output => ("Out", self.next_output_marker_subtype()?),
            NoteKind::Text => return None,
        };
        let text = self.next_marker_caption(prefix)?;
        self.remember();
        let marker = AnalysisMarker { reference, subtype };
        let id = self.push_note(kind, at, text, TextFormat::Plain, Some(marker));
        self.select(id, false);
        Some(id)
    }

    /// Replace the caption without rebuilding either terminal or the marker subtype.
    ///
    /// # Errors
    /// Rejects unsupported marker records and text that cannot be entered on one line.
    pub fn set_marker_label(&mut self, id: Id, label: String) -> Result<(), String> {
        let index = self
            .document
            .notes
            .iter()
            .position(|note| note.id == id && note.can_set_marker_label())
            .ok_or("This marker has no editable label.")?;
        if label.contains(['\0', '\r', '\n']) {
            return Err("Enter a single-line marker label without null characters.".into());
        }
        // FUN_017BF050 copies the accepted caption verbatim, including an
        // empty label or the curve group suffix used by output markers.
        if self.document.notes[index].text != label {
            self.remember();
            self.document.notes[index].text = label;
        }
        Ok(())
    }

    /// The first available output slot in the active sheet.
    #[must_use]
    pub fn next_output_marker_subtype(&self) -> Option<i16> {
        // FUN_01994FD0 scans 100 output slots. Inputs have negative subtypes.
        let used: BTreeSet<_> = self
            .document
            .notes
            .iter()
            .filter(|note| note.kind == NoteKind::Output)
            .filter_map(|note| note.marker.map(|marker| marker.subtype))
            .collect();
        (0..100).find(|slot| !used.contains(slot))
    }

    fn next_marker_caption(&self, prefix: &str) -> Option<String> {
        // FUN_019A44E0 tries consecutive numbers against component and marker names.
        let used: BTreeSet<_> = self
            .document
            .parts
            .iter()
            .map(|part| part.label.as_str())
            .chain(
                self.document
                    .notes
                    .iter()
                    .filter(|note| note.marker.is_some())
                    .map(|note| note.text.as_str()),
            )
            .map(str::to_ascii_lowercase)
            .collect();
        (1..=u32::MAX)
            .map(|number| format!("{prefix}{number}"))
            .find(|caption| !used.contains(&caption.to_ascii_lowercase()))
    }

    /// Inserts entered plain text with its selection and one undo record.
    pub fn write_text(&mut self, text: String, at: Point) -> Id {
        self.add_note(NoteKind::Text, at, text, TextFormat::Plain)
    }

    /// Validate formatted source before inserting one selected note and undo step.
    /// # Errors
    /// Refuses unsupported, malformed or over-limit source without changing history.
    pub fn write_equation_text(&mut self, text: String, at: Point) -> Result<Id, TextError> {
        equation_text::parse(&text)?;
        Ok(self.add_note(NoteKind::Text, at, text, TextFormat::Tina))
    }

    /// Insert native text with an independently owned record and one undo step.
    /// # Errors
    /// Refuses invalid formatted source or a position outside the native grid.
    pub fn write_native_text(
        &mut self,
        text: String,
        at: Point,
        format: TextFormat,
    ) -> Result<Id, SchematicError> {
        self.write_styled_text(text, at, format, true, TextAppearance::native_default())
    }

    /// Edit an ordinary note in place, retaining its native drawing metadata.
    /// # Errors
    /// Refuses other kinds of notes and invalid formatted source.
    pub fn replace_text(
        &mut self,
        id: Id,
        text: String,
        format: TextFormat,
    ) -> Result<(), SchematicError> {
        self.replace_ordinary_text(id, text, format, None)
    }

    fn note_source(
        text: String,
        format: TextFormat,
        native: bool,
    ) -> Result<(String, TextFormat), SchematicError> {
        if format == TextFormat::Tina {
            equation_text::parse(&text)
                .map_err(|error| SchematicError::Corrupt(error.to_string()))?;
        }
        Ok(if native {
            let text = text.replace("\r\n", "\n").replace('\r', "\n");
            let format = texts::native_format(&text, format == TextFormat::Tina);
            (text, format)
        } else {
            (text, format)
        })
    }

    fn add_note(&mut self, kind: NoteKind, at: Point, text: String, text_format: TextFormat) -> Id {
        self.remember();
        let id = self.push_note(kind, at, text, text_format, None);
        self.select(id, false);
        id
    }

    pub(crate) fn push_note(
        &mut self,
        kind: NoteKind,
        at: Point,
        text: String,
        text_format: TextFormat,
        marker: Option<AnalysisMarker>,
    ) -> Id {
        let id = self.document.take_id();
        self.document.notes.push(Note {
            id,
            kind,
            at,
            text,
            marker,
            purpose: NotePurpose::Plain,
            text_format,
            native_text: None,
            appearance: None,
            rounded_native_terminals: false,
            native_caption_absent: false,
        });
        id
    }

    pub(crate) fn load_title_block(&mut self, data: TitleData) -> Id {
        let id = self.document.take_id();
        self.document.title_blocks.push(TitleBlock { id, data });
        id
    }

    /// Insert or replace a sheet-owned title block as a single undo step.
    /// A stale object id leaves the document and its history unchanged.
    pub fn set_title_block(&mut self, target: Option<Id>, data: TitleData) -> Option<Id> {
        let id = if let Some(id) = target {
            let at = self
                .document
                .title_blocks
                .iter()
                .position(|block| block.id == id)?;
            if self.document.title_blocks[at].data != data {
                self.remember();
                self.document.title_blocks[at].data = data;
            }
            id
        } else {
            self.remember();
            self.load_title_block(data)
        };
        self.select(id, false);
        Some(id)
    }

    /// Places a picture at a grid point. A location outside the native
    /// coordinate range leaves the sheet and history untouched.
    pub fn place_picture(
        &mut self,
        at: Point,
        image: crate::schematic_file::EmbeddedPicture,
    ) -> Option<Id> {
        let units = crate::schematic_file::NATIVE_UNITS_PER_GRID_SQUARE;
        let coordinate = |value: i32| i16::try_from(value.checked_mul(units)?).ok();
        let anchor = [coordinate(at.x)?, coordinate(at.y)?];
        self.remember();
        Some(self.load_picture(anchor, image))
    }

    /// Updates the attributes of an existing picture as one undoable edit.
    ///
    /// # Errors
    /// Refuses a missing picture or properties that cannot be stored.
    pub fn set_picture_properties(
        &mut self,
        id: Id,
        properties: &crate::schematic_file::PictureProperties,
    ) -> Result<(), crate::schematic_file::Error> {
        let index = self
            .document
            .pictures
            .iter()
            .position(|picture| picture.id == id)
            .ok_or_else(|| {
                crate::schematic_file::Error::Corrupt(
                    "The picture is no longer on this sheet.".into(),
                )
            })?;
        let original = self.document.pictures[index].image();
        let image = original.with_properties(properties)?;
        if &image != original {
            self.remember();
            self.document.pictures[index].image = image;
        }
        Ok(())
    }

    pub(crate) fn load_picture(
        &mut self,
        anchor: [i16; 2],
        image: crate::schematic_file::EmbeddedPicture,
    ) -> Id {
        let id = self.document.take_id();
        self.document.pictures.push(Picture { id, anchor, image });
        id
    }

    /// Draws a wire or a bus between two places.
    ///
    /// A line from a place to itself is not a line, and the original does not
    /// leave one behind either.
    pub fn draw_wire(&mut self, from: Point, to: Point, kind: WireKind) -> Option<Id> {
        if from == to {
            return None;
        }
        self.remember();
        let id = self.document.take_id();
        self.document.wires.push(Wire {
            id,
            from,
            to,
            kind,
            identifier: None,
        });
        Some(id)
    }

    /// What the next part of this kind is called.
    ///
    /// Choose a free label across this scope and all parent sheets.
    fn next_label(&self, kind: &str) -> String {
        let used: BTreeSet<_> = self
            .document
            .parts
            .iter()
            .chain(
                self.outer
                    .iter()
                    .flat_map(|frame| frame.document.parts.iter()),
            )
            .map(|part| part.label.to_ascii_lowercase())
            .collect();
        let prefix = kind.to_ascii_lowercase();
        let largest = used
            .iter()
            .filter_map(|label| label.strip_prefix(&prefix)?.parse::<usize>().ok())
            .max()
            .unwrap_or(0);
        let mut number = largest.checked_add(1).unwrap_or(1);
        loop {
            let label = format!("{kind}{number}");
            if !used.contains(&label.to_ascii_lowercase()) {
                return label;
            }
            number = number.checked_add(1).unwrap_or(1);
        }
    }

    /// Selects one thing, or adds it to what is selected.
    pub fn select(&mut self, id: Id, add: bool) {
        if !add {
            self.document.selection.clear();
        }
        self.document.selection.insert(id);
    }

    /// Selects everything, which the original offers whether or not anything
    /// is selected already.
    pub fn select_all(&mut self) {
        self.document.selection = self.document.element_ids();
    }

    pub fn clear_selection(&mut self) {
        self.document.selection.clear();
    }

    /// Takes the selection off the sheet.
    pub fn delete_selection(&mut self) {
        if !self.document.has_selection() {
            return;
        }
        self.remember();
        let going = self.document.selection.clone();
        // A locked part stays: the point of locking it is that someone else's
        // work cannot be taken away.
        self.document
            .parts
            .retain(|part| !going.contains(&part.id) || part.locked);
        self.document.prune_exam_faults();
        self.document.wires.retain(|wire| !going.contains(&wire.id));
        self.document
            .shapes
            .retain(|shape| !going.contains(&shape.id));
        self.document.notes.retain(|note| !going.contains(&note.id));
        self.document
            .pictures
            .retain(|picture| !going.contains(&picture.id));
        self.document
            .title_blocks
            .retain(|block| !going.contains(&block.id));
        self.document
            .macro_bodies
            .retain(|id, _| self.document.parts.iter().any(|part| part.id == *id));
        self.document
            .native_classes
            .retain(|id, _| self.document.parts.iter().any(|part| part.id == *id));
        let remaining = self.document.element_ids();
        self.document.virtual_labels.retain(|label| {
            remaining.contains(&label.end.id)
                && (!going.contains(&label.id)
                    || self
                        .document
                        .parts
                        .iter()
                        .any(|p| p.id == label.end.id && p.locked))
        });
        self.document
            .native_paste_records
            .retain(|id, _| remaining.contains(id));
        if !self.document.groups.is_empty() {
            let existing = self.document.element_ids();
            self.document.prune_groups(&existing);
        }

        // What survived stays selected. A locked part is not taken away, and
        // dropping it from the selection would leave it on the sheet with no
        // way to reach it but to click it again.
        self.document
            .selection
            .retain(|id| self.document.parts.iter().any(|p| p.id == *id));
    }

    /// Turns the selected parts a quarter turn.
    pub fn rotate_selection(&mut self, right: bool) {
        if !self.document.has_selection() {
            return;
        }
        self.remember();
        let selected = self.document.selection.clone();
        for part in &mut self.document.parts {
            if selected.contains(&part.id) && !part.locked {
                part.rotation = if right {
                    part.rotation.right()
                } else {
                    part.rotation.left()
                };
            }
        }
    }

    /// Flips the selected parts.
    pub fn mirror_selection(&mut self) {
        if !self.document.has_selection() {
            return;
        }
        self.remember();
        let selected = self.document.selection.clone();
        for part in &mut self.document.parts {
            if selected.contains(&part.id) && !part.locked {
                part.mirrored = !part.mirrored;
            }
        }
    }

    /// Checks the native coordinate range for selected pictures and title blocks.
    #[must_use]
    pub fn pictures_fit_movement(&self, dx: i32, dy: i32) -> bool {
        self.document
            .pictures
            .iter()
            .filter(|picture| self.document.is_selected(picture.id))
            .all(|picture| picture.moved_anchor(dx, dy).is_some())
            && self
                .document
                .title_blocks
                .iter()
                .filter(|block| self.document.is_selected(block.id))
                .all(|block| block.data.moved_anchor(dx, dy).is_some())
    }

    /// Moves the selection by whole grid units, retaining any sub-grid picture offsets.
    pub fn move_selection(&mut self, dx: i32, dy: i32) {
        if !self.document.has_selection()
            || (dx == 0 && dy == 0)
            || !self.pictures_fit_movement(dx, dy)
            || self
                .document
                .shapes
                .iter()
                .any(|shape| self.document.is_selected(shape.id) && !shape.can_move(dx, dy))
        {
            return;
        }
        self.remember();
        let selected = self.document.selection.clone();
        for part in &mut self.document.parts {
            if selected.contains(&part.id) && !part.locked {
                part.at = part.at.moved(dx, dy);
            }
        }
        for wire in &mut self.document.wires {
            if selected.contains(&wire.id) {
                wire.from = wire.from.moved(dx, dy);
                wire.to = wire.to.moved(dx, dy);
            }
        }
        for label in &mut self.document.virtual_labels {
            if selected.contains(&label.id)
                && !selected.contains(&label.end.id)
                && !self
                    .document
                    .parts
                    .iter()
                    .any(|p| p.id == label.end.id && p.locked)
            {
                label.offset = label.offset.moved(dx, dy);
            }
        }
        for shape in &mut self.document.shapes {
            if selected.contains(&shape.id) {
                shape.translate(dx, dy);
            }
        }
        for note in &mut self.document.notes {
            if selected.contains(&note.id) {
                note.at = note.at.moved(dx, dy);
                if let Some(marker) = &mut note.marker {
                    marker.reference = marker.reference.moved(dx, dy);
                }
            }
        }
        for block in self
            .document
            .title_blocks
            .iter_mut()
            .filter(|block| selected.contains(&block.id))
        {
            if let Some(anchor) = block.data.moved_anchor(dx, dy) {
                block.data.anchor = anchor;
                block.data.alignment = 0;
            }
        }
        for picture in self
            .document
            .pictures
            .iter_mut()
            .filter(|picture| selected.contains(&picture.id))
        {
            if let Some(anchor) = picture.moved_anchor(dx, dy) {
                picture.anchor = anchor;
            }
        }
    }

    /// Moves the selected parts in the drawing order, which is what the
    /// `Arrange` group does: the later a part is in the list, the later it is
    /// drawn, and so the further forward it appears.
    pub fn arrange(&mut self, how: Arrange) {
        if !self.document.has_selection() {
            return;
        }
        self.remember();
        let selected = self.document.selection.clone();
        let (mut chosen, mut rest): (Vec<Part>, Vec<Part>) = self
            .document
            .parts
            .drain(..)
            .partition(|part| selected.contains(&part.id));

        match how {
            Arrange::ToFront => {
                rest.append(&mut chosen);
                self.document.parts = rest;
            }
            Arrange::ToBack => {
                chosen.append(&mut rest);
                self.document.parts = chosen;
            }
            Arrange::Forward | Arrange::Backward => {
                // One place at a time, which is what Forward and Backward do.
                let mut all = rest;
                let step = usize::from(matches!(how, Arrange::Forward));
                for part in chosen {
                    let at = all
                        .iter()
                        .position(|other| other.at == part.at && other.kind == part.kind)
                        .unwrap_or(all.len());
                    let to = if step == 1 {
                        (at + 1).min(all.len())
                    } else {
                        at.saturating_sub(1)
                    };
                    all.insert(to, part);
                }
                self.document.parts = all;
            }
        }
    }

    /// Goes back one state.
    pub fn undo(&mut self) {
        if let Some(mut previous) = self.behind.pop() {
            previous.active_group = self.document.active_group();
            previous.set_faults_enabled(self.document.faults_enabled());
            self.ahead.push(self.document.clone());
            self.document = previous;
        }
    }

    /// Goes forward one state.
    pub fn redo(&mut self) {
        if let Some(mut next) = self.ahead.pop() {
            next.active_group = self.document.active_group();
            next.set_faults_enabled(self.document.faults_enabled());
            self.behind.push(self.document.clone());
            self.document = next;
        }
    }

    /// The thing drawn at a place, if anything is.
    ///
    /// The later a part is drawn the further forward it is, so the search runs
    /// backwards: a click lands on what is on top.
    #[must_use]
    pub fn at(&self, point: Point) -> Option<Id> {
        self.document
            .parts
            .iter()
            .rev()
            .find(|part| part.at == point)
            .map(|part| part.id)
    }

    /// Starts again with an empty sheet, as `File > New` does.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// A fresh sheet holding a document read from a file.
    ///
    /// Nothing behind it and nothing ahead: what was on the sheet before
    /// belongs to the sheet that was there before, and undoing past the point
    /// a file was opened is not something the original offers.
    #[must_use]
    pub fn holding(document: Document) -> Self {
        let saved = (!document.modified).then(|| document.clone());
        Self {
            document,
            saved,
            ..Self::default()
        }
    }

    /// Open a converted document with no native save checkpoint or undo history.
    #[must_use]
    pub fn imported(mut document: Document) -> Self {
        document.modified = true;
        document.selection.clear();
        Self::holding(document)
    }

    /// Calls a part something else.
    ///
    /// Renaming is what a board layout sends back when it has moved parts
    /// about, and what the editor does when a part is given a name by hand.
    /// A part that is not there is not renamed, and nothing is remembered
    /// for the undo in that case.
    pub fn rename(&mut self, id: Id, label: impl Into<String>) -> bool {
        if !self.document.parts.iter().any(|part| part.id == id) {
            return false;
        }
        self.remember();
        if let Some(part) = self.document.parts.iter_mut().find(|part| part.id == id) {
            part.label = label.into();
        }
        self.refresh_virtual_paths();
        true
    }

    /// The part with a label, if the sheet has one.
    #[must_use]
    pub fn part_called(&self, label: &str) -> Option<Id> {
        self.document
            .parts
            .iter()
            .find(|part| part.label == label)
            .map(|part| part.id)
    }

    /// Says the sheet has been written out, so it is no longer modified.
    pub fn mark_saved(&mut self) {
        self.saved = Some(self.project_document());
        if let Some(root) = self.outer.first_mut() {
            root.document.modified = false;
        } else {
            self.document.modified = false;
        }
    }
}

/// How the `Arrange` group moves the selection in the drawing order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arrange {
    ToFront,
    ToBack,
    Forward,
    Backward,
}

fn merge_scope_items<T: Clone>(
    outside: &mut Vec<T>,
    edited: &[T],
    owned: &BTreeSet<Id>,
    id: impl Fn(&T) -> Id,
) {
    let last = outside.iter().rposition(|item| owned.contains(&id(item)));
    let mut remaining = edited.iter();
    let mut merged = Vec::with_capacity(outside.len() + edited.len());
    for (index, item) in outside.iter().enumerate() {
        if owned.contains(&id(item)) {
            if let Some(replacement) = remaining.next() {
                merged.push(replacement.clone());
            }
        } else {
            merged.push(item.clone());
        }
        if Some(index) == last {
            merged.extend(remaining.by_ref().cloned());
        }
    }
    if last.is_none() {
        merged.extend(remaining.cloned());
    }
    *outside = merged;
}

#[cfg(test)]
#[path = "schematic_document_tests.rs"]
mod schematic_document_tests;

impl Part {
    /// Saved state of a decoded native high/low switch.
    #[must_use]
    pub fn native_switch_high(&self) -> Option<bool> {
        match self.native_digital.as_ref()?.as_ref().ok()?.as_ref() {
            digital::Device::HighLowSwitch(switch) => Some(switch.high),
            _ => None,
        }
    }
}

impl Sheet {
    /// Change the switch and its label together without altering its voltage parameters.
    ///
    /// # Errors
    /// The selected part must be a decoded and unlocked switch.
    pub fn set_switch_state(&mut self, id: Id, label: String, high: bool) -> Result<(), String> {
        let index = self
            .document
            .parts
            .iter()
            .position(|p| p.id == id && !p.locked)
            .ok_or("Select an unlocked digital switch.")?;
        let part = &self.document.parts[index];
        let Some(Ok(device)) = &part.native_digital else {
            return Err("Missing digital model.".into());
        };
        let digital::Device::HighLowSwitch(mut switch) = **device else {
            return Err("Select a high/low switch.".into());
        };
        if switch.high == high && part.label == label {
            return Ok(());
        }
        switch.high = high;
        self.remember();
        let part = &mut self.document.parts[index];
        part.label = label;
        part.native_digital = Some(Ok(Arc::new(digital::Device::HighLowSwitch(switch))));
        self.refresh_virtual_paths();
        Ok(())
    }
}
