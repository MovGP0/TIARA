use super::*;

#[test]
fn provider_configuration_maps_prompts_without_changing_the_key() {
    let cases = [
        (0, "Enter your OpenAI API Key:"),
        (1, "Enter your GROQ API Key:"),
        (2, "Enter your OpenRouter API Key:"),
        (3, "Enter your Ollama API Key:"),
    ];
    let mut window = Window::default();
    window.update(Message::KeyChanged("  retained key  ".to_owned()));

    for (selector, prompt) in cases {
        window.configure_provider(selector);
        assert_eq!(window.provider_selector(), selector);
        assert_eq!(window.prompt(), prompt);
        assert_eq!(window.api_key(), "  retained key  ");
    }

    let prompt = window.prompt().to_owned();
    window.configure_provider(9);
    assert_eq!(window.provider_selector(), 9);
    assert_eq!(window.prompt(), prompt);
    assert_eq!(window.api_key(), "  retained key  ");
}

#[test]
fn creation_sets_the_dialog_help_context() {
    let mut window = Window::default();
    assert_eq!(window.help_context(), HELP_CONTEXT);

    window.help_context = 0;
    window.update(Message::Created);

    assert_eq!(window.help_context(), HELP_CONTEXT);
}

#[test]
fn api_key_reader_copies_the_exact_edit_text() {
    let mut window = Window::default();
    window.update(Message::KeyChanged("  gróq-key\r\n".to_owned()));

    let copied = window.copy_api_key_text();

    assert_eq!(copied, "  gróq-key\r\n");
    assert_eq!(window.api_key(), "  gróq-key\r\n");

    window.update(Message::KeyChanged(String::new()));
    assert_eq!(window.copy_api_key_text(), "");
}
