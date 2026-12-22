use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WriteStep {
    Prepare,
    Count(usize),
    Primary(usize),
    Secondary(usize),
}

#[derive(Debug, Default)]
struct Writer {
    ready: bool,
    primary: usize,
    secondary: usize,
    steps: Vec<WriteStep>,
}

impl DiagramWriteHost for Writer {
    fn stream_ready(&mut self) -> bool {
        self.ready
    }

    fn prepare(&mut self) {
        self.steps.push(WriteStep::Prepare);
    }

    fn primary_count(&mut self) -> usize {
        self.primary
    }

    fn secondary_count(&mut self) -> usize {
        self.secondary
    }

    fn write_count(&mut self, total: usize) {
        self.steps.push(WriteStep::Count(total));
    }

    fn write_primary(&mut self, index: usize) {
        self.steps.push(WriteStep::Primary(index));
    }

    fn write_secondary(&mut self, index: usize) {
        self.steps.push(WriteStep::Secondary(index));
    }
}

#[test]
fn one_count_covers_both_collections() {
    let mut host = Writer {
        ready: true,
        primary: 2,
        secondary: 3,
        ..Writer::default()
    };

    assert_eq!(write_diagram(&mut host), Some(5));
    assert_eq!(
        host.steps
            .iter()
            .filter(|step| matches!(step, WriteStep::Count(_)))
            .count(),
        1
    );
    assert!(host.steps.contains(&WriteStep::Count(5)));
}

#[test]
fn the_diagram_is_brought_up_to_date_before_the_count_is_written() {
    let mut host = Writer {
        ready: true,
        primary: 1,
        ..Writer::default()
    };
    write_diagram(&mut host);

    assert_eq!(host.steps.first(), Some(&WriteStep::Prepare));
    assert_eq!(host.steps.get(1), Some(&WriteStep::Count(1)));
}

#[test]
fn the_first_collection_is_written_before_the_second() {
    let mut host = Writer {
        ready: true,
        primary: 1,
        secondary: 1,
        ..Writer::default()
    };
    write_diagram(&mut host);

    assert_eq!(
        host.steps,
        [
            WriteStep::Prepare,
            WriteStep::Count(2),
            WriteStep::Primary(0),
            WriteStep::Secondary(0),
        ]
    );
}

#[test]
fn a_stream_that_refuses_is_not_written_to_at_all() {
    let mut host = Writer::default();

    assert_eq!(write_diagram(&mut host), None);
    assert!(host.steps.is_empty());
}

#[test]
fn an_empty_diagram_still_writes_its_count() {
    let mut host = Writer {
        ready: true,
        ..Writer::default()
    };

    assert_eq!(write_diagram(&mut host), Some(0));
    assert!(host.steps.contains(&WriteStep::Count(0)));
}

