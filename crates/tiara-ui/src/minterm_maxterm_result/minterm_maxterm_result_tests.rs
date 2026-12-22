use std::path::PathBuf;

use super::*;

#[test]
fn initializer_sets_recovered_parameters_and_help_context() {
    let mut window = Window::default();
    window.initialize();
    assert_eq!(window.first_parameter, 3);
    assert_eq!(window.second_parameter, 23);
    assert_eq!(window.help_context, HELP_CONTEXT);
    assert!(window.context_help);
}

#[test]
fn form_help_resolves_file_clears_continuation_and_returns_true() {
    let window = Window::default();
    let mut help = Help::default();
    let mut continue_help = true;
    assert!(window.handle_help(Path::new("help"), &mut help, &mut continue_help));
    assert!(!continue_help);
    assert_eq!(help.candidate, PathBuf::from("help").join(HELP_FILE_NAME));
    assert_eq!(
        help.opened,
        Some((HELP_CONTEXT, PathBuf::from("localized.chm")))
    );
}

#[test]
fn help_button_fallback_has_no_state_or_effect() {
    help_button_fallback();
}

#[derive(Default)]
struct Help {
    candidate: PathBuf,
    opened: Option<(u32, PathBuf)>,
}

impl LogicDesignHelp for Help {
    fn resolve_localized_file(&mut self, candidate: &Path) -> PathBuf {
        self.candidate = candidate.to_owned();
        PathBuf::from("localized.chm")
    }

    fn open_context(&mut self, context: u32, help_file: &Path) {
        self.opened = Some((context, help_file.to_owned()));
    }
}
