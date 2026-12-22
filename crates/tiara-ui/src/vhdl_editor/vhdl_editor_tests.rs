use super::*;

#[derive(Debug, Default)]
struct FollowUp {
    calls: Vec<bool>,
    result: bool,
}

impl SaveFollowUp for FollowUp {
    fn finish(&mut self, save_as_mode: bool) -> bool {
        self.calls.push(save_as_mode);
        self.result
    }
}

#[derive(Default)]
struct Lifecycle {
    synchronized: usize,
    cleared: usize,
    definitions: Vec<SyntaxDefinition>,
}

impl LifecycleHost for Lifecycle {
    fn synchronize_active_editor(&mut self) {
        self.synchronized += 1;
    }

    fn discover_syntax_definitions(&mut self) -> Vec<SyntaxDefinition> {
        self.definitions.clone()
    }

    fn clear_editor_registration(&mut self) {
        self.cleared += 1;
    }
}

#[derive(Default)]
struct Status {
    calls: usize,
}

impl CursorStatusAdapter for Status {
    fn cursor_status(
        &mut self,
        line_label_resource: u16,
        column_label_resource: u16,
    ) -> CursorStatus {
        self.calls += 1;
        CursorStatus {
            line: i32::try_from(self.calls).unwrap_or(i32::MAX),
            column: 7,
            display_text: format!(
                "{line_label_resource:04X}:{} {column_label_resource:04X}:7",
                self.calls
            ),
        }
    }
}

#[derive(Default)]
struct Tree {
    hit: Option<FileTreeHit>,
    syntax: Option<SyntaxDefinition>,
    global_options_enabled: bool,
    applied_syntaxes: Vec<Option<SyntaxDefinition>>,
    global_option_calls: usize,
    c_cpp_option_calls: usize,
}

impl FileTreeAdapter for Tree {
    fn hit_test(&mut self, _x: i32, _y: i32) -> FileTreeHit {
        self.hit.unwrap_or(FileTreeHit {
            zones: 0,
            node_index: None,
        })
    }

    fn resolve_syntax(
        &mut self,
        _definitions: &[SyntaxDefinition],
        _node_label: &str,
    ) -> Option<SyntaxDefinition> {
        self.syntax.clone()
    }

    fn apply_syntax(&mut self, syntax: Option<&SyntaxDefinition>) {
        self.applied_syntaxes.push(syntax.cloned());
    }

    fn should_apply_global_editor_options(&self) -> bool {
        self.global_options_enabled
    }

    fn apply_global_editor_options(&mut self) {
        self.global_option_calls += 1;
    }

    fn disable_c_and_cpp_specific_option(&mut self) {
        self.c_cpp_option_calls += 1;
    }
}

fn embedded_window(mode: SaveMode) -> Window {
    Window::new("entity demo is\nend entity;", mode, HdlTarget::default())
}

#[test]
fn fun_014a02a0_activate_synchronizes_the_application_host() {
    let mut window = embedded_window(SaveMode::CurrentTarget);
    let mut host = Lifecycle::default();

    window.activate(&mut host);

    assert_eq!(host.synchronized, 1);
    assert_eq!(window.lifecycle(), LifecycleState::Active);
}

#[test]
fn fun_014a02c0_close_releases_owned_payloads_and_clears_editing() {
    let mut window = embedded_window(SaveMode::CurrentTarget);
    window.set_files(vec![
        FileNode {
            label: "one.vhd".to_owned(),
            content: Some("one".to_owned()),
            state_flags: FILE_NODE_OWNS_PAYLOAD,
            editing: true,
        },
        FileNode {
            label: "two.vhd".to_owned(),
            content: Some("two".to_owned()),
            state_flags: 0,
            editing: true,
        },
    ]);
    window.selected_file = Some(0);

    assert_eq!(window.close(), CloseAction::Release);

    assert!(window.files().iter().all(|node| node.content.is_none()));
    assert!(!window.files()[0].editing);
    assert!(window.files()[1].editing);
    assert_eq!(window.close_action(), Some(CloseAction::Release));
}

#[test]
fn fun_014a0370_create_discovers_syntax_definitions() {
    let definition = SyntaxDefinition {
        name: "VHDL".to_owned(),
        language_name: "VHDL".to_owned(),
    };
    let mut host = Lifecycle {
        definitions: vec![definition.clone()],
        ..Lifecycle::default()
    };
    let mut window = embedded_window(SaveMode::CurrentTarget);

    window.create(&mut host);

    assert_eq!(window.syntax_definitions, [definition]);
    assert_eq!(window.lifecycle(), LifecycleState::Created);
}

