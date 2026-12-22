use super::*;

mod tests {
    use std::path::Path;

    use super::*;

    fn shape(name: &str, library: &str, pins: &[&str]) -> SchematicShape {
        SchematicShape::new(
            name,
            library,
            pins.iter().map(|pin| (*pin).to_owned()).collect(),
        )
    }

    fn sample_shapes() -> Vec<SchematicShape> {
        vec![
            shape("Two A", "A", &["1", "2"]),
            shape("Three A", "A", &["1", "2", "3"]),
            shape("Four B", "B", &["A", "B", "C", "D"]),
        ]
    }

    fn library_items() -> Vec<String> {
        vec![ALL_LIBRARIES.to_owned(), "A".to_owned(), "B".to_owned()]
    }

    #[test]
    fn the_first_library_entry_clears_the_filter_and_the_others_set_it() {
        let mut window = Window::new(sample_shapes());
        window.configure_mode(PortMode::S2P);
        window.set_pin_count_filter(2);

        window.choose_shape_library(1, &library_items());
        assert_eq!(window.library_filter.as_deref(), Some("A"));

        window.choose_shape_library(ALL_LIBRARIES_INDEX, &library_items());
        assert_eq!(window.library_filter, None);

        window.choose_shape_library(99, &library_items());
        assert_eq!(window.library_filter, None);
    }

    #[test]
    fn the_pin_filter_change_only_rebuilds_the_shape_list() {
        let mut window = Window::new(sample_shapes());
        window.configure_mode(PortMode::S2P);
        window.set_pin_count_filter(2);
        let before = window.visible_shape_indices.clone();

        window.apply_pin_filter_change();

        assert_eq!(window.visible_shape_indices, before);
        assert_eq!(window.readiness, Readiness::Blocked);
    }

    #[test]
    fn selecting_a_shape_rebuilds_the_pin_choices_and_clears_the_mapping() {
        let mut window = Window::new(sample_shapes());
        window.configure_mode(PortMode::S2P);
        window.set_pin_count_filter(2);
        window.set_mapping(0, "1".to_owned());

        window.rebuild_pin_choices(0);

        assert_eq!(window.pin_choices(), ["1".to_owned(), "2".to_owned()]);
        assert!(window.grid_values.iter().all(String::is_empty));
        assert!(window.cell_editor().is_none());
    }

    #[test]
    fn the_second_mode_entry_appends_the_recovered_ground_pin() {
        let mut window = Window::new(sample_shapes());
        window.configure_mode(PortMode::S2P);
        window.set_pin_count_filter(2);

        window.rebuild_pin_choices(GROUND_PIN_MODE_INDEX);

        assert_eq!(
            window.pin_choices(),
            ["1".to_owned(), "2".to_owned(), GROUND_PIN.to_owned()]
        );
    }

    #[test]
    fn a_shape_list_with_no_selection_leaves_the_pin_choices_empty() {
        let mut window = Window::new(Vec::new());
        window.configure_mode(PortMode::S2P);

        window.rebuild_pin_choices(0);

        assert!(window.pin_choices().is_empty());
    }

    #[test]
    fn selecting_a_mapping_cell_shows_the_combo_and_always_allows_the_click() {
        let mut window = Window::new(sample_shapes());
        window.configure_mode(PortMode::S2P);
        window.set_pin_count_filter(2);
        window.rebuild_pin_choices(0);

        assert!(window.begin_cell_edit(MAPPING_COLUMN, 1));

        assert_eq!(
            window.cell_editor(),
            Some(&CellEditor {
                row: 1,
                visible: true,
                selected_choice: Some(0),
            })
        );
    }

    #[test]
    fn the_header_row_and_other_columns_never_show_the_combo() {
        let mut window = Window::new(sample_shapes());
        window.configure_mode(PortMode::S2P);
        window.set_pin_count_filter(2);
        window.rebuild_pin_choices(0);

        assert!(window.begin_cell_edit(MAPPING_COLUMN, HEADER_ROW));
        assert!(window.cell_editor().is_none());
        assert!(window.begin_cell_edit(0, 1));
        assert!(window.cell_editor().is_none());
    }

