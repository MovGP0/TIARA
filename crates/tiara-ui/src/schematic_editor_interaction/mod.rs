//! Iced state for the recovered Schematic Editor interaction tools.
//!
//! The editor keeps at most one interaction command alive at a time, in the
//! field the recovered bytes address as `+0x1B58`. Every tool button installs
//! its own command there and presses its own button down; the editing tool is
//! the resting state that owns no command at all.

/// The form the recovered handlers belong to.
pub const FORM_RESOURCE: &str = "SchematicEditor";

/// The recovered object kind that can carry its own double-click handler.
pub const NESTED_OBJECT_KIND: u8 = 4;

/// An opaque handle to a recovered editor interaction command.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct CommandHandle(pub u64);

/// An opaque handle to a recovered schematic object.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ObjectHandle(pub u64);

/// The Schematic Editor tool buttons that share one pressed slot.
///
/// The recovered form stores the five buttons in consecutive fields, and every
/// tool command presses exactly one of them, so pressing one is what releases
/// whichever was pressed before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorTool {
    /// `TopToolBar.EditorTools.ToolEdit` at `+0xBD0`, hinted "Editing tool".
    ///
    /// This is the resting tool: it owns no command, which is why cancelling
    /// any other tool lands here.
    Edit,
    /// `TopToolBar.EditorTools.ToolComp` at `+0xBC8`, hinted "Last component".
    LastComponent,
    /// `TopToolBar.EditorTools.ToolWire` at `+0xBC0`, hinted "Wire".
    Wire,
    /// `TopToolBar.EditorTools.ToolText` at `+0xBB8`, hinted "Text".
    Text,
    /// `TopToolBar.EditorTools.ToolHideRecon` at `+0xBB0`, hinted
    /// "Hide/Reconnect".
    HideReconnect,
}

pub trait EditorCommandHost {
    /// Reports whether a command currently occupies the editor's command slot.
    fn has_active_command(&mut self) -> bool;

    /// Destroys the command in the slot and empties it.
    fn destroy_active_command(&mut self);

    /// Writes the command slot without destroying what it held.
    fn store_active_command(&mut self, command: Option<CommandHandle>);

    /// Presses one tool button down, releasing whichever was pressed.
    fn press_tool_button(&mut self, tool: EditorTool);
}

/// Implements Ghidra function `FUN_01c6cf20` at `0x01C6CF20`.
///
/// Ends whatever interaction the editor was in and returns to the editing tool.
///
/// This is the shared cancel behind the popup menu's Cancel entry as well as
/// the editing tool button, so abandoning a half-drawn wire and clicking the
/// arrow do the same thing.
///
/// The editing tool is pressed whether or not a command was actually running,
/// which is what keeps the tool bar honest after the command destroyed itself.
pub fn cancel_active_command(host: &mut impl EditorCommandHost) {
    if host.has_active_command() {
        host.destroy_active_command();
    }
    host.press_tool_button(EditorTool::Edit);
}

/// Implements Ghidra function `FUN_01c6d690` at `0x01C6D690`.
///
/// Handles `TopToolBar.EditorTools.ToolEdit.OnClick`.
///
/// The button has nothing of its own to do: picking the editing tool *is*
/// cancelling the current one, so the recovered handler is a direct tail call
/// into the shared cancel.
pub fn activate_editing_tool(host: &mut impl EditorCommandHost) {
    cancel_active_command(host);
}

/// Implements Ghidra function `FUN_01c6cee0` at `0x01C6CEE0`.
///
/// Moves a new command into the editor's command slot.
///
/// A command that replaces a running one cancels it first, which also presses
/// the editing tool — so the tool bar briefly shows the arrow before the caller
/// presses its own button. Callers in this module always press theirs
/// afterwards, so the intermediate state is never painted.
///
/// Clearing the slot with `None` is the recovered exception: the guard requires
/// a non-empty replacement, so an existing command is overwritten without being
/// destroyed. That leak is preserved here rather than fixed, because callers in
/// the recovered build only ever pass a real command.
pub fn install_command(command: Option<CommandHandle>, host: &mut impl EditorCommandHost) {
    if host.has_active_command() && command.is_some() {
        cancel_active_command(host);
    }
    host.store_active_command(command);
}

pub trait ToolActivationHost: EditorCommandHost {
    /// The shared guard that blocks editing in some editor states.
    fn editing_blocked(&mut self) -> bool;

