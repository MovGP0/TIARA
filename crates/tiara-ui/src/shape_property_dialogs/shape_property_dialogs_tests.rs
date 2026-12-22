use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct PickerError;

struct Picker {
    result: Result<bool, PickerError>,
    calls: u32,
}

impl FontPicker for Picker {
    type Error = PickerError;

    fn execute(&mut self) -> Result<bool, Self::Error> {
        self.calls = self.calls.saturating_add(1);
        self.result
    }
}

#[derive(Default)]
struct ColorPort {
    loaded: Vec<ShapeCustomColorEntry>,
    choice: Option<ShapePinColorChoice>,
    choose_inputs: Vec<(u32, Vec<ShapeCustomColorEntry>)>,
    writes: Vec<(String, ShapeCustomColorEntry)>,
}

#[derive(Default)]
struct HintPort {
    size: HintSize,
    inputs: Vec<(i32, String)>,
}

impl PinPropertiesNameHintPort for HintPort {
    fn measure_hint(&mut self, maximum_width: i32, text: &str) -> Result<HintSize, String> {
        self.inputs.push((maximum_width, text.to_owned()));
        Ok(self.size)
    }
}

impl PinPropertiesColorPort for ColorPort {
    fn load_custom_colors(&mut self, section: &str) -> Result<Vec<ShapeCustomColorEntry>, String> {
        assert_eq!(section, COLOR_DIALOG_CUSTOM_COLORS_SECTION);
        Ok(self.loaded.clone())
    }

    fn choose_color(
        &mut self,
        current: u32,
        custom_colors: &[ShapeCustomColorEntry],
    ) -> Result<Option<ShapePinColorChoice>, String> {
        self.choose_inputs.push((current, custom_colors.to_vec()));
        Ok(self.choice.clone())
    }

    fn write_custom_color(
        &mut self,
        section: &str,
        entry: &ShapeCustomColorEntry,
    ) -> Result<(), String> {
        self.writes.push((section.to_owned(), entry.clone()));
        Ok(())
    }
}

fn text_value() -> ShapeTextValue {
    ShapeTextValue {
        text: "label".to_owned(),
        font: ShapeFontValue {
            family: "Arial".to_owned(),
            point_size: 10,
            style: FontStyle::Regular,
        },
    }
}

#[test]
fn font_picker_accept_and_cancel_results_are_both_ignored() {
    let original = text_value();
    for accepted in [false, true] {
        let mut window = TextPropertiesWindow::new(original.clone());
        let mut picker = Picker {
            result: Ok(accepted),
            calls: 0,
        };
        assert!(window.open_font_picker(&mut picker).is_ok());
        assert_eq!(picker.calls, 1);
        assert_eq!(window.working(), &original);
    }
}

#[test]
fn pending_font_request_executes_once_and_errors_propagate() {
    let mut window = TextPropertiesWindow::new(text_value());
    let _ = window.update(TextPropertiesMessage::FontPressed);
    let mut picker = Picker {
        result: Err(PickerError),
        calls: 0,
    };
    assert_eq!(
        window.run_pending_font_picker(&mut picker),
        Err(PickerError)
    );
    assert_eq!(picker.calls, 1);
    assert!(window.font_picker_requested());
}

#[test]
fn reader_uses_recovered_precedence_and_defaults_to_east() {
    let mut buttons = DirectionButtons::default();
    assert_eq!(buttons.selected_direction_code(), DirectionCode(0));
    buttons.down = [true, true, true, true];
    assert_eq!(buttons.selected_direction_code(), DirectionCode(3));
    buttons.down = [false, false, true, true];
    assert_eq!(buttons.selected_direction_code(), DirectionCode(1));
}

#[test]
fn set_if_changed_avoids_repeated_speed_button_setter_calls() {
    let mut buttons = DirectionButtons::default();
    assert!(buttons.set_button_if_changed(PinDirection::East, true));
    assert!(!buttons.set_button_if_changed(PinDirection::East, true));
    assert_eq!(buttons.setter_call_count(PinDirection::East), 1);
}

#[test]
fn direction_codes_select_one_button_and_unsupported_code_clears_all() {
    let mut buttons = DirectionButtons::default();
    for direction in PinDirection::ALL {
        buttons.apply_direction_code(DirectionCode(direction.code()));
        assert!(buttons.is_down(direction));
        assert!(
            PinDirection::ALL
                .into_iter()
                .filter(|candidate| *candidate != direction)
                .all(|candidate| !buttons.is_down(candidate))
        );
    }
    buttons.apply_direction_code(DirectionCode(99));
    assert!(
        PinDirection::ALL
            .into_iter()
            .all(|direction| !buttons.is_down(direction))
    );
}

#[test]
fn every_pin_direction_has_its_recovered_label() {
    assert_eq!(
        PinDirection::ALL.map(PinDirection::label),
        ["North", "East", "South", "West"]
    );
}

#[test]
fn click_router_ignores_other_sender_and_uses_speed_button_tag_low_byte() {
    let mut buttons = DirectionButtons::default();
    buttons.apply_direction_code(DirectionCode(0));
    assert!(!buttons.route_direction_click(DirectionSender::Other));
    assert_eq!(buttons.selected_direction_code(), DirectionCode(0));
    assert!(buttons.route_direction_click(DirectionSender::SpeedButton { tag: 0x103 }));
    assert_eq!(buttons.selected_direction_code(), DirectionCode(3));
    assert!(buttons.route_direction_click(DirectionSender::SpeedButton { tag: 0xff }));
    assert!(
        PinDirection::ALL
            .into_iter()
            .all(|direction| !buttons.is_down(direction))
    );
}

