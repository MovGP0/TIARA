use super::*;

mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct Settings {
        bools: Vec<(String, bool)>,
        floats: Vec<(String, f64)>,
        strings: Vec<(String, String)>,
        separators: Vec<char>,
    }

    impl PcbSettingsReader for Settings {
        fn read_bool(&mut self, section: &str, key: &str, default: bool) -> bool {
            assert_eq!(section, SETTINGS_SECTION);
            self.bools
                .iter()
                .find(|(stored, _)| stored == key)
                .map_or(default, |(_, value)| *value)
        }

        fn read_float(
            &mut self,
            section: &str,
            key: &str,
            default: f64,
            decimal_separator: char,
        ) -> f64 {
            assert_eq!(section, SETTINGS_SECTION);
            self.separators.push(decimal_separator);
            self.floats
                .iter()
                .find(|(stored, _)| stored == key)
                .map_or(default, |(_, value)| *value)
        }

        fn read_string(&mut self, section: &str, key: &str, default: &str) -> String {
            assert_eq!(section, SETTINGS_SECTION);
            self.strings
                .iter()
                .find(|(stored, _)| stored == key)
                .map_or_else(|| default.to_owned(), |(_, value)| value.clone())
        }
    }

    #[derive(Debug, Clone, PartialEq)]
    enum Step {
        Hint,
        DefaultTemplate,
        Projects(bool),
        Open(PathBuf),
        BoardSize(f64, f64),
        Template(PathBuf),
        ProjectMode(bool),
        SelectProject(i32),
        TemplateMode(bool),
        Close,
        Help(u32),
    }

    #[derive(Debug, Default)]
    struct CreateHost {
        settings: Settings,
        default_template: PathBuf,
        project_count: usize,
        steps: Vec<Step>,
    }

    impl PcbWizardCreateHost for CreateHost {
        fn create_hint_window(&mut self) {
            self.steps.push(Step::Hint);
        }

        fn default_template(&mut self) -> PathBuf {
            self.steps.push(Step::DefaultTemplate);
            self.default_template.clone()
        }

        fn fill_project_choices(&mut self, show_all: bool) -> usize {
            self.steps.push(Step::Projects(show_all));
            self.project_count
        }

        fn open_settings(&mut self, path: &Path) {
            self.steps.push(Step::Open(path.to_path_buf()));
        }

        fn settings(&mut self) -> &mut dyn PcbSettingsReader {
            &mut self.settings
        }

        fn set_board_size(&mut self, width: f64, height: f64) {
            self.steps.push(Step::BoardSize(width, height));
        }

        fn show_template_path(&mut self, template: &Path) {
            self.steps.push(Step::Template(template.to_path_buf()));
        }

        fn apply_project_mode(&mut self, new_project: bool) {
            self.steps.push(Step::ProjectMode(new_project));
        }

        fn select_project(&mut self, index: i32) {
            self.steps.push(Step::SelectProject(index));
        }

        fn apply_template_mode(&mut self, use_template: bool) {
            self.steps.push(Step::TemplateMode(use_template));
        }

        fn close_settings(&mut self) {
            self.steps.push(Step::Close);
        }

        fn set_help_context(&mut self, context: u32) {
            self.steps.push(Step::Help(context));
        }
    }

    #[test]
    fn create_falls_back_to_the_recovered_defaults_for_every_missing_key() {
        let mut host = CreateHost {
            default_template: PathBuf::from(r"C:\TINA\board.tpl"),
            ..CreateHost::default()
        };

        let staged = create_pcb_wizard(Path::new(r"C:\ProgramData\TINA"), &mut host);

        assert!(!staged.auto_placement);
        assert!(!staged.auto_route);
        assert!(!staged.use_template);
        assert!((staged.board_width - DEFAULT_BOARD_SIZE).abs() < f64::EPSILON);
        assert!((staged.board_height - DEFAULT_BOARD_SIZE).abs() < f64::EPSILON);
        assert_eq!(staged.template, PathBuf::from(r"C:\TINA\board.tpl"));
        assert!(staged.new_project);
        assert_eq!(
            host.settings.separators,
            [NUMERIC_DECIMAL_SEPARATOR, NUMERIC_DECIMAL_SEPARATOR]
        );
    }

    #[test]
    fn create_stages_stored_values_and_follows_the_open_project_branch() {
        let mut host = CreateHost {
            default_template: PathBuf::from(r"C:\TINA\board.tpl"),
            project_count: 2,
            settings: Settings {
                bools: vec![
                    (AUTO_PLACEMENT_KEY.to_owned(), true),
                    (USE_TEMPLATE_KEY.to_owned(), true),
                ],
                floats: vec![
                    (BOARD_WIDTH_KEY.to_owned(), 1200.0),
                    (BOARD_HEIGHT_KEY.to_owned(), 800.0),
                ],
                strings: vec![(TEMPLATE_KEY.to_owned(), r"C:\Boards\stored.tpl".to_owned())],
                separators: Vec::new(),
            },
            steps: Vec::new(),
        };

        let staged = create_pcb_wizard(Path::new(r"C:\ProgramData\TINA"), &mut host);

        assert!(staged.auto_placement);
        assert!(!staged.auto_route);
        assert!(staged.use_template);
        assert_eq!(staged.template, PathBuf::from(r"C:\Boards\stored.tpl"));
        assert!(!staged.new_project);
        assert_eq!(
            host.steps,
            [
                Step::Hint,
                Step::DefaultTemplate,
                Step::Projects(false),
                Step::Open(Path::new(r"C:\ProgramData\TINA").join(SETTINGS_FILE)),
                Step::BoardSize(1200.0, 800.0),
                Step::Template(PathBuf::from(r"C:\Boards\stored.tpl")),
                Step::ProjectMode(false),
                Step::SelectProject(0),
                Step::TemplateMode(true),
                Step::Close,
                Step::Help(HELP_CONTEXT),
            ]
        );
    }

    #[derive(Debug, Default)]
    struct TeardownHost {
        steps: Vec<&'static str>,
    }

    impl PcbWizardTeardownHost for TeardownHost {
        fn hide_hint_window(&mut self) {
            self.steps.push("hide");
        }

        fn release_hint_window(&mut self) {
            self.steps.push("release");
        }
    }

    #[test]
    fn destroy_hides_the_hint_window_before_releasing_it() {
        let mut host = TeardownHost::default();

        destroy_pcb_wizard(&mut host);

        assert_eq!(host.steps, ["hide", "release"]);
    }

    #[derive(Debug, Default)]
    struct ActivateHost {
        captions: Vec<String>,
        localized: usize,
        applied: Vec<String>,
    }

    impl PcbWizardActivateHost for ActivateHost {
        fn localize_form(&mut self) {
            self.localized += 1;
        }

        fn unit_caption(&mut self, index: usize) -> String {
            self.captions.get(index).cloned().unwrap_or_default()
        }

        fn set_unit_labels(&mut self, caption: &str) {
            self.applied.push(caption.to_owned());
        }
    }

    #[test]
    fn the_inch_unit_code_selects_the_first_caption_and_every_other_the_second() {
        let mut host = ActivateHost {
            captions: vec!["(inch)".to_owned(), "(mm)".to_owned()],
            ..ActivateHost::default()
        };

        assert_eq!(activate_pcb_wizard(INCH_UNIT_CODE, &mut host), "(inch)");
        assert_eq!(activate_pcb_wizard(3, &mut host), "(mm)");

        assert_eq!(host.localized, 2);
        assert_eq!(host.applied, ["(inch)".to_owned(), "(mm)".to_owned()]);
    }

    #[derive(Debug, Default)]
    struct ErrorHost {
        reported: Vec<String>,
    }

    impl PcbDimensionErrorHost for ErrorHost {
        fn report_dimension_error(&mut self, message: &str) {
            self.reported.push(message.to_owned());
        }
    }

    #[derive(Debug, Default)]
    struct HintHost {
        project: Option<String>,
        fits: bool,
        template: Option<String>,
        displayed: String,
    }

    impl PcbWizardHintHost for HintHost {
        fn selected_project_text(&mut self) -> Option<String> {
            self.project.clone()
        }

        fn project_text_fits(&mut self, _text: &str) -> bool {
            self.fits
        }

        fn full_template_text(&mut self) -> Option<String> {
            self.template.clone()
        }

        fn displayed_template_text(&mut self) -> String {
            self.displayed.clone()
        }
    }

    fn hint(target: HintTarget) -> WizardHint {
        WizardHint {
            target,
            text: "designed".to_owned(),
            timing: 0,
            show: false,
        }
    }

    #[test]
    fn the_project_combo_shows_a_hint_only_for_text_that_no_longer_fits() {
        let mut clipped = HintHost {
            project: Some("A very long project name".to_owned()),
            ..HintHost::default()
        };
        let mut request = hint(HintTarget::ProjectCombo);
        assert!(resolve_wizard_hint(&mut request, &mut clipped));
        assert_eq!(request.text, "A very long project name");
        assert_eq!(request.timing, WIZARD_HINT_TIMING);
        assert!(request.show);

        let mut fitting = HintHost {
            project: Some("Short".to_owned()),
            fits: true,
            ..HintHost::default()
        };
        let mut request = hint(HintTarget::ProjectCombo);
        assert!(!resolve_wizard_hint(&mut request, &mut fitting));
        assert!(!request.show);
        assert_eq!(request.text, "designed");
    }

    #[test]
    fn the_template_label_shows_the_full_path_only_when_it_is_elided() {
        let mut elided = HintHost {
            template: Some(r"C:\Boards\very\long\board.tpl".to_owned()),
            displayed: r"C:\...\board.tpl".to_owned(),
            ..HintHost::default()
        };
        let mut request = hint(HintTarget::TemplateLabel);
        assert!(resolve_wizard_hint(&mut request, &mut elided));
        assert_eq!(request.text, r"C:\Boards\very\long\board.tpl");

        let mut whole = HintHost {
            template: Some("board.tpl".to_owned()),
            displayed: "board.tpl".to_owned(),
            ..HintHost::default()
        };
        let mut request = hint(HintTarget::TemplateLabel);
        assert!(!resolve_wizard_hint(&mut request, &mut whole));
        assert!(!request.show);
    }

    #[test]
    fn every_other_control_keeps_its_designed_hint() {
        let mut host = HintHost::default();
        let mut request = hint(HintTarget::Other);

        assert!(!resolve_wizard_hint(&mut request, &mut host));

        assert_eq!(request.text, "designed");
        assert_eq!(request.timing, 0);
    }

    #[test]
    fn both_dimension_edits_report_their_own_error_text_unchanged() {
        let mut host = ErrorHost::default();

        report_board_dimension_error("Invalid width", &mut host);
        report_board_dimension_error("Invalid height", &mut host);

        assert_eq!(
            host.reported,
            ["Invalid width".to_owned(), "Invalid height".to_owned()]
        );
    }
}