    #[test]
    fn a_cell_value_outside_the_pin_list_leaves_the_combo_unselected() {
        let mut window = Window::new(sample_shapes());
        window.configure_mode(PortMode::S2P);
        window.set_pin_count_filter(2);
        window.rebuild_pin_choices(0);
        window.set_mapping(0, "2".to_owned());

        assert!(window.begin_cell_edit(MAPPING_COLUMN, 1));
        assert_eq!(
            window
                .cell_editor()
                .and_then(|editor| editor.selected_choice),
            Some(1)
        );

        window.set_mapping(0, "missing".to_owned());
        assert!(window.begin_cell_edit(MAPPING_COLUMN, 1));
        assert_eq!(
            window
                .cell_editor()
                .and_then(|editor| editor.selected_choice),
            None
        );
    }

    #[test]
    fn choosing_a_pin_writes_it_into_the_covered_cell_and_hides_the_combo() {
        let mut window = Window::new(sample_shapes());
        window.configure_mode(PortMode::S2P);
        window.set_pin_count_filter(2);
        window.rebuild_pin_choices(0);
        assert!(window.begin_cell_edit(MAPPING_COLUMN, 2));

        window.select_pin_choice(Some(1));
        assert!(window.commit_cell_edit());

        assert_eq!(window.grid_values[1], "2");
        assert!(window.cell_editor().is_none());
    }

    #[test]
    fn committing_without_an_open_editor_or_a_selection_writes_nothing() {
        let mut window = Window::new(sample_shapes());
        window.configure_mode(PortMode::S2P);
        window.set_pin_count_filter(2);
        window.rebuild_pin_choices(0);

        assert!(!window.commit_cell_edit());

        assert!(window.begin_cell_edit(MAPPING_COLUMN, 1));
        window.select_pin_choice(None);
        assert!(!window.commit_cell_edit());

        assert!(window.grid_values.iter().all(String::is_empty));
        assert!(window.cell_editor().is_none());
    }

    #[test]
    fn candidate_selection_uses_s8p_as_the_fallback() {
        let window = Window::new(sample_shapes());

        assert_eq!(
            candidate_for_selection(&window.candidates, 0).mode,
            PortMode::S1P
        );
        assert_eq!(
            candidate_for_selection(&window.candidates, 6).mode,
            PortMode::S7P
        );
        assert_eq!(
            candidate_for_selection(&window.candidates, 7).mode,
            PortMode::S8P
        );
        assert_eq!(
            candidate_for_selection(&window.candidates, 99).mode,
            PortMode::S8P
        );
    }

    #[test]
    fn mode_rebuilds_rows_and_pin_filters_without_clearing_loaded_state() {
        let mut window = Window::new(sample_shapes());
        window.load_state = LoadState::Loaded(PathBuf::from("old.s1p"));

        window.configure_mode(PortMode::S2P);
        assert_eq!(window.grid_values().len(), 4);
        assert_eq!(window.pin_count_choices(), [2, 3, 4]);
        assert!(window.pin_count_filter_enabled());
        assert!(
            window
                .available_pin_names()
                .contains(&GROUND_PIN.to_owned())
        );

        window.configure_mode(PortMode::S5P);
        assert_eq!(window.grid_values().len(), 5);
        assert_eq!(window.pin_count_choices(), [5]);
        assert!(!window.pin_count_filter_enabled());
        assert_eq!(
            window.load_state(),
            &LoadState::Loaded(PathBuf::from("old.s1p"))
        );
    }

    #[test]
    fn shape_refresh_filters_by_pin_count_and_library_and_clears_mappings() {
        let mut window = Window::new(sample_shapes());
        window.configure_mode(PortMode::S2P);
        window.set_pin_count_filter(4);
        assert_eq!(window.visible_shapes(), [&sample_shapes()[2]]);
        window.set_mapping(0, "A".to_owned());

        window.set_library_filter(Some("A".to_owned()));

        assert!(window.visible_shapes().is_empty());
        assert!(window.grid_values().iter().all(String::is_empty));
        assert_eq!(window.readiness(), Readiness::Blocked);
    }

    #[test]
    fn shape_mapping_preserves_ground_indexes_and_missing_pin_sentinel() {
        let shape = shape("Two", "A", &["P1", "P2"]);
        let mut candidate = SBlockCandidate::new(PortMode::S2P);
        let values = vec!["P2".to_owned(), GROUND_PIN.to_owned(), "unknown".to_owned()];

        apply_shape_and_pins(&shape, &values, &mut candidate);

        assert_eq!(candidate.shape, Some(shape));
        assert_eq!(
            candidate.terminal_mapping,
            [
                PinTarget::ShapePinIndex(1),
                PinTarget::Ground,
                PinTarget::ShapePinIndex(2),
            ]
        );
    }

