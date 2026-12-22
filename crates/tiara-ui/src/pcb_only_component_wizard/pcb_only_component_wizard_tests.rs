use super::*;

mod wizard_handler_tests {
    use super::*;

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum PaintStep {
        Background(IconRowRect),
        Icon(i32, i32, i32, bool),
    }

    #[derive(Debug, Default)]
    struct Painter {
        steps: Vec<PaintStep>,
    }

    impl IconRowPainter for Painter {
        fn fill_background(&mut self, rect: IconRowRect) {
            self.steps.push(PaintStep::Background(rect));
        }

        fn draw_icon(&mut self, index: i32, x: i32, y: i32, transparent: bool) {
            self.steps.push(PaintStep::Icon(index, x, y, transparent));
        }
    }

    #[test]
    fn an_icon_row_paints_the_background_then_the_inset_icon() {
        let mut painter = Painter::default();
        let rect = IconRowRect {
            left: 6,
            top: 12,
            right: 40,
            bottom: 28,
        };

        draw_icon_row(3, rect, &mut painter);

        assert_eq!(
            painter.steps,
            [PaintStep::Background(rect), PaintStep::Icon(3, 7, 13, true)]
        );
    }

    #[derive(Debug, Default)]
    struct TeardownHost {
        steps: Vec<&'static str>,
    }

    impl WizardTeardownHost for TeardownHost {
        fn hide_hint_window(&mut self) {
            self.steps.push("hide");
        }

        fn release_hint_window(&mut self) {
            self.steps.push("release-hint");
        }

        fn release_private_objects(&mut self) {
            self.steps.push("release-objects");
        }
    }

    #[test]
    fn destroy_hides_the_balloon_before_it_releases_anything() {
        let mut host = TeardownHost::default();

        destroy_wizard(&mut host);

        assert_eq!(host.steps, ["hide", "release-hint", "release-objects"]);
    }

