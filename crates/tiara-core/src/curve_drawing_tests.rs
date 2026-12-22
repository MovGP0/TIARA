use super::*;

mod tests {
    use super::*;

    #[test]
    fn a_curve_needs_two_points_and_a_rectangle_with_both_dimensions() {
        assert!(curve_is_drawable(2, true, 100, 50));

        assert!(!curve_is_drawable(1, true, 100, 50));
        assert!(!curve_is_drawable(2, false, 100, 50));
        assert!(!curve_is_drawable(2, true, 0, 50));
        assert!(!curve_is_drawable(2, true, 100, 0));
    }

    #[test]
    fn an_undrawable_curve_takes_no_path_at_all() {
        assert_eq!(draw_path(1, true, 100, 50, true, true), DrawPath::Skipped);
    }

    #[test]
    fn a_crowded_curve_is_decimated_when_the_setting_allows_it() {
        // 100 pixels wide, 300 points: more than one point per half-pixel.
        assert_eq!(
            draw_path(300, true, 100, 50, true, true),
            DrawPath::Decimated
        );
    }

    #[test]
    fn a_curve_that_is_not_crowded_is_drawn_carefully_even_with_the_setting_on() {
        // Exactly two points per pixel is not yet more than two.
        assert_eq!(draw_path(200, true, 100, 50, true, true), DrawPath::Clipped);
        assert_eq!(
            draw_path(201, true, 100, 50, true, true),
            DrawPath::Decimated
        );
    }

    #[test]
    fn the_fast_path_needs_all_three_conditions() {
        for (allows, enabled) in [(false, true), (true, false), (false, false)] {
            assert_eq!(
                draw_path(10_000, true, 100, 50, allows, enabled),
                DrawPath::Clipped,
                "allows {allows}, enabled {enabled}"
            );
        }
    }

    #[test]
    fn a_selected_curve_is_drawn_red() {
        assert_eq!(
            curve_pen(0x00ff_0000, true, false).colour,
            SELECTED_CURVE_COLOUR
        );
    }

    #[test]
    fn an_ordinary_curve_keeps_its_own_colour() {
        assert_eq!(curve_pen(0x00ff_0000, false, false).colour, 0x00ff_0000);
    }

    #[test]
    fn the_monochrome_rule_wins_over_the_selection_one() {
        assert_eq!(
            curve_pen(0x00ff_0000, true, true).colour,
            MONOCHROME_CURVE_COLOUR
        );
        assert_eq!(
            curve_pen(0x00ff_0000, false, true).colour,
            MONOCHROME_CURVE_COLOUR
        );
    }

    #[test]
    fn the_selected_colour_is_red_in_the_recovered_byte_order() {
        assert_eq!(SELECTED_CURVE_COLOUR & 0x00_00ff, 0xff);
        assert_eq!(SELECTED_CURVE_COLOUR & 0xff_ff00, 0);
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Step {
        Begin,
        Draw,
    }

    #[derive(Debug, Default)]
    struct Object {
        content: bool,
        marked_before_asking: Option<bool>,
        marked: bool,
        steps: Vec<Step>,
    }

    impl SelfDrawingHost for Object {
        fn begin(&mut self) {
            self.marked = true;
            self.steps.push(Step::Begin);
        }

        fn has_content(&mut self) -> bool {
            self.marked_before_asking = Some(self.marked);
            self.content
        }

        fn draw(&mut self) {
            self.steps.push(Step::Draw);
        }
    }

    #[test]
    fn an_object_with_content_is_drawn() {
        let mut host = Object {
            content: true,
            ..Object::default()
        };

        assert!(draw_if_present(&mut host));
        assert_eq!(host.steps, [Step::Begin, Step::Draw]);
    }

    #[test]
    fn an_object_with_nothing_to_draw_is_still_marked() {
        let mut host = Object::default();

        assert!(!draw_if_present(&mut host));
        assert_eq!(host.steps, [Step::Begin]);
    }

    #[test]
    fn the_mark_comes_before_the_question_because_it_decides_the_answer() {
        let mut host = Object {
            content: true,
            ..Object::default()
        };
        draw_if_present(&mut host);

        assert_eq!(host.marked_before_asking, Some(true));
    }

    #[test]
    fn the_empty_response_is_an_answer_rather_than_an_absence() {
        assert_eq!(empty_response(), 0);
    }
}

mod raster_tests {
    use super::*;

