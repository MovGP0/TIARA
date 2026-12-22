use super::*;

const EVERY_FAMILY: [Family; 4] = [
    Family::Samd21,
    Family::MegaAvr,
    Family::Nrf51,
    Family::ClassicAvr,
];

#[test]
fn three_families_are_tested_for_and_the_fourth_is_what_is_left() {
    assert_eq!(FAMILY_CODES.len(), 3);
    assert!(!FAMILY_CODES.iter().any(|(_, f)| *f == Family::ClassicAvr));
}

#[test]
fn a_number_the_program_does_not_know_builds_something_rather_than_failing() {
    for code in [0, 4, -1, 99] {
        assert_eq!(family_for(code), Family::ClassicAvr, "{code}");
    }
}

#[test]
fn each_of_the_three_numbers_chooses_its_own_family() {
    assert_eq!(family_for(1), Family::Samd21);
    assert_eq!(family_for(2), Family::MegaAvr);
    assert_eq!(family_for(3), Family::Nrf51);
}

#[test]
fn every_family_has_a_toolchain_and_no_two_share_one() {
    for family in EVERY_FAMILY {
        assert_eq!(toolchain_for(family).family, family);
    }
    assert_eq!(TOOLCHAINS.len(), EVERY_FAMILY.len());
}

#[test]
fn the_two_processor_families_name_their_processor_in_the_flags() {
    for family in [Family::Samd21, Family::Nrf51] {
        let held = toolchain_for(family);
        assert!(!held.names_the_part, "{family:?}");
        assert!(held.cxx.contains("mcpu=cortex-m0"), "{family:?}");
    }
}

#[test]
fn the_two_avr_families_leave_the_part_to_be_appended() {
    for family in [Family::MegaAvr, Family::ClassicAvr] {
        let held = toolchain_for(family);
        assert!(held.names_the_part, "{family:?}");
        assert!(held.cxx.ends_with("mmcu="), "{family:?}");
        assert!(held.c.ends_with("mmcu="), "{family:?}");
    }
}

#[test]
fn so_their_flags_are_not_complete_until_the_board_is_known() {
    let held = toolchain_for(Family::ClassicAvr);

    assert!(held.link.ends_with("mmcu="));
}

#[test]
fn the_two_avr_families_share_their_compiler_flags_but_not_their_linking() {
    let newer = toolchain_for(Family::MegaAvr);
    let classic = toolchain_for(Family::ClassicAvr);

    assert_eq!(newer.cxx, classic.cxx);
    assert_eq!(newer.c, classic.c);
    assert_ne!(newer.link, classic.link);
}

#[test]
fn the_processor_families_make_a_raw_image_and_the_avr_ones_do_not() {
    assert_eq!(toolchain_for(Family::Samd21).to_binary, "-O;binary");
    assert_eq!(toolchain_for(Family::Nrf51).to_binary, "-O;binary");
    assert!(
        toolchain_for(Family::ClassicAvr)
            .to_binary
            .contains(".eeprom")
    );
}

#[test]
fn every_family_makes_a_hex_image_the_same_way() {
    for family in EVERY_FAMILY {
        assert_eq!(toolchain_for(family).to_hex, "-O;ihex;-R;.eeprom");
    }
}

#[test]
fn one_part_is_linked_differently_from_every_other() {
    // It lets the linker shorten long jumps, which the largest classic part
    // needs because its program memory does not fit the short form.
    assert_eq!(classic_link_for(RELAXED_PART), RELAXED_LINK);
    assert!(RELAXED_LINK.contains("--relax"));
}

#[test]
fn and_every_other_part_is_linked_the_ordinary_way() {
    for part in ["atmega328p", "atmega32u4", "atmega1280", ""] {
        assert_eq!(
            classic_link_for(part),
            toolchain_for(Family::ClassicAvr).link,
            "{part}"
        );
    }
}

#[test]
fn the_test_is_on_the_part_and_not_on_the_family_so_it_is_a_list_of_one() {
    assert_ne!(
        classic_link_for(RELAXED_PART),
        classic_link_for("atmega2561")
    );
}