    /// Reports whether the application is running a script.
    fn scripting_active(&mut self) -> bool;

    /// Re-inserts the component inserted most recently.
    fn insert_last_component(&mut self);

    /// Constructs the interaction command belonging to one tool.
    ///
    /// The recovered build reaches two different constructors here — one for
    /// the wire command class at `PTR_FUN_013606D0` and one for the
    /// hide/reconnect class at `PTR_FUN_01362168` — so the choice of
    /// constructor belongs to the host rather than to the shared flow.
    fn construct_command(&mut self, tool: EditorTool) -> CommandHandle;
}

/// Implements Ghidra function `FUN_01c6d6a0` at `0x01C6D6A0`.
///
/// Handles `TopToolBar.EditorTools.ToolComp.OnClick` and the Insert menu's
/// "Last &Component" entry.
///
/// Unlike the other tools this one installs no command: re-inserting the last
/// component happens immediately, and the button is pressed so the tool bar
/// shows which insertion is armed.
///
/// A blocked editor or a running script makes the click a no-op, so a recorded
/// session cannot be perturbed by a stray tool-bar click.
pub fn activate_last_component_tool(host: &mut impl ToolActivationHost) -> bool {
    if host.editing_blocked() || host.scripting_active() {
        return false;
    }
    host.insert_last_component();
    host.press_tool_button(EditorTool::LastComponent);
    true
}

/// Implements Ghidra functions `FUN_01c6d6f0` at `0x01C6D6F0` and
/// `FUN_01c6d920` at `0x01C6D920`.
///
/// Arms one of the command-driven tools: wire, or hide/reconnect.
///
/// Both handlers have the same shape — guard, construct, install, press — and
/// differ only in the command class they build, so they share one flow here.
/// Arming the tool performs no edit by itself; the following canvas interaction
/// is what draws the wire or hides the object.
///
/// A blocked editor or a running script makes the click a no-op.
pub fn activate_command_tool(tool: EditorTool, host: &mut impl ToolActivationHost) -> bool {
    if host.editing_blocked() || host.scripting_active() {
        return false;
    }
    let command = host.construct_command(tool);
    install_command(Some(command), host);
    host.press_tool_button(tool);
    true
}

/// A point in the editor's own coordinates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DocumentPoint {
    pub x: i32,
    pub y: i32,
}

pub trait TextInsertionHost: EditorCommandHost {
    /// The shared guard that blocks editing in some editor states.
    fn editing_blocked(&mut self) -> bool;

    /// Creates the temporary text object.
    fn create_text_object(&mut self) -> ObjectHandle;

    /// Runs the text object's own entry and validation step.
    fn enter_text(&mut self, object: ObjectHandle) -> bool;

    fn destroy_object(&mut self, object: ObjectHandle);

    /// Pushes the undo record that describes adding this object.
    fn record_undo_step(&mut self, object: ObjectHandle);

    fn add_object_to_document(&mut self, object: ObjectHandle);

    /// Writes `SelectPart(...)` script lines for the objects already present.
    fn record_selection_script(&mut self);

    /// The insertion point the editor last placed the caret at.
    fn insertion_point(&mut self) -> DocumentPoint;

    fn place_object(&mut self, object: ObjectHandle, at: DocumentPoint);

    /// Makes this object the only selected one.
    fn select_only(&mut self, object: ObjectHandle);

    fn draw_object(&mut self, object: ObjectHandle);

    /// Refreshes the editor around the point the object landed on.
    fn refresh_after_insert(&mut self, at: DocumentPoint);
}

/// Implements Ghidra function `FUN_01c6d750` at `0x01C6D750`.
///
/// Handles `TopToolBar.EditorTools.ToolText.OnClick` and the Insert menu's
/// "&Text" entry.
///
/// The text tool is the one tool that asks for its content up front: the object
/// is built and its entry step runs before anything reaches the document, so
/// cancelling the text entry leaves the schematic untouched. That rejection
/// path destroys the temporary object and falls back to the editing tool rather
/// than leaving the text tool armed with nothing to place.
///
/// Accepted text is added under one undo record, placed at the current
/// insertion point, made the only selection, and drawn — then the text tool is
/// pressed so the next click starts another one.
pub fn insert_text_object(host: &mut impl TextInsertionHost) -> Option<ObjectHandle> {
    if host.editing_blocked() {
        return None;
    }

    let object = host.create_text_object();
    if !host.enter_text(object) {
        host.destroy_object(object);
        cancel_active_command(host);
        return None;
    }

    host.record_undo_step(object);
    host.add_object_to_document(object);
    host.record_selection_script();

    let at = host.insertion_point();
    host.place_object(object, at);
    host.select_only(object);
    host.draw_object(object);
    host.refresh_after_insert(at);
    host.press_tool_button(EditorTool::Text);
    Some(object)
}

