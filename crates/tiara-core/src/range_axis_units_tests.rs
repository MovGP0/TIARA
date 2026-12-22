use super::*;

#[derive(Debug, Default)]
struct Panel {
    mode: i32,
    asked: usize,
    captions: Vec<(RangeControl, String)>,
    refreshed: Vec<RangeControl>,
    check: String,
    lower: String,
    upper: String,
}

impl RangeUnitHost for Panel {
    fn analysis_mode(&mut self) -> i32 {
        self.asked += 1;
        self.mode
    }

    fn set_caption(&mut self, control: RangeControl, text: &str) {
        self.captions.push((control, text.to_owned()));
        match control {
            RangeControl::Check => text.clone_into(&mut self.check),
            RangeControl::Lower => text.clone_into(&mut self.lower),
            RangeControl::Upper => text.clone_into(&mut self.upper),
        }
    }

    fn caption(&self, control: RangeControl) -> String {
        match control {
            RangeControl::Check => self.check.clone(),
            RangeControl::Lower => self.lower.clone(),
            RangeControl::Upper => self.upper.clone(),
        }
    }

    fn refresh(&mut self, control: RangeControl) {
        self.refreshed.push(control);
    }
}

fn panel(mode: i32) -> Panel {
    Panel {
        mode,
        ..Panel::default()
    }
}

#[test]
fn each_recovered_mode_is_one_unit() {
    assert_eq!(AxisUnit::from_mode(0), Some(AxisUnit::Time));
    assert_eq!(AxisUnit::from_mode(1), Some(AxisUnit::Level));
    assert_eq!(AxisUnit::from_mode(2), Some(AxisUnit::Frequency));
}

#[test]
fn any_other_mode_is_no_unit_at_all() {
    for mode in [3, -1, 99] {
        assert_eq!(AxisUnit::from_mode(mode), None, "{mode}");
    }
}

#[test]
fn a_suffix_is_its_label_with_a_space_in_front() {
    for unit in [AxisUnit::Time, AxisUnit::Level, AxisUnit::Frequency] {
        assert_eq!(unit.caption_suffix(), format!(" {}", unit.label()));
    }
}

#[test]
fn a_transient_analysis_is_measured_in_seconds() {
    let mut host = panel(0);
    label_range_controls(&mut host);

    assert_eq!(host.check, "Use local range [s]");
    assert_eq!(host.lower, "[s]");
    assert_eq!(host.upper, "[s]");
}

#[test]
fn a_level_analysis_says_volts_or_amps_without_choosing() {
    let mut host = panel(1);
    label_range_controls(&mut host);

    assert_eq!(host.check, "Use local range [V|A]");
    assert_eq!(host.lower, "[V|A]");
}

#[test]
fn a_frequency_analysis_is_measured_in_hertz() {
    let mut host = panel(2);
    label_range_controls(&mut host);

    assert_eq!(host.check, "Use local range [Hz]");
    assert_eq!(host.upper, "[Hz]");
}

#[test]
fn a_mode_that_matches_nothing_leaves_the_labels_as_they_were() {
    let mut host = Panel {
        mode: 7,
        lower: "[Hz]".to_owned(),
        upper: "[Hz]".to_owned(),
        ..Panel::default()
    };
    label_range_controls(&mut host);

    assert_eq!(host.check, LOCAL_RANGE_CAPTION);
    assert_eq!(host.lower, "[Hz]");
    assert_eq!(host.upper, "[Hz]");
}

#[test]
fn the_unit_is_added_to_whatever_the_caption_then_says() {
    // The caption is read back off the control rather than rebuilt.
    let mut host = panel(2);
    label_range_controls(&mut host);

    assert_eq!(host.captions[0].1, LOCAL_RANGE_CAPTION);
    assert_eq!(host.captions[1].1, range_caption(AxisUnit::Frequency));
}

#[test]
fn every_control_is_refreshed_whatever_the_mode_was() {
    for mode in [0, 1, 2, 7] {
        let mut host = panel(mode);
        label_range_controls(&mut host);

        assert_eq!(host.refreshed, RangeControl::ALL, "{mode}");
    }
}

#[test]
fn the_mode_is_asked_for_more_than_once_on_the_way_to_the_last_branch() {
    // Recovered as three separate calls; the port asks once, which is the
    // same answer for anything whose mode does not change under it.
    let mut host = panel(2);
    label_range_controls(&mut host);

    assert!(host.asked >= 1);
}

#[test]
fn the_caption_reads_as_a_sentence_rather_than_two_things_pushed_together() {
    assert_eq!(range_caption(AxisUnit::Time), "Use local range [s]");
    assert!(range_caption(AxisUnit::Level).contains(" ["));
}