#[test]
fn pin_window_stages_direction_and_commits_only_after_accept() {
    let original = PinPropertiesValue {
        name: "PIN_A".to_owned(),
        direction: DirectionCode(2),
        name_color: 0x0012_3456,
    };
    let mut caller = original.clone();
    let mut window = PinPropertiesWindow::new(original.clone());
    let _ = window.update(PinPropertiesMessage::DirectionPressed(PinDirection::North));
    assert!(!window.commit_to(&mut caller));
    assert_eq!(caller, original);
    let _ = window.update(PinPropertiesMessage::Accept);
    assert!(window.commit_to(&mut caller));
    assert_eq!(caller.direction, DirectionCode(3));
}

#[test]
fn fun_017a2270_builds_the_configuration_path_and_attaches_the_preview() {
    let mut window = PinPropertiesWindow::new(PinPropertiesValue {
        name: "PIN_A".to_owned(),
        direction: DirectionCode(0),
        name_color: 0x0012_3456,
    });

    window.on_create(Path::new(r"C:\Tina"));

    assert_eq!(window.configuration_path(), Path::new(r"C:\Tina\tina.ini"));
    assert!(window.color_preview_attached());
}

#[test]
fn fun_017a2330_releases_configuration_and_preview_lifecycle_state() {
    let mut window = PinPropertiesWindow::new(PinPropertiesValue {
        name: "PIN_A".to_owned(),
        direction: DirectionCode(0),
        name_color: 0x0012_3456,
    });
    window.on_create(Path::new(r"C:\Tina"));

    window.on_destroy();

    assert!(window.configuration_path().as_os_str().is_empty());
    assert!(!window.color_preview_attached());
}

#[test]
fn fun_017a2370_invalidates_the_color_preview_on_every_name_key_down() {
    let mut window = PinPropertiesWindow::new(PinPropertiesValue {
        name: "PIN_A".to_owned(),
        direction: DirectionCode(0),
        name_color: 0x0012_3456,
    });
    window.on_create(Path::new(r"C:\Tina"));

    window.name_key_down();
    window.name_key_down();

    assert_eq!(window.color_preview_cache_generation(), 2);
    assert!(window.color_preview_attached());
}

#[test]
fn fun_017a2390_consumes_reserved_name_characters_and_places_the_hint() {
    let mut window = PinPropertiesWindow::new(PinPropertiesValue {
        name: "PIN_A".to_owned(),
        direction: DirectionCode(0),
        name_color: 0x0012_3456,
    });
    let mut port = HintPort {
        size: HintSize {
            width: 80,
            height: 24,
        },
        ..HintPort::default()
    };
    let expected = NameHintOverlay {
        text: "Pin-name syntax".to_owned(),
        bounds: ScreenBounds {
            left: 140,
            top: 180,
            right: 220,
            bottom: 204,
        },
        background_color: SYSTEM_INFORMATION_BACKGROUND,
    };

    for key in ['*', ',', ':'] {
        assert_eq!(
            window.name_key_press(
                key,
                ScreenBounds {
                    left: 20,
                    top: 30,
                    right: 120,
                    bottom: 70,
                },
                ScreenPoint { x: 110, y: 100 },
                1920,
                "Pin-name syntax",
                &mut port,
            ),
            Ok(NameKeyPressResult {
                remaining_key: None,
                overlay: Some(expected.clone()),
            })
        );
    }
    assert_eq!(window.active_name_hint(), Some(&expected));
    assert_eq!(port.inputs.len(), 3);
    assert_eq!(
        window.name_key_press(
            'A',
            ScreenBounds::default(),
            ScreenPoint::default(),
            1920,
            "Pin-name syntax",
            &mut port,
        ),
        Ok(NameKeyPressResult {
            remaining_key: Some('A'),
            overlay: None,
        })
    );
    assert_eq!(port.inputs.len(), 3);
}

#[test]
fn fun_017a2060_stages_color_and_persists_accepted_custom_entries() {
    let loaded = vec![ShapeCustomColorEntry {
        name: "ColorA".to_owned(),
        value: "255".to_owned(),
    }];
    let accepted = vec![
        ShapeCustomColorEntry {
            name: "ColorA".to_owned(),
            value: "65280".to_owned(),
        },
        ShapeCustomColorEntry {
            name: "ColorB".to_owned(),
            value: "16711680".to_owned(),
        },
    ];
    let mut port = ColorPort {
        loaded: loaded.clone(),
        choice: Some(ShapePinColorChoice {
            color: 0x0000_ff00,
            custom_colors: accepted.clone(),
        }),
        ..ColorPort::default()
    };
    let mut window = PinPropertiesWindow::new(PinPropertiesValue {
        name: "PIN_A".to_owned(),
        direction: DirectionCode(0),
        name_color: 0x0000_00ff,
    });
    let _ = window.update(PinPropertiesMessage::ColorPressed);

    assert_eq!(window.run_pending_name_color_picker(&mut port), Ok(true));

    assert_eq!(window.working().name_color, 0x0000_ff00);
    assert_eq!(port.choose_inputs, [(0x0000_00ff, loaded)]);
    assert_eq!(
        port.writes,
        accepted
            .into_iter()
            .map(|entry| (COLOR_DIALOG_CUSTOM_COLORS_SECTION.to_owned(), entry))
            .collect::<Vec<_>>()
    );

    port.choice = None;
    let _ = window.update(PinPropertiesMessage::ColorPressed);
    assert_eq!(window.run_pending_name_color_picker(&mut port), Ok(true));
    assert_eq!(window.working().name_color, 0x0000_ff00);
}
