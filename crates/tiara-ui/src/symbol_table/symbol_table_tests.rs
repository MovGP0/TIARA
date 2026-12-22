use super::{Message, Window};

#[test]
fn assigning_lines_replaces_the_read_only_view_text() {
    let mut window = Window::default();

    window.update(Message::AssignLines("pi\nj\nanswer".to_owned()));

    assert_eq!(window.lines, "pi\nj\nanswer");
}
