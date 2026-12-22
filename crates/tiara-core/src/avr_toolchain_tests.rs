use super::*;

#[test]
fn four_tools_are_looked_for_and_all_of_them_are_named() {
    assert_eq!(TOOLS.len(), 4);
    for tool in TOOLS {
        assert!(tool.starts_with("avr-"), "{tool}");
        // The recovered names are lower case exactly.
        assert_eq!(&tool[tool.len() - 4..], ".exe", "{tool}");
    }
}

#[test]
fn a_board_name_is_turned_into_the_part_it_carries() {
    assert_eq!(settle_part("wifi"), "atmega328p");
}

#[test]
fn and_one_part_name_is_turned_into_another() {
    assert_eq!(settle_part("atmega328p_32"), "atmega328p");
}

#[test]
fn a_name_that_is_neither_is_left_alone() {
    assert_eq!(settle_part("attiny85"), "attiny85");
    assert_eq!(settle_part(""), "");
}

#[test]
fn the_two_replacements_are_tested_one_after_the_other() {
    // The second runs on whatever the first left behind, so the order is
    // part of the behaviour.
    assert_eq!(PART_ALIASES.len(), 2);
    assert_eq!(PART_ALIASES[0].1, PART_ALIASES[1].1);
}

#[test]
fn the_family_word_is_looked_for_anywhere_in_the_name() {
    // Which is what lets a part called atmega328p be recognised at all,
    // since the word sits three characters in.
    assert_eq!(pack_for("atmega328p"), Some("ATmega_DFP\\"));
    assert!(!"atmega328p".starts_with("mega"));
}

#[test]
fn a_small_part_chooses_the_other_pack() {
    assert_eq!(pack_for("attiny85"), Some("ATtiny_DFP\\"));
}

#[test]
fn a_name_holding_neither_word_chooses_nothing() {
    assert_eq!(pack_for("at90can128"), None);
    assert_eq!(pack_for(""), None);
}

#[test]
fn a_name_holding_both_words_is_answered_with_the_second() {
    // Both searches run and neither stops the other, so the second simply
    // overwrites the first.
    assert!(both_words_match("attiny_megasomething"));
    assert_eq!(pack_for("attiny_megasomething"), Some("ATmega_DFP\\"));
}

#[test]
fn and_nothing_complains_when_that_happens() {
    // The only complaint is for a name that matched nothing at all.
    assert!(pack_for("attiny_megasomething").is_some());
}

#[test]
fn an_ordinary_name_matches_only_one_word() {
    assert!(!both_words_match("atmega328p"));
    assert!(!both_words_match("attiny85"));
}

#[test]
fn the_two_packs_are_named_differently_from_the_words_that_choose_them() {
    for (_, word, pack) in FAMILY_PACKS {
        assert!(!pack.starts_with(word), "{word} {pack}");
        assert!(pack.to_lowercase().contains(word), "{word} {pack}");
    }
}

#[test]
fn four_checks_on_the_installation_produce_three_distinct_messages() {
    let mut distinct = PATH_REFUSALS.to_vec();
    distinct.sort_unstable();
    distinct.dedup();

    assert_eq!(PATH_REFUSALS.len(), 4);
    assert_eq!(distinct.len(), 3);
}

#[test]
fn and_one_of_the_three_cannot_say_which_check_produced_it() {
    assert_eq!(ambiguous_refusals(), ["Invalid Atmel Studio path"]);
}

#[test]
fn the_other_two_are_told_apart_by_a_word_in_brackets() {
    let bracketed: Vec<&str> = PATH_REFUSALS
        .iter()
        .filter(|message| message.contains('('))
        .copied()
        .collect();

    assert_eq!(bracketed.len(), 2);
    assert_ne!(bracketed[0], bracketed[1]);
}

#[test]
fn the_missing_pack_messages_are_told_apart_where_the_path_ones_are_not() {
    let messages: Vec<&str> = MISSING_PACK.iter().map(|(_, held)| *held).collect();

    assert_ne!(messages[0], messages[1]);
    for message in messages {
        assert!(message.contains('('), "{message}");
    }
}

#[test]
fn each_family_has_a_message_of_its_own() {
    for (family, _) in MISSING_PACK {
        assert!(FAMILY_PACKS.iter().any(|(held, _, _)| *held == family));
    }
}

#[test]
fn only_one_message_says_what_to_do_about_the_problem() {
    assert!(NO_PATH_SET.contains("Configure"));
    assert!(NO_PATH_SET.contains("Options"));
    for message in PATH_REFUSALS {
        assert!(!message.contains("Configure"), "{message}");
    }
}

#[test]
fn the_message_about_the_family_names_what_is_supported_and_not_what_was_asked() {
    assert_eq!(UNSUPPORTED_FAMILY, "Tiny or Mega supported");
    assert!(!UNSUPPORTED_FAMILY.contains("not"));
}

#[test]
fn the_debug_define_is_given_whether_or_not_anything_is_being_debugged() {
    assert!(COMPILE_PREFIX.contains("-DDEBUG"));
}

#[test]
fn the_compiler_is_told_which_language_it_is_reading() {
    assert!(COMPILE_PREFIX.contains("-x c"));
    assert!(COMPILE_SUFFIX.contains("-std=gnu99"));
}

#[test]
fn and_is_asked_for_the_files_each_object_depends_on() {
    assert!(COMPILE_SUFFIX.contains("-MD"));
    assert!(COMPILE_SUFFIX.contains("-MP"));
    assert!(COMPILE_SUFFIX.contains("-MF"));
}

#[test]
fn everything_is_written_into_a_folder_named_outright() {
    assert_eq!(OUTPUT_FOLDER, "Debug\\");
    assert!(OUTPUT_FOLDER.contains('\\'));
}

#[test]
fn and_it_is_the_same_folder_the_other_toolchain_builder_uses() {
    // Two unrelated build paths agreeing on a hard-coded name that neither
    // can be told to change.
    assert!(crate::arduino_build::ALWAYS_A_MAP_FILE.contains(OUTPUT_FOLDER.trim_end_matches('\\')));
}

#[test]
fn both_builders_also_ask_for_a_map_file() {
    assert!(MAP_FLAG.contains("-Map="));
    assert!(crate::arduino_build::ALWAYS_A_MAP_FILE.contains("-Map="));
}

#[test]
fn a_build_leaves_three_files_with_three_different_endings() {
    let mut endings = OUTPUT_SUFFIXES.to_vec();
    let before = endings.len();
    endings.sort_unstable();
    endings.dedup();

    assert_eq!(endings.len(), before);
    for ending in OUTPUT_SUFFIXES {
        assert!(ending.starts_with('.'), "{ending}");
    }
}

#[test]
fn the_pack_is_reached_by_two_folders_beneath_it() {
    assert!(PACK_INCLUDE.starts_with('\\'));
    assert!(PACK_DEVICE.starts_with('\\'));
    assert!(PACK_DEVICE.ends_with('\\'));
    assert_ne!(PACK_INCLUDE, PACK_DEVICE);
}

#[test]
fn every_path_in_the_module_is_written_the_way_one_platform_writes_them() {
    for path in [
        TOOLCHAIN_PATH,
        PACKS_PATH,
        PACK_INCLUDE,
        PACK_DEVICE,
        OUTPUT_FOLDER,
    ] {
        assert!(path.contains('\\'), "{path}");
        assert!(!path.contains('/'), "{path}");
    }
}
