use super::*;

mod tests {
    use super::*;

    fn prefix_of(value: f64) -> Result<SiPrefix, ValueOutOfBands> {
        choose_prefix(value).map(|(_, prefix)| prefix)
    }

    fn scaled(value: f64) -> f64 {
        choose_prefix(value).map_or(f64::NAN, |(scaled, _)| scaled)
    }

    #[test]
    fn a_value_already_in_range_keeps_itself_and_takes_no_prefix() {
        assert!((scaled(4.7) - 4.7).abs() < 1e-12);
        assert_eq!(prefix_of(4.7), Ok(SiPrefix::Unscaled));
        assert_eq!(SiPrefix::Unscaled.symbol(), "");
    }

    #[test]
    fn each_band_is_named_by_its_own_prefix() {
        // Taken from the middle of each band; the edges are their own story.
        let expected = [
            (5e-15, SiPrefix::Femto),
            (5e-12, SiPrefix::Pico),
            (5e-9, SiPrefix::Nano),
            (5e-6, SiPrefix::Micro),
            (5e-3, SiPrefix::Milli),
            (5.0, SiPrefix::Unscaled),
            (5e3, SiPrefix::Kilo),
            (5e6, SiPrefix::Mega),
            (5e9, SiPrefix::Giga),
        ];
        for (value, prefix) in expected {
            assert_eq!(prefix_of(value), Ok(prefix), "{value}");
        }
    }

    #[test]
    fn a_round_thousand_stays_in_the_band_below_it() {
        // Building the scales by repeated multiplication leaves each one a
        // hair above the power of ten it stands for, so the value that looks
        // like the start of a band sits just short of it. A measurement of
        // exactly one kilovolt is written as 1000 V.
        assert_eq!(prefix_of(1e3), Ok(SiPrefix::Unscaled));
        assert_eq!(prefix_of(1e6), Ok(SiPrefix::Kilo));
        assert_eq!(prefix_of(1e9), Ok(SiPrefix::Mega));
        assert_eq!(prefix_of(1e12), Ok(SiPrefix::Giga));
    }

    #[test]
    fn the_epsilon_moves_the_bottom_bands_edge_by_a_tenth_of_a_percent() {
        // Subtracting a fixed 1e-15 from an edge of 1e-12 is a real shift;
        // by the time the edges are large it is nothing at all. So the femto
        // band stops a thousandth short of pico and never reads above 999 f.
        assert_eq!(prefix_of(9.995e-13), Ok(SiPrefix::Pico));
        assert_eq!(prefix_of(9.985e-13), Ok(SiPrefix::Femto));
    }

    #[test]
    fn the_bands_tile_without_gaps_because_both_edges_move_together() {
        let scales = band_scales();
        for band in 0..scales.len() - 1 {
            // Spelled the way the search spells it, not the accurate way.
            #[allow(clippy::suboptimal_flops)]
            let upper = scales[band] * 1000.0 - 1e-15;
            let next_lower = scales[band + 1] - 1e-15;

            assert!((upper - next_lower).abs() < f64::EPSILON, "{band}");
        }
    }

    #[test]
    fn scaling_brings_a_value_into_the_readable_range() {
        assert!((scaled(4.7e-6) - 4.7).abs() < 1e-9);
        assert!((scaled(2.2e3) - 2.2).abs() < 1e-9);
    }

    #[test]
    fn the_top_band_reuses_the_band_below_its_prefix() {
        // The recovered defect: 2e12 is a thousand giga, not two giga.
        assert_eq!(prefix_of(2e12), Ok(SiPrefix::Giga));
        assert!((scaled(2e12) - 2.0).abs() < 1e-9);
        assert_eq!(SiPrefix::BANDS[8], SiPrefix::BANDS[9]);
    }

    #[test]
    fn the_sign_is_set_aside_for_the_search_and_put_back() {
        assert_eq!(prefix_of(-4.7e-6), Ok(SiPrefix::Micro));
        assert!((scaled(-4.7e-6) + 4.7).abs() < 1e-9);
    }

