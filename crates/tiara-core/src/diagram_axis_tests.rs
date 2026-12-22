use super::*;

mod tests {
    use super::*;

    fn close(left: f64, right: f64) -> bool {
        (left - right).abs() <= 1e-9 * right.abs().max(1.0)
    }

    #[test]
    fn only_one_code_means_a_logarithmic_axis() {
        assert_eq!(AxisScale::from_code(2), AxisScale::Logarithmic);
        for code in [0, 1, 3, 4, 255] {
            assert_eq!(AxisScale::from_code(code), AxisScale::Linear);
        }
    }

    #[test]
    fn the_recovered_masks_select_one_orientation_and_a_pair() {
        assert!(orientation_in(0, SINGLE_ORIENTATION));
        assert!(!orientation_in(1, SINGLE_ORIENTATION));

        assert!(orientation_in(1, PAIRED_ORIENTATIONS));
        assert!(orientation_in(2, PAIRED_ORIENTATIONS));
        assert!(!orientation_in(0, PAIRED_ORIENTATIONS));
        assert!(!orientation_in(3, PAIRED_ORIENTATIONS));
    }

    #[test]
    fn an_orientation_past_the_recovered_limit_matches_nothing() {
        for mask in [SINGLE_ORIENTATION, PAIRED_ORIENTATIONS, 0xff] {
            assert!(!orientation_in(8, mask));
            assert!(!orientation_in(200, mask));
        }
    }

    fn measured(crossing: AxisRange, computed: AxisRange) -> ExtentItem {
        ExtentItem {
            measured: true,
            stored: AxisRange::new(0.0, 0.0),
            crossing,
            computed,
        }
    }

    fn stored(range: AxisRange) -> ExtentItem {
        ExtentItem {
            measured: false,
            stored: range,
            crossing: AxisRange::new(0.0, 0.0),
            computed: AxisRange::new(0.0, 0.0),
        }
    }

    #[test]
    fn an_item_offers_a_different_range_by_the_way_the_axis_runs() {
        let item = measured(AxisRange::new(1.0, 2.0), AxisRange::new(10.0, 20.0));

        assert_eq!(item.source_for(1), Some(ExtentSource::Crossing));
        assert_eq!(item.source_for(2), Some(ExtentSource::Crossing));
        assert_eq!(item.source_for(0), Some(ExtentSource::Computed));
        assert_eq!(item.source_for(3), None);
    }

    #[test]
    fn an_item_that_only_stores_a_range_offers_it_to_one_orientation() {
        let item = stored(AxisRange::new(-5.0, 5.0));

        assert_eq!(item.source_for(0), Some(ExtentSource::Stored));
        assert_eq!(item.source_for(1), None);
        assert_eq!(item.source_for(2), None);
    }

    #[test]
    fn the_extent_is_the_union_of_every_contributing_item() {
        let items = [
            measured(AxisRange::new(1.0, 4.0), AxisRange::new(0.0, 0.0)),
            measured(AxisRange::new(-2.0, 3.0), AxisRange::new(0.0, 0.0)),
        ];

        assert_eq!(data_extent(&items, 1), Some(AxisRange::new(-2.0, 4.0)));
    }

    #[test]
    fn the_first_contributor_seeds_the_extent_rather_than_widening_an_empty_one() {
        // Every value is far from zero, so a zero-seeded scan would be wrong.
        let items = [measured(
            AxisRange::new(100.0, 200.0),
            AxisRange::new(0.0, 0.0),
        )];

        assert_eq!(data_extent(&items, 1), Some(AxisRange::new(100.0, 200.0)));
    }

    #[test]
    fn an_axis_whose_items_all_decline_has_no_extent_at_all() {
        let items = [measured(AxisRange::new(1.0, 4.0), AxisRange::new(2.0, 3.0))];

        assert_eq!(data_extent(&items, 3), None);
        assert_eq!(data_extent(&[], 0), None);
    }

    #[test]
    fn items_of_both_kinds_contribute_to_the_one_orientation_they_share() {
        let items = [
            stored(AxisRange::new(-1.0, 1.0)),
            measured(AxisRange::new(0.0, 0.0), AxisRange::new(5.0, 9.0)),
        ];

        assert_eq!(data_extent(&items, 0), Some(AxisRange::new(-1.0, 9.0)));
    }

    #[test]
    fn an_axis_already_showing_everything_does_not_zoom() {
        let range = AxisRange::new(0.0, 10.0);

        assert_eq!(
            zoom_out_step(range, AxisRange::new(2.0, 8.0), AxisScale::Linear),
            None
        );
        assert_eq!(zoom_out_step(range, range, AxisScale::Linear), None);
    }

    #[test]
    fn zooming_out_adds_a_quarter_at_each_end() {
        let step = zoom_out_step(
            AxisRange::new(0.0, 10.0),
            AxisRange::new(-100.0, 100.0),
            AxisScale::Linear,
        )
        .expect("it zooms");

        assert!(close(step.minimum, -2.5));
        assert!(close(step.maximum, 12.5));
    }

    #[test]
    fn zooming_out_settles_exactly_on_the_data_rather_than_overshooting() {
        let mut range = AxisRange::new(0.0, 10.0);
        let extent = AxisRange::new(-1.0, 11.0);

        while let Some(next) = zoom_out_step(range, extent, AxisScale::Linear) {
            range = next;
        }

        assert!(close(range.minimum, extent.minimum));
        assert!(close(range.maximum, extent.maximum));
    }