    #[test]
    fn an_untouched_column_is_recognisable_by_its_own_sentinels() {
        let empty = ColumnSpan::empty();

        assert!(empty.is_empty());
        assert_eq!(empty.top, EMPTY_SPAN_TOP);
        assert_eq!(empty.bottom, EMPTY_SPAN_BOTTOM);
        assert_eq!(EMPTY_SPAN_TOP, -EMPTY_SPAN_BOTTOM);
    }

    #[test]
    fn the_first_row_put_into_a_column_wins_over_both_sentinels() {
        let mut column = ColumnSpan::empty();
        column.include(40);

        assert!(!column.is_empty());
        assert_eq!(
            column,
            ColumnSpan {
                top: 40,
                bottom: 40
            }
        );
    }

    #[test]
    fn a_column_grows_to_cover_every_row_put_into_it() {
        let mut column = ColumnSpan::empty();
        for row in [40, 10, 25, 90] {
            column.include(row);
        }

        assert_eq!(
            column,
            ColumnSpan {
                top: 10,
                bottom: 90
            }
        );
    }

    #[test]
    fn a_pen_of_no_width_has_no_profile() {
        assert!(pen_profile(0).is_empty());
        assert!(pen_profile(-5).is_empty());
    }

    #[test]
    fn the_profile_has_one_entry_per_column_the_pen_covers() {
        for width in [1, 2, 3, 8, 17] {
            assert_eq!(
                pen_profile(width).len(),
                usize::try_from(width).expect("a positive width"),
                "width {width}"
            );
        }
    }

    #[test]
    fn an_absurd_pen_width_is_narrowed_rather_than_refused() {
        assert_eq!(
            pen_profile(100_000).len(),
            usize::try_from(MAX_PEN_WIDTH).expect("a positive width")
        );
    }

    #[test]
    fn the_profile_is_widest_in_the_middle_and_narrows_to_its_edges() {
        let profile = pen_profile(9);
        let middle = profile.len() / 2;

        assert!(profile[middle] >= profile[0]);
        assert!(profile[middle] >= profile[profile.len() - 1]);
        assert!(profile[0] <= profile[1]);
    }

    #[test]
    fn the_profile_reaches_about_the_pens_own_width_at_its_centre() {
        let profile = pen_profile(10);
        let widest = profile.iter().copied().max().expect("a profile");

        assert!((9..=10).contains(&widest), "widest was {widest}");
    }

    #[test]
    fn an_empty_column_spreads_nothing_however_thick_the_pen() {
        let raw = vec![ColumnSpan::empty(); 5];
        let spread = spread_pen(&raw, 9);

        assert!(spread.iter().all(|column| column.is_empty()));
    }

    #[test]
    fn a_single_point_spreads_into_the_columns_the_pen_covers() {
        let mut raw = vec![ColumnSpan::empty(); 9];
        raw[4] = ColumnSpan {
            top: 50,
            bottom: 50,
        };

        let spread = spread_pen(&raw, 5);
        let touched = spread.iter().filter(|c| !c.is_empty()).count();

        assert!(touched > 1, "a thick pen should reach its neighbours");
        assert!(!spread[4].is_empty());
    }

    #[test]
    fn a_pen_of_no_width_leaves_the_columns_exactly_as_they_were() {
        let mut raw = vec![ColumnSpan::empty(); 3];
        raw[1] = ColumnSpan {
            top: 10,
            bottom: 20,
        };

        assert_eq!(spread_pen(&raw, 0), raw);
    }

    #[test]
    fn the_spread_never_reaches_outside_the_columns_there_are() {
        let mut raw = vec![ColumnSpan::empty(); 3];
        raw[0] = ColumnSpan {
            top: 10,
            bottom: 10,
        };
        raw[2] = ColumnSpan {
            top: 10,
            bottom: 10,
        };

        // Would reach well past both ends if it were not bounded.
        assert_eq!(spread_pen(&raw, 21).len(), 3);
    }

    #[test]
    fn a_span_entirely_outside_the_plot_is_dropped_rather_than_flattened() {
        let spans = [
            ColumnSpan {
                top: -50,
                bottom: -40,
            },
            ColumnSpan {
                top: 10,
                bottom: 20,
            },
            ColumnSpan {
                top: 500,
                bottom: 600,
            },
        ];

        let clipped = clip_columns(&spans, 0, 100);

        assert_eq!(clipped[0], None);
        assert_eq!(
            clipped[1],
            Some(ColumnSpan {
                top: 10,
                bottom: 20
            })
        );
        assert_eq!(clipped[2], None);
    }

