use super::*;

mod tests {
    use super::*;

    #[derive(Debug, Default)]
    struct DropDownHost {
        blocked: bool,
        selection: i32,
        items: Vec<String>,
        typed: String,
        text: String,
        item_index: i32,
        inserted: Vec<i32>,
    }

    impl ComponentDropDownHost for DropDownHost {
        fn editing_blocked(&mut self) -> bool {
            self.blocked
        }

        fn resolve_selection(&mut self) -> i32 {
            self.selection
        }

        fn insert_component(&mut self, index: i32) {
            self.inserted.push(index);
        }
    }

    impl ComponentDropDownTextHost for DropDownHost {
        fn typed_text(&mut self) -> String {
            self.typed.clone()
        }

        fn find_item(&mut self, text: &str) -> i32 {
            self.items
                .iter()
                .position(|item| item == text)
                .map_or(NO_SELECTION, |index| {
                    i32::try_from(index).unwrap_or(NO_SELECTION)
                })
        }

        fn item_text(&mut self, index: i32) -> String {
            usize::try_from(index)
                .ok()
                .and_then(|index| self.items.get(index))
                .cloned()
                .unwrap_or_default()
        }

        fn set_text(&mut self, text: &str) {
            self.text = text.to_owned();
        }

        fn set_item_index(&mut self, index: i32) {
            self.item_index = index;
        }
    }

    fn drop_down_host() -> DropDownHost {
        DropDownHost {
            selection: 12,
            items: vec!["Resistor".to_owned(), "Capacitor".to_owned()],
            item_index: NO_SELECTION,
            ..DropDownHost::default()
        }
    }

    #[test]
    fn choosing_a_name_inserts_that_component() {
        let mut host = drop_down_host();

        assert!(drop_down_selection_changed(&mut host));

        assert_eq!(host.inserted, [12]);
    }

    #[test]
    fn a_selection_that_resolves_to_nothing_inserts_nothing() {
        let mut host = DropDownHost {
            selection: NO_SELECTION,
            ..drop_down_host()
        };

        assert!(!drop_down_selection_changed(&mut host));

        assert!(host.inserted.is_empty());
    }

    #[test]
    fn a_blocked_editor_never_resolves_the_selection() {
        let mut host = DropDownHost {
            blocked: true,
            ..drop_down_host()
        };

        assert!(!drop_down_selection_changed(&mut host));
        assert!(host.inserted.is_empty());
    }

    #[test]
    fn keys_other_than_return_pass_straight_through() {
        let mut host = drop_down_host();

        assert_eq!(
            drop_down_key_pressed(b'R'.into(), &mut host),
            u16::from(b'R')
        );
        assert!(host.inserted.is_empty());
        assert_eq!(host.item_index, NO_SELECTION);
    }

    #[test]
    fn return_commits_the_matching_item_and_swallows_the_key() {
        let mut host = DropDownHost {
            typed: "Capacitor".to_owned(),
            ..drop_down_host()
        };

        assert_eq!(drop_down_key_pressed(COMMIT_KEY, &mut host), CONSUMED_KEY);

        assert_eq!(host.item_index, 1);
        assert_eq!(host.text, "Capacitor");
        assert_eq!(host.inserted, [12]);
    }

    #[test]
    fn unmatched_text_falls_back_to_the_first_item() {
        let mut host = DropDownHost {
            typed: "Nonesuch".to_owned(),
            ..drop_down_host()
        };

        assert_eq!(drop_down_key_pressed(COMMIT_KEY, &mut host), CONSUMED_KEY);

        assert_eq!(host.item_index, 0);
        assert_eq!(host.text, "Resistor");
        assert_eq!(host.inserted, [12]);
    }

    #[test]
    fn a_column_past_the_last_part_draws_no_symbol() {
        let cell = part_cell(9, 12, false, 0, 4);

        assert_eq!(cell.part_index, None);
        assert!(!cell.highlighted);
    }

    #[test]
    fn mirroring_counts_the_columns_back_from_the_end() {
        assert_eq!(part_cell(0, 12, true, 0, 12).part_index, Some(11));
        assert_eq!(part_cell(11, 12, true, 0, 12).part_index, Some(0));
    }

    #[test]
    fn hot_track_lights_a_cell_up_without_pressing_it_in() {
        let hot = part_cell(2, 12, false, CELL_HOT_TRACK, 12);

        assert!(hot.highlighted);
        assert_eq!(hot.content_offset, 0);
        assert_eq!(hot.top_left_edge, BUTTON_HIGHLIGHT);
        assert_eq!(hot.bottom_right_edge, BUTTON_SHADOW);
    }