    #[test]
    fn a_logarithmic_axis_zooms_by_ratio() {
        let step = zoom_out_step(
            AxisRange::new(1.0, 100.0),
            AxisRange::new(1e-9, 1e9),
            AxisScale::Logarithmic,
        )
        .expect("it zooms");

        // Two decades, so a quarter is half a decade at each end.
        assert!(close(step.minimum, 10_f64.powf(-0.5)));
        assert!(close(step.maximum, 10_f64.powf(2.5)));
    }

    #[test]
    fn scrolling_moves_by_a_fraction_of_the_range_not_a_fixed_amount() {
        let wide = scroll_down(AxisRange::new(0.0, 100.0), -1e9, 10, AxisScale::Linear);
        let narrow = scroll_down(AxisRange::new(0.0, 10.0), -1e9, 10, AxisScale::Linear);

        assert!(close(wide.range.minimum, -10.0));
        assert!(close(narrow.range.minimum, -1.0));
        assert!(wide.moved && narrow.moved);
    }

    #[test]
    fn scrolling_keeps_the_width_when_it_meets_the_limit() {
        let step = scroll_down(AxisRange::new(1.0, 11.0), 0.0, 4, AxisScale::Linear);

        assert!(close(step.range.minimum, 0.0));
        assert!(close(step.range.span(), 10.0));
        assert!(step.moved);
    }

    #[test]
    fn scrolling_against_the_limit_reports_that_nothing_moved() {
        // The range already starts at the limit, so the clamp cancels the
        // step exactly.
        let step = scroll_down(AxisRange::new(0.0, 10.0), 0.0, 4, AxisScale::Linear);

        assert!(close(step.range.minimum, 0.0));
        assert!(close(step.range.maximum, 10.0));
        assert!(!step.moved);
    }

    #[test]
    fn a_logarithmic_scroll_keeps_the_ratio_when_it_meets_the_limit() {
        let step = scroll_down(AxisRange::new(1.0, 100.0), 0.1, 1, AxisScale::Logarithmic);

        assert!(close(step.range.minimum, 0.1));
        assert!(close(step.range.maximum, 10.0));
    }

    #[test]
    fn the_logarithmic_path_always_says_it_moved_even_when_it_did_not() {
        // Recovered asymmetry: only the linear path reports standing still.
        let step = scroll_down(AxisRange::new(1.0, 100.0), 1.0, 4, AxisScale::Logarithmic);

        assert!(close(step.range.minimum, 1.0));
        assert!(step.moved);
    }

    #[test]
    fn the_label_placements_cover_seven_of_the_eight_orientations() {
        for orientation in BEFORE_ORIENTATIONS {
            assert_eq!(label_placement(orientation), Some(LabelPlacement::Before));
        }
        for orientation in AFTER_ORIENTATIONS {
            assert_eq!(label_placement(orientation), Some(LabelPlacement::After));
        }

        assert_eq!(label_placement(3), None);
        assert_eq!(label_placement(8), None);
    }

    #[test]
    fn every_orientation_is_placed_at_most_once() {
        for orientation in BEFORE_ORIENTATIONS {
            assert!(!AFTER_ORIENTATIONS.contains(&orientation));
        }
    }

    #[test]
    fn a_label_before_the_point_ends_at_it_and_one_after_starts_past_it() {
        let anchor = LabelOrigin { x: 100, y: 50 };

        assert_eq!(
            label_origin(LabelPlacement::Before, anchor, 12, 16),
            LabelOrigin { x: 88, y: 50 }
        );
        assert_eq!(
            label_origin(LabelPlacement::After, anchor, 12, 16),
            LabelOrigin { x: 101, y: 66 }
        );
    }

    #[test]
    fn scrolling_up_mirrors_scrolling_down() {
        let range = AxisRange::new(0.0, 10.0);

        let up = scroll_up(range, 1e9, 10, AxisScale::Linear);
        let down = scroll_down(range, -1e9, 10, AxisScale::Linear);

        assert!(close(up.range.minimum, 1.0));
        assert!(close(down.range.minimum, -1.0));
        assert!(close(up.range.span(), down.range.span()));
    }

    #[test]
    fn scrolling_up_keeps_the_width_when_it_meets_the_upper_limit() {
        let step = scroll_up(AxisRange::new(0.0, 10.0), 12.0, 4, AxisScale::Linear);

        assert!(close(step.range.maximum, 12.0));
        assert!(close(step.range.span(), 10.0));
    }

    #[test]
    fn scrolling_against_the_upper_limit_reports_that_nothing_moved() {
        let step = scroll_up(AxisRange::new(0.0, 10.0), 10.0, 4, AxisScale::Linear);

        assert!(close(step.range.maximum, 10.0));
        assert!(!step.moved);
    }

    #[test]
    fn a_logarithmic_scroll_up_keeps_the_ratio_at_the_limit() {
        let step = scroll_up(
            AxisRange::new(1.0, 100.0),
            1000.0,
            1,
            AxisScale::Logarithmic,
        );

        assert!(close(step.range.maximum, 1000.0));
        assert!(close(step.range.minimum, 10.0));
    }

    #[test]
    fn the_two_limits_are_independent_of_one_another() {
        // Pinned at the top, free at the bottom.
        let range = AxisRange::new(5.0, 10.0);
        assert!(!scroll_up(range, 10.0, 4, AxisScale::Linear).moved);
        assert!(scroll_down(range, -100.0, 4, AxisScale::Linear).moved);
    }