mod drop_down_hint_tests {
    use super::*;

    #[derive(Debug, Default)]
    struct Combo {
        open: bool,
        probe: DropDownProbe,
        width: i32,
        shown: Option<String>,
        hides: usize,
        shows: Vec<(String, u32, i32)>,
    }

    impl Combo {
        fn over_a_long_entry() -> Self {
            Self {
                open: true,
                probe: DropDownProbe {
                    window_class: DROP_DOWN_LIST_CLASS.to_owned(),
                    entry: Some("A very long footprint name".to_owned()),
                    entry_width: 400,
                },
                width: 120,
                ..Self::default()
            }
        }
    }

    impl DropDownHintHost for Combo {
        fn drop_down_open(&mut self) -> bool {
            self.open
        }

        fn probe(&mut self) -> DropDownProbe {
            self.probe.clone()
        }

        fn combo_width(&mut self) -> i32 {
            self.width
        }

        fn shown_text(&mut self) -> Option<String> {
            self.shown.clone()
        }

        fn hide_hint(&mut self) {
            self.hides += 1;
            self.shown = None;
        }

        fn show_hint(&mut self, text: &str, color: u32, offset: i32) {
            self.shows.push((text.to_owned(), color, offset));
            self.shown = Some(text.to_owned());
        }
    }

