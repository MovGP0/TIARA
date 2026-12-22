use super::{ADDRESSES, address_for, is_a_web_address, open_in_the_browser};
use crate::schematic_editor::menu_tree;

#[test]
fn every_address_is_a_command_the_menu_carries() {
    for (command, _) in ADDRESSES {
        assert!(
            menu_tree::find(command).is_some(),
            "{command} should be in the menu"
        );
    }
}

#[test]
fn the_caption_in_the_menu_is_the_address_it_opens() {
    for (command, address) in ADDRESSES {
        let caption = menu_tree::find(command).unwrap().caption;
        assert_eq!(address, format!("http://{caption}"));
    }
}

#[test]
fn a_command_that_leads_nowhere_says_so() {
    assert_eq!(address_for("wwwtinacom"), Some("http://www.tina.com"));
    assert_eq!(address_for("mnNew"), None);
    assert_eq!(address_for(""), None);
}

#[test]
fn only_a_web_address_is_handed_to_the_system() {
    assert!(is_a_web_address("http://www.tina.com"));
    assert!(is_a_web_address("https://www.tina.com"));

    for other in [
        "file:///C:/Windows/System32/cmd.exe",
        "C:/Windows/System32/cmd.exe",
        "mailto:someone@example.com",
        "",
    ] {
        assert!(!is_a_web_address(other), "{other} should be refused");
    }
}

#[test]
fn something_that_is_not_an_address_is_refused_before_anything_starts() {
    // Nothing is launched: the refusal comes before the command is built.
    let refused = open_in_the_browser("C:/Windows/System32/cmd.exe");
    assert!(refused.is_err());
    assert_eq!(
        refused.unwrap_err().kind(),
        std::io::ErrorKind::InvalidInput
    );
}