    #[derive(Debug, Default)]
    struct Control {
        orientation: u8,
        moves: bool,
        scrolled: Option<ScrollDirection>,
        cleared: Option<LabelOrigin>,
        redrawn: bool,
    }

    impl ScrollControlHost for Control {
        fn orientation(&mut self) -> u8 {
            self.orientation
        }

        fn scroll(&mut self, direction: ScrollDirection) -> bool {
            self.scrolled = Some(direction);
            self.moves
        }

        fn sample_size(&mut self, direction: ScrollDirection) -> (i32, i32) {
            match direction {
                ScrollDirection::Up => (10, 12),
                ScrollDirection::Down => (20, 24),
            }
        }

        fn anchor(&mut self) -> LabelOrigin {
            LabelOrigin { x: 100, y: 50 }
        }

        fn clear_strip(&mut self, origin: LabelOrigin) {
            self.cleared = Some(origin);
        }

        fn redraw(&mut self) {
            self.redrawn = true;
        }
    }

    #[test]
    fn a_control_scrolls_then_repaints_the_strip() {
        let mut host = Control {
            orientation: 0,
            moves: true,
            ..Control::default()
        };

        assert!(scroll_control(&mut host, ScrollDirection::Up));
        assert_eq!(host.scrolled, Some(ScrollDirection::Up));
        assert_eq!(host.cleared, Some(LabelOrigin { x: 90, y: 50 }));
        assert!(host.redrawn);
    }

    #[test]
    fn each_direction_clears_a_strip_sized_for_its_own_arrow() {
        let mut up = Control {
            orientation: 1,
            moves: true,
            ..Control::default()
        };
        scroll_control(&mut up, ScrollDirection::Up);

        let mut down = Control {
            orientation: 1,
            moves: true,
            ..Control::default()
        };
        scroll_control(&mut down, ScrollDirection::Down);

        assert_ne!(up.cleared, down.cleared);
    }

    #[test]
    fn an_axis_that_did_not_move_is_left_alone() {
        let mut host = Control {
            orientation: 0,
            moves: false,
            ..Control::default()
        };

        assert!(!scroll_control(&mut host, ScrollDirection::Down));
        assert!(host.cleared.is_none());
        assert!(!host.redrawn);
    }

    #[test]
    fn an_orientation_with_no_placement_is_never_scrolled_at_all() {
        for orientation in [3, 8, 200] {
            let mut host = Control {
                orientation,
                moves: true,
                ..Control::default()
            };

            assert!(!scroll_control(&mut host, ScrollDirection::Up));
            assert_eq!(host.scrolled, None);
        }
    }
}

mod diagram_wide_tests {
    use super::*;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Visit {
        Primary(usize),
        Secondary(usize),
        Linked(usize),
    }

    #[derive(Debug, Default)]
    struct Diagram {
        primary: usize,
        secondary: usize,
        linked: Vec<usize>,
        visits: Vec<Visit>,
    }

    impl DiagramAxesHost for Diagram {
        fn primary_count(&mut self) -> usize {
            self.primary
        }

        fn secondary_count(&mut self) -> usize {
            self.secondary
        }

        fn linked_axis(&mut self, index: usize) -> bool {
            self.linked.contains(&index)
        }

        fn visit_primary(&mut self, index: usize) {
            self.visits.push(Visit::Primary(index));
        }

        fn visit_secondary(&mut self, index: usize) {
            self.visits.push(Visit::Secondary(index));
        }

        fn visit_linked(&mut self, index: usize) {
            self.visits.push(Visit::Linked(index));
        }
    }

    #[test]
    fn every_axis_of_both_collections_takes_one_step() {
        let mut host = Diagram {
            primary: 2,
            secondary: 2,
            ..Diagram::default()
        };

        zoom_all_axes(&mut host);

        assert_eq!(
            host.visits,
            [
                Visit::Primary(0),
                Visit::Primary(1),
                Visit::Secondary(0),
                Visit::Secondary(1),
            ]
        );
    }

    #[test]
    fn a_linked_axis_is_stepped_right_after_the_one_it_rides_on() {
        let mut host = Diagram {
            secondary: 3,
            linked: vec![1],
            ..Diagram::default()
        };

        zoom_all_axes(&mut host);

        assert_eq!(
            host.visits,
            [
                Visit::Secondary(0),
                Visit::Secondary(1),
                Visit::Linked(1),
                Visit::Secondary(2),
            ]
        );
    }

    #[test]
    fn a_diagram_with_no_axes_does_nothing() {
        let mut host = Diagram::default();
        zoom_all_axes(&mut host);

        assert!(host.visits.is_empty());
    }

    #[derive(Debug, Default)]
    struct Flags {
        primary: usize,
        secondary: usize,
        grid: usize,
        written: Vec<(&'static str, usize, bool)>,
    }

    impl DiagramFlagHost for Flags {
        fn primary_count(&mut self) -> usize {
            self.primary
        }

        fn secondary_count(&mut self) -> usize {
            self.secondary
        }

        fn grid_count(&mut self) -> usize {
            self.grid
        }

        fn set_primary(&mut self, index: usize, value: bool) {
            self.written.push(("primary", index, value));
        }

        fn set_secondary(&mut self, index: usize, value: bool) {
            self.written.push(("secondary", index, value));
        }

        fn set_grid(&mut self, index: usize, value: bool) {
            self.written.push(("grid", index, value));
        }
    }