    #[test]
    fn accepted_load_populates_the_active_candidate_and_enables_complete_grid() {
        let mut window = Window::new(sample_shapes());
        window.configure_mode(PortMode::S2P);
        for row in 0..window.grid_values().len() {
            window.set_mapping(row, "1".to_owned());
        }

        let result = window.load_text("network.s2p", "# HZ S RI R 50\n1 1 0 2 0 3 0 4 0\n");

        assert!(result.is_ok());
        assert_eq!(window.selected_candidate().parameters.port_count, 2);
        assert_eq!(window.readiness(), Readiness::Ready);
        assert_eq!(window.status_text(), "network.s2p");
    }

    #[test]
    fn accept_transfers_only_the_selected_mode_candidate() {
        let mut window = Window::new(sample_shapes());
        window.configure_mode(PortMode::S2P);
        for row in 0..window.grid_values().len() {
            window.set_mapping(row, "1".to_owned());
        }

        assert!(window.accept().is_ok());
        let candidate = window.into_accepted_candidate();

        assert!(candidate.is_some_and(|value| {
            value.mode == PortMode::S2P && value.terminal_mapping.len() == 4
        }));

        let cancelled = Window::new(sample_shapes()).into_accepted_candidate();
        assert!(cancelled.is_none());
    }

    #[test]
    fn load_message_requests_the_mode_specific_native_dialog() {
        let mut window = Window::new(sample_shapes());
        window.configure_mode(PortMode::S7P);

        let action = window
            .update(Message::Load)
            .unwrap_or_else(|error| panic!("unexpected update error: {error}"));

        assert_eq!(
            action,
            Action::LoadRequested(LoadRequest {
                mode: PortMode::S7P
            })
        );
        assert_eq!(PortMode::S7P.extension(), "s7p");
        assert_eq!(Path::new("network.s7p").extension(), Some("s7p".as_ref()));
    }

    #[test]
    fn update_routes_every_wizard_message() {
        let mut window = Window::new(sample_shapes());

        assert_eq!(
            window.update(Message::ModeSelected(PortMode::S2P)),
            Ok(Action::None)
        );
        assert_eq!(
            window.update(Message::LibrarySelected("A".to_owned())),
            Ok(Action::None)
        );
        assert_eq!(
            window.update(Message::LibrarySelected(ALL_LIBRARIES.to_owned())),
            Ok(Action::None)
        );
        assert_eq!(
            window.update(Message::PinCountSelected(2)),
            Ok(Action::None)
        );
        assert_eq!(
            window.update(Message::ShapeSelected(ShapeChoice {
                catalog_index: 0,
                label: "Two A".to_owned(),
            })),
            Ok(Action::None)
        );
        assert_eq!(
            window.update(Message::MappingSelected(0, "1".to_owned())),
            Ok(Action::None)
        );
        assert_eq!(window.update(Message::Idle), Ok(Action::None));
        assert_eq!(window.update(Message::NoOp), Ok(Action::None));
        assert_eq!(
            window.update(Message::Load),
            Ok(Action::LoadRequested(LoadRequest {
                mode: PortMode::S2P,
            }))
        );
        assert_eq!(window.update(Message::Accept), Ok(Action::Accepted));
        assert_eq!(window.update(Message::Cancel), Ok(Action::Cancelled));

        let mut empty = Window::new(Vec::new());
        assert_eq!(
            empty.update(Message::Accept),
            Err(AcceptError::ShapeUnavailable)
        );
    }

    #[test]
    fn every_port_mode_has_its_native_extension() {
        assert_eq!(
            PortMode::ALL.map(PortMode::extension),
            ["s1p", "s2p", "s3p", "s4p", "s5p", "s6p", "s7p", "s8p"]
        );
    }
}

mod create_and_draw_tests {
    use super::*;

    #[derive(Debug, Default)]
    struct Wizard {
        hidden: bool,
        width_read_before_hiding: Option<bool>,
    }

    impl BlockWizardCreateHost for Wizard {
        fn resolve_symbol_name(&mut self, symbol_id: u16) -> String {
            format!("SYM{symbol_id:03X}")
        }

        fn library_names(&mut self) -> Vec<String> {
            vec!["All".to_owned(), "Digital".to_owned()]
        }

        fn template_width(&mut self) -> i32 {
            self.width_read_before_hiding = Some(!self.hidden);
            240
        }

        fn hide_template(&mut self) {
            self.hidden = true;
        }

        fn port_name_field(&mut self) -> String {
            "IN1".to_owned()
        }