#[test]
fn fun_014a03b0_destroy_drops_catalogue_and_clears_registration() {
    let mut host = Lifecycle {
        definitions: vec![SyntaxDefinition {
            name: "VHDL".to_owned(),
            language_name: "VHDL".to_owned(),
        }],
        ..Lifecycle::default()
    };
    let mut window = embedded_window(SaveMode::CurrentTarget);
    window.create(&mut host);

    window.destroy(&mut host);

    assert!(window.syntax_definitions.is_empty());
    assert_eq!(host.cleared, 1);
    assert_eq!(window.lifecycle(), LifecycleState::Destroyed);
}

#[test]
fn fun_014a05a0_key_up_refreshes_cursor_status() {
    let mut window = embedded_window(SaveMode::CurrentTarget);
    let mut status = Status::default();

    window.editor_key_up(&mut status);

    assert_eq!(status.calls, 1);
    assert_eq!(window.cursor_status().map(|value| value.line), Some(1));
}

#[test]
fn fun_014a05c0_mouse_down_refreshes_cursor_status() {
    let mut window = embedded_window(SaveMode::CurrentTarget);
    let mut status = Status::default();

    window.editor_mouse_down(&mut status);

    assert_eq!(status.calls, 1);
    assert_eq!(window.cursor_status().map(|value| value.column), Some(7));
}

#[test]
fn fun_014a05e0_mouse_up_refreshes_cursor_status() {
    let mut window = embedded_window(SaveMode::CurrentTarget);
    let mut status = Status::default();

    window.editor_mouse_up(&mut status);

    assert_eq!(status.calls, 1);
    assert!(
        window
            .cursor_status()
            .is_some_and(|value| value.display_text.contains("03E5"))
    );
}

#[test]
fn fun_014a0600_show_clears_selection_enables_editor_option_and_refreshes_status() {
    let mut window = embedded_window(SaveMode::CurrentTarget);
    window.set_files(vec![FileNode {
        label: "one.vhd".to_owned(),
        content: Some("one".to_owned()),
        state_flags: 0,
        editing: false,
    }]);
    window.selected_file = Some(0);
    let mut status = Status::default();

    window.show(&mut status);

    assert_eq!(window.selected_file(), None);
    assert!(window.editor_show_option_enabled());
    assert_eq!(status.calls, 1);
    assert_eq!(window.lifecycle(), LifecycleState::Visible);
}

#[test]
fn fun_014a08a0_left_label_hit_loads_content_and_applies_syntax() {
    let mut window = embedded_window(SaveMode::CurrentTarget);
    window.set_files(vec![FileNode {
        label: "source.c".to_owned(),
        content: Some("int main(void) {}".to_owned()),
        state_flags: 0,
        editing: true,
    }]);
    let syntax = SyntaxDefinition {
        name: "C".to_owned(),
        language_name: C_AND_CPP_LANGUAGE.to_owned(),
    };
    let mut tree = Tree {
        hit: Some(FileTreeHit {
            zones: 0x08,
            node_index: Some(0),
        }),
        syntax: Some(syntax.clone()),
        global_options_enabled: true,
        ..Tree::default()
    };
    window.set_modified(true);

    assert!(window.file_tree_mouse_down(MouseButton::Left, 4, 8, &mut tree));

    assert_eq!(window.text(), "int main(void) {}");
    assert!(!window.modified());
    assert_eq!(window.selected_file(), Some(0));
    assert_eq!(window.current_syntax(), Some(&syntax));
    assert_eq!(tree.applied_syntaxes, [Some(syntax)]);
    assert_eq!(tree.global_option_calls, 1);
    assert_eq!(tree.c_cpp_option_calls, 1);

    tree.hit = Some(FileTreeHit {
        zones: 0x08,
        node_index: Some(0),
    });
    assert!(!window.file_tree_mouse_down(MouseButton::Right, 4, 8, &mut tree));
}

#[test]
fn both_target_class_writers_replace_embedded_content() {
    for class in [TargetClass::Primary, TargetClass::Alternate] {
        let mut target = HdlTarget {
            class,
            storage: HdlStorage::Embedded("old".to_owned()),
        };
        match class {
            TargetClass::Primary => Window::write_primary_target(&mut target, "new"),
            TargetClass::Alternate => Window::write_alternate_target(&mut target, "new"),
        }
        .expect("embedded write");
        assert_eq!(target.storage, HdlStorage::Embedded("new".to_owned()));
    }
}