    #[test]
    fn the_flag_reaches_all_three_collections() {
        let mut host = Flags {
            primary: 1,
            secondary: 1,
            grid: 2,
            ..Flags::default()
        };

        set_flag_on_all(&mut host, true);

        assert_eq!(
            host.written,
            [
                ("primary", 0, true),
                ("secondary", 0, true),
                ("grid", 0, true),
                ("grid", 1, true),
            ]
        );
    }

    #[test]
    fn nothing_is_skipped_so_the_diagram_cannot_end_up_half_set() {
        let mut host = Flags {
            primary: 3,
            secondary: 2,
            grid: 1,
            ..Flags::default()
        };

        set_flag_on_all(&mut host, false);

        assert_eq!(host.written.len(), 6);
        assert!(host.written.iter().all(|(_, _, value)| !value));
    }
}

mod diagram_offer_tests {
    use super::*;

    #[derive(Debug, Default)]
    struct Diagram {
        counts: [usize; 4],
        disabled: Vec<(usize, usize)>,
        linked: Vec<usize>,
        offered: Vec<(DiagramCollection, usize)>,
    }

    impl Diagram {
        const fn slot(collection: DiagramCollection) -> usize {
            match collection {
                DiagramCollection::Primary => 0,
                DiagramCollection::Secondary => 1,
                DiagramCollection::Linked => 2,
                DiagramCollection::Auxiliary => 3,
            }
        }
    }

    impl DiagramOfferHost for Diagram {
        fn count(&mut self, collection: DiagramCollection) -> usize {
            self.counts[Self::slot(collection)]
        }

        fn enabled(&mut self, collection: DiagramCollection, index: usize) -> bool {
            !self.disabled.contains(&(Self::slot(collection), index))
        }

        fn linked_axis(&mut self, index: usize) -> bool {
            self.linked.contains(&index)
        }

        fn offer(&mut self, collection: DiagramCollection, index: usize) {
            self.offered.push((collection, index));
        }
    }

    #[test]
    fn a_diagram_with_nothing_in_it_reports_that_nobody_took_the_subject() {
        let mut host = Diagram::default();

        assert!(!offer_to_enabled_items(&mut host));
        assert!(host.offered.is_empty());
    }

    #[test]
    fn every_enabled_item_of_every_collection_is_offered_the_subject() {
        let mut host = Diagram {
            counts: [1, 1, 0, 1],
            ..Diagram::default()
        };

        assert!(offer_to_enabled_items(&mut host));
        assert_eq!(
            host.offered,
            [
                (DiagramCollection::Primary, 0),
                (DiagramCollection::Secondary, 0),
                (DiagramCollection::Auxiliary, 0),
            ]
        );
    }

    #[test]
    fn a_disabled_item_is_passed_over_rather_than_offered_and_declining() {
        let mut host = Diagram {
            counts: [2, 0, 0, 0],
            disabled: vec![(0, 0)],
            ..Diagram::default()
        };

        assert!(offer_to_enabled_items(&mut host));
        assert_eq!(host.offered, [(DiagramCollection::Primary, 1)]);
    }

    #[test]
    fn a_diagram_whose_items_are_all_disabled_reports_that_nobody_took_it() {
        let mut host = Diagram {
            counts: [1, 1, 0, 1],
            disabled: vec![(0, 0), (1, 0), (3, 0)],
            ..Diagram::default()
        };

        assert!(!offer_to_enabled_items(&mut host));
        assert!(host.offered.is_empty());
    }

    #[test]
    fn a_linked_axis_is_offered_right_after_the_one_it_rides_on() {
        let mut host = Diagram {
            counts: [0, 2, 0, 0],
            linked: vec![0],
            ..Diagram::default()
        };

        offer_to_enabled_items(&mut host);

        assert_eq!(
            host.offered,
            [
                (DiagramCollection::Secondary, 0),
                (DiagramCollection::Linked, 0),
                (DiagramCollection::Secondary, 1),
            ]
        );
    }

    #[test]
    fn a_linked_axis_can_take_something_its_host_declined() {
        let mut host = Diagram {
            counts: [0, 1, 0, 0],
            disabled: vec![(1, 0)],
            linked: vec![0],
            ..Diagram::default()
        };

        assert!(offer_to_enabled_items(&mut host));
        assert_eq!(host.offered, [(DiagramCollection::Linked, 0)]);
    }
}

mod aspect_tests {
    use super::*;

    fn near(left: f64, right: f64) -> bool {
        (left - right).abs() <= 1e-9 * right.abs().max(1.0)
    }

    #[test]
    fn spans_within_a_factor_of_two_are_left_alone() {
        for secondary in [AxisRange::new(0.0, 10.0), AxisRange::new(0.0, 5.0)] {
            assert_eq!(
                equalise_spans(AxisRange::new(0.0, 10.0), secondary),
                AspectAdjustment::None
            );
        }
    }

    #[test]
    fn the_dead_zone_reaches_exactly_to_its_bounds() {
        assert_eq!(
            equalise_spans(AxisRange::new(0.0, 10.0), AxisRange::new(0.0, 5.0)),
            AspectAdjustment::None
        );
        assert_eq!(
            equalise_spans(AxisRange::new(0.0, 5.0), AxisRange::new(0.0, 10.0)),
            AspectAdjustment::None
        );
    }