    #[test]
    fn selection_sinks_the_border_and_nudges_the_symbol() {
        let selected = part_cell(2, 12, false, CELL_SELECTED, 12);

        assert!(selected.highlighted);
        assert_eq!(selected.content_offset, 1);
        assert_eq!(selected.top_left_edge, BUTTON_SHADOW);
        assert_eq!(selected.bottom_right_edge, BUTTON_HIGHLIGHT);
    }

    #[test]
    fn an_idle_cell_keeps_the_plain_fill() {
        let idle = part_cell(2, 12, false, 0, 12);

        assert!(!idle.highlighted);
        assert_eq!(IDLE_CELL_FILL, 0x00EF_EFEF);
    }

    #[test]
    fn cells_share_their_dividing_line() {
        let bounds = part_cell_bounds(Rect {
            left: 10,
            top: 0,
            right: 42,
            bottom: 32,
        });

        assert_eq!(bounds.right, 41);
        assert_eq!(bounds.left, 10);
    }

    const STRIP: IconStrip = IconStrip {
        origin_x: 10,
        origin_y: 4,
        item_width: 16,
        item_height: 16,
        control_width: 200,
    };

    #[test]
    fn the_icon_strip_finds_the_item_under_a_point() {
        assert_eq!(STRIP.item_at(11, 5), Some(0));
        assert_eq!(STRIP.item_at(25, 12), Some(0));
        assert_eq!(STRIP.item_at(28, 12), Some(1));
    }

    #[test]
    fn a_point_in_the_gap_belongs_to_no_item() {
        assert_eq!(STRIP.item_at(26, 12), None);
        assert_eq!(STRIP.item_at(27, 12), None);
    }

    #[test]
    fn the_icon_strip_bounds_are_exclusive_on_every_side() {
        assert_eq!(STRIP.item_at(10, 12), None);
        assert_eq!(STRIP.item_at(11, 4), None);
        assert_eq!(STRIP.item_at(11, 20), None);
        assert_eq!(STRIP.item_at(190, 12), None);
    }

    #[test]
    fn strip_item_bounds_follow_the_stride() {
        assert_eq!(
            STRIP.item_bounds(2),
            Rect {
                left: 46,
                top: 4,
                right: 62,
                bottom: 20,
            }
        );
    }

    #[derive(Debug)]
    struct Hints {
        source: HintSource,
        cursor: (i32, i32),
        cell: (i32, i32),
        mirrored: bool,
        columns: i32,
        parts: i32,
    }

    impl Default for Hints {
        fn default() -> Self {
            Self {
                source: HintSource::PartGrid,
                cursor: (11, 12),
                cell: (2, 0),
                mirrored: false,
                columns: 12,
                parts: 12,
            }
        }
    }

    impl HintHost for Hints {
        fn hint_source(&mut self) -> HintSource {
            self.source
        }

        fn cursor_position(&mut self) -> (i32, i32) {
            self.cursor
        }

        fn grid_cell_at(&mut self, _x: i32, _y: i32) -> (i32, i32) {
            self.cell
        }

        fn mirrored(&mut self) -> bool {
            self.mirrored
        }

        fn grid_column_count(&mut self) -> i32 {
            self.columns
        }

        fn part_count(&mut self) -> i32 {
            self.parts
        }

        fn part_hint(&mut self, index: i32) -> String {
            format!("part {index}")
        }

        fn grid_cell_bounds(&mut self, column: i32, row: i32) -> Rect {
            Rect {
                left: column * 32,
                top: row * 32,
                right: column * 32 + 32,
                bottom: row * 32 + 32,
            }
        }

        fn icon_strip(&mut self) -> IconStrip {
            STRIP
        }

        fn icon_hint(&mut self, index: i32) -> String {
            format!("icon {index}")
        }
    }

    #[test]
    fn a_part_cell_hint_names_the_part_and_covers_only_that_cell() {
        let mut host = Hints::default();

        let decision = show_hint(&mut host);

        assert!(decision.can_show);
        assert_eq!(decision.text.as_deref(), Some("part 2"));
        assert_eq!(
            decision.cursor_rect,
            Some(Rect {
                left: 64,
                top: 0,
                right: 97,
                bottom: 33,
            })
        );
    }

    #[test]
    fn a_cell_past_the_last_part_suppresses_the_hint() {
        let mut host = Hints {
            parts: 2,
            ..Hints::default()
        };

        let decision = show_hint(&mut host);

        assert!(!decision.can_show);
        assert_eq!(decision.text, None);
    }

    #[test]
    fn a_mirrored_rack_hints_the_part_at_the_other_end() {
        let mut host = Hints {
            mirrored: true,
            ..Hints::default()
        };

        assert_eq!(show_hint(&mut host).text.as_deref(), Some("part 9"));
    }

