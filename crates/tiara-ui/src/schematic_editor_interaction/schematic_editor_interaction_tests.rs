use super::*;

mod tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum CommandStep {
        Destroy,
        Store(Option<CommandHandle>),
        Press(EditorTool),
        InsertLastComponent,
        Construct(EditorTool),
    }

    #[derive(Debug, Default)]
    struct CommandHost {
        active: Option<CommandHandle>,
        blocked: bool,
        scripting: bool,
        next_command: u64,
        steps: Vec<CommandStep>,
    }

    impl EditorCommandHost for CommandHost {
        fn has_active_command(&mut self) -> bool {
            self.active.is_some()
        }

        fn destroy_active_command(&mut self) {
            self.active = None;
            self.steps.push(CommandStep::Destroy);
        }

        fn store_active_command(&mut self, command: Option<CommandHandle>) {
            self.active = command;
            self.steps.push(CommandStep::Store(command));
        }

        fn press_tool_button(&mut self, tool: EditorTool) {
            self.steps.push(CommandStep::Press(tool));
        }
    }

    impl ToolActivationHost for CommandHost {
        fn editing_blocked(&mut self) -> bool {
            self.blocked
        }

        fn scripting_active(&mut self) -> bool {
            self.scripting
        }

        fn insert_last_component(&mut self) {
            self.steps.push(CommandStep::InsertLastComponent);
        }

        fn construct_command(&mut self, tool: EditorTool) -> CommandHandle {
            self.steps.push(CommandStep::Construct(tool));
            self.next_command += 1;
            CommandHandle(self.next_command)
        }
    }

    #[test]
    fn cancelling_returns_to_the_editing_tool_with_or_without_a_command() {
        let mut running = CommandHost {
            active: Some(CommandHandle(7)),
            ..CommandHost::default()
        };
        cancel_active_command(&mut running);
        assert_eq!(
            running.steps,
            [CommandStep::Destroy, CommandStep::Press(EditorTool::Edit)]
        );

        let mut idle = CommandHost::default();
        cancel_active_command(&mut idle);
        assert_eq!(idle.steps, [CommandStep::Press(EditorTool::Edit)]);
    }

    #[test]
    fn the_editing_tool_button_is_the_shared_cancel() {
        let mut host = CommandHost {
            active: Some(CommandHandle(3)),
            ..CommandHost::default()
        };

        activate_editing_tool(&mut host);

        assert_eq!(
            host.steps,
            [CommandStep::Destroy, CommandStep::Press(EditorTool::Edit)]
        );
        assert!(host.active.is_none());
    }

    #[test]
    fn a_replacement_command_cancels_the_running_one_first() {
        let mut host = CommandHost {
            active: Some(CommandHandle(1)),
            ..CommandHost::default()
        };

        install_command(Some(CommandHandle(2)), &mut host);

        assert_eq!(
            host.steps,
            [
                CommandStep::Destroy,
                CommandStep::Press(EditorTool::Edit),
                CommandStep::Store(Some(CommandHandle(2))),
            ]
        );
    }

    #[test]
    fn clearing_the_slot_overwrites_the_running_command_without_destroying_it() {
        // Pins the recovered guard: it requires a non-empty replacement, so an
        // empty one leaks whatever was running.
        let mut host = CommandHost {
            active: Some(CommandHandle(1)),
            ..CommandHost::default()
        };

        install_command(None, &mut host);

        assert_eq!(host.steps, [CommandStep::Store(None)]);
    }

    #[test]
    fn the_last_component_tool_inserts_immediately_and_installs_no_command() {
        let mut host = CommandHost::default();

        assert!(activate_last_component_tool(&mut host));

        assert_eq!(
            host.steps,
            [
                CommandStep::InsertLastComponent,
                CommandStep::Press(EditorTool::LastComponent),
            ]
        );
        assert!(host.active.is_none());
    }

    #[test]
    fn the_command_tools_construct_install_and_press_their_own_button() {
        for tool in [EditorTool::Wire, EditorTool::HideReconnect] {
            let mut host = CommandHost::default();

            assert!(activate_command_tool(tool, &mut host));

            assert_eq!(
                host.steps,
                [
                    CommandStep::Construct(tool),
                    CommandStep::Store(Some(CommandHandle(1))),
                    CommandStep::Press(tool),
                ]
            );
        }
    }

    #[test]
    fn arming_a_tool_over_a_running_one_passes_through_the_editing_tool() {
        let mut host = CommandHost {
            active: Some(CommandHandle(9)),
            ..CommandHost::default()
        };

        assert!(activate_command_tool(EditorTool::Wire, &mut host));

        assert_eq!(
            host.steps,
            [
                CommandStep::Construct(EditorTool::Wire),
                CommandStep::Destroy,
                CommandStep::Press(EditorTool::Edit),
                CommandStep::Store(Some(CommandHandle(1))),
                CommandStep::Press(EditorTool::Wire),
            ]
        );
    }

    #[test]
    fn a_blocked_editor_or_a_running_script_leaves_every_tool_alone() {
        for blocked in [true, false] {
            let mut host = CommandHost {
                blocked,
                scripting: !blocked,
                ..CommandHost::default()
            };

            assert!(!activate_last_component_tool(&mut host));
            assert!(!activate_command_tool(EditorTool::Wire, &mut host));
            assert!(!activate_command_tool(EditorTool::HideReconnect, &mut host));
            assert!(host.steps.is_empty());
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum TextStep {
        Create,
        Enter,
        Destroy,
        Cancel,
        Undo,
        Add,
        Script,
        Place(DocumentPoint),
        SelectOnly,
        Draw,
        Refresh(DocumentPoint),
        Press(EditorTool),
    }

    #[derive(Debug, Default)]
    struct TextHost {
        blocked: bool,
        accept: bool,
        steps: Vec<TextStep>,
    }

    impl EditorCommandHost for TextHost {
        fn has_active_command(&mut self) -> bool {
            false
        }

        fn destroy_active_command(&mut self) {
            self.steps.push(TextStep::Cancel);
        }

        fn store_active_command(&mut self, _command: Option<CommandHandle>) {
            unreachable!("the text tool never installs a command");
        }

        fn press_tool_button(&mut self, tool: EditorTool) {
            self.steps.push(TextStep::Press(tool));
        }
    }

    impl TextInsertionHost for TextHost {
        fn editing_blocked(&mut self) -> bool {
            self.blocked
        }

        fn create_text_object(&mut self) -> ObjectHandle {
            self.steps.push(TextStep::Create);
            ObjectHandle(42)
        }

        fn enter_text(&mut self, _object: ObjectHandle) -> bool {
            self.steps.push(TextStep::Enter);
            self.accept
        }

        fn destroy_object(&mut self, _object: ObjectHandle) {
            self.steps.push(TextStep::Destroy);
        }

        fn record_undo_step(&mut self, _object: ObjectHandle) {
            self.steps.push(TextStep::Undo);
        }

        fn add_object_to_document(&mut self, _object: ObjectHandle) {
            self.steps.push(TextStep::Add);
        }

        fn record_selection_script(&mut self) {
            self.steps.push(TextStep::Script);
        }

        fn insertion_point(&mut self) -> DocumentPoint {
            DocumentPoint { x: 120, y: 240 }
        }

        fn place_object(&mut self, _object: ObjectHandle, at: DocumentPoint) {
            self.steps.push(TextStep::Place(at));
        }

        fn select_only(&mut self, _object: ObjectHandle) {
            self.steps.push(TextStep::SelectOnly);
        }

        fn draw_object(&mut self, _object: ObjectHandle) {
            self.steps.push(TextStep::Draw);
        }

        fn refresh_after_insert(&mut self, at: DocumentPoint) {
            self.steps.push(TextStep::Refresh(at));
        }
    }

    #[test]
    fn accepted_text_is_placed_selected_and_leaves_the_text_tool_armed() {
        let mut host = TextHost {
            accept: true,
            ..TextHost::default()
        };

        assert_eq!(insert_text_object(&mut host), Some(ObjectHandle(42)));

        let at = DocumentPoint { x: 120, y: 240 };
        assert_eq!(
            host.steps,
            [
                TextStep::Create,
                TextStep::Enter,
                TextStep::Undo,
                TextStep::Add,
                TextStep::Script,
                TextStep::Place(at),
                TextStep::SelectOnly,
                TextStep::Draw,
                TextStep::Refresh(at),
                TextStep::Press(EditorTool::Text),
            ]
        );
    }

    #[test]
    fn rejected_text_is_destroyed_and_drops_back_to_the_editing_tool() {
        let mut host = TextHost::default();

        assert_eq!(insert_text_object(&mut host), None);

        assert_eq!(
            host.steps,
            [
                TextStep::Create,
                TextStep::Enter,
                TextStep::Destroy,
                TextStep::Press(EditorTool::Edit),
            ]
        );
    }

    #[test]
    fn a_blocked_editor_never_builds_the_text_object() {
        let mut host = TextHost {
            blocked: true,
            accept: true,
            ..TextHost::default()
        };

        assert_eq!(insert_text_object(&mut host), None);
        assert!(host.steps.is_empty());
    }

    #[derive(Debug, Default)]
    struct ClickHost {
        armed: Vec<ClickLatchingCommand>,
        focused: usize,
        latched: Vec<ClickLatchingCommand>,
    }

    impl CanvasClickHost for ClickHost {
        fn focus_canvas(&mut self) {
            self.focused += 1;
        }

        fn command_is_armed(&mut self, command: ClickLatchingCommand) -> bool {
            self.armed.contains(&command)
        }

        fn latch_click(&mut self, command: ClickLatchingCommand) {
            self.latched.push(command);
        }
    }

    #[test]
    fn a_canvas_click_focuses_the_canvas_even_with_no_command_running() {
        let mut host = ClickHost::default();

        canvas_clicked(&mut host);

        assert_eq!(host.focused, 1);
        assert!(host.latched.is_empty());
    }

    #[test]
    fn a_canvas_click_latches_only_an_already_armed_command() {
        let mut host = ClickHost {
            armed: vec![ClickLatchingCommand::Wire],
            ..ClickHost::default()
        };

        canvas_clicked(&mut host);

        assert_eq!(host.latched, [ClickLatchingCommand::Wire]);
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Claimant {
        Command,
        Busy,
        Nested,
        None,
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum DoubleClickStep {
        Overlay,
        ScriptBefore,
        SelectOnly,
        Edit,
        ScriptAfter,
    }

    #[derive(Debug)]
    struct DoubleClickHost {
        claimant: Claimant,
        has_command: bool,
        recording: bool,
        object: Option<ObjectHandle>,
        steps: Vec<DoubleClickStep>,
    }

    impl Default for DoubleClickHost {
        fn default() -> Self {
            Self {
                claimant: Claimant::None,
                has_command: false,
                recording: false,
                object: Some(ObjectHandle(5)),
                steps: Vec::new(),
            }
        }
    }

    impl CanvasDoubleClickHost for DoubleClickHost {
        fn hide_overlay(&mut self) {
            self.steps.push(DoubleClickStep::Overlay);
        }

        fn view_ready(&mut self) -> bool {
            true
        }

        fn cursor_position(&mut self) -> DocumentPoint {
            DocumentPoint { x: 40, y: 80 }
        }

        fn command_allows_double_click(&mut self, _at: DocumentPoint) -> Option<bool> {
            if self.has_command || self.claimant == Claimant::Command {
                Some(self.claimant != Claimant::Command)
            } else {
                None
            }
        }

        fn editor_busy(&mut self) -> bool {
            self.claimant == Claimant::Busy
        }

        fn to_document_point(&mut self, at: DocumentPoint) -> DocumentPoint {
            DocumentPoint {
                x: at.x / 2,
                y: at.y / 2,
            }
        }

        fn object_at(&mut self, _at: DocumentPoint) -> Option<ObjectHandle> {
            self.object
        }

        fn object_is_editable(&mut self, _object: ObjectHandle) -> bool {
            true
        }

        fn object_kind(&mut self, _object: ObjectHandle) -> u8 {
            NESTED_OBJECT_KIND
        }

        fn object_has_nested_handler(&mut self, _object: ObjectHandle) -> bool {
            true
        }

        fn nested_double_click(&mut self, _object: ObjectHandle, _at: DocumentPoint) -> bool {
            self.claimant == Claimant::Nested
        }

        fn recording_selection(&mut self) -> bool {
            self.recording
        }

        fn record_selection_script_before_edit(&mut self) {
            self.steps.push(DoubleClickStep::ScriptBefore);
        }

        fn select_only(&mut self, _object: ObjectHandle) {
            self.steps.push(DoubleClickStep::SelectOnly);
        }

        fn edit_object_properties(&mut self) {
            self.steps.push(DoubleClickStep::Edit);
        }

        fn record_selection_script_after_edit(&mut self) {
            self.steps.push(DoubleClickStep::ScriptAfter);
        }
    }

    #[test]
    fn a_double_click_with_nothing_in_the_way_opens_the_property_editor() {
        let mut host = DoubleClickHost::default();

        assert!(canvas_double_clicked(&mut host));

        assert_eq!(
            host.steps,
            [DoubleClickStep::Overlay, DoubleClickStep::Edit]
        );
    }

    #[test]
    fn a_running_command_that_permits_the_double_click_does_not_block_it() {
        let mut host = DoubleClickHost {
            has_command: true,
            ..DoubleClickHost::default()
        };

        assert!(canvas_double_clicked(&mut host));
    }

    #[test]
    fn each_claimant_in_turn_swallows_the_double_click() {
        for claimant in [Claimant::Command, Claimant::Busy, Claimant::Nested] {
            let mut host = DoubleClickHost {
                claimant,
                ..DoubleClickHost::default()
            };

            assert!(!canvas_double_clicked(&mut host));
            assert_eq!(host.steps, [DoubleClickStep::Overlay]);
        }
    }

    #[test]
    fn empty_canvas_hides_the_overlay_and_stops() {
        let mut host = DoubleClickHost {
            object: None,
            ..DoubleClickHost::default()
        };

        assert!(!canvas_double_clicked(&mut host));
        assert_eq!(host.steps, [DoubleClickStep::Overlay]);
    }

    #[test]
    fn a_recorded_session_logs_the_selection_on_both_sides_of_the_dialog() {
        let mut host = DoubleClickHost {
            recording: true,
            ..DoubleClickHost::default()
        };

        assert!(canvas_double_clicked(&mut host));

        assert_eq!(
            host.steps,
            [
                DoubleClickStep::Overlay,
                DoubleClickStep::ScriptBefore,
                DoubleClickStep::SelectOnly,
                DoubleClickStep::Edit,
                DoubleClickStep::ScriptAfter,
            ]
        );
    }
}

mod menu_and_transform_tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Step {
        Destroy,
        Store(Option<CommandHandle>),
        Press(EditorTool),
        InsertLastComponent,
        Construct(EditorTool),
        ConstructInput,
        CreateText,
        AddText,
    }

    #[derive(Debug, Default)]
    struct MenuHost {
        active: Option<CommandHandle>,
        blocked: bool,
        scripting: bool,
        steps: Vec<Step>,
    }

    impl EditorCommandHost for MenuHost {
        fn has_active_command(&mut self) -> bool {
            self.active.is_some()
        }

        fn destroy_active_command(&mut self) {
            self.active = None;
            self.steps.push(Step::Destroy);
        }

        fn store_active_command(&mut self, command: Option<CommandHandle>) {
            self.active = command;
            self.steps.push(Step::Store(command));
        }

        fn press_tool_button(&mut self, tool: EditorTool) {
            self.steps.push(Step::Press(tool));
        }
    }

    impl ToolActivationHost for MenuHost {
        fn editing_blocked(&mut self) -> bool {
            self.blocked
        }

        fn scripting_active(&mut self) -> bool {
            self.scripting
        }

        fn insert_last_component(&mut self) {
            self.steps.push(Step::InsertLastComponent);
        }

        fn construct_command(&mut self, tool: EditorTool) -> CommandHandle {
            self.steps.push(Step::Construct(tool));
            CommandHandle(1)
        }
    }

    impl InputCommandHost for MenuHost {
        fn editing_blocked(&mut self) -> bool {
            self.blocked
        }

        fn scripting_active(&mut self) -> bool {
            self.scripting
        }

        fn construct_input_command(&mut self) -> CommandHandle {
            self.steps.push(Step::ConstructInput);
            CommandHandle(2)
        }
    }

    impl TextInsertionHost for MenuHost {
        fn editing_blocked(&mut self) -> bool {
            self.blocked
        }

        fn create_text_object(&mut self) -> ObjectHandle {
            self.steps.push(Step::CreateText);
            ObjectHandle(8)
        }

        fn enter_text(&mut self, _object: ObjectHandle) -> bool {
            true
        }

        fn destroy_object(&mut self, _object: ObjectHandle) {}

        fn record_undo_step(&mut self, _object: ObjectHandle) {}

        fn add_object_to_document(&mut self, _object: ObjectHandle) {
            self.steps.push(Step::AddText);
        }

        fn record_selection_script(&mut self) {}

        fn insertion_point(&mut self) -> DocumentPoint {
            DocumentPoint { x: 0, y: 0 }
        }

        fn place_object(&mut self, _object: ObjectHandle, _at: DocumentPoint) {}

        fn select_only(&mut self, _object: ObjectHandle) {}

        fn draw_object(&mut self, _object: ObjectHandle) {}

        fn refresh_after_insert(&mut self, _at: DocumentPoint) {}
    }

    #[test]
    fn the_menu_entries_reach_the_same_tools_as_the_buttons() {
        let mut host = MenuHost::default();
        assert!(menu_insert_last_component(&mut host));
        assert_eq!(
            host.steps,
            [
                Step::InsertLastComponent,
                Step::Press(EditorTool::LastComponent)
            ]
        );

        let mut host = MenuHost::default();
        assert!(menu_insert_wire(&mut host));
        assert_eq!(
            host.steps,
            [
                Step::Construct(EditorTool::Wire),
                Step::Store(Some(CommandHandle(1))),
                Step::Press(EditorTool::Wire),
            ]
        );

        let mut host = MenuHost::default();
        assert!(menu_hide_reconnect(&mut host));
        assert_eq!(
            host.steps,
            [
                Step::Construct(EditorTool::HideReconnect),
                Step::Store(Some(CommandHandle(1))),
                Step::Press(EditorTool::HideReconnect),
            ]
        );

        let mut host = MenuHost::default();
        assert_eq!(menu_insert_text(&mut host), Some(ObjectHandle(8)));
        assert_eq!(
            host.steps,
            [
                Step::CreateText,
                Step::AddText,
                Step::Press(EditorTool::Text)
            ]
        );
    }

    #[test]
    fn the_input_command_arms_without_pressing_any_button() {
        let mut host = MenuHost::default();

        assert!(arm_input_command(&mut host));

        assert_eq!(
            host.steps,
            [Step::ConstructInput, Step::Store(Some(CommandHandle(2)))]
        );
    }

    #[test]
    fn a_blocked_editor_arms_no_input_command() {
        for (blocked, scripting) in [(true, false), (false, true)] {
            let mut host = MenuHost {
                blocked,
                scripting,
                ..MenuHost::default()
            };

            assert!(!arm_input_command(&mut host));
            assert!(host.steps.is_empty());
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum TransformStep {
        Begin(SelectionTransform),
        Apply(SelectionTransform),
        Discard,
        Commit,
        Changed,
    }

    #[derive(Debug, Default)]
    #[allow(clippy::struct_excessive_bools)]
    struct TransformHost {
        blocked: bool,
        scripting: bool,
        suspended: bool,
        changed: bool,
        steps: Vec<TransformStep>,
    }

    impl SelectionTransformHost for TransformHost {
        fn editing_blocked(&mut self) -> bool {
            self.blocked
        }

        fn scripting_active(&mut self) -> bool {
            self.scripting
        }

        fn bookkeeping_suspended(&mut self) -> bool {
            self.suspended
        }

        fn begin_undo_record(&mut self, transform: SelectionTransform) -> Option<EditUndoRecord> {
            self.steps.push(TransformStep::Begin(transform));
            Some(EditUndoRecord(1))
        }

        fn apply_transform(&mut self, transform: SelectionTransform) {
            self.steps.push(TransformStep::Apply(transform));
        }

        fn any_object_changed(&mut self) -> bool {
            self.changed
        }

        fn discard_undo_record(&mut self, _record: EditUndoRecord) {
            self.steps.push(TransformStep::Discard);
        }

        fn commit_undo_record(&mut self, _record: EditUndoRecord) {
            self.steps.push(TransformStep::Commit);
        }

        fn mark_document_changed(&mut self) {
            self.steps.push(TransformStep::Changed);
        }
    }

    #[test]
    fn every_transform_commits_one_undo_step_and_marks_the_document() {
        for transform in [
            SelectionTransform::RotateRight,
            SelectionTransform::RotateLeft,
            SelectionTransform::Mirror,
        ] {
            let mut host = TransformHost {
                changed: true,
                ..TransformHost::default()
            };

            assert!(transform_selection(transform, &mut host));

            assert_eq!(
                host.steps,
                [
                    TransformStep::Begin(transform),
                    TransformStep::Apply(transform),
                    TransformStep::Changed,
                    TransformStep::Commit,
                ]
            );
        }
    }

    #[test]
    fn a_transform_that_changes_nothing_leaves_no_undo_step_behind() {
        let mut host = TransformHost::default();

        assert!(transform_selection(SelectionTransform::Mirror, &mut host));

        assert_eq!(
            host.steps,
            [
                TransformStep::Begin(SelectionTransform::Mirror),
                TransformStep::Apply(SelectionTransform::Mirror),
                TransformStep::Discard,
            ]
        );
    }

    #[test]
    fn a_script_may_transform_only_while_the_view_suspends_its_bookkeeping() {
        let mut refused = TransformHost {
            scripting: true,
            changed: true,
            ..TransformHost::default()
        };
        assert!(!transform_selection(
            SelectionTransform::RotateRight,
            &mut refused
        ));
        assert!(refused.steps.is_empty());

        let mut allowed = TransformHost {
            scripting: true,
            suspended: true,
            changed: true,
            ..TransformHost::default()
        };
        assert!(transform_selection(
            SelectionTransform::RotateRight,
            &mut allowed
        ));
        assert_eq!(
            allowed.steps,
            [
                TransformStep::Begin(SelectionTransform::RotateRight),
                TransformStep::Apply(SelectionTransform::RotateRight),
                TransformStep::Commit,
            ]
        );
    }

    #[test]
    fn a_blocked_editor_transforms_nothing() {
        let mut host = TransformHost {
            blocked: true,
            changed: true,
            ..TransformHost::default()
        };

        assert!(!transform_selection(
            SelectionTransform::RotateLeft,
            &mut host
        ));
        assert!(host.steps.is_empty());
    }
}

mod bus_and_output_tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Step {
        Destroy,
        Store(Option<CommandHandle>),
        Press(EditorTool),
        ConstructBus,
        ConstructOutput,
    }

    #[derive(Debug, Default)]
    struct Host {
        active: Option<CommandHandle>,
        blocked: bool,
        scripting: bool,
        output_ok: bool,
        steps: Vec<Step>,
    }

    impl EditorCommandHost for Host {
        fn has_active_command(&mut self) -> bool {
            self.active.is_some()
        }

        fn destroy_active_command(&mut self) {
            self.active = None;
            self.steps.push(Step::Destroy);
        }

        fn store_active_command(&mut self, command: Option<CommandHandle>) {
            self.active = command;
            self.steps.push(Step::Store(command));
        }

        fn press_tool_button(&mut self, tool: EditorTool) {
            self.steps.push(Step::Press(tool));
        }
    }

    impl ToolActivationHost for Host {
        fn editing_blocked(&mut self) -> bool {
            self.blocked
        }

        fn scripting_active(&mut self) -> bool {
            self.scripting
        }

        fn insert_last_component(&mut self) {
            unreachable!("neither tool inserts the last component");
        }

        fn construct_command(&mut self, _tool: EditorTool) -> CommandHandle {
            unreachable!("both tools use their own constructor");
        }
    }

    impl BusToolHost for Host {
        fn construct_bus_command(&mut self) -> CommandHandle {
            self.steps.push(Step::ConstructBus);
            CommandHandle(5)
        }
    }

    impl OutputCommandHost for Host {
        fn editing_blocked(&mut self) -> bool {
            self.blocked
        }

        fn scripting_active(&mut self) -> bool {
            self.scripting
        }

        fn construct_output_command(&mut self) -> Option<CommandHandle> {
            self.steps.push(Step::ConstructOutput);
            self.output_ok.then_some(CommandHandle(6))
        }
    }

    #[test]
    fn the_bus_tool_presses_the_wire_button() {
        let mut host = Host::default();

        assert!(arm_bus_tool(&mut host));

        assert_eq!(
            host.steps,
            [
                Step::ConstructBus,
                Step::Store(Some(CommandHandle(5))),
                Step::Press(EditorTool::Wire),
            ]
        );
    }

    #[test]
    fn the_output_command_presses_no_button() {
        let mut host = Host {
            output_ok: true,
            ..Host::default()
        };

        assert!(arm_output_command(&mut host));

        assert_eq!(
            host.steps,
            [Step::ConstructOutput, Step::Store(Some(CommandHandle(6)))]
        );
    }

    #[test]
    fn an_unusable_output_command_is_never_installed() {
        let mut host = Host::default();

        assert!(!arm_output_command(&mut host));

        assert_eq!(host.steps, [Step::ConstructOutput]);
        assert!(host.active.is_none());
    }

    #[test]
    fn a_blocked_editor_arms_neither_tool() {
        for (blocked, scripting) in [(true, false), (false, true)] {
            let mut host = Host {
                blocked,
                scripting,
                output_ok: true,
                ..Host::default()
            };

            assert!(!arm_bus_tool(&mut host));
            assert!(!arm_output_command(&mut host));
            assert!(host.steps.is_empty());
        }
    }
}

mod shape_tests {
    use super::*;

    const ALL_SHAPES: [InsertShape; 8] = [
        InsertShape::Line,
        InsertShape::ArrowLinear,
        InsertShape::ArrowRoundedCorner,
        InsertShape::ArrowCircular,
        InsertShape::Polygon,
        InsertShape::Rectangle,
        InsertShape::Ellipse,
        InsertShape::Arc,
    ];

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Step {
        Store(Option<CommandHandle>),
        Press(EditorTool),
        Construct(InsertShape),
    }

    #[derive(Debug, Default)]
    struct Host {
        blocked: bool,
        scripting: bool,
        not_a_menu_entry: bool,
        steps: Vec<Step>,
    }

    impl EditorCommandHost for Host {
        fn has_active_command(&mut self) -> bool {
            false
        }

        fn destroy_active_command(&mut self) {
            unreachable!("the shape tools never cancel first");
        }

        fn store_active_command(&mut self, command: Option<CommandHandle>) {
            self.steps.push(Step::Store(command));
        }

        fn press_tool_button(&mut self, tool: EditorTool) {
            self.steps.push(Step::Press(tool));
        }
    }

    impl ShapeToolHost for Host {
        fn editing_blocked(&mut self) -> bool {
            self.blocked
        }

        fn scripting_active(&mut self) -> bool {
            self.scripting
        }

        fn sender_is_menu_entry(&mut self) -> bool {
            !self.not_a_menu_entry
        }

        fn construct_shape_command(&mut self, shape: InsertShape) -> CommandHandle {
            self.steps.push(Step::Construct(shape));
            CommandHandle(7)
        }
    }

    #[test]
    fn every_shape_arms_its_own_command_and_presses_the_wire_button() {
        for shape in ALL_SHAPES {
            let mut host = Host::default();

            assert!(arm_shape_tool(Some(shape), &mut host));

            assert_eq!(
                host.steps,
                [
                    Step::Construct(shape),
                    Step::Store(Some(CommandHandle(7))),
                    Step::Press(EditorTool::Wire),
                ]
            );
        }
    }

    #[test]
    fn an_unrecognized_entry_still_moves_the_tool_bar() {
        let mut host = Host::default();

        assert!(!arm_shape_tool(None, &mut host));

        assert_eq!(host.steps, [Step::Press(EditorTool::Wire)]);
    }

    #[test]
    fn a_sender_that_is_not_a_menu_entry_is_ignored_entirely() {
        let mut host = Host {
            not_a_menu_entry: true,
            ..Host::default()
        };

        assert!(!arm_shape_tool(Some(InsertShape::Arc), &mut host));
        assert!(host.steps.is_empty());
    }

    #[test]
    fn a_blocked_editor_or_a_running_script_arms_no_shape() {
        for (blocked, scripting) in [(true, false), (false, true)] {
            let mut host = Host {
                blocked,
                scripting,
                ..Host::default()
            };

            assert!(!arm_shape_tool(Some(InsertShape::Line), &mut host));
            assert!(host.steps.is_empty());
        }
    }
}