    #[test]
    fn a_much_wider_first_axis_widens_the_second_to_match() {
        let adjusted = equalise_spans(AxisRange::new(0.0, 100.0), AxisRange::new(0.0, 10.0));

        let AspectAdjustment::WidenSecondary(range) = adjusted else {
            panic!("the second axis should widen")
        };
        assert!(near(range.span(), 100.0));
        assert!(near(range.minimum, -45.0));
        assert!(near(range.maximum, 55.0));
    }

    #[test]
    fn a_much_wider_second_axis_widens_the_first() {
        let adjusted = equalise_spans(AxisRange::new(0.0, 10.0), AxisRange::new(0.0, 100.0));

        let AspectAdjustment::WidenPrimary(range) = adjusted else {
            panic!("the first axis should widen")
        };
        assert!(near(range.span(), 100.0));
    }

    #[test]
    fn widening_keeps_the_range_centred_on_what_it_showed() {
        let range = AxisRange::new(10.0, 20.0);
        let widened = widened_to_match(range, 40.0);

        assert!(near(
            f64::midpoint(widened.minimum, widened.maximum),
            f64::midpoint(range.minimum, range.maximum)
        ));
        assert!(near(widened.span(), 40.0));
    }

    #[test]
    fn the_smaller_axis_grows_so_nothing_visible_stops_being_visible() {
        let secondary = AxisRange::new(0.0, 10.0);
        let AspectAdjustment::WidenSecondary(range) =
            equalise_spans(AxisRange::new(0.0, 100.0), secondary)
        else {
            panic!("the second axis should widen")
        };

        assert!(range.contains(secondary));
    }

    #[test]
    fn one_correction_is_enough_because_it_goes_all_the_way() {
        let primary = AxisRange::new(0.0, 100.0);
        let AspectAdjustment::WidenSecondary(secondary) =
            equalise_spans(primary, AxisRange::new(0.0, 1.0))
        else {
            panic!("the second axis should widen")
        };

        assert_eq!(equalise_spans(primary, secondary), AspectAdjustment::None);
    }

    #[derive(Debug, Default)]
    struct Diagram {
        linked: bool,
        primary: Option<AxisRange>,
        secondary: Option<AxisRange>,
        applied: Option<AspectAdjustment>,
    }

    impl AspectHost for Diagram {
        fn spans_are_linked(&mut self) -> bool {
            self.linked
        }

        fn primary_range(&mut self) -> AxisRange {
            self.primary.unwrap_or(AxisRange::new(0.0, 1.0))
        }

        fn secondary_range(&mut self) -> AxisRange {
            self.secondary.unwrap_or(AxisRange::new(0.0, 1.0))
        }

        fn apply(&mut self, adjustment: AspectAdjustment) {
            self.applied = Some(adjustment);
        }
    }

    #[test]
    fn a_diagram_that_does_not_link_its_spans_is_left_alone() {
        let mut host = Diagram {
            linked: false,
            primary: Some(AxisRange::new(0.0, 100.0)),
            secondary: Some(AxisRange::new(0.0, 1.0)),
            ..Diagram::default()
        };

        assert_eq!(keep_spans_in_proportion(&mut host), AspectAdjustment::None);
        assert!(host.applied.is_none());
    }

    #[test]
    fn nothing_is_applied_when_the_spans_are_already_in_proportion() {
        let mut host = Diagram {
            linked: true,
            primary: Some(AxisRange::new(0.0, 10.0)),
            secondary: Some(AxisRange::new(0.0, 10.0)),
            ..Diagram::default()
        };

        assert_eq!(keep_spans_in_proportion(&mut host), AspectAdjustment::None);
        assert!(host.applied.is_none());
    }

    #[test]
    fn a_drifted_diagram_has_its_adjustment_applied() {
        let mut host = Diagram {
            linked: true,
            primary: Some(AxisRange::new(0.0, 100.0)),
            secondary: Some(AxisRange::new(0.0, 10.0)),
            ..Diagram::default()
        };

        let adjustment = keep_spans_in_proportion(&mut host);

        assert!(matches!(adjustment, AspectAdjustment::WidenSecondary(_)));
        assert_eq!(host.applied, Some(adjustment));
    }
}

mod merge_tests {
    use super::*;