#[test]
fn both_target_class_writers_save_external_utf8_text() {
    let folder = std::env::current_dir()
        .expect("current directory")
        .join(".temp")
        .join(format!("vhdl_targets_{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("temporary directory");
    for (index, class) in [TargetClass::Primary, TargetClass::Alternate]
        .into_iter()
        .enumerate()
    {
        let path = folder.join(format!("target_{index}.vhd"));
        let mut target = HdlTarget {
            class,
            storage: HdlStorage::External(path.clone()),
        };
        match class {
            TargetClass::Primary => Window::write_primary_target(&mut target, "entity β"),
            TargetClass::Alternate => Window::write_alternate_target(&mut target, "entity β"),
        }
        .expect("external write");
        assert_eq!(
            std::fs::read_to_string(path).expect("UTF-8 text"),
            "entity β"
        );
    }
    std::fs::remove_dir_all(&folder).expect("temporary cleanup");
}

#[test]
fn clean_save_is_a_complete_noop() {
    let mut window = embedded_window(SaveMode::CurrentTarget);
    let mut follow_up = FollowUp::default();
    assert!(!window.save(&mut follow_up).expect("clean save"));
    assert!(follow_up.calls.is_empty());
    assert_eq!(window.target.storage, HdlStorage::Embedded(String::new()));
}

#[test]
fn modified_save_marks_clean_before_writing_and_runs_follow_up() {
    let mut window = embedded_window(SaveMode::CurrentTarget);
    window.set_modified(true);
    let mut follow_up = FollowUp::default();
    assert!(window.save(&mut follow_up).expect("modified save"));
    assert!(!window.modified());
    assert_eq!(follow_up.calls, [false]);
    assert_eq!(
        window.target.storage,
        HdlStorage::Embedded("entity demo is\nend entity;".to_owned())
    );
}

#[test]
fn failed_current_save_retains_recovered_clean_state() {
    let mut window = Window::new(
        "text",
        SaveMode::CurrentTarget,
        HdlTarget {
            class: TargetClass::Primary,
            storage: HdlStorage::External(PathBuf::new()),
        },
    );
    window.set_modified(true);
    let error = window.save(&mut FollowUp::default());
    assert!(error.is_err());
    assert!(!window.modified());
}

#[test]
fn choose_file_save_as_cancel_is_noop_and_success_keeps_modified() {
    let mut window = embedded_window(SaveMode::ChooseFile);
    window.set_modified(true);
    let mut follow_up = FollowUp::default();
    assert!(!window.save_as(None, &mut follow_up).expect("cancel"));

    let folder = std::env::current_dir()
        .expect("current directory")
        .join(".temp")
        .join(format!("vhdl_editor_{}", std::process::id()));
    std::fs::create_dir_all(&folder).expect("temporary directory");
    let path = folder.join("saved.vhd");
    assert!(
        window
            .save_as(Some(&path), &mut follow_up)
            .expect("save as")
    );
    assert_eq!(
        std::fs::read_to_string(&path).expect("saved text"),
        window.text()
    );
    assert!(window.modified());
    assert!(follow_up.calls.is_empty());
    std::fs::remove_dir_all(&folder).expect("temporary cleanup");
}

#[test]
fn target_mode_save_as_uses_follow_up_result_for_modified_state() {
    let mut window = embedded_window(SaveMode::CurrentTarget);
    window.set_modified(true);
    let mut follow_up = FollowUp {
        result: false,
        ..FollowUp::default()
    };
    assert!(window.save_as(None, &mut follow_up).expect("target save"));
    assert!(window.modified());
    follow_up.result = true;
    assert!(
        window
            .save_as_from_toolbar(None, &mut follow_up)
            .expect("toolbar target save")
    );
    assert!(!window.modified());
    assert_eq!(follow_up.calls, [true, true]);
}

#[test]
fn select_all_and_copy_preserve_document_and_selection_mode() {
    let mut window = embedded_window(SaveMode::ChooseFile);
    window.set_selection_mode(2);
    window.select_all();
    assert_eq!(
        window.copy_payload(),
        Some(ClipboardPayload {
            text: window.text(),
            selection_mode: 2,
        })
    );
    assert!(!window.modified());
}

#[test]
fn empty_copy_and_close_request_do_not_save() {
    let mut window = embedded_window(SaveMode::CurrentTarget);
    assert_eq!(window.copy_payload(), None);
    window.set_modified(true);
    window.request_close();
    assert!(window.close_requested());
    assert!(window.modified());
    assert_eq!(window.target.storage, HdlStorage::Embedded(String::new()));
}

#[test]
fn update_routes_every_vhdl_editor_message() {
    let mut current = embedded_window(SaveMode::CurrentTarget);
    let _ = current.update(Message::Edit(text_editor::Action::Edit(
        text_editor::Edit::Paste("signal route : bit;".to_owned().into()),
    )));
    let _ = current.update(Message::Save);
    current.set_modified(true);
    let _ = current.update(Message::SaveAs);
    let _ = current.update(Message::SelectAll);
    let _ = current.update(Message::Copy);
    let _ = current.update(Message::ClipboardWritten);
    let _ = current.update(Message::RequestClose);

    assert!(current.close_requested());
    assert!(current.text().contains("signal route"));

    let mut choose_file = embedded_window(SaveMode::ChooseFile);
    let save_task = choose_file.update(Message::SaveAs);
    drop(save_task);
    let _ = choose_file.update(Message::SaveAsSelected(None));
    assert_eq!(choose_file.last_error(), None);
}