/// The command classes a canvas click latches, in the recovered test order.
///
/// Both are tested against the one command in the slot, so at most one can
/// match; the recovered handler still re-reads the slot between the two tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClickLatchingCommand {
    /// The command class at `PTR_FUN_013611B8`. The recovered symbols do not
    /// name it. Its armed flag sits at `+0x29` and its latch at `+0x2A`.
    Unidentified,
    /// The wire command class at `PTR_FUN_013606D0` — the one
    /// [`activate_command_tool`] installs for [`EditorTool::Wire`]. Its armed
    /// flag sits at `+0x1A` and its latch at `+0x1B`.
    Wire,
}

impl ClickLatchingCommand {
    /// The order the recovered handler tests the two classes in.
    pub const TEST_ORDER: [Self; 2] = [Self::Unidentified, Self::Wire];
}

pub trait CanvasClickHost {
    /// Makes the schematic canvas the form's active control.
    fn focus_canvas(&mut self);

    /// Reports whether the command in the slot is of this class and is armed.
    fn command_is_armed(&mut self, command: ClickLatchingCommand) -> bool;

    /// Latches the click on the command of this class.
    fn latch_click(&mut self, command: ClickLatchingCommand);
}

/// Implements Ghidra function `FUN_01c6d5f0` at `0x01C6D5F0`.
///
/// Handles `EditorPanel.SchEditBox.OnClick`.
///
/// Clicking the canvas always takes the keyboard focus, which is what makes the
/// editor's shortcuts work after the user has been in the component list.
///
/// Beyond that the click only latches a flag on the running command, and only
/// on a command that already armed itself — the click never arms one. A command
/// that is not one of the two latching classes sees nothing at all.
pub fn canvas_clicked(host: &mut impl CanvasClickHost) {
    host.focus_canvas();

    for command in ClickLatchingCommand::TEST_ORDER {
        if host.command_is_armed(command) {
            host.latch_click(command);
        }
    }
}

pub trait CanvasDoubleClickHost {
    /// Hides and refreshes the overlay control at `+0x2510`.
    fn hide_overlay(&mut self);

    /// Reports whether a document view with a drawing surface is open.
    fn view_ready(&mut self) -> bool;

    /// The cursor position in the canvas's own client coordinates.
    fn cursor_position(&mut self) -> DocumentPoint;

    /// Asks the running command whether the default double-click may proceed.
    ///
    /// `None` means no command is installed, which lets it proceed.
    fn command_allows_double_click(&mut self, at: DocumentPoint) -> Option<bool>;

    /// Reports whether an analysis or modal state is in progress.
    fn editor_busy(&mut self) -> bool;

    /// Converts a client point to the document's own coordinates.
    fn to_document_point(&mut self, at: DocumentPoint) -> DocumentPoint;

    fn object_at(&mut self, at: DocumentPoint) -> Option<ObjectHandle>;

    /// Reports whether this object may be opened in the current editor mode.
    fn object_is_editable(&mut self, object: ObjectHandle) -> bool;

    fn object_kind(&mut self, object: ObjectHandle) -> u8;

    /// Reports whether the object carries its own double-click handler.
    fn object_has_nested_handler(&mut self, object: ObjectHandle) -> bool;

    /// Runs the object's own double-click handler, reporting whether it
    /// consumed the click.
    fn nested_double_click(&mut self, object: ObjectHandle, at: DocumentPoint) -> bool;

    /// Reports whether selection changes are being written to the script log.
    fn recording_selection(&mut self) -> bool;

    /// Writes `SelectPart(...)` lines for the objects other than the anchor.
    ///
    /// The recovered call passes the double-clicked object, but the callee
    /// ignores that argument and skips the view's own anchor field instead.
    fn record_selection_script_before_edit(&mut self);

    /// Makes this object the only selected one.
    fn select_only(&mut self, object: ObjectHandle);

    /// Opens the property editor for the current selection.
    fn edit_object_properties(&mut self);

    /// Writes `SelectPart(...)` lines for every object.
    fn record_selection_script_after_edit(&mut self);
}

