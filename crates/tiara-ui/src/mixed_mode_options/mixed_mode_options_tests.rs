use super::*;

#[derive(Debug, Default)]
struct Host {
    errors: Vec<String>,
    lookups: Vec<u16>,
    help_contexts: Vec<u32>,
}

impl MixedOptionsHost for Host {
    fn show_error(&mut self, message: &str) {
        self.errors.push(message.to_owned());
    }

    fn localize(&mut self, message_id: u16) -> String {
        self.lookups.push(message_id);
        format!("message:{message_id:#06x}")
    }

    fn set_help_context(&mut self, context: u32) {
        self.help_contexts.push(context);
    }
}

#[test]
fn the_two_mode_rotations_are_exact_inverses_for_every_entry() {
    for mode in 0..CONTROL_MODE_COUNT {
        let index = control_index_for_mode(mode);
        assert!((0..3).contains(&index));
        assert_eq!(control_mode_for_index(index), mode);
    }
    assert_eq!(control_index_for_mode(0), 2);
    assert_eq!(control_index_for_mode(1), 0);
    assert_eq!(control_index_for_mode(2), 1);
}

#[test]
fn create_seeds_both_controls_and_sets_the_help_context() {
    let mut host = Host::default();

    let controls = create_mixed_options_controls(
        MixedModeSettings {
            end_time: 2.5,
            control_mode: 1,
        },
        &mut host,
    );

    assert!((controls.end_time - 2.5).abs() < f64::EPSILON);
    assert_eq!(controls.control_index, 0);
    assert_eq!(host.help_contexts, [HELP_CONTEXT]);
}

#[test]
fn an_edit_error_publishes_the_control_text_and_raises_the_latch() {
    let mut host = Host::default();
    let mut latch = ErrorLatch::default();

    report_end_time_edit_error(&mut latch, "Invalid number", &mut host);

    assert!(latch.raised);
    assert_eq!(latch.message, "Invalid number");
    assert_eq!(host.errors, ["Invalid number".to_owned()]);
    assert!(host.lookups.is_empty());
}

#[test]
fn the_close_query_consumes_one_raised_latch() {
    let mut latch = ErrorLatch {
        raised: true,
        message: "boom".to_owned(),
    };

    assert!(!query_mixed_options_close(&mut latch));
    assert!(query_mixed_options_close(&mut latch));
    assert!(query_mixed_options_close(&mut latch));
}

#[test]
fn accept_stores_the_marker_value_and_rotated_mode_for_a_positive_end_time() {
    let mut host = Host::default();
    let mut latch = ErrorLatch::default();
    let mut settings = MixedModeSettings {
        end_time: 1.0,
        control_mode: 0,
    };

    let accepted = accept_mixed_options(
        MixedOptionsControls {
            end_time: 4.0,
            control_index: 1,
        },
        &mut settings,
        &mut latch,
        &mut host,
    );

    assert_eq!(
        accepted,
        Some(AcceptedMixedOptions {
            marker: ACCEPTED_MARKER,
            end_time: 4.0,
            control_mode: 2,
        })
    );
    assert!(host.errors.is_empty());
    assert!(!latch.raised);
    assert_eq!(
        settings,
        MixedModeSettings {
            end_time: 1.0,
            control_mode: 0,
        }
    );
}

#[test]
fn a_non_positive_end_time_reports_the_localized_message_and_blocks_the_close() {
    for end_time in [0.0, -1.0] {
        let mut host = Host::default();
        let mut latch = ErrorLatch::default();
        let mut settings = MixedModeSettings::default();

        let accepted = accept_mixed_options(
            MixedOptionsControls {
                end_time,
                control_index: 0,
            },
            &mut settings,
            &mut latch,
            &mut host,
        );

        assert_eq!(accepted, None);
        assert_eq!(host.lookups, [NON_POSITIVE_END_TIME_MESSAGE_ID]);
        assert_eq!(
            host.errors,
            [format!("message:{NON_POSITIVE_END_TIME_MESSAGE_ID:#06x}")]
        );
        assert!(latch.raised);
        assert!(!query_mixed_options_close(&mut latch));
    }
}

#[test]
fn accept_is_skipped_while_an_earlier_edit_error_is_still_latched() {
    let mut host = Host::default();
    let mut latch = ErrorLatch::default();
    report_end_time_edit_error(&mut latch, "Invalid number", &mut host);

    let accepted = accept_mixed_options(
        MixedOptionsControls {
            end_time: 9.0,
            control_index: 2,
        },
        &mut MixedModeSettings::default(),
        &mut latch,
        &mut host,
    );

    assert_eq!(accepted, None);
    assert!(host.lookups.is_empty());
}
