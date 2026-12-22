use std::io::Cursor;

use super::{
    PinKind, PinLayout, PowerGroup, comma_separated_field, parse_vendor_pin_list, shorten_middle,
};

#[test]
fn field_extractor_returns_final_and_empty_fields() {
    assert_eq!(comma_separated_field("1,CLK,INPUT", 3), "INPUT");
    assert_eq!(comma_separated_field("1,CLK", 2), "CLK");
    assert_eq!(comma_separated_field("", 1), "");
    assert_eq!(comma_separated_field("1", 2), "");
}

#[test]
fn parser_classifies_known_categories_and_ignores_unknown_categories() {
    let input =
        "1,A,INPUT\n2,B,INOUT\n3,C,BUFFER\n4,D,OUTPUT\n5,E,\n6,VCC,POWER\n7,GND,POWER\n8,X,NC\n";
    let mut layout = PinLayout::default();
    let summary = parse_vendor_pin_list(Cursor::new(input), &mut layout, |name| {
        if name == "VCC" {
            PowerGroup::First
        } else {
            PowerGroup::Second
        }
    })
    .expect("valid in-memory pin list");
    assert_eq!(summary.appended, 7);
    assert_eq!(summary.ignored, 1);
    assert_eq!(layout.input_group[0].kind, PinKind::Input);
    assert_eq!(layout.input_group[1].kind, PinKind::InOut);
    assert_eq!(layout.input_group[2].kind, PinKind::Buffer);
    assert_eq!(layout.output_group[0].kind, PinKind::Output);
    assert_eq!(layout.output_group[1].kind, PinKind::Buffer);
    assert_eq!(layout.first_power_group[0].name, "VCC");
    assert_eq!(layout.second_power_group[0].name, "GND");
}

#[test]
fn parser_appends_to_existing_layout() {
    let mut layout = PinLayout::default();
    parse_vendor_pin_list(Cursor::new("1,A,INPUT\n"), &mut layout, |_| {
        PowerGroup::First
    })
    .expect("first list");
    parse_vendor_pin_list(Cursor::new("2,B,INPUT\n"), &mut layout, |_| {
        PowerGroup::First
    })
    .expect("second list");
    assert_eq!(layout.input_group.len(), 2);
}

#[test]
fn middle_shortening_preserves_both_ends() {
    assert_eq!(shorten_middle("C:/vendor/pins.csv", 12), "C:/ve....csv");
    assert_eq!(shorten_middle("pins.csv", 12), "pins.csv");
}
