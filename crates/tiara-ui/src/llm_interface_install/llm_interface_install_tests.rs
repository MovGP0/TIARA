use super::{Message, RuntimeLinkLauncher, Window};

#[derive(Default)]
struct Launcher {
    targets: Vec<String>,
    fail: bool,
}

impl RuntimeLinkLauncher for Launcher {
    type Error = ();

    fn open(&mut self, target: &str) -> Result<(), Self::Error> {
        self.targets.push(target.to_owned());
        if self.fail { Err(()) } else { Ok(()) }
    }
}

#[test]
fn link_click_opens_the_current_runtime_target_on_every_click() {
    let mut window = Window::new("Install the runtime", "https://example.test/first");
    let mut launcher = Launcher::default();

    drop(window.update(Message::LinkClicked, &mut launcher));
    window.set_link_text("https://example.test/second");
    drop(window.update(Message::LinkClicked, &mut launcher));

    assert_eq!(
        launcher.targets,
        vec!["https://example.test/first", "https://example.test/second"]
    );
    assert_eq!(window.message_text(), "Install the runtime");
    assert_eq!(window.link_text(), "https://example.test/second");
}

#[test]
fn link_click_ignores_launcher_failure_and_keeps_dialog_content() {
    let window = Window::new("Missing runtime", "not-a-valid-target");
    let mut launcher = Launcher {
        fail: true,
        ..Launcher::default()
    };

    window.link_clicked(&mut launcher);

    assert_eq!(launcher.targets, vec!["not-a-valid-target"]);
    assert_eq!(window.message_text(), "Missing runtime");
    assert_eq!(window.link_text(), "not-a-valid-target");
}
