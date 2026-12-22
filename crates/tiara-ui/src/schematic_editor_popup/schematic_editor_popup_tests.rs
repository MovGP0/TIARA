use super::*;

#[derive(Debug, Default)]
struct McuHost {
    prepared: Vec<(String, ObjectHandle, u32)>,
    opened: Vec<(ObjectHandle, i32)>,
}

impl McuEditorHost for McuHost {
    fn popup_target(&mut self) -> ObjectHandle {
        ObjectHandle(11)
    }

    fn working_directory(&mut self) -> String {
        r"C:\TINA\Work".to_owned()
    }

    fn prepare_sources(
        &mut self,
        working_directory: &str,
        component: ObjectHandle,
        flags: u32,
    ) -> i32 {
        self.prepared
            .push((working_directory.to_owned(), component, flags));
        3
    }

    fn open_code_editor(&mut self, component: ObjectHandle, source: i32) {
        self.opened.push((component, source));
    }
}

#[test]
fn the_mcu_editor_prepares_the_sources_before_opening_them() {
    let mut host = McuHost::default();

    open_mcu_code_editor(&mut host);

    assert_eq!(
        host.prepared,
        [(r"C:\TINA\Work".to_owned(), ObjectHandle(11), 0xFFFF)]
    );
    assert_eq!(host.opened, [(ObjectHandle(11), 3)]);
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ActivateStep {
    Begin,
    Activate,
    Discard,
    Commit,
    Changed,
    Invalidate,
}

#[derive(Debug, Default)]
struct ActivateHost {
    blocked: bool,
    activated: bool,
    steps: Vec<ActivateStep>,
}

impl ActivateComponentsHost for ActivateHost {
    fn editing_blocked(&mut self) -> bool {
        self.blocked
    }

    fn begin_undo_record(&mut self) -> Option<UndoRecord> {
        self.steps.push(ActivateStep::Begin);
        Some(UndoRecord(1))
    }

    fn set_components_active(&mut self, _active: bool) {
        self.steps.push(ActivateStep::Activate);
    }

    fn any_component_activated(&mut self) -> bool {
        self.activated
    }

    fn discard_undo_record(&mut self, _record: UndoRecord) {
        self.steps.push(ActivateStep::Discard);
    }

    fn commit_undo_record(&mut self, _record: UndoRecord) {
        self.steps.push(ActivateStep::Commit);
    }

    fn mark_document_changed(&mut self) {
        self.steps.push(ActivateStep::Changed);
    }

    fn invalidate_canvas(&mut self) {
        self.steps.push(ActivateStep::Invalidate);
    }
}

#[test]
fn activating_components_commits_one_undo_step_and_repaints() {
    let mut host = ActivateHost {
        activated: true,
        ..ActivateHost::default()
    };

    assert!(activate_components(&mut host));

    assert_eq!(
        host.steps,
        [
            ActivateStep::Begin,
            ActivateStep::Activate,
            ActivateStep::Changed,
            ActivateStep::Commit,
            ActivateStep::Invalidate,
        ]
    );
}

#[test]
fn a_circuit_with_nothing_to_activate_leaves_no_undo_step_behind() {
    let mut host = ActivateHost::default();

    assert!(!activate_components(&mut host));

    assert_eq!(
        host.steps,
        [
            ActivateStep::Begin,
            ActivateStep::Activate,
            ActivateStep::Discard,
        ]
    );
}

#[test]
fn deactivating_takes_the_same_path_as_activating() {
    let mut host = ActivateHost {
        activated: true,
        ..ActivateHost::default()
    };

    assert!(deactivate_components(&mut host));

    assert_eq!(
        host.steps,
        [
            ActivateStep::Begin,
            ActivateStep::Activate,
            ActivateStep::Changed,
            ActivateStep::Commit,
            ActivateStep::Invalidate,
        ]
    );
}

#[test]
fn a_blocked_editor_activates_nothing() {
    let mut host = ActivateHost {
        blocked: true,
        activated: true,
        ..ActivateHost::default()
    };

    assert!(!activate_components(&mut host));
    assert!(host.steps.is_empty());
}

#[derive(Debug, Default)]
struct SystemCHost {
    chosen: Option<String>,
    code_model: bool,
    prompts: Vec<String>,
    assigned: Vec<(ObjectHandle, String)>,
    notices: Vec<(String, u16, u16)>,
}

impl SystemCDllHost for SystemCHost {
    fn popup_target(&mut self) -> ObjectHandle {
        ObjectHandle(4)
    }

    fn default_directory(&mut self) -> String {
        r"C:\TINA\Temp\conv".to_owned()
    }

    fn choose_dll(&mut self, initial_directory: &str) -> Option<String> {
        self.prompts.push(initial_directory.to_owned());
        self.chosen.clone()
    }

    fn has_code_model(&mut self, _component: ObjectHandle) -> bool {
        self.code_model
    }

    fn assign_dll(&mut self, component: ObjectHandle, path: &str) {
        self.assigned.push((component, path.to_owned()));
    }

    fn notify(&mut self, message: &str, kind: u16, duration: u16) {
        self.notices.push((message.to_owned(), kind, duration));
    }
}

#[test]
fn assigning_a_dll_confirms_it() {
    let mut host = SystemCHost {
        chosen: Some(r"C:\libs\block.dll".to_owned()),
        code_model: true,
        ..SystemCHost::default()
    };

    assert!(assign_systemc_dll(&mut host));

    assert_eq!(host.prompts, [r"C:\TINA\Temp\conv".to_owned()]);
    assert_eq!(
        host.assigned,
        [(ObjectHandle(4), r"C:\libs\block.dll".to_owned())]
    );
    assert_eq!(
        host.notices,
        [(
            SYSTEMC_ASSIGNED_MESSAGE.to_owned(),
            NOTIFICATION_KIND,
            NOTIFICATION_DURATION
        )]
    );
}

#[test]
fn a_cancelled_chooser_changes_nothing() {
    let mut host = SystemCHost {
        code_model: true,
        ..SystemCHost::default()
    };

    assert!(!assign_systemc_dll(&mut host));

    assert_eq!(host.prompts.len(), 1);
    assert!(host.assigned.is_empty());
    assert!(host.notices.is_empty());
}

#[test]
fn a_component_with_no_code_model_is_still_asked_for_a_dll_first() {
    // Pins the recovered order: the chooser runs before the component is
    // checked, so the dialog appears and then nothing happens.
    let mut host = SystemCHost {
        chosen: Some(r"C:\libs\block.dll".to_owned()),
        ..SystemCHost::default()
    };

    assert!(!assign_systemc_dll(&mut host));

    assert_eq!(host.prompts.len(), 1);
    assert!(host.assigned.is_empty());
    assert!(host.notices.is_empty());
}
