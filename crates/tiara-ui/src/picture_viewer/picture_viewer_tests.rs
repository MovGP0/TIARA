use super::*;

#[test]
fn close_request_selects_release_disposition() {
    let mut window = Window::new(window::Id::unique(), "Example");

    let _close_task = window.update(Message::CloseRequested);

    assert_eq!(window.close_disposition, CloseDisposition::Release);
}

#[test]
fn title_uses_recovered_figure_caption_pattern() {
    let window = Window::new(window::Id::unique(), "Waveform");

    assert_eq!(window.title(), "Figure - Waveform");
}