    #[test]
    fn only_two_of_the_diagrams_modes_allow_the_collapse() {
        assert!(mode_allows_merge(0));
        assert!(mode_allows_merge(2));

        for mode in [1, 3, 4, 5, 6, 7, 8, 200] {
            assert!(!mode_allows_merge(mode), "mode {mode}");
        }
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Step {
        EnableSecondary(usize),
        EnableAuxiliary(usize),
        ResetWindow,
        DropLinked,
        DropSecondary(usize),
        AdoptExtent,
        Relayout(usize),
        FreeGrid(usize),
        ClearGrids,
        BuildGrid(String),
    }

    #[derive(Debug, Default)]
    struct Diagram {
        allowed: bool,
        mode: u8,
        secondary: usize,
        auxiliary: usize,
        grids: usize,
        linked: bool,
        steps: Vec<Step>,
    }

    impl Diagram {
        fn ready() -> Self {
            Self {
                allowed: true,
                mode: 0,
                secondary: 3,
                auxiliary: 2,
                grids: 2,
                ..Self::default()
            }
        }
    }

    impl AxisMergeHost for Diagram {
        fn can_merge(&mut self) -> bool {
            self.allowed
        }

        fn mode(&mut self) -> u8 {
            self.mode
        }

        fn secondary_count(&mut self) -> usize {
            self.secondary
        }

        fn auxiliary_count(&mut self) -> usize {
            self.auxiliary
        }

        fn grid_count(&mut self) -> usize {
            self.grids
        }

        fn enable_secondary(&mut self, index: usize) {
            self.steps.push(Step::EnableSecondary(index));
        }

        fn enable_auxiliary(&mut self, index: usize) {
            self.steps.push(Step::EnableAuxiliary(index));
        }

        fn reset_window(&mut self) {
            self.steps.push(Step::ResetWindow);
        }

        fn first_has_linked_axis(&mut self) -> bool {
            self.linked
        }

        fn drop_linked_axis(&mut self) {
            self.linked = false;
            self.steps.push(Step::DropLinked);
        }

        fn drop_secondary(&mut self, index: usize) {
            self.secondary -= 1;
            self.steps.push(Step::DropSecondary(index));
        }

        fn adopt_combined_extent(&mut self) {
            self.steps.push(Step::AdoptExtent);
        }

        fn relayout_secondary(&mut self, index: usize) {
            self.steps.push(Step::Relayout(index));
        }

        fn free_grid_item(&mut self, index: usize) {
            self.steps.push(Step::FreeGrid(index));
        }

        fn clear_grids(&mut self) {
            self.grids = 0;
            self.steps.push(Step::ClearGrids);
        }

        fn build_grid(&mut self, name: &str) {
            self.grids = 1;
            self.steps.push(Step::BuildGrid(name.to_owned()));
        }
    }

    #[test]
    fn a_diagram_that_cannot_merge_is_untouched() {
        let mut host = Diagram {
            allowed: false,
            ..Diagram::ready()
        };

        assert!(!merge_to_single_axis(&mut host));
        assert!(host.steps.is_empty());
    }

    #[test]
    fn a_mode_that_does_not_allow_it_is_untouched_too() {
        let mut host = Diagram {
            mode: 1,
            ..Diagram::ready()
        };

        assert!(!merge_to_single_axis(&mut host));
        assert!(host.steps.is_empty());
    }

    #[test]
    fn everything_is_switched_back_on_before_any_axis_is_thrown_away() {
        let mut host = Diagram::ready();
        merge_to_single_axis(&mut host);

        let last_enable = host
            .steps
            .iter()
            .rposition(|step| matches!(step, Step::EnableSecondary(_) | Step::EnableAuxiliary(_)))
            .expect("things are enabled");
        let first_drop = host
            .steps
            .iter()
            .position(|step| matches!(step, Step::DropSecondary(_)))
            .expect("axes are dropped");

        assert!(last_enable < first_drop);
    }

    #[test]
    fn the_item_window_goes_back_to_the_top_before_the_list_shrinks() {
        let mut host = Diagram::ready();
        merge_to_single_axis(&mut host);

        let reset = host
            .steps
            .iter()
            .position(|step| *step == Step::ResetWindow)
            .expect("the window is reset");
        let first_drop = host
            .steps
            .iter()
            .position(|step| matches!(step, Step::DropSecondary(_)))
            .expect("axes are dropped");

        assert!(reset < first_drop);
    }

    #[test]
    fn axes_are_removed_one_at_a_time_always_at_the_same_index() {
        let mut host = Diagram::ready();
        merge_to_single_axis(&mut host);

        let drops: Vec<_> = host
            .steps
            .iter()
            .filter(|step| matches!(step, Step::DropSecondary(_)))
            .collect();
        assert_eq!(drops.len(), 2);
        assert!(
            drops
                .iter()
                .all(|step| **step == Step::DropSecondary(COLLAPSE_REMOVAL_INDEX))
        );
        assert_eq!(host.secondary, 1);
    }

    #[test]
    fn a_diagram_that_already_has_one_axis_drops_none() {
        let mut host = Diagram {
            secondary: 1,
            ..Diagram::ready()
        };

        assert!(merge_to_single_axis(&mut host));
        assert!(
            !host
                .steps
                .iter()
                .any(|step| matches!(step, Step::DropSecondary(_)))
        );
    }

    #[test]
    fn a_linked_axis_is_dropped_before_the_ordinary_ones() {
        let mut host = Diagram {
            linked: true,
            ..Diagram::ready()
        };
        merge_to_single_axis(&mut host);

        let linked = host
            .steps
            .iter()
            .position(|step| *step == Step::DropLinked)
            .expect("the linked axis is dropped");
        let first_drop = host
            .steps
            .iter()
            .position(|step| matches!(step, Step::DropSecondary(_)))
            .expect("axes are dropped");

        assert!(linked < first_drop);
    }

    #[test]
    fn the_surviving_axis_takes_the_extent_before_it_is_laid_out() {
        let mut host = Diagram::ready();
        merge_to_single_axis(&mut host);

        let adopted = host
            .steps
            .iter()
            .position(|step| *step == Step::AdoptExtent)
            .expect("the extent is adopted");
        let laid_out = host
            .steps
            .iter()
            .position(|step| matches!(step, Step::Relayout(_)))
            .expect("it is laid out");

        assert!(adopted < laid_out);
    }

    #[test]
    fn the_grid_is_rebuilt_rather_than_adjusted() {
        let mut host = Diagram::ready();
        merge_to_single_axis(&mut host);

        assert!(host.steps.contains(&Step::FreeGrid(0)));
        assert!(host.steps.contains(&Step::FreeGrid(1)));
        assert!(host.steps.contains(&Step::ClearGrids));
        assert_eq!(
            host.steps.last(),
            Some(&Step::BuildGrid(MERGED_GRID_NAME.to_owned()))
        );
        assert_eq!(host.grids, 1);
    }

    #[test]
    fn a_diagram_with_no_grids_still_gets_one() {
        let mut host = Diagram {
            grids: 0,
            ..Diagram::ready()
        };
        merge_to_single_axis(&mut host);

        assert!(!host.steps.contains(&Step::ClearGrids));
        assert_eq!(
            host.steps.last(),
            Some(&Step::BuildGrid(MERGED_GRID_NAME.to_owned()))
        );
    }
}

mod split_tests {
    use super::*;

