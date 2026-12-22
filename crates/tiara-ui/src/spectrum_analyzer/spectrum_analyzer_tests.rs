use super::{ANALYZER_MODE, FORM_RESOURCE, TITLE, Window};
use crate::signal_analyzer::AnalyzerKind;

#[test]
fn the_window_opens_as_the_spectrum_analyser() {
    assert_eq!(
        AnalyzerKind::from_mode(ANALYZER_MODE),
        AnalyzerKind::Spectrum
    );
    assert_eq!(Window::default().0.analyzer_kind(), AnalyzerKind::Spectrum);
}

#[test]
fn it_is_the_signal_analyser_form_under_another_caption() {
    assert_eq!(FORM_RESOURCE, crate::signal_analyzer::FORM_RESOURCE);
    assert_ne!(TITLE, crate::signal_analyzer::TITLE);
}