    #[test]
    fn zero_is_answered_without_searching_and_keeps_no_prefix() {
        let chosen = choose_prefix(0.0);

        assert_eq!(chosen.map(|(_, prefix)| prefix), Ok(SiPrefix::Unscaled));
        assert!(scaled(0.0).abs() < f64::EPSILON);
    }

    #[test]
    fn no_positive_value_is_ever_too_small_to_name() {
        // The epsilon pulls the bottom band's lower edge to exactly zero.
        for value in [1e-20, 1e-100, f64::MIN_POSITIVE] {
            assert_eq!(
                choose_prefix(value).map(|(_, prefix)| prefix),
                Ok(SiPrefix::Femto)
            );
        }
    }

    #[test]
    fn only_the_top_of_the_range_can_fail() {
        assert_eq!(choose_prefix(1e16), Err(ValueOutOfBands));
        assert_eq!(choose_prefix(-1e20), Err(ValueOutOfBands));
        // And only barely: the top edge is a hair above a thousand million
        // million, so that value itself is still nameable.
        assert_eq!(prefix_of(1e15), Ok(SiPrefix::Giga));
        assert_eq!(choose_prefix(f64::INFINITY), Err(ValueOutOfBands));
        assert_eq!(choose_prefix(f64::NAN), Err(ValueOutOfBands));
    }

    #[test]
    fn the_failure_is_reported_where_a_prefix_belongs() {
        assert_eq!(prefix_text(choose_prefix(1e16)), WRONG_INPUT_MESSAGE);
        assert_eq!(prefix_text(choose_prefix(4.7e-6)), "u");
    }

    #[test]
    fn the_bands_are_built_the_way_the_search_builds_them() {
        let scales = band_scales();

        assert_eq!(scales.len(), SiPrefix::BANDS.len());
        assert!((scales[0] - SMALLEST_BAND).abs() < f64::EPSILON);
        for window in scales.windows(2) {
            assert!((window[1] / window[0] - 1000.0).abs() < 1e-6);
        }
    }

    #[test]
    fn a_single_character_is_a_unit_already() {
        let vocabulary = UnitVocabulary::engineering();

        assert_eq!(base_unit("V", &vocabulary), "V");
        assert_eq!(base_unit("s", &vocabulary), "s");
        // Even one that would otherwise read as a prefix.
        assert_eq!(base_unit("m", &vocabulary), "m");
    }

    #[test]
    fn a_prefixed_unit_is_stripped_back_to_its_base() {
        let vocabulary = UnitVocabulary::engineering();

        assert_eq!(base_unit("mV", &vocabulary), "V");
        assert_eq!(base_unit("kOhm", &vocabulary), "Ohm");
        assert_eq!(base_unit("uF", &vocabulary), "F");
    }

    #[test]
    fn units_that_look_prefixed_are_recognised_whole() {
        let vocabulary = UnitVocabulary::engineering();

        assert_eq!(base_unit("Celsius", &vocabulary), "Celsius");
        assert_eq!(base_unit("deg", &vocabulary), "deg");
        assert_eq!(base_unit("dB", &vocabulary), "dB");
    }

    #[test]
    fn a_whole_unit_is_matched_from_the_front_rather_than_exactly() {
        let vocabulary = UnitVocabulary::engineering();

        assert_eq!(base_unit("degree", &vocabulary), "deg");
    }

    #[test]
    fn the_last_recognised_name_wins() {
        // Every name is tested and a later match overwrites an earlier one.
        let vocabulary = UnitVocabulary {
            prefix_symbols: &[],
            whole_units: &["ab", "abc"],
        };

        assert_eq!(base_unit("abcd", &vocabulary), "abc");

        let reversed = UnitVocabulary {
            prefix_symbols: &[],
            whole_units: &["abc", "ab"],
        };

        assert_eq!(base_unit("abcd", &reversed), "ab");
    }

    #[test]
    fn nothing_and_too_much_both_come_back_empty() {
        let vocabulary = UnitVocabulary::engineering();

        assert_eq!(base_unit("", &vocabulary), "");
        assert_eq!(base_unit("Ohm/Volt", &vocabulary), "");
    }