    #[test]
    fn one_mode_allows_the_split_against_two_that_allow_the_collapse() {
        assert!(mode_allows_split(0));
        assert!(!mode_allows_split(2));

        // Mode 2 can be collapsed but not split.
        assert!(mode_allows_merge(2));
    }

    #[test]
    fn the_device_modes_that_hide_the_unit_are_the_recovered_pair() {
        assert!(device_mode_hides_unit(0));
        assert!(device_mode_hides_unit(3));

        for mode in [1, 2, 4, 5, 6, 7, 8] {
            assert!(!device_mode_hides_unit(mode), "mode {mode}");
        }
    }

    #[test]
    fn without_grouping_a_curve_moves_alone() {
        let units = [Some(1), Some(1), Some(2)];

        assert_eq!(curves_moving_together(&units, 0, false), [0]);
        assert_eq!(curves_moving_together(&units, 1, false), [1]);
    }

    #[test]
    fn grouping_takes_every_later_curve_sharing_the_unit() {
        let units = [Some(1), Some(2), Some(1), Some(1)];

        assert_eq!(curves_moving_together(&units, 0, true), [0, 2, 3]);
    }

    #[test]
    fn grouping_never_reaches_backwards() {
        let units = [Some(1), Some(1), Some(1)];

        assert_eq!(curves_moving_together(&units, 1, true), [1, 2]);
        assert_eq!(curves_moving_together(&units, 2, true), [2]);
    }

    #[test]
    fn a_curve_with_no_unit_never_joins_a_group() {
        let units = [None, None, Some(1)];

        // Not even another curve that also has none.
        assert_eq!(curves_moving_together(&units, 0, true), [0]);
    }

    #[test]
    fn a_unitless_curve_is_not_taken_along_by_one_that_has_a_unit() {
        let units = [Some(1), None, Some(1)];

        assert_eq!(curves_moving_together(&units, 0, true), [0, 2]);
    }

    #[test]
    fn the_covering_range_is_seeded_by_the_first_rather_than_by_zero() {
        let ranges = [AxisRange::new(100.0, 200.0), AxisRange::new(150.0, 300.0)];

        assert_eq!(range_covering(&ranges), Some(AxisRange::new(100.0, 300.0)));
        assert_eq!(range_covering(&[]), None);
    }

    #[derive(Debug, Clone, PartialEq)]
    enum Step {
        ResetWindow,
        Name(usize, String, bool),
        Colour(usize, usize),
        Move(usize, Vec<usize>),
        Range(usize, AxisRange),
    }

    #[derive(Debug)]
    struct Diagram {
        allowed: bool,
        mode: u8,
        curves: Vec<Vec<Option<u32>>>,
        names: Vec<Vec<String>>,
        hides_unit: bool,
        can_move: bool,
        steps: Vec<Step>,
    }

    impl Diagram {
        fn with(curves: Vec<Vec<Option<u32>>>, names: Vec<Vec<String>>) -> Self {
            Self {
                allowed: true,
                mode: 0,
                curves,
                names,
                hides_unit: false,
                can_move: true,
                steps: Vec::new(),
            }
        }
    }

    impl AxisSplitHost for Diagram {
        fn can_split(&mut self) -> bool {
            self.allowed
        }

        fn mode(&mut self) -> u8 {
            self.mode
        }

        fn reset_window(&mut self) {
            self.steps.push(Step::ResetWindow);
        }

        fn axis_count(&mut self) -> usize {
            self.curves.len()
        }

        fn curve_count(&mut self, axis: usize) -> usize {
            self.curves[axis].len()
        }

        fn curve_name(&mut self, axis: usize, curve: usize) -> String {
            self.names[axis].get(curve).cloned().unwrap_or_default()
        }

        fn resource_string(&mut self, id: u32) -> String {
            format!("res{id:#06x}")
        }

        fn curve_units(&mut self, axis: usize) -> Vec<Option<u32>> {
            self.curves[axis].clone()
        }

        fn device_hides_unit(&mut self, _axis: usize) -> bool {
            self.hides_unit
        }

        fn name_axis(&mut self, axis: usize, name: &str, with_unit: bool) {
            self.steps
                .push(Step::Name(axis, name.to_owned(), with_unit));
        }

        fn take_curve_colour(&mut self, axis: usize, curve: usize) {
            self.steps.push(Step::Colour(axis, curve));
        }

        fn move_curves_out(&mut self, axis: usize, curves: &[usize]) -> bool {
            self.steps.push(Step::Move(axis, curves.to_vec()));
            if !self.can_move {
                return false;
            }
            for index in curves.iter().rev() {
                self.curves[axis].remove(*index);
                if *index < self.names[axis].len() {
                    self.names[axis].remove(*index);
                }
            }
            true
        }