    #[test]
    fn an_icon_strip_hint_names_the_item_and_nudges_the_hint_window() {
        let mut host = Hints {
            source: HintSource::IconStrip,
            cursor: (28, 12),
            ..Hints::default()
        };

        let decision = show_hint(&mut host);

        assert!(decision.can_show);
        assert_eq!(decision.text.as_deref(), Some("icon 1"));
        assert_eq!(decision.cursor_rect, Some(STRIP.item_bounds(1)));
        assert_eq!(decision.hint_offset_x, 31);
        assert_eq!(decision.hint_offset_y, -48);
    }

    #[test]
    fn a_point_between_icons_leaves_the_hint_untouched() {
        let mut host = Hints {
            source: HintSource::IconStrip,
            cursor: (26, 12),
            ..Hints::default()
        };

        let decision = show_hint(&mut host);

        assert!(decision.can_show);
        assert_eq!(decision.text, None);
        assert_eq!(decision.cursor_rect, None);
    }

    #[test]
    fn any_other_control_keeps_its_own_hint() {
        let mut host = Hints {
            source: HintSource::Other,
            ..Hints::default()
        };

        let decision = show_hint(&mut host);

        assert!(decision.can_show);
        assert_eq!(decision.text, None);
    }
}

mod pointer_tests {
    use super::*;

    #[derive(Debug, Default)]
    struct Pointer {
        refreshes: usize,
        left: i32,
        columns: i32,
        visible: i32,
        scrolled: Vec<i32>,
    }

    impl PartGridPointerHost for Pointer {
        fn refresh_rack(&mut self) {
            self.refreshes += 1;
        }

        fn left_column(&mut self) -> i32 {
            self.left
        }

        fn column_count(&mut self) -> i32 {
            self.columns
        }

        fn visible_columns(&mut self) -> i32 {
            self.visible
        }

        fn scroll_to_column(&mut self, column: i32) {
            self.scrolled.push(column);
        }
    }

    #[test]
    fn a_rack_scrolled_to_the_end_steps_back_one_column() {
        let mut host = Pointer {
            left: 6,
            columns: 10,
            visible: 4,
            ..Pointer::default()
        };

        assert!(part_grid_pressed(&mut host));

        assert_eq!(host.refreshes, 1);
        assert_eq!(host.scrolled, [3]);
    }

    #[test]
    fn a_rack_that_is_not_at_the_end_only_refreshes() {
        let mut host = Pointer {
            left: 2,
            columns: 10,
            visible: 4,
            ..Pointer::default()
        };

        assert!(!part_grid_pressed(&mut host));

        assert_eq!(host.refreshes, 1);
        assert!(host.scrolled.is_empty());
    }

    #[test]
    fn an_empty_rack_never_scrolls() {
        let mut host = Pointer::default();

        assert!(!part_grid_pressed(&mut host));
        assert!(host.scrolled.is_empty());
    }

    #[derive(Debug, Default)]
    struct Hover {
        hot: Option<i32>,
        redrawn: Vec<(i32, u8, Rect)>,
    }

    impl PartGridHoverHost for Hover {
        fn hot_column(&mut self) -> Option<i32> {
            self.hot
        }

        fn column_width(&mut self) -> i32 {
            32
        }

        fn row_height(&mut self) -> i32 {
            30
        }

        fn redraw_cell(&mut self, column: i32, state: u8, bounds: Rect) {
            self.redrawn.push((column, state, bounds));
        }
    }

    #[test]
    fn leaving_redraws_only_the_cell_the_pointer_was_over() {
        let mut host = Hover {
            hot: Some(3),
            ..Hover::default()
        };

        assert!(part_grid_left(&mut host));

        assert_eq!(
            host.redrawn,
            [(
                3,
                LEAVE_REDRAW_STATE,
                Rect {
                    left: 96,
                    top: 0,
                    right: 128,
                    bottom: 30,
                }
            )]
        );
    }

    #[test]
    fn leaving_a_rack_with_no_hot_cell_redraws_nothing() {
        let mut host = Hover::default();

        assert!(!part_grid_left(&mut host));
        assert!(host.redrawn.is_empty());
    }

    #[derive(Debug, Default)]
    struct Click {
        armed: bool,
        latches: usize,
    }

    impl PartGridClickHost for Click {
        fn command_armed(&mut self) -> bool {
            self.armed
        }

        fn latch_click(&mut self) {
            self.latches += 1;
        }
    }

    #[test]
    fn a_rack_click_latches_only_an_armed_command() {
        let mut armed = Click {
            armed: true,
            ..Click::default()
        };
        assert!(part_grid_clicked(&mut armed));
        assert_eq!(armed.latches, 1);

        let mut idle = Click::default();
        assert!(!part_grid_clicked(&mut idle));
        assert_eq!(idle.latches, 0);
    }
}