    #[test]
    fn an_unrecognised_unit_comes_back_empty_the_same_way() {
        let vocabulary = UnitVocabulary::engineering();

        assert_eq!(base_unit("Xyz", &vocabulary), "");
        assert_eq!(base_unit("Ohm", &vocabulary), "");
    }

    #[test]
    fn seven_characters_are_looked_at_and_eight_are_not() {
        let vocabulary = UnitVocabulary::engineering();

        assert_eq!(RECOVERED_WHOLE_UNIT.chars().count(), LONGEST_UNIT);
        assert_eq!(base_unit(RECOVERED_WHOLE_UNIT, &vocabulary), "Celsius");
        assert_eq!(base_unit("mCelsius", &vocabulary), "");
    }

    #[test]
    fn the_two_halves_are_inverses_over_every_prefix_the_chooser_emits() {
        let vocabulary = UnitVocabulary::engineering();
        for prefix in SiPrefix::BANDS {
            let unit = format!("{}V", prefix.symbol());

            assert_eq!(base_unit(&unit, &vocabulary), "V", "{unit}");
        }
    }

    #[test]
    fn the_recovered_stripper_knew_fewer_prefixes_than_this_one() {
        // Recorded because it is the one place the port knowingly differs.
        assert!(UnitVocabulary::engineering().prefix_symbols.len() > RECOVERED_PREFIX_COUNT);
    }
}

mod multiplier_tests {
    use super::*;

    #[test]
    fn each_prefix_multiplies_by_its_own_power_of_ten() {
        let expected = [
            (SiPrefix::Femto, 1e-15),
            (SiPrefix::Pico, 1e-12),
            (SiPrefix::Nano, 1e-9),
            (SiPrefix::Micro, 1e-6),
            (SiPrefix::Milli, 1e-3),
            (SiPrefix::Unscaled, 1.0),
            (SiPrefix::Kilo, 1e3),
            (SiPrefix::Mega, 1e6),
            (SiPrefix::Giga, 1e9),
        ];
        for (prefix, multiplier) in expected {
            assert!(
                (prefix.multiplier() - multiplier).abs() < f64::EPSILON * multiplier.abs(),
                "{prefix:?}"
            );
        }
    }

    #[test]
    fn the_two_recoveries_of_the_prefix_set_agree() {
        // The chooser's bands come from a search that starts at 1e-15 and
        // multiplies by a thousand; this table is eight separate doubles
        // compiled into a different function. Nothing forces them to match.
        let mut from_bands: Vec<SiPrefix> = SiPrefix::BANDS
            .into_iter()
            .filter(|prefix| *prefix != SiPrefix::Unscaled)
            .collect();
        from_bands.dedup();

        assert_eq!(from_bands, MULTIPLIER_PREFIXES.to_vec());
    }

    #[test]
    fn the_table_is_exact_where_the_bands_drift() {
        let scales = band_scales();

        // The chooser's unscaled band is not quite one.
        assert!((scales[5] - 1.0).abs() > 0.0);
        // The multiplier for the band below it is exactly a thousandth.
        assert!((SiPrefix::Milli.multiplier() - 1e-3).abs() < f64::EPSILON * 1e-3);
    }

    #[test]
    fn scaling_down_and_back_up_returns_very_nearly_the_value() {
        let (scaled, prefix) = choose_prefix(4.7e-6).expect("in range");
        let back = scaled * prefix.multiplier();

        assert!((back - 4.7e-6).abs() < 1e-20);
    }

    #[test]
    fn a_symbol_resolves_to_its_own_prefix() {
        for prefix in MULTIPLIER_PREFIXES {
            let symbol = prefix.symbol().chars().next().expect("a symbol");

            assert_eq!(SiPrefix::from_symbol(symbol), Some(prefix));
        }
    }

    #[test]
    fn milli_and_mega_are_told_apart_by_case_alone() {
        assert_eq!(SiPrefix::from_symbol('m'), Some(SiPrefix::Milli));
        assert_eq!(SiPrefix::from_symbol('M'), Some(SiPrefix::Mega));
    }

    #[test]
    fn the_unscaled_band_has_no_symbol_to_resolve() {
        assert!(!MULTIPLIER_PREFIXES.contains(&SiPrefix::Unscaled));
        assert_eq!(SiPrefix::from_symbol('x'), None);
    }