/// Implements Ghidra function `FUN_01c6d980` at `0x01C6D980`.
///
/// Handles `EditorPanel.SchEditBox.OnDblClick`.
///
/// Double-clicking an object opens its properties, but only after three other
/// claimants have declined it: a running command may swallow the double-click
/// so that placing a wire is not interrupted, a busy editor ignores it
/// entirely, and an object that carries a nested handler — a macro opening its
/// own contents, say — gets first refusal.
///
/// Only when all of them pass does the object become the selection and its
/// property editor open. The selection is written to the script log on both
/// sides of the dialog, so a recorded session replays the same selection the
/// user saw.
///
/// Returns whether the property editor was opened.
pub fn canvas_double_clicked(host: &mut impl CanvasDoubleClickHost) -> bool {
    host.hide_overlay();

    if !host.view_ready() {
        return false;
    }

    let at = host.cursor_position();
    if host.command_allows_double_click(at) == Some(false) {
        return false;
    }

    if host.editor_busy() {
        return false;
    }

    let document_point = host.to_document_point(at);
    let Some(object) = host.object_at(document_point) else {
        return false;
    };
    if !host.object_is_editable(object) {
        return false;
    }

    if host.object_kind(object) == NESTED_OBJECT_KIND
        && host.object_has_nested_handler(object)
        && host.nested_double_click(object, document_point)
    {
        return false;
    }

    if host.recording_selection() {
        host.record_selection_script_before_edit();
        host.select_only(object);
    }

    host.edit_object_properties();

    if host.recording_selection() {
        host.record_selection_script_after_edit();
    }

    true
}

/// Implements Ghidra function `FUN_01c773a0` at `0x01C773A0`.
///
/// Handles `MainMenu.Insert.mnComponent.OnClick` and
/// `SchPopup.pmLastComponent.OnClick` ("Last &Component").
///
/// Both entries are direct tail calls into the tool button's handler, and
/// neither looks at its sender, so menu, popup and tool button behave
/// identically.
pub fn menu_insert_last_component(host: &mut impl ToolActivationHost) -> bool {
    activate_last_component_tool(host)
}

/// Implements Ghidra function `FUN_01c773b0` at `0x01C773B0`.
///
/// Handles `MainMenu.Insert.mnWire.OnClick` and `SchPopup.pmWire.OnClick`
/// ("&Wire").
///
/// A direct tail call into the wire tool button's handler.
pub fn menu_insert_wire(host: &mut impl ToolActivationHost) -> bool {
    activate_command_tool(EditorTool::Wire, host)
}

/// Implements Ghidra function `FUN_01c772e0` at `0x01C772E0`.
///
/// Handles `MainMenu.Edit.mnHideReconnect.OnClick` ("&Hide/Reconnect").
///
/// A direct tail call into the hide/reconnect tool button's handler. The click
/// only arms the mode; the following canvas interaction decides which object is
/// hidden or reconnected.
pub fn menu_hide_reconnect(host: &mut impl ToolActivationHost) -> bool {
    activate_command_tool(EditorTool::HideReconnect, host)
}

/// Implements Ghidra function `FUN_01c77460` at `0x01C77460`.
///
/// Handles `MainMenu.Insert.mnText.OnClick` ("&Text").
///
/// A direct tail call into the text tool button's handler, so the menu entry
/// also asks for the text before anything reaches the schematic.
pub fn menu_insert_text(host: &mut impl TextInsertionHost) -> Option<ObjectHandle> {
    insert_text_object(host)
}

/// Implements Ghidra function `FUN_01c773c0` at `0x01C773C0`.
///
/// Handles `MainMenu.Insert.mnInput.OnClick` ("&Input").
///
/// Arms the input-placement command.
///
/// This is the one armed tool with no button of its own on the tool bar, so
/// nothing in the tool bar shows that it is armed — the editing tool stays
/// pressed from whatever came before.
///
/// A blocked editor or a running script makes the click a no-op.
pub fn arm_input_command(host: &mut impl InputCommandHost) -> bool {
    if host.editing_blocked() || host.scripting_active() {
        return false;
    }
    let command = host.construct_input_command();
    install_command(Some(command), host);
    true
}

pub trait InputCommandHost: EditorCommandHost {
    /// The shared guard that blocks editing in some editor states.
    fn editing_blocked(&mut self) -> bool;

    /// Reports whether the application is running a script.
    fn scripting_active(&mut self) -> bool;