        fn block_caption(&mut self) -> String {
            "Block1".to_owned()
        }
    }

    #[test]
    fn the_palette_keeps_the_recovered_order_rather_than_sorting() {
        assert_eq!(
            PALETTE_SYMBOL_IDS,
            [0xAF, 0xAE, 0xB9, 0xBA, 0xBB, 0xBC, 0xBD, 0xC2]
        );
        // The first two run backwards, so the order is the palette's own.
        assert!(PALETTE_SYMBOL_IDS[0] > PALETTE_SYMBOL_IDS[1]);
    }

    #[test]
    fn every_palette_entry_takes_its_name_from_the_catalogue() {
        let mut host = Wizard::default();
        let created = create_block_wizard(&mut host);

        assert_eq!(created.palette.len(), PALETTE_SYMBOL_IDS.len());
        assert_eq!(created.palette[0].symbol_id, 0xAF);
        assert_eq!(created.palette[0].name, "SYM0AF");
        assert_eq!(created.palette[7].name, "SYM0C2");
    }

    #[test]
    fn the_template_is_measured_before_it_is_hidden() {
        let mut host = Wizard::default();
        let created = create_block_wizard(&mut host);

        assert_eq!(created.preview_width, 240);
        assert_eq!(host.width_read_before_hiding, Some(true));
        assert!(host.hidden);
    }

    #[test]
    fn the_starting_values_are_read_out_of_the_form_rather_than_set() {
        let mut host = Wizard::default();
        let created = create_block_wizard(&mut host);

        assert_eq!(created.port_name, "IN1");
        assert_eq!(created.caption, "Block1");
        assert_eq!(created.libraries, ["All", "Digital"]);
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Paint {
        Background(ItemRect),
        Text(ItemRect, String),
        Symbol(ItemRect, usize),
    }

    #[derive(Debug, Default)]
    struct Combo {
        selected: bool,
        items: Vec<String>,
        line_height: i32,
        paints: Vec<Paint>,
    }

    impl DeviceItemHost for Combo {
        fn fill_background(&mut self, rect: ItemRect) {
            self.paints.push(Paint::Background(rect));
        }

        fn device_selected(&mut self) -> bool {
            self.selected
        }

        fn item_text(&mut self, index: usize) -> String {
            self.items.get(index).cloned().unwrap_or_default()
        }

        fn line_height(&mut self) -> i32 {
            self.line_height
        }

        fn draw_text(&mut self, at: ItemRect, text: &str) {
            self.paints.push(Paint::Text(at, text.to_owned()));
        }

        fn draw_symbol(&mut self, at: ItemRect, index: usize) {
            self.paints.push(Paint::Symbol(at, index));
        }
    }

    fn combo() -> Combo {
        Combo {
            selected: true,
            items: vec!["7400".to_owned(), "7402".to_owned()],
            line_height: 14,
            paints: Vec::new(),
        }
    }

    #[test]
    fn an_item_draws_its_name_indented_and_its_symbol_raised() {
        let mut host = combo();
        let rect = ItemRect { left: 4, top: 20 };

        assert_eq!(
            draw_device_item(&mut host, rect, 1),
            DeviceItemDraw::Painted {
                text: "7402".to_owned(),
                text_at: ItemRect { left: 6, top: 20 },
                symbol_at: ItemRect { left: 4, top: 6 },
            }
        );
    }

    #[test]
    fn the_background_is_filled_before_anything_is_decided() {
        let mut host = Combo {
            selected: false,
            ..combo()
        };
        let rect = ItemRect { left: 4, top: 20 };

        assert_eq!(
            draw_device_item(&mut host, rect, 0),
            DeviceItemDraw::BackgroundOnly
        );
        assert_eq!(host.paints, [Paint::Background(rect)]);
    }

    #[test]
    fn an_unselected_list_leaves_every_entry_blank() {
        let mut host = Combo {
            selected: false,
            ..combo()
        };

        draw_device_item(&mut host, ItemRect::default(), 0);

        assert!(
            !host
                .paints
                .iter()
                .any(|paint| matches!(paint, Paint::Text(..) | Paint::Symbol(..)))
        );
    }

    #[test]
    fn the_background_comes_first_when_the_item_is_painted_too() {
        let mut host = combo();

        draw_device_item(&mut host, ItemRect { left: 0, top: 0 }, 0);

        assert!(matches!(host.paints.first(), Some(Paint::Background(_))));
        assert_eq!(host.paints.len(), 3);
    }
}