#[test]
fn a_map_file_is_asked_for_whether_or_not_anyone_wants_it() {
    assert!(ALWAYS_A_MAP_FILE.contains("-Map="));
}

#[test]
fn and_it_goes_to_a_place_named_outright_in_one_platform_s_way() {
    assert!(ALWAYS_A_MAP_FILE.contains("Debug"));
    assert!(ALWAYS_A_MAP_FILE.contains('\\'));
    assert!(!ALWAYS_A_MAP_FILE.contains('/'));
}

#[test]
fn exactly_two_classic_boards_describe_their_usb_device() {
    assert!(describes_its_usb("Arduino Micro"));
    assert!(describes_its_usb("Arduino Leonardo"));
    assert!(!describes_its_usb("Arduino Uno"));
}

#[test]
fn and_the_match_is_exact_so_a_longer_name_does_not_count() {
    assert!(!describes_its_usb("Arduino Micro Pro"));
    assert!(!describes_its_usb("My Arduino Micro"));
}

#[test]
fn but_the_radio_shield_is_matched_by_how_the_name_begins() {
    // The two tests sit a few lines apart and do not agree about what
    // matching a board name means.
    assert!(takes_the_radio_shield("Arduino Mega"));
    assert!(takes_the_radio_shield("Arduino Mega 2560"));
    assert!(!takes_the_radio_shield("The Arduino Mega"));
}

#[test]
fn so_one_test_would_accept_what_the_other_refuses() {
    let name = "Arduino Mega 2560";

    assert!(takes_the_radio_shield(name));
    assert!(!describes_its_usb("Arduino Micro Pro"));
}

#[test]
fn one_family_describes_its_usb_for_every_board_of_the_family() {
    assert!(always_describes_usb(Family::Samd21));
    for family in [Family::MegaAvr, Family::Nrf51, Family::ClassicAvr] {
        assert!(!always_describes_usb(family), "{family:?}");
    }
}

#[test]
fn the_maker_of_the_usb_device_is_the_same_whatever_the_board() {
    assert_eq!(USB_MAKER, "Unknown");
}

#[test]
fn every_family_builds_the_same_four_defines_before_its_own() {
    assert_eq!(COMMON_DEFINES[0], "F_CPU=");
    for family in EVERY_FAMILY {
        assert!(
            FAMILY_DEFINES.iter().any(|(held, _)| *held == family),
            "{family:?}"
        );
    }
}

#[test]
fn the_two_avr_families_name_their_architecture_outright() {
    // So an AVR architecture cannot be varied the way a Cortex one can.
    for family in [Family::MegaAvr, Family::ClassicAvr] {
        let (_, defines) = FAMILY_DEFINES
            .iter()
            .find(|(held, _)| *held == family)
            .expect("listed");

        assert!(defines.contains("ARDUINO_ARCH_"), "{family:?}");
    }
}

#[test]
fn and_the_two_cortex_families_leave_it_to_be_filled_in() {
    for family in [Family::Samd21, Family::Nrf51] {
        let (_, defines) = FAMILY_DEFINES
            .iter()
            .find(|(held, _)| *held == family)
            .expect("listed");

        assert!(!defines.contains("ARDUINO_ARCH_"), "{family:?}");
    }
}

#[test]
fn which_is_the_same_split_that_decides_whether_the_flags_need_the_board() {
    for family in EVERY_FAMILY {
        let (_, defines) = FAMILY_DEFINES
            .iter()
            .find(|(held, _)| *held == family)
            .expect("listed");

        assert_eq!(
            defines.contains("ARDUINO_ARCH_"),
            toolchain_for(family).names_the_part,
            "{family:?}"
        );
    }
}

#[test]
fn no_two_families_add_the_same_defines() {
    let mut added: Vec<&str> = FAMILY_DEFINES.iter().map(|(_, held)| *held).collect();
    let before = added.len();
    added.sort_unstable();
    added.dedup();

    assert_eq!(added.len(), before);
}
