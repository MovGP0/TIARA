use super::{Message, Window};

#[test]
fn show_assigns_the_owned_encoded_graphic_once_the_window_is_visible() {
    let mut window = Window::new(vec![1, 2, 3, 4]);
    assert!(!window.is_image_displayed());

    drop(window.update(Message::Show));

    assert!(window.is_image_displayed());
}
