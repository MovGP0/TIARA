use super::{ARROW_HELP_CONTEXT, HELP_CONTEXT, Message, PenValue, Window};

#[test]
fn create_initializes_the_owned_pen_and_help_context() {
    let mut window = Window::default();
    let _ = window.update(Message::ColorSelected(7));
    let _ = window.update(Message::StyleSelected(3));
    let _ = window.update(Message::WidthChanged(9));

    window.on_create();

    assert_eq!(window.staged_pen(), PenValue::default());
    assert_eq!(window.color_index(), 0);
    assert_eq!(window.style_index(), 0);
    assert_eq!(window.width(), 1);
    assert_eq!(window.help_context(), HELP_CONTEXT);
}

#[test]
fn arrow_create_uses_its_help_context_and_the_shared_pen_defaults() {
    let mut window = Window::default();
    let _ = window.update(Message::WidthChanged(8));

    window.on_arrow_create();

    assert_eq!(window.staged_pen(), PenValue::default());
    assert_eq!(window.width(), 1);
    assert_eq!(window.help_context(), ARROW_HELP_CONTEXT);
}

#[test]
fn destroy_releases_the_owned_staged_pen() {
    let mut window = Window::default();
    window.on_create();

    window.on_destroy();
}

#[test]
fn pen_and_arrow_close_copy_color_style_and_width_into_the_staged_pen() {
    let mut window = Window::default();
    window.on_create();
    let _ = window.update(Message::ColorSelected(11));
    let _ = window.update(Message::StyleSelected(4));
    let _ = window.update(Message::WidthChanged(7));

    window.on_close();

    assert_eq!(
        window.staged_pen(),
        PenValue {
            color: 0x00ff_0000,
            width: 7,
            style: super::PenStyle::DashDotDot,
        }
    );
}
