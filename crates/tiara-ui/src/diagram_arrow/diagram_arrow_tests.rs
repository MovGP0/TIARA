use super::*;
use std::collections::HashMap;

#[derive(Debug)]
struct Reader {
    expected_version: u16,
    archived: Option<ArchivedArrow>,
}

impl ArrowArchiveReader for Reader {
    type Error = &'static str;

    fn read_arrow(&mut self, version: u16) -> Result<ArchivedArrow, Self::Error> {
        assert_eq!(version, self.expected_version);
        self.archived.take().ok_or("archive exhausted")
    }
}

#[derive(Debug, Default)]
struct Registry {
    objects: HashMap<DiagramObjectId, DiagramObjectHandle>,
    active_diagram: Option<DiagramObjectHandle>,
    registrations: Vec<(DiagramObjectHandle, DiagramObjectHandle)>,
    figures: Vec<(DiagramObjectHandle, String, DiagramObjectHandle)>,
}

#[derive(Debug, Default)]
struct Writer {
    records: Vec<ArchivedArrow>,
}

impl ArrowArchiveWriter for Writer {
    type Error = &'static str;

    fn write_arrow(&mut self, arrow: &ArchivedArrow) -> Result<(), Self::Error> {
        self.records.push(arrow.clone());
        Ok(())
    }
}

#[derive(Debug, Default)]
struct IdProvider {
    ids: HashMap<DiagramObjectHandle, DiagramObjectId>,
}

impl ArrowArchiveIdProvider for IdProvider {
    fn id_for(&self, handle: DiagramObjectHandle) -> Option<DiagramObjectId> {
        self.ids.get(&handle).copied()
    }
}

impl ArrowDiagramRegistry for Registry {
    fn resolve(&self, id: DiagramObjectId) -> Option<DiagramObjectHandle> {
        self.objects.get(&id).copied()
    }

    fn active_diagram(&self) -> Option<DiagramObjectHandle> {
        self.active_diagram
    }

    fn register_arrow(&mut self, target: DiagramObjectHandle, arrow: DiagramObjectHandle) {
        self.registrations.push((target, arrow));
    }

    fn add_figure(
        &mut self,
        owner: DiagramObjectHandle,
        collection_name: &str,
        arrow: DiagramObjectHandle,
    ) {
        self.figures
            .push((owner, collection_name.to_owned(), arrow));
    }
}

fn archived_arrow(transient: bool) -> ArchivedArrow {
    ArchivedArrow {
        id: Some(DiagramObjectId(4)),
        transient,
        geometry: ArrowGeometry {
            start_x: 1.0,
            start_y: 2.0,
            end_x: 3.0,
            end_y: 4.0,
        },
        relative_position: ArrowRelativePosition { x: 0.25, y: 0.75 },
        text: ArrowText {
            content: "load current".to_owned(),
        },
        pen: ArrowPen {
            color: 0x12_34_56,
            width: 2,
            style: 3,
        },
        style: ArrowStyle {
            option: 5,
            flags: 0x80,
        },
        owner_id: Some(DiagramObjectId(10)),
        attached_object_id: Some(DiagramObjectId(20)),
        attachment: ArrowAttachment {
            first: 0.4,
            second: 0.6,
        },
    }
}

#[test]
fn archive_reader_restores_fields_registers_target_and_adds_figure() {
    let archived = archived_arrow(false);
    let expected = archived.clone();
    let mut reader = Reader {
        expected_version: 0x71,
        archived: Some(archived),
    };
    let mut registry = Registry::default();
    registry
        .objects
        .insert(DiagramObjectId(10), DiagramObjectHandle(100));
    registry
        .objects
        .insert(DiagramObjectId(20), DiagramObjectHandle(200));
    let arrow_handle = DiagramObjectHandle(300);
    let mut arrow = DiagramArrow::default();

    arrow
        .read_from_archive(arrow_handle, 0x71, &mut reader, &mut registry)
        .unwrap();

    assert_eq!(arrow.id, expected.id);
    assert_eq!(arrow.geometry, expected.geometry);
    assert_eq!(arrow.relative_position, expected.relative_position);
    assert_eq!(arrow.text, expected.text);
    assert_eq!(arrow.pen, expected.pen);
    assert_eq!(arrow.style, expected.style);
    assert_eq!(arrow.owner, Some(DiagramObjectHandle(100)));
    assert_eq!(arrow.attached_object, Some(DiagramObjectHandle(200)));
    assert_eq!(arrow.attachment, expected.attachment);
    assert_eq!(
        registry.registrations,
        [(DiagramObjectHandle(200), arrow_handle)]
    );
    assert_eq!(
        registry.figures,
        [(DiagramObjectHandle(100), "Text".to_owned(), arrow_handle)]
    );
}

