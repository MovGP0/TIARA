use super::*;

#[test]
fn the_shortcut_encoding_matches_delphis() {
    assert_eq!(shortcut_for(0x41, false, false, false), 0x41);
    assert_eq!(shortcut_for(0x41, true, false, false), 0x2041);
    assert_eq!(shortcut_for(0x41, false, true, false), 0x4041);
    assert_eq!(shortcut_for(0x41, false, false, true), 0x8041);
    assert_eq!(shortcut_for(0x41, true, true, true), 0xE041);
}

#[test]
fn a_prefixed_entry_names_a_macro_file() {
    assert_eq!(
        classify_shortcut_entry(r"$TINA\MACROS\opamp.tsm", &[]),
        Some(ShortcutTarget::MacroFile(
            r"$TINA\MACROS\opamp.tsm".to_owned()
        ))
    );
}

#[test]
fn the_caller_may_supply_a_second_macro_prefix() {
    assert_eq!(
        classify_shortcut_entry(r"$USER\own.tsm", &["$USER"]),
        Some(ShortcutTarget::MacroFile(r"$USER\own.tsm".to_owned()))
    );
    assert_eq!(
        classify_shortcut_entry(r"$USER\own.tsm", &[]),
        None,
        "without the prefix the entry is not a number either"
    );
}

#[test]
fn an_empty_extra_prefix_never_matches() {
    assert_eq!(
        classify_shortcut_entry("42", &[""]),
        Some(ShortcutTarget::Component(42))
    );
}

#[test]
fn a_hash_entry_names_a_library_part_and_its_variant() {
    assert_eq!(
        classify_shortcut_entry("#TL071#SPICE", &[]),
        Some(ShortcutTarget::LibraryPart {
            name: "TL071".to_owned(),
            variant: "SPICE".to_owned(),
        })
    );
}

#[test]
fn a_hash_entry_without_a_variant_falls_back_to_the_placeholder() {
    assert_eq!(
        classify_shortcut_entry("#TL071", &[]),
        Some(ShortcutTarget::LibraryPart {
            name: "TL071".to_owned(),
            variant: AUTOMATIC_VARIANT.to_owned(),
        })
    );
}

#[test]
fn anything_else_is_read_as_a_component_id() {
    assert_eq!(
        classify_shortcut_entry("17", &[]),
        Some(ShortcutTarget::Component(17))
    );
    assert_eq!(classify_shortcut_entry("not a number", &[]), None);
}

#[test]
fn the_fixed_keys_map_to_their_commands() {
    assert_eq!(canvas_key_command(0x1B), Some(CanvasKeyCommand::Cancel));
    assert_eq!(canvas_key_command(0x20), Some(CanvasKeyCommand::InsertWire));
    assert_eq!(
        canvas_key_command(0x2D),
        Some(CanvasKeyCommand::InsertLastComponent)
    );
    assert_eq!(
        canvas_key_command(0x2E),
        Some(CanvasKeyCommand::DeleteSelection)
    );
    assert_eq!(
        canvas_key_command(0x6A),
        Some(CanvasKeyCommand::MirrorSelection)
    );
    assert_eq!(
        canvas_key_command(0x6B),
        Some(CanvasKeyCommand::RotateSelectionRight)
    );
    assert_eq!(
        canvas_key_command(0x6D),
        Some(CanvasKeyCommand::RotateSelectionLeft)
    );
    assert_eq!(canvas_key_command(0x74), Some(CanvasKeyCommand::Redraw));
    assert_eq!(canvas_key_command(0x78), Some(CanvasKeyCommand::Swallow));
    assert_eq!(
        canvas_key_command(0x7A),
        Some(CanvasKeyCommand::AssignMcuCode)
    );
    assert_eq!(canvas_key_command(b'A'.into()), None);
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    Command,
    Insert(ShortcutTarget),
    Run(CanvasKeyCommand),
    Forward,
}

#[derive(Debug, Default)]
struct Host {
    command_claims: bool,
    shortcut: u16,
    entries: Vec<(u16, String)>,
    ctrl: bool,
    steps: Vec<Step>,
}

impl CanvasKeyHost for Host {
    fn offer_to_command(&mut self, _message: CanvasMessage) -> bool {
        self.steps.push(Step::Command);
        self.command_claims
    }

    fn pressed_shortcut(&mut self) -> u16 {
        self.shortcut
    }

