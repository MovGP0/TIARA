use super::*;

mod tests {
    use super::*;

    #[test]
    fn the_readout_keeps_the_recovered_spacing() {
        assert_eq!(
            format_position(DocumentPoint { x: 12, y: -34 }),
            " X: 12  Y: -34"
        );
        assert!(POSITION_FORMAT.starts_with(' '));
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Step {
        Pan(i32, i32),
        Track,
        Commands(Option<ObjectHandle>),
        Status(String),
        ClearHint,
        Overlay(ObjectHandle),
        Cursor(u16),
    }

    #[derive(Debug)]
    #[allow(clippy::struct_excessive_bools)]
    struct Host {
        panning: bool,
        view: bool,
        command: bool,
        node: NodeHit,
        scripting: bool,
        node_cursors: bool,
        object: Option<ObjectHandle>,
        object_cursor: u16,
        kind: u8,
        nested: bool,
        nested_cursor: u16,
        followable: bool,
        overlay: bool,
        steps: Vec<Step>,
    }

    impl Default for Host {
        fn default() -> Self {
            Self {
                panning: false,
                view: true,
                command: false,
                node: NodeHit::None,
                scripting: false,
                node_cursors: true,
                object: Some(ObjectHandle(3)),
                object_cursor: 0,
                kind: 1,
                nested: false,
                nested_cursor: 0x30,
                followable: false,
                overlay: false,
                steps: Vec::new(),
            }
        }
    }

    impl PointerHost for Host {
        fn panning(&mut self) -> bool {
            self.panning
        }

        fn pan_to(&mut self, x: i32, y: i32) {
            self.steps.push(Step::Pan(x, y));
        }

        fn view_ready(&mut self) -> bool {
            self.view
        }

        fn track_pointer(&mut self, _buttons: u16, _x: i32, _y: i32) {
            self.steps.push(Step::Track);
        }

        fn to_document_point(&mut self, x: i32, y: i32) -> DocumentPoint {
            DocumentPoint { x: x * 2, y: y * 2 }
        }

        fn insertion_point(&mut self) -> DocumentPoint {
            DocumentPoint { x: 100, y: 200 }
        }

        fn update_object_commands(&mut self, object: Option<ObjectHandle>) {
            self.steps.push(Step::Commands(object));
        }

        fn set_status_position(&mut self, text: &str) {
            self.steps.push(Step::Status(text.to_owned()));
        }

        fn command_running(&mut self) -> bool {
            self.command
        }

        fn node_at(&mut self, _at: DocumentPoint) -> NodeHit {
            self.node
        }

        fn clear_canvas_hint(&mut self) {
            self.steps.push(Step::ClearHint);
        }

        fn scripting_active(&mut self) -> bool {
            self.scripting
        }

        fn node_cursor_enabled(&mut self) -> bool {
            self.node_cursors
        }

        fn object_at(&mut self, _at: DocumentPoint) -> Option<ObjectHandle> {
            self.object
        }

        fn object_cursor(&mut self, _object: ObjectHandle, _at: DocumentPoint) -> u16 {
            self.object_cursor
        }

        fn object_kind(&mut self, _object: ObjectHandle) -> u8 {
            self.kind
        }

        fn object_has_nested_handler(&mut self, _object: ObjectHandle) -> bool {
            self.nested
        }

        fn nested_cursor(&mut self, _object: ObjectHandle, _at: DocumentPoint) -> u16 {
            self.nested_cursor
        }

        fn object_is_followable(&mut self, _object: ObjectHandle) -> bool {
            self.followable
        }

        fn object_shows_value_overlay(&mut self, _object: ObjectHandle) -> bool {
            self.overlay
        }

        fn show_value_overlay(&mut self, object: ObjectHandle) {
            self.steps.push(Step::Overlay(object));
        }

        fn set_cursor(&mut self, cursor: u16) {
            self.steps.push(Step::Cursor(cursor));
        }
    }

    #[test]
    fn a_pan_in_progress_takes_the_whole_event() {
        let mut host = Host {
            panning: true,
            ..Host::default()
        };

        assert_eq!(pointer_moved(LEFT_BUTTON, 40, 80, &mut host), None);

        assert_eq!(host.steps, [Step::Pan(40, 80)]);
    }

    #[test]
    fn an_idle_move_updates_the_readout_and_the_commands() {
        let mut host = Host::default();

        assert_eq!(pointer_moved(0, 5, 7, &mut host), Some(CURSOR_DEFAULT));

        assert_eq!(
            host.steps,
            [
                Step::Track,
                Step::Commands(Some(ObjectHandle(3))),
                Step::Status(" X: 10  Y: 14".to_owned()),
                Step::ClearHint,
                Step::Cursor(CURSOR_DEFAULT),
            ]
        );
    }

    #[test]
    fn a_running_command_keeps_the_cursor_to_itself() {
        let mut host = Host {
            command: true,
            ..Host::default()
        };

        assert_eq!(pointer_moved(0, 5, 7, &mut host), None);

        assert!(
            !host
                .steps
                .iter()
                .any(|step| matches!(step, Step::Cursor(_)))
        );
    }

    #[test]
    fn a_node_under_the_pointer_claims_the_cursor() {
        let mut host = Host {
            node: NodeHit::Node(Some(ObjectHandle(9))),
            ..Host::default()
        };

        assert_eq!(pointer_moved(0, 5, 7, &mut host), Some(CURSOR_NODE));
        assert!(host.steps.contains(&Step::Cursor(CURSOR_NODE)));
    }

    #[test]
    fn node_cursors_can_be_switched_off() {
        for (scripting, enabled) in [(true, true), (false, false)] {
            let mut host = Host {
                node: NodeHit::Node(None),
                scripting,
                node_cursors: enabled,
                ..Host::default()
            };

            assert_eq!(pointer_moved(0, 5, 7, &mut host), Some(CURSOR_DEFAULT));
        }
    }

    #[test]
    fn holding_shift_looks_past_the_node_to_the_object() {
        let mut host = Host {
            node: NodeHit::Node(Some(ObjectHandle(9))),
            followable: true,
            ..Host::default()
        };

        assert_eq!(
            pointer_moved(SHIFT_HELD, 5, 7, &mut host),
            Some(CURSOR_LINK)
        );
    }

    #[test]
    fn an_object_that_asks_for_a_cursor_gets_it() {
        let mut host = Host {
            object_cursor: 0x42,
            followable: true,
            ..Host::default()
        };

        assert_eq!(pointer_moved(0, 5, 7, &mut host), Some(0x42));
    }

    #[test]
    fn a_nested_object_is_asked_before_the_link_cursor() {
        let mut host = Host {
            kind: NESTED_OBJECT_KIND,
            nested: true,
            followable: true,
            ..Host::default()
        };

        assert_eq!(pointer_moved(0, 5, 7, &mut host), Some(0x30));
    }

    #[test]
    fn a_script_skips_the_nested_cursor_and_falls_back() {
        let mut host = Host {
            kind: NESTED_OBJECT_KIND,
            nested: true,
            followable: true,
            scripting: true,
            ..Host::default()
        };

        assert_eq!(pointer_moved(0, 5, 7, &mut host), Some(CURSOR_LINK));
    }

    #[test]
    fn an_object_with_a_value_model_shows_the_overlay() {
        let mut host = Host {
            kind: VALUE_OVERLAY_KIND,
            overlay: true,
            ..Host::default()
        };

        pointer_moved(0, 5, 7, &mut host);

        assert!(host.steps.contains(&Step::Overlay(ObjectHandle(3))));
    }

    #[test]
    fn empty_canvas_leaves_the_default_cursor() {
        let mut host = Host {
            object: None,
            ..Host::default()
        };

        assert_eq!(pointer_moved(0, 5, 7, &mut host), Some(CURSOR_DEFAULT));
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum ReleaseStep {
        EndPan,
        Commit,
        Clear,
    }

    #[derive(Debug)]
    #[allow(clippy::struct_excessive_bools)]
    struct ReleaseHost {
        panning: bool,
        view: bool,
        command: Option<bool>,
        scripting: bool,
        drag: bool,
        steps: Vec<ReleaseStep>,
    }

    impl Default for ReleaseHost {
        fn default() -> Self {
            Self {
                panning: false,
                view: true,
                command: None,
                scripting: false,
                drag: true,
                steps: Vec::new(),
            }
        }
    }

    impl PointerReleaseHost for ReleaseHost {
        fn panning(&mut self) -> bool {
            self.panning
        }

        fn end_pan(&mut self) {
            self.steps.push(ReleaseStep::EndPan);
        }

        fn view_ready(&mut self) -> bool {
            self.view
        }

        fn command_accepts_release(&mut self, _x: i32, _y: i32) -> Option<bool> {
            self.command
        }

        fn scripting_active(&mut self) -> bool {
            self.scripting
        }

        fn pending_drag(&mut self) -> bool {
            self.drag
        }

        fn commit_drag(&mut self) {
            self.steps.push(ReleaseStep::Commit);
        }

        fn clear_drag(&mut self) {
            self.steps.push(ReleaseStep::Clear);
        }
    }

    #[test]
    fn releasing_out_of_a_pan_only_ends_the_pan() {
        let mut host = ReleaseHost {
            panning: true,
            ..ReleaseHost::default()
        };

        assert!(!pointer_released(1, 2, &mut host));

        assert_eq!(host.steps, [ReleaseStep::EndPan]);
    }

    #[test]
    fn a_release_commits_the_pending_drag() {
        let mut host = ReleaseHost::default();

        assert!(pointer_released(1, 2, &mut host));

        assert_eq!(host.steps, [ReleaseStep::Commit, ReleaseStep::Clear]);
    }

    #[test]
    fn a_command_that_declines_the_release_leaves_the_drag_alone() {
        let mut host = ReleaseHost {
            command: Some(false),
            ..ReleaseHost::default()
        };

        assert!(!pointer_released(1, 2, &mut host));

        assert!(host.steps.is_empty());
    }

    #[test]
    fn a_script_discards_the_pending_drag_instead_of_applying_it() {
        let mut host = ReleaseHost {
            scripting: true,
            ..ReleaseHost::default()
        };

        assert!(!pointer_released(1, 2, &mut host));

        assert_eq!(host.steps, [ReleaseStep::Clear]);
    }

    #[test]
    fn a_release_with_no_view_does_nothing() {
        let mut host = ReleaseHost {
            view: false,
            ..ReleaseHost::default()
        };

        assert!(!pointer_released(1, 2, &mut host));
        assert!(host.steps.is_empty());
    }
}

mod press_tests {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Step {
        Overlay,
        Pan,
        Deselect,
        Wire(i32),
        SelectOnly,
        Add,
        Remove,
        Script,
        Toggle(bool),
        Consume,
        UndoRecord,
        Drag,
        RubberBand,
        ClearPopup,
        PopupTarget,
    }

    #[derive(Debug)]
    #[allow(clippy::struct_excessive_bools, clippy::struct_field_names)]
    struct Press {
        suspended: bool,
        view: bool,
        command: Option<bool>,
        busy: bool,
        blocked: bool,
        interactive: bool,
        pin: Option<i32>,
        pin_wiring: bool,
        object: Option<ObjectHandle>,
        selectable: bool,
        kind: u8,
        selected: bool,
        takes_press: bool,
        probe_takes: bool,
        steps: Vec<Step>,
    }

    impl Default for Press {
        fn default() -> Self {
            Self {
                suspended: false,
                view: true,
                command: None,
                busy: false,
                blocked: false,
                interactive: false,
                pin: None,
                pin_wiring: true,
                object: Some(ObjectHandle(1)),
                selectable: true,
                kind: 1,
                selected: false,
                takes_press: false,
                probe_takes: false,
                steps: Vec::new(),
            }
        }
    }

    impl PointerPressHost for Press {
        fn hide_overlay(&mut self) {
            self.steps.push(Step::Overlay);
        }

        fn bookkeeping_suspended(&mut self) -> bool {
            self.suspended
        }

        fn begin_pan(&mut self, _x: i32, _y: i32) {
            self.steps.push(Step::Pan);
        }

        fn view_ready(&mut self) -> bool {
            self.view
        }

        fn command_allows_press(&mut self, _x: i32, _y: i32) -> Option<bool> {
            self.command
        }

        fn editor_busy(&mut self) -> bool {
            self.busy
        }

        fn editing_blocked(&mut self) -> bool {
            self.blocked
        }

        fn interactive_active(&mut self) -> bool {
            self.interactive
        }

        fn deselect_all(&mut self) {
            self.steps.push(Step::Deselect);
        }

        fn to_document_point(&mut self, x: i32, y: i32) -> DocumentPoint {
            DocumentPoint { x, y }
        }

        fn pin_at(&mut self, _at: DocumentPoint) -> Option<i32> {
            self.pin
        }

        fn scripting_active(&mut self) -> bool {
            false
        }

        fn pin_wiring_enabled(&mut self) -> bool {
            self.pin_wiring
        }

        fn arm_wire_at_pin(&mut self, pin: i32) {
            self.steps.push(Step::Wire(pin));
        }

        fn object_at(&mut self, _at: DocumentPoint) -> Option<ObjectHandle> {
            self.object
        }

        fn object_is_selectable(&mut self, _object: Option<ObjectHandle>) -> bool {
            self.selectable
        }

        fn object_kind(&mut self, _object: ObjectHandle) -> u8 {
            self.kind
        }

        fn object_selected(&mut self, _object: ObjectHandle) -> bool {
            self.selected
        }

        fn select_only(&mut self, _object: ObjectHandle) {
            self.steps.push(Step::SelectOnly);
        }

        fn add_to_selection(&mut self, _object: ObjectHandle) {
            self.steps.push(Step::Add);
        }

        fn remove_from_selection(&mut self, _object: ObjectHandle) {
            self.steps.push(Step::Remove);
        }

        fn record_selection_script(&mut self, _object: ObjectHandle) {
            self.steps.push(Step::Script);
        }

        fn toggle_object_state(&mut self, _object: ObjectHandle, on: bool) {
            self.steps.push(Step::Toggle(on));
        }

        fn object_takes_press(&mut self, _object: ObjectHandle, _at: DocumentPoint) -> bool {
            self.takes_press
        }

        fn consume_press(&mut self, _object: ObjectHandle) {
            self.steps.push(Step::Consume);
        }

        fn probe_takes_press(&mut self, _object: ObjectHandle, _at: DocumentPoint) -> bool {
            self.probe_takes
        }

        fn begin_drag_undo_record(&mut self) {
            self.steps.push(Step::UndoRecord);
        }

        fn begin_drag(&mut self, _at: DocumentPoint) {
            self.steps.push(Step::Drag);
        }

        fn begin_rubber_band(&mut self, _at: DocumentPoint) {
            self.steps.push(Step::RubberBand);
        }

        fn clear_popup_target(&mut self) {
            self.steps.push(Step::ClearPopup);
        }

        fn set_popup_target(&mut self, _object: ObjectHandle) {
            self.steps.push(Step::PopupTarget);
        }
    }

    #[test]
    fn ctrl_with_the_middle_button_starts_a_pan_before_anything_else() {
        let mut host = Press {
            command: Some(false),
            busy: true,
            ..Press::default()
        };

        assert_eq!(
            pointer_pressed(false, MIDDLE_BUTTON | CONTROL_HELD, 1, 2, &mut host),
            PressOutcome::PanStarted
        );

        assert_eq!(host.steps, [Step::Overlay, Step::Pan]);
    }

    #[test]
    fn a_pin_arms_the_wire_command_outright() {
        let mut host = Press {
            pin: Some(4),
            ..Press::default()
        };

        assert_eq!(
            pointer_pressed(false, 0, 1, 2, &mut host),
            PressOutcome::WireArmed
        );

        assert!(host.steps.contains(&Step::Wire(4)));
    }

    #[test]
    fn shift_grabs_the_object_a_pin_sits_on_instead_of_wiring() {
        let mut host = Press {
            pin: Some(4),
            ..Press::default()
        };

        assert_eq!(
            pointer_pressed(false, SHIFT_HELD, 1, 2, &mut host),
            PressOutcome::DragStarted
        );

        assert!(!host.steps.iter().any(|step| matches!(step, Step::Wire(_))));
    }

    #[test]
    fn an_empty_canvas_begins_a_rubber_band() {
        let mut host = Press {
            object: None,
            ..Press::default()
        };

        assert_eq!(
            pointer_pressed(false, 0, 1, 2, &mut host),
            PressOutcome::RubberBand
        );

        assert_eq!(
            host.steps,
            [Step::Overlay, Step::Deselect, Step::RubberBand]
        );
    }

    #[test]
    fn ctrl_keeps_the_rest_of_the_selection_when_the_canvas_is_empty() {
        let mut host = Press {
            object: None,
            ..Press::default()
        };

        assert_eq!(
            pointer_pressed(false, CONTROL_HELD, 1, 2, &mut host),
            PressOutcome::RubberBand
        );

        assert!(!host.steps.contains(&Step::Deselect));
    }

    #[test]
    fn a_plain_press_selects_and_begins_one_undo_step() {
        let mut host = Press::default();

        assert_eq!(
            pointer_pressed(false, 0, 1, 2, &mut host),
            PressOutcome::DragStarted
        );

        assert_eq!(
            host.steps,
            [
                Step::Overlay,
                Step::SelectOnly,
                Step::Script,
                Step::UndoRecord,
                Step::Drag,
            ]
        );
    }

    #[test]
    fn an_already_selected_object_is_dragged_without_reselecting() {
        let mut host = Press {
            selected: true,
            ..Press::default()
        };

        assert_eq!(
            pointer_pressed(false, 0, 1, 2, &mut host),
            PressOutcome::DragStarted
        );

        assert!(!host.steps.contains(&Step::SelectOnly));
    }

    #[test]
    fn ctrl_toggles_an_object_in_and_out_of_the_selection() {
        let mut adding = Press::default();
        assert_eq!(
            pointer_pressed(false, CONTROL_HELD, 1, 2, &mut adding),
            PressOutcome::DragStarted
        );
        assert!(adding.steps.contains(&Step::Add));

        let mut removing = Press {
            selected: true,
            ..Press::default()
        };
        assert_eq!(
            pointer_pressed(false, CONTROL_HELD, 1, 2, &mut removing),
            PressOutcome::Ignored
        );
        assert!(removing.steps.contains(&Step::Remove));
        assert!(!removing.steps.contains(&Step::Drag));
    }

    #[test]
    fn the_toggling_kind_flips_its_own_state_on_shift() {
        let mut host = Press {
            kind: TOGGLING_OBJECT_KIND,
            ..Press::default()
        };

        assert_eq!(
            pointer_pressed(false, SHIFT_HELD, 1, 2, &mut host),
            PressOutcome::ObjectToggled
        );

        assert!(host.steps.contains(&Step::Toggle(true)));
    }

    #[test]
    fn an_object_with_a_nested_handler_can_consume_the_press() {
        let mut host = Press {
            takes_press: true,
            ..Press::default()
        };

        assert_eq!(
            pointer_pressed(false, 0, 1, 2, &mut host),
            PressOutcome::ConsumedByObject
        );

        assert!(!host.steps.contains(&Step::Drag));
    }

    #[test]
    fn a_probe_object_can_consume_it_too() {
        let mut host = Press {
            kind: PROBE_OBJECT_KIND,
            probe_takes: true,
            ..Press::default()
        };

        assert_eq!(
            pointer_pressed(false, 0, 1, 2, &mut host),
            PressOutcome::ConsumedByObject
        );
    }

    #[test]
    fn an_unselectable_object_is_dragged_without_a_rubber_band() {
        let mut host = Press {
            selectable: false,
            ..Press::default()
        };

        assert_eq!(
            pointer_pressed(false, 0, 1, 2, &mut host),
            PressOutcome::DragStarted
        );

        assert!(host.steps.contains(&Step::SelectOnly));
        assert!(!host.steps.contains(&Step::RubberBand));
    }

    #[test]
    fn a_blocked_editor_clears_the_selection_only_in_interactive_mode() {
        let mut plain = Press {
            blocked: true,
            ..Press::default()
        };
        assert_eq!(
            pointer_pressed(false, 0, 1, 2, &mut plain),
            PressOutcome::Ignored
        );
        assert!(!plain.steps.contains(&Step::Deselect));

        let mut interactive = Press {
            blocked: true,
            interactive: true,
            ..Press::default()
        };
        assert_eq!(
            pointer_pressed(false, 0, 1, 2, &mut interactive),
            PressOutcome::Ignored
        );
        assert!(interactive.steps.contains(&Step::Deselect));
    }

    #[test]
    fn a_running_command_that_declines_drops_the_press() {
        let mut host = Press {
            command: Some(false),
            ..Press::default()
        };

        assert_eq!(
            pointer_pressed(false, 0, 1, 2, &mut host),
            PressOutcome::Ignored
        );
        assert_eq!(host.steps, [Step::Overlay]);
    }

    #[test]
    fn the_right_button_records_a_popup_target_without_dragging() {
        let mut host = Press::default();

        assert_eq!(
            pointer_pressed(true, RIGHT_BUTTON, 1, 2, &mut host),
            PressOutcome::PopupTarget
        );

        assert_eq!(
            host.steps,
            [
                Step::Overlay,
                Step::ClearPopup,
                Step::SelectOnly,
                Step::PopupTarget,
            ]
        );
    }

    #[test]
    fn a_right_press_while_a_command_runs_only_clears_the_target() {
        let mut host = Press {
            command: Some(true),
            ..Press::default()
        };

        assert_eq!(
            pointer_pressed(true, RIGHT_BUTTON, 1, 2, &mut host),
            PressOutcome::Ignored
        );

        assert_eq!(host.steps, [Step::Overlay, Step::ClearPopup]);
    }

    #[test]
    fn the_suppression_flag_drops_the_press_entirely() {
        let mut host = Press::default();

        assert_eq!(
            pointer_pressed(false, SUPPRESS_PRESS, 1, 2, &mut host),
            PressOutcome::Ignored
        );
        assert_eq!(host.steps, [Step::Overlay]);
    }
}
