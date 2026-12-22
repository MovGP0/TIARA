use super::*;

#[derive(Default)]
struct Host {
    lookups: Vec<u16>,
    captions: Vec<String>,
}

impl ModeBannerHost for Host {
    fn localize(&mut self, caption_id: u16) -> String {
        self.lookups.push(caption_id);
        format!("caption:{caption_id:#06x}")
    }

    fn set_mode_caption(&mut self, caption: &str) {
        self.captions.push(caption.to_owned());
    }
}

#[derive(Default)]
struct ButtonHost {
    states: Vec<bool>,
}

impl AcceptButtonHost for ButtonHost {
    fn set_accept_enabled(&mut self, enabled: bool) {
        self.states.push(enabled);
    }
}

#[test]
fn only_a_name_with_content_after_the_recovered_trim_is_accepted() {
    assert!(!is_user_name_accepted(""));
    assert!(!is_user_name_accepted("   "));
    assert!(!is_user_name_accepted("\t\r\n"));
    assert!(!is_user_name_accepted("\u{1}\u{2}"));
    assert!(is_user_name_accepted("a"));
    assert!(is_user_name_accepted("  Ada Lovelace  "));
}

#[test]
fn the_edit_handler_and_the_close_query_share_one_decision() {
    let mut host = ButtonHost::default();

    for entered in ["", " ", "Ada", "Ada Lovelace "] {
        let enabled = update_accept_button(entered, &mut host);
        assert_eq!(enabled, can_close_user_name_prompt(entered));
    }

    assert_eq!(host.states, [false, false, true, true]);
}

#[test]
fn a_clear_primary_flag_shows_the_literal_banner_without_a_lookup() {
    let mut host = Host::default();

    let caption = show_mode_banner(ModeFlags::default(), &mut host);

    assert_eq!(caption, ModeCaption::Literal(UNEXPECTED_MODE_CAPTION));
    assert!(host.lookups.is_empty());
    assert_eq!(host.captions, [UNEXPECTED_MODE_CAPTION.to_owned()]);
}

#[test]
fn the_secondary_flag_selects_between_the_two_localized_banners() {
    let mut host = Host::default();

    assert_eq!(
        show_mode_banner(
            ModeFlags {
                primary: true,
                secondary: true,
            },
            &mut host,
        ),
        ModeCaption::Localized(BOTH_MODE_FLAGS_CAPTION_ID)
    );
    assert_eq!(
        show_mode_banner(
            ModeFlags {
                primary: true,
                secondary: false,
            },
            &mut host,
        ),
        ModeCaption::Localized(PRIMARY_MODE_FLAG_CAPTION_ID)
    );

    assert_eq!(
        host.lookups,
        [BOTH_MODE_FLAGS_CAPTION_ID, PRIMARY_MODE_FLAG_CAPTION_ID]
    );
    assert_eq!(
        host.captions,
        [
            format!("caption:{BOTH_MODE_FLAGS_CAPTION_ID:#06x}"),
            format!("caption:{PRIMARY_MODE_FLAG_CAPTION_ID:#06x}"),
        ]
    );
}

#[test]
fn iced_messages_gate_acceptance_without_a_live_window() {
    let mut host = Host::default();
    let mut window = Window::new("Examination Mode".to_owned());

    window.update(
        Message::Shown(ModeFlags {
            primary: true,
            secondary: false,
        }),
        &mut host,
    );
    assert_eq!(
        window.banner(),
        format!("caption:{PRIMARY_MODE_FLAG_CAPTION_ID:#06x}")
    );

    window.update(Message::NameChanged("   ".to_owned()), &mut host);
    assert!(!window.accept_enabled());
    window.update(Message::Accept, &mut host);
    assert!(!window.is_accepted());

    window.update(Message::NameChanged(" Ada ".to_owned()), &mut host);
    assert!(window.accept_enabled());
    window.update(Message::Accept, &mut host);
    assert!(window.is_accepted());
    assert_eq!(window.name(), " Ada ");
}