    fn shortcut_entries(&mut self) -> Vec<(u16, String)> {
        self.entries.clone()
    }

    fn extra_macro_prefixes(&mut self) -> Vec<String> {
        Vec::new()
    }

    fn insert_shortcut_target(&mut self, target: ShortcutTarget) {
        self.steps.push(Step::Insert(target));
    }

    fn ctrl_down(&mut self) -> bool {
        self.ctrl
    }

    fn run_key_command(&mut self, command: CanvasKeyCommand) {
        self.steps.push(Step::Run(command));
    }

    fn forward_to_document(&mut self, _message: CanvasMessage) {
        self.steps.push(Step::Forward);
    }
}

const fn key_down(key: u16) -> CanvasMessage {
    CanvasMessage {
        id: KEY_DOWN_MESSAGE,
        key,
        handled: false,
    }
}

#[test]
fn a_message_someone_already_handled_is_left_alone() {
    let mut host = Host::default();

    let outcome = canvas_default_handler(
        CanvasMessage {
            handled: true,
            ..key_down(0x2E)
        },
        &mut host,
    );

    assert_eq!(outcome, CanvasMessageOutcome::Claimed);
    assert!(host.steps.is_empty());
}

#[test]
fn the_running_command_gets_first_refusal() {
    let mut host = Host {
        command_claims: true,
        ..Host::default()
    };

    let outcome = canvas_default_handler(key_down(0x2E), &mut host);

    assert_eq!(outcome, CanvasMessageOutcome::Claimed);
    assert_eq!(host.steps, [Step::Command]);
}

#[test]
fn a_fixed_key_runs_its_command() {
    let mut host = Host::default();

    let outcome = canvas_default_handler(key_down(0x2E), &mut host);

    assert_eq!(outcome, CanvasMessageOutcome::Handled);
    assert_eq!(
        host.steps,
        [Step::Command, Step::Run(CanvasKeyCommand::DeleteSelection)]
    );
}

#[test]
fn f9_is_swallowed_without_running_anything() {
    let mut host = Host::default();

    let outcome = canvas_default_handler(key_down(0x78), &mut host);

    assert_eq!(outcome, CanvasMessageOutcome::Handled);
    assert_eq!(host.steps, [Step::Command]);
}

#[test]
fn holding_ctrl_leaves_the_fixed_keys_to_the_document() {
    let mut host = Host {
        ctrl: true,
        ..Host::default()
    };

    let outcome = canvas_default_handler(key_down(0x2E), &mut host);

    assert_eq!(outcome, CanvasMessageOutcome::Ignored);
    assert_eq!(host.steps, [Step::Command]);
}

#[test]
fn a_component_shortcut_runs_even_while_ctrl_is_held() {
    let mut host = Host {
        ctrl: true,
        shortcut: shortcut_for(b'R'.into(), false, true, false),
        entries: vec![(
            shortcut_for(b'R'.into(), false, true, false),
            "17".to_owned(),
        )],
        ..Host::default()
    };

    let outcome = canvas_default_handler(key_down(b'R'.into()), &mut host);

    assert_eq!(outcome, CanvasMessageOutcome::Handled);
    assert_eq!(
        host.steps,
        [Step::Command, Step::Insert(ShortcutTarget::Component(17))]
    );
}

#[test]
fn an_unclaimed_key_reaches_the_document() {
    let mut host = Host::default();

    let outcome = canvas_default_handler(key_down(b'A'.into()), &mut host);

    assert_eq!(outcome, CanvasMessageOutcome::Forwarded);
    assert_eq!(host.steps, [Step::Command, Step::Forward]);
}

#[test]
fn key_up_and_character_messages_go_straight_to_the_document() {
    for id in [KEY_UP_MESSAGE, CHAR_MESSAGE] {
        let mut host = Host::default();

        let outcome = canvas_default_handler(
            CanvasMessage {
                id,
                ..key_down(0x2E)
            },
            &mut host,
        );

        assert_eq!(outcome, CanvasMessageOutcome::Forwarded);
        assert_eq!(host.steps, [Step::Command, Step::Forward]);
    }
}

#[test]
fn any_other_message_is_left_alone() {
    let mut host = Host::default();

    let outcome = canvas_default_handler(
        CanvasMessage {
            id: 0x0200,
            ..key_down(0)
        },
        &mut host,
    );

    assert_eq!(outcome, CanvasMessageOutcome::Ignored);
    assert_eq!(host.steps, [Step::Command]);
}