        fn curve_ranges(&mut self, axis: usize) -> Vec<AxisRange> {
            (0..self.curves[axis].len())
                .map(|index| {
                    let base = f64::from(u32::try_from(index).unwrap_or(u32::MAX));
                    AxisRange::new(base, base + 1.0)
                })
                .collect()
        }

        fn set_range_and_pin(&mut self, axis: usize, range: AxisRange) {
            self.steps.push(Step::Range(axis, range));
        }
    }

    #[test]
    fn a_diagram_that_cannot_split_is_untouched() {
        let mut host = Diagram {
            allowed: false,
            ..Diagram::with(
                vec![vec![Some(1), Some(2)]],
                vec![vec!["a".to_owned(), "b".to_owned()]],
            )
        };

        assert!(!split_to_one_axis_per_curve(&mut host, false));
        assert!(host.steps.is_empty());
    }

    #[test]
    fn a_mode_that_does_not_allow_it_is_untouched_too() {
        let mut host = Diagram {
            mode: 2,
            ..Diagram::with(
                vec![vec![Some(1), Some(2)]],
                vec![vec!["a".to_owned(), "b".to_owned()]],
            )
        };

        assert!(!split_to_one_axis_per_curve(&mut host, false));
        assert!(host.steps.is_empty());
    }

    #[test]
    fn an_axis_with_no_curves_is_passed_over() {
        let mut host = Diagram::with(vec![vec![]], vec![vec![]]);

        assert!(split_to_one_axis_per_curve(&mut host, false));
        assert_eq!(host.steps, [Step::ResetWindow]);
    }

    #[test]
    fn an_axis_takes_its_name_and_colour_from_the_curve_left_on_it() {
        let mut host = Diagram::with(vec![vec![Some(1)]], vec![vec!["Voltage".to_owned()]]);

        split_to_one_axis_per_curve(&mut host, false);

        assert!(
            host.steps
                .contains(&Step::Name(0, "Voltage".to_owned(), true))
        );
        assert!(host.steps.contains(&Step::Colour(0, 0)));
    }

    #[test]
    fn a_nameless_curve_falls_back_to_a_resource_string_and_takes_no_unit() {
        let mut host = Diagram::with(vec![vec![Some(1)]], vec![vec![String::new()]]);

        split_to_one_axis_per_curve(&mut host, false);

        assert!(
            host.steps
                .contains(&Step::Name(0, "res0x0820".to_owned(), false))
        );
        assert!(
            !host
                .steps
                .iter()
                .any(|step| matches!(step, Step::Colour(..)))
        );
    }

    #[test]
    fn a_device_that_hides_the_unit_still_names_the_axis() {
        let mut host = Diagram {
            hides_unit: true,
            ..Diagram::with(vec![vec![Some(1)]], vec![vec!["Voltage".to_owned()]])
        };

        split_to_one_axis_per_curve(&mut host, false);

        assert!(
            host.steps
                .contains(&Step::Name(0, "Voltage".to_owned(), false))
        );
    }

    #[test]
    fn curves_are_moved_off_one_at_a_time_until_one_is_left() {
        let mut host = Diagram::with(
            vec![vec![Some(1), Some(2), Some(3)]],
            vec![vec!["a".to_owned(), "b".to_owned(), "c".to_owned()]],
        );

        split_to_one_axis_per_curve(&mut host, false);

        let moves = host
            .steps
            .iter()
            .filter(|step| matches!(step, Step::Move(..)))
            .count();
        assert_eq!(moves, 2);
        assert_eq!(host.curves[0].len(), 1);
    }

    #[test]
    fn grouping_leaves_one_axis_per_unit_rather_than_one_per_curve() {
        let mut host = Diagram::with(
            vec![vec![Some(1), Some(2), Some(1)]],
            vec![vec!["a".to_owned(), "b".to_owned(), "c".to_owned()]],
        );

        split_to_one_axis_per_curve(&mut host, true);

        assert!(host.steps.contains(&Step::Move(0, vec![0, 2])));
        assert_eq!(host.curves[0], [Some(2)]);
    }

    #[test]
    fn nothing_moves_when_every_curve_would_move_together() {
        let mut host = Diagram::with(
            vec![vec![Some(1), Some(1)]],
            vec![vec!["a".to_owned(), "b".to_owned()]],
        );

        split_to_one_axis_per_curve(&mut host, true);

        assert!(!host.steps.iter().any(|step| matches!(step, Step::Move(..))));
        assert_eq!(host.curves[0].len(), 2);
    }

    #[test]
    fn a_split_axis_is_given_the_range_covering_what_is_left_on_it() {
        let mut host = Diagram::with(
            vec![vec![Some(1), Some(2)]],
            vec![vec!["a".to_owned(), "b".to_owned()]],
        );

        split_to_one_axis_per_curve(&mut host, false);

        assert!(
            host.steps
                .iter()
                .any(|step| matches!(step, Step::Range(0, _)))
        );
    }

    #[test]
    fn a_split_that_cannot_make_new_axes_gives_up_rather_than_looping() {
        let mut host = Diagram {
            can_move: false,
            ..Diagram::with(
                vec![vec![Some(1), Some(2), Some(3)]],
                vec![vec!["a".to_owned(), "b".to_owned(), "c".to_owned()]],
            )
        };

        assert!(split_to_one_axis_per_curve(&mut host, false));
        assert_eq!(host.curves[0].len(), 3);
    }
}