    #[test]
    fn a_prefixed_unit_multiplies_by_its_prefix() {
        assert!((multiplier_for_prefix("mV", &[]) - 1e-3).abs() < f64::EPSILON);
        assert!((multiplier_for_prefix("kOhm", &[]) - 1e3).abs() < 1e-9);
    }

    #[test]
    fn a_bare_unit_multiplies_by_one() {
        assert!((multiplier_for_prefix("V", &[]) - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn a_unit_too_long_to_look_at_multiplies_by_one() {
        assert!((multiplier_for_prefix("microvolt", &[]) - 1.0).abs() < f64::EPSILON);
        assert!((multiplier_for_prefix("", &[]) - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn an_unrecognised_first_character_multiplies_by_one() {
        // Where the recovered code returns whatever was on the stack.
        assert!((multiplier_for_prefix("Xy", &[]) - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn a_stand_in_for_a_missing_value_is_answered_before_anything_else() {
        let markers = [WRONG_INPUT_MESSAGE];

        assert!((multiplier_for_prefix(WRONG_INPUT_MESSAGE, &markers) - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn the_two_halves_of_a_prefixed_unit_come_apart_together() {
        let vocabulary = UnitVocabulary::engineering();

        assert_eq!(base_unit("mV", &vocabulary), "V");
        assert!((multiplier_for_prefix("mV", &[]) - 1e-3).abs() < f64::EPSILON);
    }
}

mod apply_tests {
    use super::*;

    fn close(left: f64, right: f64) -> bool {
        (left - right).abs() <= f64::EPSILON * right.abs().max(1.0)
    }

    #[test]
    fn a_prefixed_unit_scales_the_value_it_belongs_to() {
        assert!(close(apply_prefix(4.7, "mV", &[]), 4.7e-3));
        assert!(close(apply_prefix(2.2, "kOhm", &[]), 2.2e3));
        assert!(close(apply_prefix(1.0, "pF", &[]), 1e-12));
    }

    #[test]
    fn kilo_is_the_one_prefix_matched_without_regard_to_case() {
        assert!(close(apply_prefix(2.2, "KOhm", &[]), 2.2e3));
        // Its sibling compares exactly and so leaves this one alone.
        assert!(close(multiplier_for_prefix("KOhm", &[]), 1.0));
    }

    #[test]
    fn milli_and_mega_are_still_told_apart_by_case() {
        assert!(close(apply_prefix(1.0, "mV", &[]), 1e-3));
        assert!(close(apply_prefix(1.0, "MV", &[]), 1e6));
    }

    #[test]
    fn a_bare_unit_leaves_the_value_alone() {
        assert!(close(apply_prefix(4.7, "V", &[]), 4.7));
    }

    #[test]
    fn a_unit_too_long_to_look_at_leaves_it_alone() {
        assert!(close(apply_prefix(4.7, "microvolt", &[]), 4.7));
        assert!(close(apply_prefix(4.7, "", &[]), 4.7));
    }

    #[test]
    fn a_first_character_it_does_not_know_leaves_it_alone() {
        // Where the sibling returns whatever was on the stack, this is defined.
        assert!(close(apply_prefix(4.7, "Xy", &[]), 4.7));
    }

    #[test]
    fn a_stand_in_for_a_missing_value_leaves_it_alone() {
        let markers = [WRONG_INPUT_MESSAGE];

        assert!(close(apply_prefix(4.7, WRONG_INPUT_MESSAGE, &markers), 4.7));
    }

    #[test]
    fn scaling_agrees_with_the_multiplier_wherever_both_recognise_the_prefix() {
        for unit in ["fF", "pF", "nF", "uF", "mV", "kOhm", "MOhm", "GOhm"] {
            assert!(
                close(
                    apply_prefix(3.0, unit, &[]),
                    3.0 * multiplier_for_prefix(unit, &[])
                ),
                "{unit}"
            );
        }
    }

    #[test]
    fn a_negative_value_keeps_its_sign() {
        assert!(close(apply_prefix(-4.7, "mV", &[]), -4.7e-3));
    }
}
