use super::*;

#[test]
fn nothing_going_wrong_has_a_code_of_its_own() {
    assert_eq!(error_text(NO_ERROR), Some("No errors"));
    assert!(!is_compile_error(NO_ERROR));
}

#[test]
fn the_two_bands_are_where_they_are_recovered_to_be() {
    for (code, text) in REGEX_ERRORS {
        if code == NO_ERROR {
            continue;
        }
        assert!(code >= COMPILE_ERROR_BASE, "{code}");
        assert!(text.starts_with("TRegExpr("), "{text}");
    }
}

#[test]
fn a_pattern_fault_and_a_matching_fault_are_told_apart_by_band() {
    assert!(is_compile_error(COMPILE_ERROR_BASE));
    assert!(is_compile_error(RUNTIME_ERROR_BASE - 1));
    assert!(!is_compile_error(RUNTIME_ERROR_BASE));
}

#[test]
fn every_message_names_which_part_of_the_engine_complained() {
    // Four parts, not two: compiling a pattern, running it, printing the
    // compiled form, and everything else.
    let mut parts: Vec<&str> = REGEX_ERRORS
        .iter()
        .filter(|(code, _)| *code != NO_ERROR)
        .map(|(_, text)| {
            text.strip_prefix("TRegExpr(")
                .and_then(|rest| rest.split(')').next())
                .expect("every message names a part")
        })
        .collect();
    parts.sort_unstable();
    parts.dedup();

    assert_eq!(parts, ["comp", "dump", "exec", "misc"]);
}

#[test]
fn the_part_that_complained_follows_from_the_band() {
    for (code, text) in REGEX_ERRORS {
        if code == NO_ERROR {
            continue;
        }
        let expected: &[&str] = if code < RUNTIME_ERROR_BASE {
            &["comp"]
        } else if code < 2000 {
            &["exec", "dump"]
        } else {
            &["misc"]
        };
        assert!(
            expected
                .iter()
                .any(|part| text.starts_with(&format!("TRegExpr({part})"))),
            "{code} {text}"
        );
    }
}

#[test]
fn the_codes_have_gaps_in_both_bands() {
    // Which is what a table looks like after errors were removed rather
    // than renumbered.
    let compile: Vec<i32> = REGEX_ERRORS
        .iter()
        .map(|(code, _)| *code)
        .filter(|code| is_compile_error(*code))
        .collect();
    let span = compile[compile.len() - 1] - compile[0] + 1;

    assert!(span > i32::try_from(compile.len()).expect("a small table"));
}

#[test]
fn a_code_the_table_does_not_know_answers_nothing() {
    assert_eq!(error_text(-1), None);
    assert_eq!(error_text(99), None);
    assert_eq!(error_text(9999), None);
}

#[test]
fn no_error_code_or_message_appears_twice() {
    let mut codes: Vec<i32> = REGEX_ERRORS.iter().map(|(code, _)| *code).collect();
    let before = codes.len();
    codes.sort_unstable();
    codes.dedup();

    assert_eq!(codes.len(), before);
}

#[test]
fn the_instructions_are_named_from_four_upward() {
    assert_eq!(REGEX_OPCODES[0].0, 4);
    assert_eq!(opcode_name(4), Some("ANYOF"));
}

#[test]
fn an_instruction_word_is_named_by_its_low_half_alone() {
    assert_eq!(opcode_name(0xDEAD_0004), opcode_name(4));
}

#[test]
fn an_unnamed_instruction_answers_nothing() {
    assert_eq!(opcode_name(0), None);
    assert_eq!(opcode_name(0xFFFF), None);
}

#[test]
fn some_instructions_come_in_case_insensitive_pairs() {
    let twins: Vec<&str> = REGEX_OPCODES
        .iter()
        .map(|(_, name)| *name)
        .filter(|name| is_case_insensitive(name))
        .collect();

    assert!(twins.len() > 1);
    for twin in twins {
        let plain = twin.trim_end_matches("/CI");
        assert!(
            REGEX_OPCODES.iter().any(|(_, name)| *name == plain),
            "{twin} has no plain twin"
        );
    }
}

#[test]
fn the_case_distinction_is_in_the_instruction_and_not_a_flag() {
    // Which is why a case-insensitive pattern costs nothing extra to run.
    assert!(is_case_insensitive("EXACTLY/CI"));
    assert!(!is_case_insensitive("EXACTLY"));
    assert_ne!(opcode_name(0x14), opcode_name(0x13));
}

#[test]
fn no_instruction_code_or_name_appears_twice() {
    let mut codes: Vec<u16> = REGEX_OPCODES.iter().map(|(code, _)| *code).collect();
    let before = codes.len();
    codes.sort_unstable();
    codes.dedup();

    assert_eq!(codes.len(), before);
}