#[test]
fn a_file_at_the_recovered_version_does_not_carry_the_settings() {
    assert!(!version_carries_axis_settings(AXIS_ADJUST_SETTINGS_VERSION));
    assert!(!version_carries_axis_settings(0));
    assert!(version_carries_axis_settings(
        AXIS_ADJUST_SETTINGS_VERSION + 1
    ));
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ReadStep {
    Clear,
    Construct(ReadItemKind),
    ClearFlag,
    Adopt,
    ApplySettings(String, String),
    Refresh,
    Default,
}

#[derive(Debug, Default)]
struct Reader {
    ready: bool,
    items: Vec<Option<(ReadItemKind, u16)>>,
    cursor: usize,
    no_current: bool,
    steps: Vec<ReadStep>,
}

impl DiagramReadHost for Reader {
    fn stream_ready(&mut self) -> bool {
        self.ready
    }

    fn clear_collections(&mut self) {
        self.steps.push(ReadStep::Clear);
    }

    fn read_count(&mut self) -> usize {
        self.items.len()
    }

    fn read_item_header(&mut self) -> Option<(ReadItemKind, u16)> {
        let item = self.items.get(self.cursor).copied().flatten();
        self.cursor += 1;
        item
    }

    fn construct_item(&mut self, kind: ReadItemKind) {
        self.steps.push(ReadStep::Construct(kind));
    }

    fn clear_item_flag(&mut self) {
        self.steps.push(ReadStep::ClearFlag);
    }

    fn adopt_principal(&mut self) {
        self.steps.push(ReadStep::Adopt);
    }

    fn apply_application_axis_settings(&mut self, x_setting: &str, y_setting: &str) {
        self.steps.push(ReadStep::ApplySettings(
            x_setting.to_owned(),
            y_setting.to_owned(),
        ));
    }

    fn refresh_collections(&mut self) {
        self.steps.push(ReadStep::Refresh);
    }

    fn has_no_current_item(&mut self) -> bool {
        self.no_current
    }

    fn adopt_default_item(&mut self) {
        self.steps.push(ReadStep::Default);
    }
}

#[test]
fn every_item_the_registry_knows_is_constructed() {
    let mut host = Reader {
        ready: true,
        items: vec![
            Some((ReadItemKind::Other, 0x30)),
            Some((ReadItemKind::DirectlyListed, 0x30)),
        ],
        ..Reader::default()
    };

    read_diagram(&mut host);

    assert!(
        host.steps
            .contains(&ReadStep::Construct(ReadItemKind::Other))
    );
    assert!(
        host.steps
            .contains(&ReadStep::Construct(ReadItemKind::DirectlyListed))
    );
}

#[test]
fn a_class_the_registry_does_not_know_is_passed_over_rather_than_aborting() {
    let mut host = Reader {
        ready: true,
        items: vec![None, Some((ReadItemKind::Other, 0x30))],
        ..Reader::default()
    };

    read_diagram(&mut host);

    // The item after the unknown one is still read.
    assert!(
        host.steps
            .contains(&ReadStep::Construct(ReadItemKind::Other))
    );
}

#[test]
fn an_old_file_takes_its_axis_settings_from_the_application() {
    let mut host = Reader {
        ready: true,
        items: vec![Some((ReadItemKind::Principal, 0x20))],
        ..Reader::default()
    };

    read_diagram(&mut host);

    assert!(host.steps.contains(&ReadStep::ApplySettings(
        "AdjustXAxes".to_owned(),
        "AdjustYAxes".to_owned()
    )));
}

#[test]
fn a_new_enough_file_carries_them_itself() {
    let mut host = Reader {
        ready: true,
        items: vec![Some((ReadItemKind::Principal, 0x22))],
        ..Reader::default()
    };

    read_diagram(&mut host);

    assert!(
        !host
            .steps
            .iter()
            .any(|step| matches!(step, ReadStep::ApplySettings(..)))
    );
    assert!(host.steps.contains(&ReadStep::Adopt));
}

#[test]
fn only_the_one_class_has_its_flag_cleared() {
    let mut host = Reader {
        ready: true,
        items: vec![
            Some((ReadItemKind::FlagCleared, 0x30)),
            Some((ReadItemKind::Other, 0x30)),
        ],
        ..Reader::default()
    };

    read_diagram(&mut host);

    assert_eq!(
        host.steps
            .iter()
            .filter(|step| **step == ReadStep::ClearFlag)
            .count(),
        1
    );
}

#[test]
fn a_refused_stream_still_refreshes_and_still_gets_a_default_item() {
    let mut host = Reader {
        ready: false,
        no_current: true,
        ..Reader::default()
    };

    read_diagram(&mut host);

    assert_eq!(host.steps, [ReadStep::Refresh, ReadStep::Default]);
}

#[test]
fn a_diagram_that_named_a_current_item_keeps_it() {
    let mut host = Reader {
        ready: true,
        no_current: false,
        ..Reader::default()
    };

    read_diagram(&mut host);

    assert!(!host.steps.contains(&ReadStep::Default));
}

#[test]
fn a_read_reports_how_many_items_the_stream_named() {
    let mut host = Reader {
        ready: true,
        items: vec![Some((ReadItemKind::Other, 0x30)), None],
        ..Reader::default()
    };

    assert_eq!(read_diagram(&mut host), Some(2));
}

#[test]
fn a_refused_stream_reports_nothing_read() {
    let mut host = Reader::default();

    assert_eq!(read_diagram(&mut host), None);
}

#[test]
fn the_collections_are_cleared_before_anything_is_read_into_them() {
    let mut host = Reader {
        ready: true,
        items: vec![Some((ReadItemKind::Other, 0x30))],
        ..Reader::default()
    };

    read_diagram(&mut host);

    assert_eq!(host.steps.first(), Some(&ReadStep::Clear));
}
