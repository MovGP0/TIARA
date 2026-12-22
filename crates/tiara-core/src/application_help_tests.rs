use super::*;

#[test]
fn the_route_is_decided_by_one_setting_for_the_whole_application() {
    assert_eq!(help_route(false), HelpRoute::SystemViewer);
    assert_eq!(help_route(true), HelpRoute::OwnWindow);
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    Resolve,
    SystemViewer(String, u32, i32),
    OpenWindow(String),
    ShowTopic(i32),
}

#[derive(Debug, Default)]
struct Application {
    own_window: bool,
    open_file: Option<String>,
    steps: Vec<Step>,
}

impl HelpHost for Application {
    fn uses_own_window(&mut self) -> bool {
        self.own_window
    }

    fn resolve_help_file(&mut self) {
        self.steps.push(Step::Resolve);
    }

    fn help_file_for(&mut self, topic: &str) -> String {
        format!(r"C:\Tina\{topic}")
    }

    fn show_in_system_viewer(&mut self, file: &str, command: u32, topic: i32) {
        self.steps
            .push(Step::SystemViewer(file.to_owned(), command, topic));
    }

    fn own_window_file(&mut self) -> Option<String> {
        self.open_file.clone()
    }

    fn open_own_window(&mut self, file: &str) {
        self.open_file = Some(file.to_owned());
        self.steps.push(Step::OpenWindow(file.to_owned()));
    }

    fn show_in_own_window(&mut self, topic: i32) {
        self.steps.push(Step::ShowTopic(topic));
    }
}

#[test]
fn the_system_viewer_is_asked_for_a_numbered_topic() {
    let mut host = Application::default();

    assert_eq!(
        show_help_topic(&mut host, 0x469, "TINA.CHM"),
        HelpRoute::SystemViewer
    );
    assert_eq!(
        host.steps,
        [
            Step::Resolve,
            Step::SystemViewer(r"C:\Tina\TINA.CHM".to_owned(), 0x0f, 0x469),
        ]
    );
}

#[test]
fn the_own_window_is_reused_for_further_topics_of_the_same_file() {
    let mut host = Application {
        own_window: true,
        ..Application::default()
    };

    show_help_topic(&mut host, 1, "TINA.CHM");
    host.steps.clear();
    show_help_topic(&mut host, 2, "TINA.CHM");

    assert_eq!(host.steps, [Step::ShowTopic(2)]);
}

#[test]
fn a_different_file_replaces_the_window_rather_than_opening_a_second() {
    let mut host = Application {
        own_window: true,
        open_file: Some("OLD.CHM".to_owned()),
        ..Application::default()
    };

    show_help_topic(&mut host, 5, "TINA.CHM");

    assert_eq!(
        host.steps,
        [Step::OpenWindow("TINA.CHM".to_owned()), Step::ShowTopic(5),]
    );
}

#[test]
fn the_own_window_route_never_resolves_a_file_path() {
    let mut host = Application {
        own_window: true,
        ..Application::default()
    };
    show_help_topic(&mut host, 1, "TINA.CHM");

    assert!(!host.steps.contains(&Step::Resolve));
}

#[test]
fn the_user_folder_sits_under_documents_rather_than_the_installation() {
    assert_eq!(
        user_data_directory(r"C:\Users\Me\Documents", "TINA", "\\"),
        r"C:\Users\Me\Documents\DesignSoft\TINA"
    );
}

#[test]
fn the_shared_folder_sits_under_the_windows_directory() {
    assert_eq!(
        shared_data_directory(r"C:\Windows\", "TINA"),
        r"C:\Windows\DesignSoft\TINA"
    );
}

#[derive(Debug, Default)]
struct Folders {
    documents: Option<String>,
    windows: Option<String>,
    primary: String,
    mirror: Option<String>,
    shared: Option<String>,
}

impl DataFolderHost for Folders {
    fn application_name(&mut self) -> String {
        "TINA".to_owned()
    }

    fn documents_folder(&mut self) -> Option<String> {
        self.documents.clone()
    }

    fn path_separator(&mut self) -> String {
        "\\".to_owned()
    }

    fn windows_folder(&mut self) -> Option<String> {
        self.windows.clone()
    }

    fn set_primary_folder(&mut self, path: &str) {
        self.primary = path.to_owned();
    }

    fn primary_folder(&mut self) -> String {
        self.primary.clone()
    }

    fn set_mirror_folder(&mut self, path: &str) {
        self.mirror = Some(path.to_owned());
    }

    fn set_shared_folder(&mut self, path: &str) {
        self.shared = Some(path.to_owned());
    }
}

#[test]
fn both_folders_are_filled_in_when_the_system_names_them() {
    let mut host = Folders {
        documents: Some(r"C:\Users\Me\Documents".to_owned()),
        windows: Some(r"C:\Windows\".to_owned()),
        ..Folders::default()
    };

    fill_data_folders(&mut host);

    assert_eq!(host.primary, r"C:\Users\Me\Documents\DesignSoft\TINA");
    assert_eq!(host.shared.as_deref(), Some(r"C:\Windows\DesignSoft\TINA"));
}

#[test]
fn the_mirror_follows_the_field_rather_than_the_computed_path() {
    // The system refuses the documents folder, so the primary field keeps
    // whatever it had — and the mirror matches it rather than disagreeing.
    let mut host = Folders {
        documents: None,
        primary: "left over".to_owned(),
        ..Folders::default()
    };

    fill_data_folders(&mut host);

    assert_eq!(host.mirror.as_deref(), Some("left over"));
}

#[test]
fn either_folder_can_be_missing_without_the_other() {
    let mut no_documents = Folders {
        windows: Some(r"C:\Windows\".to_owned()),
        ..Folders::default()
    };
    fill_data_folders(&mut no_documents);
    assert!(no_documents.primary.is_empty());
    assert!(no_documents.shared.is_some());

    let mut no_windows = Folders {
        documents: Some(r"C:\Docs".to_owned()),
        ..Folders::default()
    };
    fill_data_folders(&mut no_windows);
    assert!(!no_windows.primary.is_empty());
    assert!(no_windows.shared.is_none());
}
