use super::*;

#[test]
fn shared_manager_still_builds_the_iced_view_and_routes_messages() {
    let mut window = Window::default();
    let _: Element<'_, Message> = window.view();
    drop(window.update(Message::SearchListChanged("work;vendor".into())));
    drop(window.update(Message::ToggleExpanded));
    assert_eq!(window.search_list(), "work;vendor");
    assert!(window.expanded());
    let _: Element<'_, Message> = window.view();
}
