use super::{Board, Message, Project, UNITS, Window};

#[test]
fn it_opens_on_what_the_resource_marks_checked() {
    let window = Window::default();
    assert_eq!(window.board, Board::Template);
    assert_eq!(window.project, Project::New);
    assert!(!window.auto_placement);
    assert!(!window.auto_route);
}

#[test]
fn the_size_applies_only_when_there_is_no_template() {
    let mut window = Window::default();
    assert!(!window.size_applies());

    window.update(Message::BoardChosen(Board::Size));
    assert!(window.size_applies());
}

#[test]
fn the_project_list_applies_only_when_an_existing_one_is_being_modified() {
    let mut window = Window::default();
    assert_eq!(window.project, Project::New);

    window.update(Message::ProjectChosen(Project::Existing));
    assert_eq!(window.project, Project::Existing);
}

#[test]
fn the_size_keeps_what_is_typed_into_it() {
    let mut window = Window::default();
    window.update(Message::BoardChosen(Board::Size));
    window.update(Message::WidthChanged("3.2".to_owned()));
    window.update(Message::HeightChanged("2.1".to_owned()));

    assert_eq!(window.width, "3.2");
    assert_eq!(window.height, "2.1");
}

#[test]
fn the_size_is_read_in_inches_because_the_resource_hides_the_other_choice() {
    assert_eq!(UNITS[super::DEFAULT_UNIT], "inch (\")");
    assert_eq!(UNITS.len(), 2);
}

#[test]
fn placement_and_routing_are_switched_on_separately() {
    let mut window = Window::default();
    window.update(Message::AutoPlacementToggled(true));
    assert!(window.auto_placement);
    assert!(!window.auto_route);

    window.update(Message::AutoRouteToggled(true));
    assert!(window.auto_route);
}
