use iced::widget::{button, column, container, row, text, text_input};
use iced::{Element, Length, Task};

use crate::shared::window_shell;

pub const TITLE: &str = "Macro Properties";
pub const FORM_RESOURCE: &str = "MacroPropertiesForm";

/// No photograph. `Tools > Edit Macro Properties` is greyed outside a macro,
/// and the original was never driven into one, so there was never a window
/// to photograph. It was built from the form instead.
pub const SCREENSHOT: &str = "";

/// `TMacroPropertiesForm.FormCreate`, which is what the original runs when
/// the window is made.
pub const ORIGINAL_FUNCTION: Option<&str> = Some("01b925f0");
pub const LIBRARY_EVALUATION: &str = "iced 0.13 supplies the form controls and message/update state; Rust enums, Vec, Option, sorting, and integer geometry supply the staged transaction and auto-shape layout; text measurement and the modal shape catalog remain typed adapters because neither the standard library nor iced exposes the recovered application catalog contract";

const STATUS: &str = "Edit macro properties";
const TOOLBAR: &[&str] = &[];
const AUTO_SHAPE_UPDATED_RESOURCE: u16 = 0x085e;
const GRID: i32 = 8;
const PIN_SPACING: i32 = 16;
const CHANGE_STORAGE_ENABLED: u8 = 1;
const EMBED_ENABLED: u8 = 2;
const ACCEPTED: u8 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TerminalSide {
    Left,
    Top,
    Right,
    Bottom,
}