    #[test]
    fn an_entry_that_exactly_fills_the_combo_still_gets_a_hint() {
        assert!(entry_overflows(120, 120));
        assert!(entry_overflows(116, 120));
        assert!(!entry_overflows(115, 120));
        assert!(!entry_overflows(10, 120));
    }

    #[test]
    fn a_closed_list_takes_the_hint_down() {
        let mut host = Combo::default();

        assert_eq!(refresh_drop_down_hint(&mut host), HintAction::Hide);
        assert_eq!(host.hides, 1);
    }

    #[test]
    fn a_long_entry_under_the_pointer_raises_the_hint() {
        let mut host = Combo::over_a_long_entry();

        assert_eq!(
            refresh_drop_down_hint(&mut host),
            HintAction::Show("A very long footprint name".to_owned())
        );
        assert_eq!(
            host.shows,
            [(
                "A very long footprint name".to_owned(),
                HINT_COLOR,
                HINT_OFFSET
            )]
        );
    }

    #[test]
    fn the_same_entry_twice_leaves_the_hint_alone() {
        let mut host = Combo::over_a_long_entry();
        refresh_drop_down_hint(&mut host);

        assert_eq!(refresh_drop_down_hint(&mut host), HintAction::Leave);
        assert_eq!(host.shows.len(), 1);
    }