#[test]
fn unresolved_owner_falls_back_to_active_diagram() {
    let mut reader = Reader {
        expected_version: 0x50,
        archived: Some(archived_arrow(false)),
    };
    let mut registry = Registry {
        active_diagram: Some(DiagramObjectHandle(500)),
        ..Registry::default()
    };
    let arrow_handle = DiagramObjectHandle(600);
    let mut arrow = DiagramArrow::default();

    arrow
        .read_from_archive(arrow_handle, 0x50, &mut reader, &mut registry)
        .unwrap();

    assert_eq!(arrow.owner, Some(DiagramObjectHandle(500)));
    assert_eq!(arrow.attached_object, None);
    assert!(registry.registrations.is_empty());
    assert_eq!(
        registry.figures,
        [(DiagramObjectHandle(500), "Text".to_owned(), arrow_handle)]
    );
}

#[test]
fn transient_arrow_ignores_references_and_collection_registration() {
    let mut reader = Reader {
        expected_version: 0x71,
        archived: Some(archived_arrow(true)),
    };
    let mut registry = Registry::default();
    registry
        .objects
        .insert(DiagramObjectId(10), DiagramObjectHandle(100));
    registry
        .objects
        .insert(DiagramObjectId(20), DiagramObjectHandle(200));
    let mut arrow = DiagramArrow::default();

    arrow
        .read_from_archive(DiagramObjectHandle(300), 0x71, &mut reader, &mut registry)
        .unwrap();

    assert!(arrow.transient);
    assert_eq!(arrow.owner, None);
    assert_eq!(arrow.attached_object, None);
    assert!(registry.registrations.is_empty());
    assert!(registry.figures.is_empty());
}

#[test]
fn missing_owner_returns_error_without_changing_the_arrow() {
    let mut reader = Reader {
        expected_version: 0x71,
        archived: Some(archived_arrow(false)),
    };
    let mut registry = Registry::default();
    let mut arrow = DiagramArrow {
        text: ArrowText {
            content: "keep".to_owned(),
        },
        ..DiagramArrow::default()
    };

    let result =
        arrow.read_from_archive(DiagramObjectHandle(300), 0x71, &mut reader, &mut registry);

    assert_eq!(result, Err(ArrowArchiveReadError::MissingOwner));
    assert_eq!(arrow.text.content, "keep");
    assert!(registry.registrations.is_empty());
    assert!(registry.figures.is_empty());
}

#[test]
fn archive_writer_preserves_fields_and_resolves_reference_ids() {
    let arrow = DiagramArrow {
        id: Some(DiagramObjectId(4)),
        transient: false,
        geometry: ArrowGeometry {
            start_x: 1.0,
            start_y: 2.0,
            end_x: 3.0,
            end_y: 4.0,
        },
        relative_position: ArrowRelativePosition { x: 0.25, y: 0.75 },
        text: ArrowText {
            content: "load current".to_owned(),
        },
        pen: ArrowPen {
            color: 0x12_34_56,
            width: 2,
            style: 3,
        },
        style: ArrowStyle {
            option: 5,
            flags: 0x80,
        },
        owner: Some(DiagramObjectHandle(100)),
        attached_object: Some(DiagramObjectHandle(200)),
        attachment: ArrowAttachment {
            first: 0.4,
            second: 0.6,
        },
    };
    let mut ids = IdProvider::default();
    ids.ids
        .insert(DiagramObjectHandle(100), DiagramObjectId(10));
    ids.ids
        .insert(DiagramObjectHandle(200), DiagramObjectId(20));
    let mut writer = Writer::default();

    arrow.write_to_archive(&mut writer, &ids).unwrap();

    assert_eq!(
        writer.records,
        [ArchivedArrow {
            id: arrow.id,
            transient: arrow.transient,
            geometry: arrow.geometry,
            relative_position: arrow.relative_position,
            text: arrow.text,
            pen: arrow.pen,
            style: arrow.style,
            owner_id: Some(DiagramObjectId(10)),
            attached_object_id: Some(DiagramObjectId(20)),
            attachment: arrow.attachment,
        }]
    );
}

#[test]
fn archive_writer_keeps_absent_references_for_sentinel_encoding() {
    let arrow = DiagramArrow {
        id: Some(DiagramObjectId(4)),
        owner: None,
        attached_object: None,
        ..DiagramArrow::default()
    };
    let mut writer = Writer::default();

    arrow
        .write_to_archive(&mut writer, &IdProvider::default())
        .unwrap();

    assert_eq!(writer.records[0].owner_id, None);
    assert_eq!(writer.records[0].attached_object_id, None);
}

#[test]
fn archive_writer_rejects_live_reference_without_stable_id() {
    let arrow = DiagramArrow {
        owner: Some(DiagramObjectHandle(100)),
        ..DiagramArrow::default()
    };
    let mut writer = Writer::default();

    let result = arrow.write_to_archive(&mut writer, &IdProvider::default());

    assert_eq!(
        result,
        Err(ArrowArchiveWriteError::MissingObjectId(
            DiagramObjectHandle(100)
        ))
    );
    assert!(writer.records.is_empty());
}