impl TerminalSide {
    const fn index(self) -> usize {
        match self {
            Self::Left => 0,
            Self::Top => 1,
            Self::Right => 2,
            Self::Bottom => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Terminal {
    pub label: String,
    pub side: TerminalSide,
    pub order: i32,
    pub emphasized: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextRole {
    Caption,
    PinLabel { emphasized: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TextExtent {
    pub width: i32,
    pub height: i32,
}

pub trait TextMeasurer {
    fn measure(&self, text: &str, role: TextRole) -> TextExtent;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

impl Bounds {
    #[must_use]
    pub const fn width(self) -> i32 {
        self.right - self.left
    }

    #[must_use]
    pub const fn height(self) -> i32 {
        self.bottom - self.top
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShapePin {
    pub label: String,
    pub side: TerminalSide,
    pub position: Point,
    pub emphasized: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoShape {
    pub name: String,
    pub body: Bounds,
    pub caption_position: Point,
    pub pins: Vec<ShapePin>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MacroCircuit {
    pub terminals: Vec<Terminal>,
}

/// Builds a graphical auto-shape from a macro circuit.
///
/// Reimplements Ghidra function `FUN_019a26a0` at `0x019A26A0`. Terminals are
/// grouped and ordered by side, label extents and caption extents determine an
/// aligned body, and pins are distributed on the four body edges.
#[must_use]
pub fn generate_auto_shape(
    circuit: &MacroCircuit,
    name: &str,
    measurer: &impl TextMeasurer,
) -> AutoShape {
    let mut groups: [Vec<Terminal>; 4] = std::array::from_fn(|_| Vec::new());
    for terminal in &circuit.terminals {
        groups[terminal.side.index()].push(terminal.clone());
    }
    for group in &mut groups {
        group.sort_by_key(|terminal| terminal.order);
    }

    let caption = measurer.measure(name, TextRole::Caption);
    let horizontal_label_width = maximum_label_width(&groups[0], &groups[2], measurer);
    let vertical_label_width = maximum_label_width(&groups[1], &groups[3], measurer);

    let minimum_width = pin_span(groups[1].len()).max(pin_span(groups[3].len()));
    let measured_width = align_strict(
        align_strict(caption.width, GRID)
            .saturating_add(align_strict(horizontal_label_width.saturating_mul(2), GRID)),
        PIN_SPACING,
    );
    let width = minimum_width.max(measured_width);

    let minimum_height = pin_span(groups[0].len()).max(pin_span(groups[2].len()));
    let measured_height = align_strict(
        align_strict(caption.height, GRID)
            .saturating_add(align_strict(vertical_label_width.saturating_mul(2), GRID)),
        PIN_SPACING,
    );
    let height = minimum_height.max(measured_height);
    let body = Bounds {
        left: -(width / 2),
        top: -(height / 2),
        right: width / 2,
        bottom: height / 2,
    };

    let mut pins = Vec::with_capacity(circuit.terminals.len());
    append_pins(&mut pins, &groups[0], body);
    append_pins(&mut pins, &groups[1], body);
    append_pins(&mut pins, &groups[2], body);
    append_pins(&mut pins, &groups[3], body);

    AutoShape {
        name: name.to_owned(),
        body,
        caption_position: Point {
            x: body.left + 4,
            y: body.top - 15,
        },
        pins,
    }
}

fn maximum_label_width(
    first: &[Terminal],
    second: &[Terminal],
    measurer: &impl TextMeasurer,
) -> i32 {
    first
        .iter()
        .chain(second)
        .map(|terminal| {
            measurer
                .measure(
                    &terminal.label,
                    TextRole::PinLabel {
                        emphasized: terminal.emphasized,
                    },
                )
                .width
        })
        .max()
        .unwrap_or(0)
}

fn pin_span(count: usize) -> i32 {
    i32::try_from(count)
        .unwrap_or(i32::MAX)
        .saturating_add(1)
        .saturating_mul(PIN_SPACING)
        .max(PIN_SPACING)
}

fn align_strict(value: i32, alignment: i32) -> i32 {
    value
        .max(0)
        .div_euclid(alignment)
        .saturating_add(1)
        .saturating_mul(alignment)
}

fn append_pins(pins: &mut Vec<ShapePin>, terminals: &[Terminal], body: Bounds) {
    let count = i32::try_from(terminals.len()).unwrap_or(i32::MAX);
    if count == 0 {
        return;
    }
    let side = terminals[0].side;
    let span = match side {
        TerminalSide::Left | TerminalSide::Right => body.height(),
        TerminalSide::Top | TerminalSide::Bottom => body.width(),
    };
    let step = span.div_euclid(count.saturating_add(1)).div_euclid(GRID) * GRID;
    let start = span
        .saturating_sub(step.saturating_mul(count.saturating_sub(1)))
        .div_euclid(PIN_SPACING)
        * GRID;

    for (index, terminal) in terminals.iter().enumerate() {
        let offset = start.saturating_add(
            i32::try_from(index)
                .unwrap_or(i32::MAX)
                .saturating_mul(step),
        );
        let position = match side {
            TerminalSide::Left => Point {
                x: body.left,
                y: body.top + offset,
            },
            TerminalSide::Top => Point {
                x: body.left + offset,
                y: body.top,
            },
            TerminalSide::Right => Point {
                x: body.right,
                y: body.top + offset,
            },
            TerminalSide::Bottom => Point {
                x: body.left + offset,
                y: body.bottom,
            },
        };
        pins.push(ShapePin {
            label: terminal.label.clone(),
            side,
            position,
            emphasized: terminal.emphasized,
        });
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ShapeReference {
    pub library_qualifier: Option<String>,
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MacroDefinition {
    pub name: String,
    pub default_label: String,
    pub default_parameters: String,
    pub shape: ShapeReference,
    pub referenced_storage: bool,
    pub storage_reference: String,
    pub active_shape: Option<AutoShape>,
    pub live_graphic_shape: Option<AutoShape>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct MacroInstance {
    pub embed_reference: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShapeSelection {
    pub display_name: String,
    pub library_qualifier: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShapeDialogResult {
    Cancelled,
    Accepted(Option<ShapeSelection>),
}

pub trait ShapeDialog {
    fn select_shape(&mut self, circuit: &MacroCircuit, current_shape: &str) -> ShapeDialogResult;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    BrowseShape,
    UpdateAutoShape,
    CloseAccepted,
    CloseCancelled,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    NameChanged(String),
    DefaultLabelChanged(String),
    DefaultParametersChanged(String),
    BrowseShape,
    StoreByContent,
    EmbedMacro,
    UpdateAutoShape,
    Accept,
    Cancel,
    NoOp,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Window {
    definition: MacroDefinition,
    instance: MacroInstance,
    working_circuit: Option<MacroCircuit>,
    name: String,
    default_label: String,
    default_parameters: String,
    shape_name: String,
    shape_qualifier: String,
    staged_referenced_storage: bool,
    staged_embed_reference: String,
    flags: u8,
    notification_resource: Option<u16>,
    pending_action: Option<Action>,
}

/// The window over a macro with nothing in it, which is what the shell holds
/// until one is opened.
impl Default for Window {
    fn default() -> Self {
        Self::new(MacroDefinition::default(), MacroInstance::default(), None)
    }
}

impl Window {
    #[must_use]
    pub fn new(
        definition: MacroDefinition,
        instance: MacroInstance,
        working_circuit: Option<MacroCircuit>,
    ) -> Self {
        let mut flags = 0;
        if definition.referenced_storage {
            flags |= CHANGE_STORAGE_ENABLED;
        }
        if !instance.embed_reference.is_empty() {
            flags |= EMBED_ENABLED;
        }
        Self {
            name: definition.name.clone(),
            default_label: definition.default_label.clone(),
            default_parameters: definition.default_parameters.clone(),
            shape_name: definition.shape.name.clone(),
            shape_qualifier: definition
                .shape
                .library_qualifier
                .clone()
                .unwrap_or_default(),
            staged_referenced_storage: definition.referenced_storage,
            staged_embed_reference: instance.embed_reference.clone(),
            definition,
            instance,
            working_circuit,
            flags,
            notification_resource: None,
            pending_action: None,
        }
    }

    pub fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::NameChanged(value) => self.name = value,
            Message::DefaultLabelChanged(value) => self.default_label = value,
            Message::DefaultParametersChanged(value) => self.default_parameters = value,
            Message::BrowseShape => self.pending_action = Some(Action::BrowseShape),
            Message::StoreByContent => self.stage_store_by_content(),
            Message::EmbedMacro => self.stage_embed_macro(),
            Message::UpdateAutoShape => self.pending_action = Some(Action::UpdateAutoShape),
            Message::Accept => {
                self.accept();
                self.pending_action = Some(Action::CloseAccepted);
            }
            Message::Cancel => self.pending_action = Some(Action::CloseCancelled),
            Message::NoOp => {}
        }
        Task::none()
    }

    #[must_use]
    pub const fn take_action(&mut self) -> Option<Action> {
        self.pending_action.take()
    }

    /// Stages a shape chosen in the Macro Shapes dialog.
    ///
    /// Reimplements Ghidra function `FUN_01b92290` at `0x01B92290`. A missing
    /// working circuit, Cancel, or an accepted dialog without a selection is a
    /// no-op. The macro definition is not changed before outer acceptance.
    pub fn browse_shape(&mut self, dialog: &mut impl ShapeDialog) {
        let Some(circuit) = self.working_circuit.as_ref() else {
            return;
        };
        let ShapeDialogResult::Accepted(Some(selection)) =
            dialog.select_shape(circuit, &self.shape_name)
        else {
            return;
        };
        self.shape_name = selection.display_name;
        self.shape_qualifier = selection.library_qualifier;
    }

    /// Stages referenced-storage mode as false and disables its command.
    ///
    /// Reimplements Ghidra function `FUN_01b92440` at `0x01B92440`. The macro
    /// definition remains unchanged until outer acceptance.
    pub const fn stage_store_by_content(&mut self) {
        self.staged_referenced_storage = false;
        self.flags &= !CHANGE_STORAGE_ENABLED;
    }

    /// Clears the staged instance reference and disables its command.
    ///
    /// Reimplements Ghidra function `FUN_01b92470` at `0x01B92470`. The
    /// selected macro instance remains unchanged until outer acceptance.
    pub fn stage_embed_macro(&mut self) {
        self.staged_embed_reference.clear();
        self.flags &= !EMBED_ENABLED;
    }

    /// Generates and immediately applies a new macro auto-shape.
    ///
    /// Reimplements Ghidra function `FUN_01b924a0` at `0x01B924A0`. A missing
    /// working circuit is a no-op. A generated shape updates the definition and
    /// attached live graphic immediately, updates the visible name, clears the
    /// picker qualifier, and stages localized message resource `0x085E`.
    pub fn update_auto_shape(&mut self, measurer: &impl TextMeasurer) -> bool {
        let Some(circuit) = self.working_circuit.as_ref() else {
            return false;
        };
        let shape = generate_auto_shape(circuit, &self.name, measurer);
        self.definition.shape = ShapeReference {
            library_qualifier: None,
            name: shape.name.clone(),
        };
        self.definition.active_shape = Some(shape.clone());
        if self.definition.live_graphic_shape.is_some() {
            self.definition.live_graphic_shape = Some(shape.clone());
        }
        self.shape_name = shape.name;
        self.shape_qualifier.clear();
        self.notification_resource = Some(AUTO_SHAPE_UPDATED_RESOURCE);
        true
    }

    /// Applies the staged form values to the macro definition and instance.
    ///
    /// Reimplements Ghidra function `FUN_01b92970` at `0x01B92970`. This path
    /// has no local validation, rollback, retry, or error recovery.
    pub fn accept(&mut self) {
        self.definition.name.clone_from(&self.name);
        self.definition
            .default_label
            .clone_from(&self.default_label);
        self.definition
            .default_parameters
            .clone_from(&self.default_parameters);
        self.definition.shape = ShapeReference {
            library_qualifier: (!self.shape_qualifier.is_empty())
                .then(|| self.shape_qualifier.clone()),
            name: self.shape_name.clone(),
        };
        if self.definition.referenced_storage != self.staged_referenced_storage
            && !self.staged_referenced_storage
        {
            self.definition.storage_reference.clear();
        }
        self.definition.referenced_storage = self.staged_referenced_storage;
        self.instance
            .embed_reference
            .clone_from(&self.staged_embed_reference);
        self.flags |= ACCEPTED;
    }

    #[must_use]
    pub const fn definition(&self) -> &MacroDefinition {
        &self.definition
    }

    #[must_use]
    pub const fn instance(&self) -> &MacroInstance {
        &self.instance
    }

    #[must_use]
    pub const fn is_accepted(&self) -> bool {
        self.flags & ACCEPTED != 0
    }

    #[must_use]
    pub const fn change_storage_enabled(&self) -> bool {
        self.flags & CHANGE_STORAGE_ENABLED != 0
    }

    #[must_use]
    pub const fn embed_enabled(&self) -> bool {
        self.flags & EMBED_ENABLED != 0
    }

    #[must_use]
    pub const fn staged_referenced_storage(&self) -> bool {
        self.staged_referenced_storage
    }

    #[must_use]
    pub fn staged_embed_reference(&self) -> &str {
        &self.staged_embed_reference
    }

    #[must_use]
    pub fn shape_name(&self) -> &str {
        &self.shape_name
    }

    #[must_use]
    pub fn shape_qualifier(&self) -> &str {
        &self.shape_qualifier
    }

    #[must_use]
    pub const fn notification_resource(&self) -> Option<u16> {
        self.notification_resource
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let menu = window_shell::empty_menu();
        let toolbar = window_shell::toolbar(TOOLBAR, Message::NoOp);
        let browse = button("...").on_press(Message::BrowseShape);
        let storage = if self.change_storage_enabled() {
            button("Store macro by content").on_press(Message::StoreByContent)
        } else {
            button("Store macro by content")
        };
        let embed = if self.embed_enabled() {
            button("Embed macro in circuit").on_press(Message::EmbedMacro)
        } else {
            button("Embed macro in circuit")
        };
        let notification = self
            .notification_resource
            .map_or_else(String::new, |resource| {
                format!("Message resource 0x{resource:04X}")
            });
        let body = container(
            column![
                row![
                    text("Shape").width(Length::Fixed(130.0)),
                    text_input("", &self.shape_name).width(Length::Fill),
                    browse,
                ]
                .spacing(8),
                row![
                    text("Name").width(Length::Fixed(130.0)),
                    text_input("", &self.name).on_input(Message::NameChanged),
                ]
                .spacing(8),
                row![
                    text("Default label").width(Length::Fixed(130.0)),
                    text_input("", &self.default_label).on_input(Message::DefaultLabelChanged),
                ]
                .spacing(8),
                row![
                    text("Default parameters").width(Length::Fixed(130.0)),
                    text_input("", &self.default_parameters)
                        .on_input(Message::DefaultParametersChanged),
                ]
                .spacing(8),
                row![storage, embed].spacing(8),
                button("Update Auto-Shape").on_press(Message::UpdateAutoShape),
                text(notification),
                row![
                    button("OK").on_press(Message::Accept),
                    button("Cancel").on_press(Message::Cancel),
                ]
                .spacing(8),
            ]
            .spacing(10),
        )
        .padding(14)
        .width(Length::Fill)
        .height(Length::Fill);
        window_shell::frame(TITLE, menu, toolbar, body.into(), STATUS)
    }
}

/// The recovered Macro Properties help context.
pub const HELP_CONTEXT: u32 = 0x046a;

/// The two halves of the stored macro content reference.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StorageReferenceParts {
    /// The text before the separator. Empty when the reference has none.
    pub qualifier: String,
    /// The text the Content edit shows.
    pub content: String,
}

/// Splits the stored content reference at its first separator.
///
/// The recovered copy lengths assume a single-character separator, so this port
/// takes a [`char`]. A reference without the separator keeps its whole text as
/// the visible content and leaves the qualifier empty.
#[must_use]
pub fn split_storage_reference(reference: &str, separator: char) -> StorageReferenceParts {
    reference.find(separator).map_or_else(
        || StorageReferenceParts {
            qualifier: String::new(),
            content: reference.to_owned(),
        },
        |index| StorageReferenceParts {
            qualifier: reference[..index].to_owned(),
            content: reference[index + separator.len_utf8()..].to_owned(),
        },
    )
}

/// Where the dialog's working circuit comes from, selected by the recovered
/// storage-mode byte.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MacroStorageSource<'a> {
    /// Recovered mode 1. The dialog borrows a circuit the caller already holds
    /// and must not release it.
    LoadedCircuit(MacroCircuit),
    /// Recovered mode 2. The dialog builds its own circuit from embedded
    /// content and owns it. The secondary input is supplied only when the
    /// recovered gate byte is set.
    EmbeddedContent {
        content: &'a str,
        secondary: Option<&'a str>,
    },
    /// Every other recovered mode leaves the dialog without a working circuit.
    Absent,
}

/// The staged dialog state the create handler produces.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MacroPropertiesStaging {
    pub shape: String,
    pub default_label: String,
    pub default_parameters: String,
    pub content: String,
    pub storage_qualifier: String,
    pub name: String,
    pub working_circuit: Option<MacroCircuit>,
    /// True only for the recovered mode that builds the circuit here.
    pub owns_working_circuit: bool,
    pub change_storage_enabled: bool,
    pub embed_enabled: bool,
    pub embed_reference: String,
}

pub trait MacroPropertiesCreateHost {
    /// Builds a circuit from embedded macro content.
    fn load_embedded_circuit(
        &mut self,
        content: &str,
        secondary: Option<&str>,
    ) -> Option<MacroCircuit>;

    fn set_help_context(&mut self, context: u32);
}

/// Reimplements Ghidra function `FUN_01b925f0` at `0x01B925F0`.
///
/// Seeds the shape, default label, default parameters, name, and content edits
/// from the macro definition, splitting the stored content reference so the
/// Content edit shows only the part after the separator while the dialog keeps
/// the leading qualifier privately.
///
/// The storage mode decides the working circuit and its ownership: the
/// loaded-circuit mode borrows the caller's circuit, the embedded-content mode
/// builds one here and owns it, and every other mode leaves it absent. The
/// change-storage button follows the definition's referenced-storage byte and
/// the embed button follows the presence of an embed reference.
///
/// The handler assigns the help context and stages values only. It validates
/// nothing, writes no file, and changes no macro definition.
pub fn create_macro_properties_staging(
    definition: &MacroDefinition,
    embed_reference: &str,
    storage: MacroStorageSource<'_>,
    separator: char,
    host: &mut impl MacroPropertiesCreateHost,
) -> MacroPropertiesStaging {
    let parts = split_storage_reference(&definition.storage_reference, separator);
    let (working_circuit, owns_working_circuit) = match storage {
        MacroStorageSource::LoadedCircuit(circuit) => (Some(circuit), false),
        MacroStorageSource::EmbeddedContent { content, secondary } => {
            (host.load_embedded_circuit(content, secondary), true)
        }
        MacroStorageSource::Absent => (None, false),
    };

    host.set_help_context(HELP_CONTEXT);

    MacroPropertiesStaging {
        shape: definition.shape.name.clone(),
        default_label: definition.default_label.clone(),
        default_parameters: definition.default_parameters.clone(),
        content: parts.content,
        storage_qualifier: parts.qualifier,
        name: definition.name.clone(),
        working_circuit,
        owns_working_circuit,
        change_storage_enabled: definition.referenced_storage,
        embed_enabled: !embed_reference.is_empty(),
        embed_reference: embed_reference.to_owned(),
    }
}

/// Reimplements Ghidra function `FUN_01b92930` at `0x01B92930`.
///
/// Releases the working circuit only when the create handler built it for the
/// embedded-content storage mode. A borrowed circuit belongs to the caller and
/// is left alone, which is why the recovered handler tests the storage mode
/// before it frees anything. The handler saves nothing and changes no macro
/// definition, so closing with Cancel discards every staged edit.
pub fn destroy_macro_properties_staging(staging: &mut MacroPropertiesStaging) -> bool {
    if staging.owns_working_circuit && staging.working_circuit.is_some() {
        staging.working_circuit = None;
        staging.owns_working_circuit = false;
        return true;
    }
    false
}

#[cfg(test)]
mod macro_properties_tests;
