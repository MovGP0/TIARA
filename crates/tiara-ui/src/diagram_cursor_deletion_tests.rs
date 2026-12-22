use super::{
    DiagramCursorId, DiagramCursorObjectHandle, DiagramCursorOwnerHandle, DiagramCursorRemovalHost,
    SelectedCursorDeletionHost, SelectedDiagramCursor, dispatch_selected_cursor_deletion,
    remove_diagram_cursor,
};
use iced::Point;

struct Host {
    cursor_a_exists: bool,
    cursor_b_exists: bool,
    events: Vec<String>,
}

impl SelectedCursorDeletionHost for Host {
    fn cursor_exists(&mut self, cursor: DiagramCursorId) -> bool {
        self.events.push(format!("exists:{cursor:?}"));
        match cursor {
            DiagramCursorId::A => self.cursor_a_exists,
            DiagramCursorId::B => self.cursor_b_exists,
        }
    }

    fn release_cursor_button(&mut self, cursor: DiagramCursorId) {
        self.events.push(format!("release:{cursor:?}"));
    }

    fn invoke_cursor_button(&mut self, cursor: DiagramCursorId) {
        self.events.push(format!("invoke:{cursor:?}"));
    }
}

fn host() -> Host {
    Host {
        cursor_a_exists: true,
        cursor_b_exists: true,
        events: Vec::new(),
    }
}

#[test]
fn first_cursor_a_releases_and_invokes_a_button() {
    let mut host = host();
    let selection = [
        SelectedDiagramCursor { is_cursor_a: true },
        SelectedDiagramCursor { is_cursor_a: false },
    ];

    assert_eq!(
        dispatch_selected_cursor_deletion(&selection, &mut host),
        Ok(Some(DiagramCursorId::A))
    );
    assert_eq!(host.events, ["exists:A", "release:A", "invoke:A"]);
}

#[test]
fn missing_selected_cursor_is_a_silent_noop() {
    let mut host = host();
    host.cursor_b_exists = false;

    assert_eq!(
        dispatch_selected_cursor_deletion(
            &[SelectedDiagramCursor { is_cursor_a: false }],
            &mut host,
        ),
        Ok(None)
    );
    assert_eq!(host.events, ["exists:B"]);
}

#[test]
fn empty_selection_is_an_explicit_error_without_host_calls() {
    let mut host = host();

    assert!(dispatch_selected_cursor_deletion(&[], &mut host).is_err());
    assert!(host.events.is_empty());
}

struct RemovalHost {
    cursor: Option<DiagramCursorObjectHandle>,
    owner: Option<DiagramCursorOwnerHandle>,
    events: Vec<String>,
}

impl DiagramCursorRemovalHost for RemovalHost {
    fn cursor_object(&mut self, cursor: DiagramCursorId) -> Option<DiagramCursorObjectHandle> {
        self.events.push(format!("cursor:{cursor:?}"));
        self.cursor
    }

    fn cursor_owner(
        &mut self,
        cursor: DiagramCursorObjectHandle,
    ) -> Option<DiagramCursorOwnerHandle> {
        self.events.push(format!("owner:{}", cursor.0));
        self.owner
    }

    fn detach_from_owner(
        &mut self,
        owner: DiagramCursorOwnerHandle,
        cursor: DiagramCursorObjectHandle,
    ) {
        self.events.push(format!("detach:{}:{}", owner.0, cursor.0));
    }

    fn erase_cursor(&mut self, cursor: DiagramCursorObjectHandle) {
        self.events.push(format!("erase:{}", cursor.0));
    }

    fn update_diagram(&mut self, cursor: DiagramCursorObjectHandle, origin: Point) {
        self.events
            .push(format!("update:{}:{}:{}", cursor.0, origin.x, origin.y));
    }

    fn destroy_cursor(&mut self, cursor: DiagramCursorObjectHandle) {
        self.events.push(format!("destroy:{}", cursor.0));
    }

    fn clear_cursor_slot(&mut self, cursor: DiagramCursorId) {
        self.events.push(format!("clear:{cursor:?}"));
    }
}

#[test]
fn removal_detaches_erases_updates_destroys_and_clears_in_order() {
    let mut host = RemovalHost {
        cursor: Some(DiagramCursorObjectHandle(12)),
        owner: Some(DiagramCursorOwnerHandle(7)),
        events: Vec::new(),
    };

    assert!(remove_diagram_cursor(DiagramCursorId::A, &mut host));
    assert_eq!(
        host.events,
        [
            "cursor:A",
            "owner:12",
            "detach:7:12",
            "erase:12",
            "update:12:0:0",
            "destroy:12",
            "clear:A",
        ]
    );
}

#[test]
fn removal_without_owner_skips_detach_but_completes() {
    let mut host = RemovalHost {
        cursor: Some(DiagramCursorObjectHandle(4)),
        owner: None,
        events: Vec::new(),
    };

    assert!(remove_diagram_cursor(DiagramCursorId::B, &mut host));
    assert!(!host.events.iter().any(|event| event.starts_with("detach:")));
    assert_eq!(host.events.last().map(String::as_str), Some("clear:B"));
}

#[test]
fn missing_cursor_is_a_noop() {
    let mut host = RemovalHost {
        cursor: None,
        owner: Some(DiagramCursorOwnerHandle(7)),
        events: Vec::new(),
    };

    assert!(!remove_diagram_cursor(DiagramCursorId::A, &mut host));
    assert_eq!(host.events, ["cursor:A"]);
}
