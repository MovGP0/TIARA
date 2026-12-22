use std::collections::HashSet;

use super::WindowKind;

#[test]
fn every_window_kind_has_a_unique_nonempty_title() {
    let titles = WindowKind::ALL
        .iter()
        .map(|kind| kind.title())
        .collect::<HashSet<_>>();

    assert_eq!(WindowKind::ALL.len(), 58);
    assert_eq!(titles.len(), WindowKind::ALL.len());
    assert!(titles.iter().all(|title| !title.is_empty()));
}

#[test]
fn the_pcb_windows_name_the_form_each_is_actually_built_from() {
    // These two were built from the wrong form once. The wizard has a form
    // of its own; the PCB Design window is the one called `PCBWizard`; and
    // no viewer form was recovered at all, so that window says so rather
    // than borrowing the editor's.
    let wizard = WindowKind::PcbComponentWizard
        .trace()
        .expect("the wizard has a trace");
    let design = WindowKind::PcbDesign
        .trace()
        .expect("PCB Design has a trace");
    let viewer = WindowKind::PcbViewer
        .trace()
        .expect("the viewer has a trace");

    assert_eq!(wizard.form_resource, "frmPCBOnlyCompWizard");
    assert_eq!(design.form_resource, "PCBWizard");
    assert_ne!(wizard.form_resource, design.form_resource);
    assert!(viewer.form_resource.starts_with("(no recovered form"));
    assert_ne!(viewer.form_resource, "SchematicEditor");
}

#[test]
fn the_three_analysers_share_one_form_because_the_original_does() {
    // Choosing any of the three on the running original opens
    // TSignalAnalyzerWin; only the caption differs. Three windows naming
    // one form is right here, not a copy-paste fault.
    let signal = WindowKind::SignalAnalyzer.trace().expect("a trace");
    let spectrum = WindowKind::SpectrumAnalyzer.trace().expect("a trace");
    let network = WindowKind::NetworkAnalyzer.trace().expect("a trace");

    assert_eq!(signal.form_resource, spectrum.form_resource);
    assert_eq!(signal.form_resource, network.form_resource);
    assert_ne!(
        WindowKind::SignalAnalyzer.title(),
        WindowKind::SpectrumAnalyzer.title()
    );
    assert_ne!(
        WindowKind::SignalAnalyzer.title(),
        WindowKind::NetworkAnalyzer.title()
    );
}

#[test]
fn every_secondary_window_says_where_it_came_from() {
    for kind in WindowKind::ALL
        .into_iter()
        .filter(|kind| *kind != WindowKind::SchematicEditor)
    {
        let trace = kind.trace().expect("secondary window trace");

        // The form is the one thing every window has.
        assert!(!trace.form_resource.is_empty(), "{kind} names no form");
        // A photograph, where there is one, is one of ours.
        assert!(
            !trace.has_a_picture() || trace.screenshot.starts_with("screenshots/"),
            "{kind} names a picture from somewhere else"
        );
    }
}

#[test]
fn windows_without_verified_pictures_are_listed_explicitly() {
    let unphotographed: Vec<WindowKind> = WindowKind::ALL
        .into_iter()
        .filter(|kind| kind.trace().is_some_and(|trace| !trace.has_a_picture()))
        .collect();

    assert_eq!(
        unphotographed,
        [
            WindowKind::DcTransferAnalysis,
            WindowKind::MacroProperties,
            WindowKind::NetlistEditor
        ]
    );
}