    /// Constructs the input-placement command of class `PTR_FUN_01361730`.
    fn construct_input_command(&mut self) -> CommandHandle;
}

/// An opaque handle to a recovered undo record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EditUndoRecord(pub u64);

/// The transforms the editor applies to the whole selection at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionTransform {
    /// Rotate clockwise, reached from `ToolRRight` and the numeric-pad `+`.
    RotateRight,
    /// Rotate counter-clockwise, reached from `ToolRLeft` and the numeric-pad
    /// `-`.
    RotateLeft,
    /// Mirror along the Y axis, reached from `ToolMirror` and the numeric-pad
    /// `*`.
    Mirror,
}

pub trait SelectionTransformHost {
    /// The shared guard that blocks editing in some editor states.
    fn editing_blocked(&mut self) -> bool;

    /// Reports whether the application is running a script.
    fn scripting_active(&mut self) -> bool;

    /// Reports whether the view has suspended its own change bookkeeping.
    ///
    /// The recovered flag lives at `+0xD1` on the view and reads as `false`
    /// when there is no view at all.
    fn bookkeeping_suspended(&mut self) -> bool;

    /// Opens an undo record named after this transform.
    fn begin_undo_record(&mut self, transform: SelectionTransform) -> Option<EditUndoRecord>;

    /// Applies the transform to every selected object.
    fn apply_transform(&mut self, transform: SelectionTransform);

    /// Reports whether any object actually changed.
    fn any_object_changed(&mut self) -> bool;

    /// Rolls the undo record back, leaving the history untouched.
    fn discard_undo_record(&mut self, record: EditUndoRecord);

    /// Commits the undo record so the step can be undone.
    fn commit_undo_record(&mut self, record: EditUndoRecord);

    /// Marks the document changed and refreshes it.
    fn mark_document_changed(&mut self);
}

/// Implements Ghidra functions `FUN_01c6d2f0` at `0x01C6D2F0`, `FUN_01c6d1a0`
/// at `0x01C6D1A0`, and `FUN_01c6d440` at `0x01C6D440`.
///
/// Rotates or mirrors the whole selection as one undo step.
///
/// All three transforms have the same shape and differ only in the operation
/// and the name the undo record carries, so they share one flow here. Each is
/// reached from a tool-bar button and from its numeric-pad key.
///
/// A selection where nothing could be transformed throws the undo record away
/// rather than leaving an empty step in the history. The document is marked
/// changed only when the view is doing its own bookkeeping — which is what
/// keeps a scripted rotation from marking the circuit dirty a second time.
///
/// Returns whether the transform ran, which is also what the recovered handler
/// writes into the message result.
pub fn transform_selection(
    transform: SelectionTransform,
    host: &mut impl SelectionTransformHost,
) -> bool {
    if host.editing_blocked() {
        return false;
    }
    if host.scripting_active() && !host.bookkeeping_suspended() {
        return false;
    }

    let record = host.begin_undo_record(transform);
    host.apply_transform(transform);

    if host.any_object_changed() {
        if !host.scripting_active() && !host.bookkeeping_suspended() {
            host.mark_document_changed();
        }
        if let Some(record) = record {
            host.commit_undo_record(record);
        }
    } else if let Some(record) = record {
        host.discard_undo_record(record);
    }

    true
}

#[cfg(test)]
mod schematic_editor_interaction_tests;

pub trait BusToolHost: ToolActivationHost {
    /// Constructs the bus variant of the wire command.
    ///
    /// The recovered build reaches the same wire class with a different
    /// constructor argument, which is what makes a bus a wire that carries
    /// several signals.
    fn construct_bus_command(&mut self) -> CommandHandle;
}

/// Implements Ghidra function `FUN_01c92b00` at `0x01C92B00`.
///
/// Handles `MainMenu.Insert.mnBus.OnClick` ("&Bus").
///
/// Arms the bus tool.
///
/// The bus is the wire command built with its other flag, and it presses the
/// *wire* tool button — the tool bar has no bus button, so an armed bus looks
/// exactly like an armed wire.
///
/// A blocked editor or a running script makes the click a no-op.
pub fn arm_bus_tool(host: &mut impl BusToolHost) -> bool {
    if host.editing_blocked() || host.scripting_active() {
        return false;
    }

    let command = host.construct_bus_command();
    install_command(Some(command), host);
    host.press_tool_button(EditorTool::Wire);
    true
}

