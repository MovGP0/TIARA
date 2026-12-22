use super::{DelayMode, Message, NonlinearSolver, Window};
use iced::Element;
use tiara_core::advanced_analysis_options::AdvancedOptions;
use tiara_core::analysis_options::AnalysisOptions;

#[test]
fn view_builds_disabled_and_enabled_control_states() {
    let mut window = Window::new(AnalysisOptions::default(), AdvancedOptions::default());
    let _: Element<'_, Message> = window.view();

    window.synchronize_delay_mode(DelayMode::Always);
    window.synchronize_glitch_control(true);
    window.synchronize_nonlinear_solver(NonlinearSolver::PwlSearch);
    window.synchronize_acceleration_controls(true);
    window.rebuild_integration_orders(1);
    let _: Element<'_, Message> = window.view();
}

#[test]
fn advanced_dialog_keeps_its_iced_view_and_shared_parent_commit() {
    use crate::advanced_analysis_options::{Message as AdvancedMessage, Window as AdvancedWindow};

    let mut parent = Window::default();
    let mut child: AdvancedWindow = parent.advanced_options_window();
    let _: Element<'_, AdvancedMessage> = child.view();
    drop(child.update(AdvancedMessage::SubdivisionChanged("2".into())));
    drop(child.update(AdvancedMessage::Accept));
    assert!(parent.apply_advanced_options_dialog(&child));
    assert!(parent.advanced_options_modified());
    assert_eq!(
        parent
            .advanced_options_window()
            .working()
            .rollback_subdivision,
        2
    );
}
