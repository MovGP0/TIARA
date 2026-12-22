use super::*;

#[derive(Default)]
struct TextProvider {
    requests: Vec<(u16, Option<u8>)>,
}

impl MapFaultTextProvider for TextProvider {
    fn load_text(&mut self, resource: u16) -> String {
        self.requests.push((resource, None));
        match resource {
            SWITCH_ON_TEXT_RESOURCE => "On".to_owned(),
            SWITCH_OFF_TEXT_RESOURCE => "Off".to_owned(),
            _ => String::new(),
        }
    }

    fn format_switch_label(&mut self, resource: u16, switch_number: u8) -> String {
        self.requests.push((resource, Some(switch_number)));
        format!("{switch_number}. switch")
    }
}

#[test]
fn form_create_builds_eight_localized_on_rows() {
    let mut text = TextProvider::default();

    let grid = create_fault_mapping_grid(&mut text);

    assert_eq!(
        grid.choice_labels,
        MapFaultChoiceLabels {
            on: "On".to_owned(),
            off: "Off".to_owned(),
        }
    );
    assert_eq!(grid.rows.len(), usize::from(SWITCH_COUNT));
    for (switch_number, row) in (1..=SWITCH_COUNT).zip(&grid.rows) {
        assert_eq!(row.switch_number, switch_number);
        assert_eq!(row.label, format!("{switch_number}. switch"));
        assert!(row.mapped_to_hardware);
    }
    assert_eq!(text.requests[0], (SWITCH_ON_TEXT_RESOURCE, None));
    assert_eq!(text.requests[1], (SWITCH_OFF_TEXT_RESOURCE, None));
    assert_eq!(text.requests.len(), usize::from(SWITCH_COUNT) + 2);
}