    #[test]
    fn moving_to_another_long_entry_replaces_the_hint() {
        let mut host = Combo::over_a_long_entry();
        refresh_drop_down_hint(&mut host);

        host.probe.entry = Some("Another long footprint name".to_owned());
        assert_eq!(
            refresh_drop_down_hint(&mut host),
            HintAction::Show("Another long footprint name".to_owned())
        );
        assert_eq!(host.shows.len(), 2);
    }

    #[test]
    fn an_entry_that_fits_takes_a_stale_hint_down() {
        let mut host = Combo::over_a_long_entry();
        refresh_drop_down_hint(&mut host);

        host.probe.entry_width = 10;
        assert_eq!(refresh_drop_down_hint(&mut host), HintAction::Hide);
        assert_eq!(host.hides, 1);
        assert_eq!(host.shown, None);
    }

    #[test]
    fn a_pointer_somewhere_else_on_screen_changes_nothing() {
        let mut host = Combo::over_a_long_entry();
        refresh_drop_down_hint(&mut host);
        host.probe.window_class = "Edit".to_owned();

        assert_eq!(refresh_drop_down_hint(&mut host), HintAction::Leave);
        assert_eq!(host.hides, 0);
        assert_eq!(host.shows.len(), 1);
    }

    #[test]
    fn a_pointer_over_the_list_but_on_no_entry_changes_nothing() {
        let mut host = Combo::over_a_long_entry();
        host.probe.entry = None;

        assert_eq!(refresh_drop_down_hint(&mut host), HintAction::Leave);
        assert_eq!(host.hides, 0);
        assert!(host.shows.is_empty());
    }

    #[test]
    fn closing_the_list_forgets_the_entry_the_hint_was_showing() {
        let mut host = Combo::over_a_long_entry();
        refresh_drop_down_hint(&mut host);

        host.open = false;
        refresh_drop_down_hint(&mut host);
        host.open = true;

        // The same entry raises the hint again rather than being taken for a
        // duplicate.
        assert_eq!(
            refresh_drop_down_hint(&mut host),
            HintAction::Show("A very long footprint name".to_owned())
        );
    }

    #[test]
    fn the_hint_follows_the_users_theme_rather_than_a_fixed_colour() {
        // The high byte marks a system colour index, not a literal RGB.
        assert_eq!(HINT_COLOR & 0xff00_0000, 0xff00_0000);
        assert_eq!(HINT_COLOR & 0x00ff_ffff, 0x18);
    }
}