    #[test]
    fn a_span_that_straddles_the_edge_is_cut_to_it() {
        let spans = [ColumnSpan {
            top: -10,
            bottom: 50,
        }];

        assert_eq!(
            clip_columns(&spans, 0, 100)[0],
            Some(ColumnSpan { top: 0, bottom: 50 })
        );
    }

    #[test]
    fn an_empty_column_clips_to_nothing() {
        assert_eq!(clip_columns(&[ColumnSpan::empty()], 0, 100)[0], None);
    }

    #[test]
    fn neighbouring_bars_that_already_meet_are_left_alone() {
        let raw = [
            ColumnSpan {
                top: 10,
                bottom: 20,
            },
            ColumnSpan {
                top: 21,
                bottom: 30,
            },
        ];
        let mut columns: Vec<_> = raw.iter().copied().map(Some).collect();
        let before = columns.clone();

        close_gaps(&mut columns, &raw);

        assert_eq!(columns, before);
    }

    #[test]
    fn a_gap_between_two_bars_is_split_between_them() {
        let raw = [
            ColumnSpan {
                top: 10,
                bottom: 20,
            },
            ColumnSpan {
                top: 60,
                bottom: 70,
            },
        ];
        let mut columns: Vec<_> = raw.iter().copied().map(Some).collect();

        close_gaps(&mut columns, &raw);

        let first = columns[0].expect("still drawn");
        let second = columns[1].expect("still drawn");

        // They now meet, and neither was stretched the whole way.
        assert_eq!(first.bottom + 1, second.top);
        assert!(first.bottom > 20);
        assert!(second.top < 60);
    }

    #[test]
    fn a_gap_the_other_way_round_is_closed_too() {
        let raw = [
            ColumnSpan {
                top: 60,
                bottom: 70,
            },
            ColumnSpan {
                top: 10,
                bottom: 20,
            },
        ];
        let mut columns: Vec<_> = raw.iter().copied().map(Some).collect();

        close_gaps(&mut columns, &raw);

        let first = columns[0].expect("still drawn");
        let second = columns[1].expect("still drawn");

        assert_eq!(second.bottom + 1, first.top);
    }

    #[test]
    fn a_gap_next_to_an_empty_column_is_left_open() {
        let raw = [
            ColumnSpan {
                top: 10,
                bottom: 20,
            },
            ColumnSpan::empty(),
            ColumnSpan {
                top: 60,
                bottom: 70,
            },
        ];
        let mut columns = vec![Some(raw[0]), None, Some(raw[2])];

        close_gaps(&mut columns, &raw);

        assert_eq!(columns[0], Some(raw[0]));
        assert_eq!(columns[2], Some(raw[2]));
    }

    #[derive(Debug, Default)]
    struct Canvas {
        bars: Vec<(i32, i32, i32)>,
    }

    impl ColumnDrawHost for Canvas {
        fn draw_column(&mut self, x: i32, top: i32, bottom_exclusive: i32) {
            self.bars.push((x, top, bottom_exclusive));
        }
    }

    #[test]
    fn one_bar_is_drawn_per_column_that_holds_anything() {
        let raw = vec![
            ColumnSpan {
                top: 10,
                bottom: 20,
            },
            ColumnSpan::empty(),
            ColumnSpan {
                top: 30,
                bottom: 31,
            },
        ];
        let mut host = Canvas::default();

        assert_eq!(draw_columns(&mut host, &raw, 0, 100, 0, 200), 2);
        assert_eq!(host.bars, [(100, 10, 21), (102, 30, 32)]);
    }

    #[test]
    fn the_bar_runs_one_past_its_bottom_row() {
        let raw = vec![ColumnSpan { top: 5, bottom: 5 }];
        let mut host = Canvas::default();

        draw_columns(&mut host, &raw, 0, 0, 0, 200);

        assert_eq!(host.bars, [(0, 5, 6)]);
    }

    #[test]
    fn a_curve_entirely_outside_the_plot_draws_nothing() {
        let raw = vec![
            ColumnSpan {
                top: 500,
                bottom: 600
            };
            4
        ];
        let mut host = Canvas::default();

        assert_eq!(draw_columns(&mut host, &raw, 0, 0, 0, 100), 0);
        assert!(host.bars.is_empty());
    }

    #[test]
    fn the_work_is_proportional_to_the_plots_width_not_the_data() {
        // However many points went in, there is at most one bar per column.
        let raw = vec![ColumnSpan { top: 0, bottom: 90 }; 7];
        let mut host = Canvas::default();

        assert_eq!(draw_columns(&mut host, &raw, 0, 0, 0, 100), 7);
    }
}