pub trait OutputCommandHost: EditorCommandHost {
    /// The shared guard that blocks editing in some editor states.
    fn editing_blocked(&mut self) -> bool;

    /// Reports whether the application is running a script.
    fn scripting_active(&mut self) -> bool;

    /// Constructs the output-placement command.
    ///
    /// Returns `None` when the command built itself into an unusable state —
    /// the recovered check is a negative index on the new object.
    fn construct_output_command(&mut self) -> Option<CommandHandle>;
}

/// Implements Ghidra function `FUN_01c77410` at `0x01C77410`.
///
/// Handles `MainMenu.Insert.mnOutput.OnClick` ("&Output").
///
/// Arms the output-placement command, unless the command cannot be used.
///
/// This is the only tool that inspects what it just built: a command that comes
/// back with a negative index is dropped on the floor rather than installed, so
/// choosing Output on a circuit with nothing to attach to leaves the editor
/// exactly as it was.
///
/// Note that the rejected command is not destroyed either — the recovered
/// handler simply stops, which leaks it. That is preserved here as a `None`
/// that installs nothing.
pub fn arm_output_command(host: &mut impl OutputCommandHost) -> bool {
    if host.editing_blocked() || host.scripting_active() {
        return false;
    }

    let Some(command) = host.construct_output_command() else {
        return false;
    };

    install_command(Some(command), host);
    true
}

/// The drawing shapes the Insert menu arms a placement tool for.
///
/// The recovered handler matches the clicked entry against eight fields and
/// reaches four command classes between them, so the shapes group as the
/// classes group rather than as the menu lists them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InsertShape {
    /// `Insert.mnShape.mnLine` ("&Line"): the line class with flag `0`.
    Line,
    /// `Insert.mnShape.mnArrow.mnArrowLinear` ("&Linear"): the same line class
    /// with flag `1` — an arrow is a line that draws a head.
    ArrowLinear,
    /// `Insert.mnShape.mnArrow.mnArrowRoundedCorner` ("&Rounded corner"): the
    /// curved-arrow class with flag `0`.
    ArrowRoundedCorner,
    /// `Insert.mnShape.mnArrow.mnArrowCircular` ("&Circular"): the same curved
    /// class with flag `1`.
    ArrowCircular,
    /// `Insert.mnShape.mnPolygon` ("&Polygon"): its own class, with no flag.
    Polygon,
    /// `Insert.mnShape.mnRectangle` ("&Rectangle"): the closed-shape class with
    /// code `0`.
    Rectangle,
    /// `Insert.mnShape.mnEllipse` ("&Ellipse"): the same class with code `1`.
    Ellipse,
    /// `Insert.mnShape.mnArc` ("&Arc"): the same class with code `2`.
    Arc,
}

pub trait ShapeToolHost: EditorCommandHost {
    /// The shared guard that blocks editing in some editor states.
    fn editing_blocked(&mut self) -> bool;

    /// Reports whether the application is running a script.
    fn scripting_active(&mut self) -> bool;

    /// Reports whether the clicked control is a menu entry at all.
    ///
    /// The recovered handler tests its `Sender` before comparing it against the
    /// eight fields, so anything else reaching this handler is ignored.
    fn sender_is_menu_entry(&mut self) -> bool;

    /// Constructs the placement command for one shape.
    fn construct_shape_command(&mut self, shape: InsertShape) -> CommandHandle;
}

/// Implements Ghidra function `FUN_01c97500` at `0x01C97500`.
///
/// Handles the eight `MainMenu.Insert.mnShape` entries.
///
/// Arms the placement tool for one drawing shape.
///
/// All eight press the *wire* tool button afterwards — the tool bar has no
/// shape buttons, so an armed shape looks exactly like an armed wire, the same
/// way the bus does.
///
/// The button is pressed even when the clicked entry matched none of the eight
/// fields, so a shape entry the handler does not recognize still moves the tool
/// bar without arming anything.
///
/// A blocked editor or a running script makes the click a no-op.
///
/// Returns whether a command was armed.
pub fn arm_shape_tool(shape: Option<InsertShape>, host: &mut impl ShapeToolHost) -> bool {
    if host.editing_blocked() || host.scripting_active() || !host.sender_is_menu_entry() {
        return false;
    }

    let armed = shape.is_some_and(|shape| {
        let command = host.construct_shape_command(shape);
        install_command(Some(command), host);
        true
    });

    host.press_tool_button(EditorTool::Wire);
    armed
}
