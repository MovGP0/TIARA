use super::{MENUS, Message, PAGES, TOOLBAR, Window};

#[test]
fn it_opens_on_the_flowchart_page() {
    let window = Window::default();
    assert_eq!(window.page(), 0);
    assert_eq!(PAGES[window.page()], "Flowchart");
    assert_eq!(window.line, 1);
    assert!(!window.is_running());
}

#[test]
fn the_five_menus_are_the_ones_the_resource_names() {
    let names: Vec<&str> = MENUS.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, ["File", "Edit", "Tools", "Debug", "Help"]);

    let file = MENUS[0].1;
    assert_eq!(file[0], "New Flowchart");
    assert!(file.contains(&"Save HEX"));
    assert_eq!(file[file.len() - 1], "Exit");
}

#[test]
fn the_toolbar_is_named_by_the_hints_the_resource_gives_it() {
    assert_eq!(TOOLBAR.len(), 9);
    assert_eq!(TOOLBAR[0], "New Flowchart");
    assert!(TOOLBAR.contains(&"Step Forward (F8)"));
    assert!(TOOLBAR.contains(&"Toggle BreakPoint"));
}

#[test]
fn a_page_that_is_not_there_is_ignored() {
    let mut window = Window::default();
    window.update(Message::PageChosen(PAGES.len()));
    assert_eq!(window.page(), 0);

    window.update(Message::PageChosen(3));
    assert_eq!(window.page(), 3);
}

#[test]
fn running_and_stopping_are_one_state_whichever_reaches_them() {
    let mut window = Window::default();
    window.update(Message::ToolCommand("Run"));
    assert!(window.is_running());

    // The Debug menu's Trace Stop does what the toolbar's Stop does.
    window.update(Message::MenuCommand("Trace Stop"));
    assert!(!window.is_running());
}

#[test]
fn stopping_puts_the_time_and_the_line_back() {
    let mut window = Window::default();
    window.update(Message::ToolCommand("Run"));
    window.update(Message::ToolCommand("Stop"));

    assert_eq!(window.elapsed, "0 s");
    assert_eq!(window.line, 1);
}

#[test]
fn the_two_switches_are_kept_separately() {
    let mut window = Window::default();
    window.update(Message::LockToggled(true));
    assert!(window.locked);
    assert!(!window.animating);

    window.update(Message::AnimateToggled(true));
    assert!(window.animating);
}