    #[test]
    fn the_group_edit_colour_shows_whether_the_name_already_exists() {
        let known = vec!["Passives".to_owned(), "Sources".to_owned()];

        assert_eq!(group_name_color("Passives", &known), EXISTING_GROUP_COLOR);
        assert_eq!(group_name_color("Brand New", &known), NEW_GROUP_COLOR);
        assert_eq!(group_name_color("", &known), NEW_GROUP_COLOR);
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum ChoiceStep {
        Rebuild,
        Select(i32),
    }

    #[derive(Debug, Default)]
    struct ChoiceHost {
        paths: Vec<String>,
        steps: Vec<ChoiceStep>,
    }

    impl RegistryFileChoiceHost for ChoiceHost {
        fn registry_file_path(&mut self, index: usize) -> String {
            self.paths.get(index).cloned().unwrap_or_default()
        }

        fn rebuild_groups(&mut self) {
            self.steps.push(ChoiceStep::Rebuild);
        }

        fn select_group(&mut self, index: i32) {
            self.steps.push(ChoiceStep::Select(index));
        }
    }

    #[test]
    fn choosing_a_registry_file_rebuilds_the_groups_and_resets_the_selection() {
        let mut host = ChoiceHost {
            paths: vec!["core.tcr".to_owned(), "mine.tcr".to_owned()],
            steps: Vec::new(),
        };

        assert_eq!(choose_registry_file(1, &mut host), "mine.tcr");

        assert_eq!(host.steps, [ChoiceStep::Rebuild, ChoiceStep::Select(0)]);
    }

    #[derive(Debug, Default)]
    struct HintHost {
        hides: usize,
        shown: Vec<String>,
    }

    impl NameHintHost for HintHost {
        fn hide_name_hint(&mut self) {
            self.hides += 1;
        }

        fn invalid_name_message(&mut self) -> String {
            "A name cannot contain:".to_owned()
        }

        fn show_name_hint(&mut self, message: &str) {
            self.shown.push(message.to_owned());
        }
    }

    #[test]
    fn a_rejected_name_character_is_swallowed_and_named_in_the_balloon() {
        let mut host = HintHost::default();

        assert!(reject_invalid_name_key('|', r#"\/?"<>|"#, &mut host));

        assert_eq!(
            host.shown,
            [format!(
                "A name cannot contain:{INVALID_NAME_CHARACTER_LIST}"
            )]
        );
    }

    #[test]
    fn an_accepted_character_passes_through_and_any_key_down_clears_the_balloon() {
        let mut host = HintHost::default();

        assert!(!reject_invalid_name_key('a', r#"\/?"<>|"#, &mut host));
        assert!(host.shown.is_empty());

        hide_invalid_name_hint(&mut host);
        hide_invalid_name_hint(&mut host);
        assert_eq!(host.hides, 2);
    }
}

mod tests {
    use super::*;

    struct Dialog(ShapeDialogResult);

    impl ShapeDialog for Dialog {
        fn select_shape(&mut self) -> ShapeDialogResult {
            self.0.clone()
        }
    }

    #[derive(Default)]
    struct Adapter {
        choose_path: Option<PathBuf>,
        prepared: Vec<(String, String)>,
        proposed_path: Option<PathBuf>,
        saved: Vec<(String, PathBuf)>,
        updates: Vec<(GroupTarget, MacroRecord)>,
    }

    impl MacroSaveAdapter for Adapter {
        type PreparedShape = String;

        fn prepare_shape(
            &mut self,
            display_value: &str,
            associated_identity: &str,
        ) -> Result<Self::PreparedShape, WizardError> {
            self.prepared
                .push((display_value.to_owned(), associated_identity.to_owned()));
            Ok(associated_identity.to_owned())
        }

        fn choose_output_path(&mut self, proposed_path: &Path) -> Option<PathBuf> {
            self.proposed_path = Some(proposed_path.to_owned());
            self.choose_path.clone()
        }

        fn save_macro(
            &mut self,
            component_name: &str,
            _shape: &Self::PreparedShape,
            output_path: &Path,
        ) -> Result<String, WizardError> {
            self.saved
                .push((component_name.to_owned(), output_path.to_owned()));
            Ok("component-id".to_owned())
        }

        fn update_component_file(
            &mut self,
            group: &GroupTarget,
            record: &MacroRecord,
        ) -> Result<(), WizardError> {
            self.updates.push((group.clone(), record.clone()));
            Ok(())
        }
    }

    fn complete_window() -> Window {
        let mut window = Window::new(vec!["Existing".to_owned()]);
        window.component_name = "Part".to_owned();
        window.shape_display = "DIP-8".to_owned();
        window.shape_identity = "catalog/dip8".to_owned();
        window
    }

    #[test]
    fn browse_cancel_and_empty_acceptance_leave_shape_unchanged() {
        let mut window = complete_window();
        let before = (window.shape_display.clone(), window.shape_identity.clone());
        window.browse_shape(&mut Dialog(ShapeDialogResult::Cancelled));
        assert_eq!(
            (window.shape_display.clone(), window.shape_identity.clone()),
            before
        );
        window.browse_shape(&mut Dialog(ShapeDialogResult::Accepted(None)));
        assert_eq!(
            (window.shape_display.clone(), window.shape_identity.clone()),
            before
        );
    }

    #[test]
    fn browse_selection_copies_display_and_associated_values() {
        let mut window = complete_window();
        window.browse_shape(&mut Dialog(ShapeDialogResult::Accepted(Some(
            ShapeSelection {
                display_value: "SOIC-8".to_owned(),
                associated_identity: "catalog/soic8".to_owned(),
            },
        ))));
        assert_eq!(window.shape_values(), ("SOIC-8", "catalog/soic8"));
    }

    #[test]
    fn group_mode_handlers_change_only_enablement() {
        let mut window = complete_window();
        window.new_group = "Retained".to_owned();
        window.select_new_group_mode();
        assert_eq!(
            window.group_controls(),
            GroupControlState {
                existing_group_enabled: false,
                new_group_enabled: true,
            }
        );
        window.select_existing_group_mode();
        assert_eq!(
            window.group_controls(),
            GroupControlState {
                existing_group_enabled: true,
                new_group_enabled: false,
            }
        );
        assert_eq!(window.new_group, "Retained");
        assert_eq!(window.selected_group.as_deref(), Some("Existing"));
    }

    #[test]
    fn save_cancel_prepares_shape_but_does_not_set_success_or_update() -> Result<(), WizardError> {
        let mut window = complete_window();
        let mut adapter = Adapter::default();
        assert_eq!(
            window.save_macro(Path::new("user"), &mut adapter)?,
            SaveOutcome::Cancelled
        );
        assert_eq!(
            adapter.proposed_path,
            Some(PathBuf::from("user/MacroLib/Part.tsm"))
        );
        assert_eq!(adapter.prepared.len(), 1);
        assert!(adapter.saved.is_empty());
        assert!(adapter.updates.is_empty());
        assert!(!window.accepted());
        Ok(())
    }

    #[test]
    fn accepted_save_registers_macro_in_existing_group() -> Result<(), WizardError> {
        let mut window = complete_window();
        let output = PathBuf::from("chosen/Part.tsm");
        let mut adapter = Adapter {
            choose_path: Some(output.clone()),
            ..Adapter::default()
        };
        assert_eq!(
            window.save_macro(Path::new("user"), &mut adapter)?,
            SaveOutcome::Saved(output.clone())
        );
        assert!(window.accepted());
        assert_eq!(window.saved_path(), Some(output.as_path()));
        assert_eq!(adapter.saved, [("Part".to_owned(), output.clone())]);
        assert_eq!(adapter.updates.len(), 1);
        assert_eq!(
            adapter.updates[0].0,
            GroupTarget::Existing("Existing".to_owned())
        );
        assert_eq!(adapter.updates[0].1.macro_type, 0x39);
        assert_eq!(adapter.updates[0].1.file_name, output);
        Ok(())
    }

    #[test]
    fn accepted_save_uses_retained_new_group_text() -> Result<(), WizardError> {
        let mut window = complete_window();
        window.select_new_group_mode();
        window.new_group = "New group".to_owned();
        let mut adapter = Adapter {
            choose_path: Some(PathBuf::from("Part.tsm")),
            ..Adapter::default()
        };
        let _ = window.save_macro(Path::new("user"), &mut adapter)?;
        assert_eq!(
            adapter.updates[0].0,
            GroupTarget::New("New group".to_owned())
        );
        Ok(())
    }

    #[test]
    fn update_routes_all_fields_modes_guards_and_actions() {
        let mut window = Window::new(vec!["First".to_owned(), "Second".to_owned()]);

        window.update(Message::ComponentNameChanged("Part".to_owned()));
        window.update(Message::NewGroupChanged("Ignored".to_owned()));
        window.update(Message::ExistingGroupSelected("Second".to_owned()));
        assert_eq!(window.component_name, "Part");
        assert_eq!(window.new_group, "");
        assert_eq!(window.selected_group.as_deref(), Some("Second"));

        window.update(Message::GroupModeSelected(GroupMode::New));
        window.update(Message::ExistingGroupSelected("First".to_owned()));
        window.update(Message::NewGroupChanged("New group".to_owned()));
        assert_eq!(window.selected_group.as_deref(), Some("Second"));
        assert_eq!(window.new_group, "New group");

        window.update(Message::GroupModeSelected(GroupMode::Existing));
        assert_eq!(window.group_mode, GroupMode::Existing);

        for (message, action) in [
            (Message::BrowseShape, Action::BrowseShape),
            (Message::Accept, Action::Accept),
            (Message::Cancel, Action::Cancel),
        ] {
            window.update(message);
            assert_eq!(window.take_action(), Some(action));
        }
        window.update(Message::NoOp);
        assert_eq!(window.take_action(), None);
    }
}

mod accept_enabled_tests {
    use super::*;

    fn filled(groups: &[&str]) -> Window {
        let mut window = Window::new(groups.iter().map(|group| (*group).to_owned()).collect());
        window.update(Message::ComponentNameChanged("R0805".to_owned()));
        window.shape_display = "RES0805".to_owned();
        window.shape_identity = "shape-1".to_owned();
        window
    }

    #[test]
    fn an_existing_group_only_needs_the_list_to_have_one() {
        let window = filled(&["Passives"]);

        assert!(window.accept_enabled());
    }

    #[test]
    fn an_empty_group_list_leaves_the_existing_mode_with_nothing_to_choose() {
        let window = filled(&[]);

        assert!(!window.accept_enabled());
    }

    #[test]
    fn the_chosen_group_itself_is_never_checked() {
        let mut window = filled(&["Passives"]);
        window.selected_group = None;

        assert!(window.accept_enabled());
    }

    #[test]
    fn a_new_group_needs_a_name() {
        let mut window = filled(&["Passives"]);
        window.select_new_group_mode();

        assert!(!window.accept_enabled());

        window.update(Message::NewGroupChanged("Resistors".to_owned()));
        assert!(window.accept_enabled());
    }

    #[test]
    fn a_new_group_that_already_exists_greys_the_button() {
        let mut window = filled(&["Passives"]);
        window.select_new_group_mode();
        window.update(Message::NewGroupChanged("Passives".to_owned()));

        assert!(!window.accept_enabled());
    }

    #[test]
    fn a_new_group_needs_no_list_at_all() {
        let mut window = filled(&[]);
        window.select_new_group_mode();
        window.update(Message::NewGroupChanged("Resistors".to_owned()));

        assert!(window.accept_enabled());
    }

    #[test]
    fn both_modes_need_the_component_name_and_the_shape() {
        for mode in [GroupMode::Existing, GroupMode::New] {
            let mut window = filled(&["Passives"]);
            if mode == GroupMode::New {
                window.select_new_group_mode();
                window.update(Message::NewGroupChanged("Resistors".to_owned()));
            }
            assert!(window.accept_enabled());

            let name = std::mem::take(&mut window.component_name);
            assert!(!window.accept_enabled());
            window.component_name = name;

            window.shape_display = String::new();
            assert!(!window.accept_enabled());
        }
    }

    #[test]
    fn the_button_ignores_the_shape_identity_that_saving_insists_on() {
        let mut window = filled(&["Passives"]);
        window.shape_identity = String::new();

        assert!(window.accept_enabled());
        assert!(!window.can_accept());
    }
}

mod create_tests {
    use super::*;

    #[test]
    fn the_recovered_option_word_reads_back_as_the_five_choices() {
        let options = SaveDialogOptions::from_word(SAVE_DIALOG_OPTIONS);

        assert!(options.overwrite_prompt);
        assert!(options.hide_read_only);
        assert!(options.show_help);
        assert!(options.path_must_exist);
        assert!(options.enable_sizing);
    }

    #[test]
    fn the_options_make_the_word_back_again() {
        assert_eq!(
            SaveDialogOptions::from_word(SAVE_DIALOG_OPTIONS).to_word(),
            SAVE_DIALOG_OPTIONS
        );
        assert_eq!(SaveDialogOptions::default().to_word(), 0);
    }

    #[test]
    fn nothing_in_the_word_asks_the_file_to_already_exist() {
        // A save dialog that insisted on an existing file could never create
        // one; the recovered word only insists on the directory.
        let options = SaveDialogOptions::from_word(SAVE_DIALOG_OPTIONS);
        assert!(options.path_must_exist);
    }

    #[test]
    fn both_macro_roots_get_a_labelled_shortcut() {
        let setup = save_dialog_setup(Path::new(r"C:\Users\Me\Tina"), Path::new(r"C:\Tina"));

        assert_eq!(
            setup.shortcuts,
            [
                r"User Macros|C:\Users\Me\Tina\Macrolib".to_owned(),
                r"Tina Macros|C:\Tina\Macrolib".to_owned(),
            ]
        );
    }

    #[test]
    fn only_the_users_own_library_is_opened_into() {
        let setup = save_dialog_setup(Path::new(r"C:\Users\Me\Tina"), Path::new(r"C:\Tina"));

        assert_eq!(
            setup.initial_directory,
            PathBuf::from(r"C:\Users\Me\Tina\Macrolib")
        );
    }

    #[test]
    fn the_dialog_carries_the_recovered_name_title_and_filter() {
        let setup = save_dialog_setup(Path::new("u"), Path::new("t"));

        assert_eq!(setup.name, "SaveTSMDlg");
        assert_eq!(setup.title, "Save Macro");
        assert_eq!(setup.filter, "Schematics Macro (*.TSM)|*.TSM");
    }

    #[test]
    fn a_group_is_a_library_file_with_its_path_and_extension_taken_off() {
        assert_eq!(
            group_names(&[
                r"C:\Tina\Macrolib\Passives.tsm".to_owned(),
                "Actives.TSM".to_owned(),
            ]),
            ["Passives", "Actives"]
        );
    }

    #[test]
    fn an_empty_library_offers_no_groups() {
        assert!(group_names(&[]).is_empty());
    }

    #[test]
    fn the_wizard_starts_on_the_existing_group_mode_with_the_first_group() {
        let (window, _) = Window::create(
            &["Passives.tsm".to_owned(), "Actives.tsm".to_owned()],
            Path::new("u"),
            Path::new("t"),
        );

        assert_eq!(
            window.group_controls(),
            GroupControlState {
                existing_group_enabled: true,
                new_group_enabled: false,
            }
        );
        assert_eq!(window.selected_group.as_deref(), Some("Passives"));
    }

    #[test]
    fn an_empty_library_leaves_nothing_selected_rather_than_a_bad_row() {
        let (window, _) = Window::create(&[], Path::new("u"), Path::new("t"));

        assert_eq!(window.selected_group, None);
        assert!(!window.accept_enabled());
    }

    #[test]
    fn the_form_registers_its_own_help_topic() {
        assert_eq!(Window::help_context(), 0x0492);
    }
}
