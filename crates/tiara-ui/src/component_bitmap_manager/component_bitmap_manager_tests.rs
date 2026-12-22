use std::cell::Cell;

use super::*;

struct AddPort {
    chosen_path: Option<String>,
    loaded: Result<LoadedBitmap, String>,
    initial_paths: Vec<String>,
}

impl AddPicturePort for AddPort {
    fn choose_bitmap_path(&mut self, initial_path: &str) -> Option<String> {
        self.initial_paths.push(initial_path.to_owned());
        self.chosen_path.clone()
    }

    fn load_bitmap(&mut self, _path: &str) -> Result<LoadedBitmap, String> {
        self.loaded.clone()
    }
}

struct ExportPort {
    chosen_path: Result<Option<PathBuf>, String>,
    requests: Vec<ExportDialogRequest>,
    saves: Vec<(PathBuf, BitmapFrame)>,
}

impl ExportBitmapPort for ExportPort {
    fn choose_export_path(
        &mut self,
        request: &ExportDialogRequest,
    ) -> Result<Option<PathBuf>, String> {
        self.requests.push(request.clone());
        self.chosen_path.clone()
    }

    fn save_bitmap(&mut self, path: &Path, bitmap: &BitmapFrame) -> Result<(), String> {
        self.saves.push((path.to_path_buf(), bitmap.clone()));
        Ok(())
    }
}

#[derive(Default)]
struct Viewport {
    directions: Vec<DragScrollDirection>,
}

impl TreeViewportPort for Viewport {
    fn scroll_one_visible_node(&mut self, direction: DragScrollDirection) {
        self.directions.push(direction);
    }
}

fn frame(value: u8) -> BitmapFrame {
    BitmapFrame {
        width: 2,
        height: 1,
        pixels: vec![value; 8],
    }
}

fn picture(name: &str, index: usize) -> MappingNode {
    MappingNode::picture(name, index)
}

fn valid_roots() -> [MappingNode; FIXED_ROOT_COUNT] {
    [
        MappingNode::variant(
            "Normal",
            vec![
                MappingNode::group("Group 1", vec![picture("A", 0), picture("B", 1)]),
                MappingNode::group("Group 2", vec![picture("C", 2), picture("D", 3)]),
            ],
        ),
        MappingNode::variant(
            "Selected",
            vec![
                MappingNode::group("Group 1", vec![picture("E", 4), picture("F", 5)]),
                MappingNode::group("Group 2", vec![picture("G", 6), picture("H", 7)]),
            ],
        ),
        MappingNode::variant("Disabled", Vec::new()),
    ]
}

#[test]
fn error_messages_cover_every_component_bitmap_failure() {
    let export_errors = [
        (
            ExportBitmapError::Dialog("dialog failed".to_owned()),
            "dialog failed",
        ),
        (
            ExportBitmapError::InvalidSelection,
            "the selection cannot be exported",
        ),
        (
            ExportBitmapError::MissingPreviewFrame(3),
            "preview frame 3 does not exist",
        ),
        (
            ExportBitmapError::InvalidFrameData,
            "preview frame data is invalid",
        ),
        (
            ExportBitmapError::InconsistentFrameSize,
            "preview frames have inconsistent dimensions",
        ),
        (
            ExportBitmapError::SizeOverflow,
            "export bitmap dimensions are too large",
        ),
        (
            ExportBitmapError::Save("save failed".to_owned()),
            "save failed",
        ),
    ];
    for (error, expected) in export_errors {
        assert_eq!(error.to_string(), expected);
    }

    let extraction_errors = [
        (ExtractionError::InvalidZoom, "picture zoom is not a number"),
        (
            ExtractionError::MissingPictureIndex("Picture".to_owned()),
            "picture node 'Picture' has no preview index",
        ),
        (
            ExtractionError::MissingPreviewFrame(4),
            "preview frame 4 does not exist",
        ),
        (
            ExtractionError::InconsistentFrameSize,
            "preview frames have inconsistent dimensions",
        ),
        (
            ExtractionError::LayoutCountTooLarge,
            "bitmap layout count does not fit in one byte",
        ),
    ];
    for (error, expected) in extraction_errors {
        assert_eq!(error.to_string(), expected);
    }

    let drop_errors = [
        (
            TreeDropError::MissingDragSource,
            "no tree drag source is stored",
        ),
        (
            TreeDropError::InvalidSource,
            "the tree drag source is invalid",
        ),
        (
            TreeDropError::InvalidTarget,
            "the tree drop target is invalid",
        ),
        (
            TreeDropError::MissingPreviewFrame(5),
            "preview frame 5 does not exist",
        ),
    ];
    for (error, expected) in drop_errors {
        assert_eq!(error.to_string(), expected);
    }

    assert_eq!(
        AddPictureError::Load("load failed".to_owned()).to_string(),
        "load failed"
    );
    assert_eq!(
        AddPictureError::UnsupportedPixelFormat(BitmapPixelFormat::Other(32)).to_string(),
        "unsupported bitmap pixel format: Other(32)"
    );
    assert_eq!(
        AddPictureError::InvalidSelection.to_string(),
        "the selected tree node does not exist"
    );
}

#[test]
fn update_routes_every_component_bitmap_message_family() {
    let mut dialog = window();

    drop(dialog.update(Message::Created {
        width: 381,
        height: 410,
    }));
    drop(dialog.update(Message::Add));
    drop(dialog.update(Message::Modify));
    drop(dialog.update(Message::Delete));
    drop(dialog.update(Message::Export));
    drop(dialog.update(Message::Group));
    drop(dialog.update(Message::TreeSelected(vec![0, 0, 0])));
    drop(dialog.update(Message::TreeSelectionChanging(vec![0, 0, 1])));
    dialog
        .begin_tree_drag(&[0, 0, 0])
        .expect("the first picture should be draggable");
    drop(dialog.update(Message::TreeDropped {
        target_path: vec![0, 1],
        hit: TreeDropHit::OnItem,
        operation: TreeDragOperation::Move,
    }));
    drop(dialog.update(Message::TreeDragEnded));
    drop(dialog.update(Message::TreeKeyDown {
        key: TreeKey::C,
        modifiers: TreeKeyModifiers {
            shift: false,
            control: true,
        },
        tree_owns_drag: false,
    }));
    drop(dialog.update(Message::TreeMouseDown {
        hit_path: Some(vec![0, 1, 2]),
        button: TreeMouseButton::Left,
        modifiers: TreeMouseModifiers::default(),
        screen_position: ScreenPoint { x: 10, y: 20 },
    }));
    drop(dialog.update(Message::NameChanged("Renamed".to_owned())));
    drop(dialog.update(Message::ZoomChanged("2".to_owned())));
    drop(dialog.update(Message::Accept));
    drop(dialog.update(Message::Cancel));
    drop(dialog.update(Message::DeleteAll));

    assert_eq!(dialog.modal_result(), Some(ModalResult::Cancel));
    assert_eq!(dialog.zoom_text, "2");
}

#[test]
fn path_adjustment_covers_unrelated_descendant_and_later_sibling_targets() {
    assert_eq!(adjust_path_after_removal(&[], &[0]), None);
    assert_eq!(adjust_path_after_removal(&[0, 0], &[1]), Some(vec![1]));
    assert_eq!(adjust_path_after_removal(&[0, 0], &[0, 0, 1]), None);
    assert_eq!(
        adjust_path_after_removal(&[0, 0], &[0, 1]),
        Some(vec![0, 0])
    );
    assert_eq!(
        adjust_path_after_removal(&[0, 1], &[0, 0]),
        Some(vec![0, 0])
    );
    assert_eq!(
        adjust_path_after_removal(&[0, 0], &[1, 1]),
        Some(vec![1, 1])
    );
}

fn window() -> Window {
    Window::new(valid_roots(), (0_u8..8).map(frame).collect(), true, 0.75)
}

#[test]
fn validator_accepts_matching_available_variants() {
    assert!(!window().has_structure_error());
}

#[test]
fn fun_017a47f0_fixes_maximum_size_selects_first_root_and_sets_help_context() {
    let mut dialog = window();

    drop(dialog.update(Message::Created {
        width: 381,
        height: 410,
    }));

    assert_eq!(
        dialog.constraints(),
        WindowConstraints {
            max_width: Some(381),
            max_height: Some(410),
        }
    );
    assert_eq!(dialog.selected_root_index(), Some(0));
    assert_eq!(dialog.help_context(), HELP_CONTEXT);
}

#[test]
fn fun_017a48e0_adds_rgb24_bitmap_below_selection_and_initializes_empty_preview() {
    let mut dialog = window();
    dialog.on_create(381, 410);
    dialog.delete_all();
    let bitmap = frame(42);
    let mut port = AddPort {
        chosen_path: Some("C:/bitmaps/switch.bmp".to_owned()),
        loaded: Ok(LoadedBitmap {
            frame: bitmap.clone(),
            pixel_format: BitmapPixelFormat::Rgb24,
            top_left_color: 0x00_11_22_33,
        }),
        initial_paths: Vec::new(),
    };

    let outcome = dialog
        .add_picture(&mut port)
        .expect("24-bit bitmap should be added");

    assert_eq!(outcome, AddPictureOutcome::Added { preview_index: 0 });
    assert_eq!(port.initial_paths, vec![String::new()]);
    assert_eq!(dialog.last_bitmap_path(), "C:/bitmaps/switch.bmp");
    assert_eq!(dialog.transparency_color(), Some(0x00_11_22_33));
    assert_eq!(dialog.preview_frames, vec![bitmap]);
    assert_eq!(dialog.roots()[0].children[0], picture("Picture #0", 0));
    assert!(!dialog.staged_empty());

    drop(dialog.update(Message::Add));
    assert!(dialog.take_add_request());
    assert!(!dialog.take_add_request());
}

#[test]
fn fun_017a48e0_cancel_is_no_op_and_non_rgb24_is_rejected() {
    let mut dialog = window();
    dialog.on_create(381, 410);
    let before = dialog.clone();
    let mut cancelled = AddPort {
        chosen_path: None,
        loaded: Err("must not load".to_owned()),
        initial_paths: Vec::new(),
    };

    assert_eq!(
        dialog.add_picture(&mut cancelled),
        Ok(AddPictureOutcome::Cancelled)
    );
    assert_eq!(dialog.roots, before.roots);
    assert_eq!(dialog.preview_frames, before.preview_frames);

    let mut unsupported = AddPort {
        chosen_path: Some("C:/bitmaps/indexed.bmp".to_owned()),
        loaded: Ok(LoadedBitmap {
            frame: frame(7),
            pixel_format: BitmapPixelFormat::Other(3),
            top_left_color: 0,
        }),
        initial_paths: Vec::new(),
    };
    assert_eq!(
        dialog.add_picture(&mut unsupported),
        Err(AddPictureError::UnsupportedPixelFormat(
            BitmapPixelFormat::Other(3)
        ))
    );
    assert_eq!(dialog.last_bitmap_path(), "C:/bitmaps/indexed.bmp");
    assert_eq!(dialog.preview_frames, before.preview_frames);
}

#[test]
fn fun_017a4b70_replaces_selected_preview_and_rebuilds_node_at_parent_end() {
    let mut dialog = window();
    dialog.on_create(381, 410);
    dialog
        .select_path(&[0, 0, 0])
        .expect("first picture should exist");
    let replacement = frame(88);
    let mut port = AddPort {
        chosen_path: Some("C:/bitmaps/replacement.bmp".to_owned()),
        loaded: Ok(LoadedBitmap {
            frame: replacement.clone(),
            pixel_format: BitmapPixelFormat::Rgb24,
            top_left_color: 0x00_aa_bb_cc,
        }),
        initial_paths: Vec::new(),
    };

    let outcome = dialog
        .modify_selected_picture(&mut port)
        .expect("RGB24 replacement should succeed");

    assert_eq!(outcome, ModifyPictureOutcome::Replaced { preview_index: 0 });
    assert_eq!(dialog.preview_frames[0], replacement);
    assert_eq!(dialog.roots[0].children[0].children[0], picture("B", 1));
    assert_eq!(
        dialog.roots[0].children[0].children[1],
        picture("Picture #0", 0)
    );
    assert_eq!(dialog.selected_path, vec![0, 0]);
    assert_eq!(dialog.transparency_color(), None);

    drop(dialog.update(Message::Modify));
    assert!(dialog.take_modify_request());
    assert!(!dialog.take_modify_request());
}

#[test]
fn fun_017a4b70_rejected_replacement_keeps_frame_but_leaves_node_removed() {
    let mut dialog = window();
    dialog.on_create(381, 410);
    dialog
        .select_path(&[0, 0, 0])
        .expect("first picture should exist");
    let old_frame = dialog.preview_frames[0].clone();
    let mut port = AddPort {
        chosen_path: Some("C:/bitmaps/indexed.bmp".to_owned()),
        loaded: Ok(LoadedBitmap {
            frame: frame(9),
            pixel_format: BitmapPixelFormat::Other(3),
            top_left_color: 0,
        }),
        initial_paths: Vec::new(),
    };

    assert_eq!(
        dialog.modify_selected_picture(&mut port),
        Err(AddPictureError::UnsupportedPixelFormat(
            BitmapPixelFormat::Other(3)
        ))
    );
    assert_eq!(dialog.preview_frames[0], old_frame);
    assert_eq!(dialog.roots[0].children[0].children.len(), 1);
    assert_eq!(dialog.roots[0].children[0].children[0], picture("B", 1));
    assert_eq!(dialog.last_bitmap_path(), "C:/bitmaps/indexed.bmp");
}

#[test]
fn fun_017a4f60_deletes_selected_node_and_marks_three_roots_empty() {
    let mut dialog = window();
    dialog.on_create(381, 410);
    dialog.delete_all();
    let retained_frame = frame(12);
    let mut port = AddPort {
        chosen_path: Some("C:/bitmaps/only.bmp".to_owned()),
        loaded: Ok(LoadedBitmap {
            frame: retained_frame.clone(),
            pixel_format: BitmapPixelFormat::Rgb24,
            top_left_color: 0x00_10_20_30,
        }),
        initial_paths: Vec::new(),
    };
    dialog
        .add_picture(&mut port)
        .expect("single picture should be added");
    dialog
        .select_path(&[0, 0])
        .expect("added picture should exist");

    dialog
        .delete_selected()
        .expect("selected picture should be deleted");

    assert!(dialog.roots.iter().all(|root| root.children.is_empty()));
    assert_eq!(dialog.preview_frames, vec![retained_frame]);
    assert!(dialog.staged_empty());
    assert_eq!(dialog.selected_path, vec![0]);

    drop(dialog.update(Message::Delete));
    assert!(dialog.take_delete_request());
    assert!(!dialog.take_delete_request());
}

#[test]
fn fun_017a4fb0_exports_picture_and_uses_scoped_bitmap_dialog_settings() {
    let mut dialog = window();
    dialog.on_create(381, 410);
    dialog
        .select_path(&[0, 0, 1])
        .expect("second picture should exist");
    let path = PathBuf::from("C:/exports/picture.bmp");
    let mut port = ExportPort {
        chosen_path: Ok(Some(path.clone())),
        requests: Vec::new(),
        saves: Vec::new(),
    };

    let outcome = dialog
        .export_selected(&mut port)
        .expect("picture export should succeed");

    assert_eq!(
        outcome,
        ExportBitmapOutcome::Saved {
            path: path.clone(),
            bitmap: frame(1),
        }
    );
    assert_eq!(
        port.requests,
        vec![ExportDialogRequest {
            initial_path: String::new(),
            filter: BITMAP_EXPORT_FILTER,
            default_extension: BITMAP_DEFAULT_EXTENSION,
        }]
    );
    assert_eq!(port.saves, vec![(path, frame(1))]);

    drop(dialog.update(Message::Export));
    assert!(dialog.take_export_request());
    assert!(!dialog.take_export_request());
}

#[test]
fn fun_017a4fb0_exports_immediate_picture_children_as_horizontal_strip() {
    let mut dialog = window();
    dialog.on_create(381, 410);
    dialog
        .select_path(&[0, 0])
        .expect("first group should exist");
    let path = PathBuf::from("C:/exports/group.bmp");
    let mut port = ExportPort {
        chosen_path: Ok(Some(path.clone())),
        requests: Vec::new(),
        saves: Vec::new(),
    };

    let outcome = dialog
        .export_selected(&mut port)
        .expect("group export should succeed");

    let expected = BitmapFrame {
        width: 4,
        height: 1,
        pixels: [vec![0; 8], vec![1; 8]].concat(),
    };
    assert_eq!(
        outcome,
        ExportBitmapOutcome::Saved {
            path: path.clone(),
            bitmap: expected.clone(),
        }
    );
    assert_eq!(port.saves, vec![(path, expected)]);
}

#[test]
fn fun_017a4fb0_cancel_does_not_build_or_save_an_export() {
    let dialog = window();
    let mut port = ExportPort {
        chosen_path: Ok(None),
        requests: Vec::new(),
        saves: Vec::new(),
    };

    assert_eq!(
        dialog.export_selected(&mut port),
        Ok(ExportBitmapOutcome::Cancelled)
    );
    assert!(port.saves.is_empty());
}

#[test]
fn fun_017a5360_adds_numbered_groups_below_the_selected_node() {
    let mut dialog = window();
    dialog.on_create(381, 410);
    let old_child_count = dialog.roots[0].children.len();

    assert_eq!(dialog.add_group(), Ok("Group #0".to_owned()));
    assert_eq!(dialog.add_group(), Ok("Group #1".to_owned()));

    assert_eq!(dialog.next_group_number(), 2);
    assert_eq!(
        dialog.roots[0].children[old_child_count],
        MappingNode::group("Group #0", Vec::new())
    );
    assert_eq!(
        dialog.roots[0].children[old_child_count + 1],
        MappingNode::group("Group #1", Vec::new())
    );
    assert_eq!(dialog.selected_path, vec![0]);

    drop(dialog.update(Message::Group));
    assert!(dialog.take_group_request());
    assert!(!dialog.take_group_request());
}

#[test]
fn fun_017a5440_enables_add_for_roots_and_groups_only() {
    let mut dialog = window();
    dialog.on_create(381, 410);
    assert!(dialog.can_add());

    dialog
        .select_path(&[0, 0])
        .expect("first group should exist");
    assert!(dialog.can_add());

    dialog
        .select_path(&[0, 0, 0])
        .expect("first picture should exist");
    assert!(!dialog.can_add());

    dialog.selected_path.clear();
    assert!(!dialog.can_add());
}

#[test]
fn fun_017a54b0_enables_delete_for_non_root_nodes_only() {
    let mut dialog = window();
    dialog.on_create(381, 410);
    assert!(!dialog.can_delete());

    dialog
        .select_path(&[0, 0])
        .expect("first group should exist");
    assert!(dialog.can_delete());

    dialog
        .select_path(&[0, 0, 0])
        .expect("first picture should exist");
    assert!(dialog.can_delete());

    dialog.selected_path.clear();
    assert!(!dialog.can_delete());
}

#[test]
fn fun_017a5510_enables_modify_for_picture_selection_only() {
    let mut dialog = window();
    dialog.on_create(381, 410);
    assert!(!dialog.can_modify());

    dialog
        .select_path(&[0, 0])
        .expect("first group should exist");
    assert!(!dialog.can_modify());

    dialog
        .select_path(&[0, 0, 0])
        .expect("first picture should exist");
    assert!(dialog.can_modify());

    dialog.selected_path.clear();
    assert!(!dialog.can_modify());
}

#[test]
fn fun_017a5560_enables_export_for_picture_or_first_picture_child() {
    let mut dialog = window();
    dialog.on_create(381, 410);
    assert!(!dialog.can_export());

    dialog
        .select_path(&[0, 0])
        .expect("first group should exist");
    assert!(dialog.can_export());

    dialog
        .select_path(&[0, 0, 0])
        .expect("first picture should exist");
    assert!(dialog.can_export());

    dialog.select_path(&[0]).expect("first root should exist");
    dialog.add_group().expect("empty group should be added");
    dialog
        .select_path(&[0, 2])
        .expect("empty group should exist");
    assert!(!dialog.can_export());

    dialog.selected_path.clear();
    assert!(!dialog.can_export());
}

#[test]
fn fun_017a55e0_enables_group_for_root_selection_only() {
    let mut dialog = window();
    dialog.on_create(381, 410);
    assert!(dialog.can_group());

    dialog
        .select_path(&[0, 0])
        .expect("first group should exist");
    assert!(!dialog.can_group());

    dialog
        .select_path(&[0, 0, 0])
        .expect("first picture should exist");
    assert!(!dialog.can_group());

    dialog.selected_path.clear();
    assert!(!dialog.can_group());
}

#[test]
fn fun_017a5640_picture_selection_sets_name_and_editor_availability() {
    let mut dialog = window();
    dialog.on_create(381, 410);
    assert!(!dialog.picture_editors_enabled());
    assert_eq!(dialog.selected_picture_path(), None);

    dialog
        .tree_selection_changed(&[0, 0, 0])
        .expect("first picture should exist");

    assert!(dialog.picture_editors_enabled());
    assert_eq!(dialog.selected_picture_path(), Some([0, 0, 0].as_slice()));
    assert_eq!(dialog.name_text(), "A");
    drop(dialog.update(Message::NameChanged("Renamed".to_owned())));
    assert_eq!(dialog.name_text(), "Renamed");

    dialog
        .tree_selection_changed(&[0, 0])
        .expect("first group should exist");

    assert!(!dialog.picture_editors_enabled());
    assert_eq!(dialog.selected_picture_path(), None);
    assert_eq!(dialog.name_text(), "Renamed");
    drop(dialog.update(Message::NameChanged("Ignored".to_owned())));
    assert_eq!(dialog.name_text(), "Renamed");
}

#[test]
fn fun_017a56b0_commits_name_fallback_and_target_selected_preview() {
    let mut dialog = window();
    dialog.on_create(381, 410);
    dialog
        .tree_selection_changed(&[0, 0, 0])
        .expect("first picture should exist");
    drop(dialog.update(Message::NameChanged(String::new())));

    dialog
        .tree_selection_changing(&[0, 0, 1])
        .expect("second picture should exist");

    assert_eq!(dialog.name_text(), "Picture #0");
    assert_eq!(dialog.roots[0].children[0].children[0].name, "Picture #0");
    assert_eq!(dialog.selected_picture_path(), Some([0, 0, 0].as_slice()));
    assert_eq!(dialog.pending_selection_preview_index(), Some(1));

    dialog
        .tree_selection_changing(&[0, 0])
        .expect("group should exist");
    assert_eq!(dialog.pending_selection_preview_index(), None);
}

#[test]
fn fun_017a5810_moves_picture_as_child_of_target_group() {
    let mut dialog = window();
    dialog.on_create(381, 410);
    dialog
        .select_path(&[0, 0, 0])
        .expect("first picture should exist");
    dialog
        .begin_tree_drag(&[0, 0, 0])
        .expect("first picture should be draggable");

    let outcome = dialog
        .tree_drag_drop(&[0, 1], TreeDropHit::OnItem, TreeDragOperation::Move)
        .expect("picture move should succeed");

    assert_eq!(
        outcome,
        TreeDropOutcome::Moved {
            path: vec![0, 1, 2]
        }
    );
    assert_eq!(dialog.roots[0].children[0].children, vec![picture("B", 1)]);
    assert_eq!(
        dialog.roots[0].children[1].children,
        vec![picture("C", 2), picture("D", 3), picture("A", 0)]
    );
    assert_eq!(dialog.selected_path, vec![0, 1, 2]);
    assert_eq!(dialog.preview_frames.len(), 8);
}

#[test]
fn fun_017a5810_ignores_self_drop_and_inserts_a_group_before_its_sibling() {
    let mut dialog = window();
    dialog
        .select_path(&[0, 0, 0])
        .expect("first picture should exist");
    dialog
        .begin_tree_drag(&[0, 0, 0])
        .expect("first picture should be draggable");
    assert_eq!(
        dialog.tree_drag_drop(&[0, 0, 0], TreeDropHit::OnItem, TreeDragOperation::Move),
        Ok(TreeDropOutcome::Ignored)
    );

    dialog
        .select_path(&[0, 0])
        .expect("first group should exist");
    dialog
        .begin_tree_drag(&[0, 0])
        .expect("first group should be draggable");
    assert_eq!(
        dialog.tree_drag_drop(&[0, 1], TreeDropHit::OnItem, TreeDragOperation::Move),
        Ok(TreeDropOutcome::Moved { path: vec![0, 0] })
    );
    assert_eq!(dialog.roots[0].children[0].name, "Group 1");
    assert_eq!(dialog.roots[0].children[1].name, "Group 2");
}

#[test]
fn fun_017a5810_copies_group_children_with_new_preview_indexes() {
    let mut dialog = window();
    dialog.on_create(381, 410);
    dialog
        .select_path(&[0, 0])
        .expect("first group should exist");
    dialog
        .begin_tree_drag(&[0, 0])
        .expect("first group should be draggable");

    let outcome = dialog
        .tree_drag_drop(&[1], TreeDropHit::OnItem, TreeDragOperation::Copy)
        .expect("group copy should succeed");

    assert_eq!(
        outcome,
        TreeDropOutcome::Copied {
            paths: vec![vec![1, 2, 0], vec![1, 2, 1]]
        }
    );
    let copied_group = &dialog.roots[1].children[2];
    assert_eq!(copied_group.name, "Group #0");
    assert_eq!(
        copied_group.children,
        vec![picture("Picture #8", 8), picture("Picture #9", 9)]
    );
    assert_eq!(dialog.preview_frames[8], frame(0));
    assert_eq!(dialog.preview_frames[9], frame(1));
    assert_eq!(dialog.next_group_number(), 1);
}

#[test]
fn fun_017a5810_ignores_drop_outside_item_and_group_on_picture() {
    let mut dialog = window();
    dialog.on_create(381, 410);
    dialog
        .select_path(&[0, 0])
        .expect("first group should exist");
    dialog
        .begin_tree_drag(&[0, 0])
        .expect("first group should be draggable");
    let before = dialog.clone();

    assert_eq!(
        dialog.tree_drag_drop(&[1], TreeDropHit::OutsideItem, TreeDragOperation::Move),
        Ok(TreeDropOutcome::Ignored)
    );
    assert_eq!(dialog.roots, before.roots);
    assert_eq!(
        dialog.tree_drag_drop(&[1, 0, 0], TreeDropHit::OnItem, TreeDragOperation::Copy),
        Ok(TreeDropOutcome::Ignored)
    );
    assert_eq!(dialog.roots, before.roots);
}

#[test]
fn fun_017a59d0_accepts_drag_and_controls_edge_scroll_timer() {
    let mut dialog = window();
    let mut viewport = Viewport::default();

    assert_eq!(
        dialog.tree_drag_over(0, 10, 240, 404, &mut viewport),
        DragOverOutcome {
            accepted: true,
            scrolled: None,
        }
    );
    assert_eq!(dialog.drag_scroll_state(), DragScrollState::Idle);

    assert_eq!(
        dialog.tree_drag_over(20, 10, 240, 404, &mut viewport),
        DragOverOutcome {
            accepted: true,
            scrolled: Some(DragScrollDirection::Up),
        }
    );
    assert_eq!(
        dialog.drag_scroll_state(),
        DragScrollState::Active(DragScrollDirection::Up)
    );
    assert_eq!(viewport.directions, vec![DragScrollDirection::Up]);

    assert_eq!(
        dialog.tree_drag_over(20, 390, 240, 404, &mut viewport),
        DragOverOutcome {
            accepted: true,
            scrolled: None,
        }
    );
    assert_eq!(viewport.directions, vec![DragScrollDirection::Up]);

    assert_eq!(
        dialog.tree_drag_over(20, 200, 240, 404, &mut viewport),
        DragOverOutcome {
            accepted: true,
            scrolled: None,
        }
    );
    assert_eq!(dialog.drag_scroll_state(), DragScrollState::Idle);

    assert_eq!(
        dialog.tree_drag_over(20, 390, 240, 404, &mut viewport),
        DragOverOutcome {
            accepted: true,
            scrolled: Some(DragScrollDirection::Down),
        }
    );
    assert_eq!(
        viewport.directions,
        vec![DragScrollDirection::Up, DragScrollDirection::Down]
    );
}

#[test]
fn fun_017a59d0_preserves_recovered_x_against_height_bound() {
    let mut dialog = window();
    let mut viewport = Viewport::default();

    let outcome = dialog.tree_drag_over(120, 10, 200, 100, &mut viewport);

    assert_eq!(
        outcome,
        DragOverOutcome {
            accepted: true,
            scrolled: None,
        }
    );
    assert!(viewport.directions.is_empty());
}

#[test]
fn fun_017a5aa0_stops_drag_scroll_without_clearing_drag_source() {
    let mut dialog = window();
    dialog.on_create(381, 410);
    dialog
        .begin_tree_drag(&[0, 0, 0])
        .expect("first picture should be draggable");
    let mut viewport = Viewport::default();
    dialog.tree_drag_over(20, 10, 240, 404, &mut viewport);
    assert_eq!(
        dialog.drag_scroll_state(),
        DragScrollState::Active(DragScrollDirection::Up)
    );

    drop(dialog.update(Message::TreeDragEnded));

    assert_eq!(dialog.drag_scroll_state(), DragScrollState::Idle);
    assert_eq!(dialog.drag_source_path(), Some([0, 0, 0].as_slice()));
}

#[test]
fn fun_017a6450_repeats_active_direction_and_ignores_idle_ticks() {
    let mut dialog = window();
    let mut viewport = Viewport::default();

    assert_eq!(dialog.tree_scroll_timer_tick(&mut viewport), None);
    assert!(viewport.directions.is_empty());

    dialog.drag_scroll_state = DragScrollState::Active(DragScrollDirection::Up);
    assert_eq!(
        dialog.tree_scroll_timer_tick(&mut viewport),
        Some(DragScrollDirection::Up)
    );
    assert_eq!(viewport.directions, vec![DragScrollDirection::Up]);
    assert_eq!(
        dialog.drag_scroll_state(),
        DragScrollState::Active(DragScrollDirection::Up)
    );

    dialog.drag_scroll_state = DragScrollState::Active(DragScrollDirection::Down);
    assert_eq!(
        dialog.tree_scroll_timer_tick(&mut viewport),
        Some(DragScrollDirection::Down)
    );
    assert_eq!(
        viewport.directions,
        vec![DragScrollDirection::Up, DragScrollDirection::Down]
    );
}

#[test]
fn fun_017a60c0_rewrites_control_letter_shortcuts() {
    let control = TreeKeyModifiers {
        shift: false,
        control: true,
    };

    assert_eq!(
        Window::tree_key_down(TreeKey::C, control, false),
        TreeKeyDownOutcome {
            key: TreeKey::Insert,
            modifiers: control,
            actions: vec![TreeKeyAction::Copy],
        }
    );
    assert_eq!(
        Window::tree_key_down(TreeKey::V, control, false),
        TreeKeyDownOutcome {
            key: TreeKey::Insert,
            modifiers: TreeKeyModifiers {
                shift: true,
                control: false,
            },
            actions: vec![TreeKeyAction::Paste],
        }
    );
    assert_eq!(
        Window::tree_key_down(TreeKey::X, control, false),
        TreeKeyDownOutcome {
            key: TreeKey::Delete,
            modifiers: TreeKeyModifiers {
                shift: true,
                control: false,
            },
            actions: vec![TreeKeyAction::Cut],
        }
    );
}

#[test]
fn fun_017a60c0_preserves_combined_insert_order_and_escape_drag_gate() {
    assert_eq!(
        Window::tree_key_down(
            TreeKey::Insert,
            TreeKeyModifiers {
                shift: true,
                control: true,
            },
            false,
        )
        .actions,
        vec![TreeKeyAction::Copy, TreeKeyAction::Paste]
    );
    assert!(
        Window::tree_key_down(TreeKey::Escape, TreeKeyModifiers::default(), false)
            .actions
            .is_empty()
    );
    assert_eq!(
        Window::tree_key_down(TreeKey::Escape, TreeKeyModifiers::default(), true).actions,
        vec![TreeKeyAction::CancelDrag]
    );

    let mut dialog = window();
    drop(dialog.update(Message::TreeKeyDown {
        key: TreeKey::C,
        modifiers: TreeKeyModifiers {
            shift: false,
            control: true,
        },
        tree_owns_drag: false,
    }));
    assert_eq!(dialog.take_key_actions(), vec![TreeKeyAction::Copy]);
    assert!(dialog.take_key_actions().is_empty());
}

#[test]
fn fun_017a61c0_stores_copy_drag_only_for_left_group_or_picture_press() {
    let mut dialog = window();
    let control = TreeMouseModifiers { control: true };
    let position = ScreenPoint { x: 120, y: 80 };

    let picture =
        dialog.tree_mouse_down(Some(&[0, 0, 0]), TreeMouseButton::Left, control, position);
    assert_eq!(picture.hit_path, Some(vec![0, 0, 0]));
    assert_eq!(picture.drag_operation, TreeDragOperation::Copy);
    assert_eq!(dialog.mouse_down_path(), Some([0, 0, 0].as_slice()));

    let root = dialog.tree_mouse_down(Some(&[0]), TreeMouseButton::Left, control, position);
    assert_eq!(root.drag_operation, TreeDragOperation::Move);

    let outside = dialog.tree_mouse_down(None, TreeMouseButton::Left, control, position);
    assert_eq!(outside.hit_path, None);
    assert_eq!(outside.drag_operation, TreeDragOperation::Move);
}

#[test]
fn fun_017a61c0_requests_context_menu_only_for_selected_right_click() {
    let mut dialog = window();
    dialog
        .select_path(&[0, 0, 0])
        .expect("first picture should be selectable");
    let position = ScreenPoint { x: 512, y: 240 };

    let selected = dialog.tree_mouse_down(
        Some(&[0, 0, 0]),
        TreeMouseButton::Right,
        TreeMouseModifiers::default(),
        position,
    );
    assert_eq!(selected.context_menu_position, Some(position));
    assert_eq!(dialog.take_context_menu_position(), Some(position));
    assert_eq!(dialog.take_context_menu_position(), None);

    let other = dialog.tree_mouse_down(
        Some(&[0, 0, 1]),
        TreeMouseButton::Right,
        TreeMouseModifiers::default(),
        ScreenPoint { x: 640, y: 360 },
    );
    assert_eq!(other.context_menu_position, None);
    assert_eq!(other.drag_operation, TreeDragOperation::Move);

    drop(dialog.update(Message::TreeMouseDown {
        hit_path: Some(vec![0, 0, 0]),
        button: TreeMouseButton::Right,
        modifiers: TreeMouseModifiers::default(),
        screen_position: position,
    }));
    assert_eq!(dialog.take_context_menu_position(), Some(position));
}

#[test]
fn fun_017a62b0_builds_picture_hint_and_expands_node_bounds() {
    let dialog = window();
    let bounds = TreeHintBounds {
        left: 8,
        top: 16,
        right: 120,
        bottom: 36,
    };

    assert_eq!(
        dialog.tree_picture_hint(true, Some(&[0, 0, 0]), Some(bounds)),
        TreeHintOutcome::Picture {
            text: "Name : A\r\nWidth : 2,  Height : 1\r\nRGB 24-bit".to_owned(),
            cursor_bounds: TreeHintBounds {
                right: 121,
                bottom: 37,
                ..bounds
            },
        }
    );
}

#[test]
fn fun_017a62b0_leaves_other_sources_and_hides_nonpictures() {
    let dialog = window();

    assert_eq!(
        dialog.tree_picture_hint(false, Some(&[0, 0, 0]), None),
        TreeHintOutcome::Unchanged
    );
    assert_eq!(
        dialog.tree_picture_hint(true, Some(&[0, 0]), None),
        TreeHintOutcome::Hidden
    );
    assert_eq!(
        dialog.tree_picture_hint(true, None, None),
        TreeHintOutcome::Hidden
    );
}

#[test]
fn fun_017a6470_updates_selected_picture_name_immediately() {
    let mut dialog = window();
    dialog
        .select_path(&[0, 0, 0])
        .expect("first picture should be selectable");

    drop(dialog.update(Message::NameChanged("New picture name".to_owned())));

    assert_eq!(dialog.name_text(), "New picture name");
    assert_eq!(
        node_at_path(&dialog.roots, &[0, 0, 0]).map(|node| node.name.as_str()),
        Some("New picture name")
    );

    dialog
        .select_path(&[0])
        .expect("variant root should be selectable");
    dialog
        .tree_name_changed("Ignored".to_owned())
        .expect("a disabled editor should be a no-op");
    assert_eq!(dialog.name_text(), "New picture name");
}

#[test]
fn validator_rejects_mixed_primary_layout_and_mismatched_variant() {
    let mut mixed = window();
    mixed.roots[0].children[1] = picture("C", 2);
    assert!(mixed.has_structure_error());

    let mut unequal_groups = window();
    unequal_groups.roots[0].children[1].children.pop();
    assert!(unequal_groups.has_structure_error());

    let mut mismatch = window();
    mismatch.roots[1].children[1].children.pop();
    assert!(mismatch.has_structure_error());
}

#[test]
fn invalid_ok_is_vetoed_once_with_exact_message() {
    let mut dialog = window();
    dialog.delete_all();
    dialog.request_accept();

    assert_eq!(dialog.modal_result(), Some(ModalResult::Accept));
    assert!(dialog.structure_error());
    assert_eq!(dialog.query_close(), CloseQueryOutcome::Vetoed);
    assert_eq!(dialog.close_message(), Some(STRUCTURE_ERROR_MESSAGE));
    assert!(!dialog.structure_error());
    assert_eq!(dialog.query_close(), CloseQueryOutcome::Allowed);
}

#[test]
fn delete_all_preserves_only_fixed_roots() {
    let mut dialog = window();
    dialog.preview_index = Some(3);

    dialog.delete_all();

    assert_eq!(dialog.roots().len(), FIXED_ROOT_COUNT);
    assert!(dialog.roots().iter().all(|root| root.children.is_empty()));
    assert_eq!(dialog.preview_index(), None);
    assert!(dialog.staged_empty());
}

#[test]
fn extraction_preserves_tree_order_and_clamps_zoom() {
    let extracted = window().extract().expect("valid mapping should extract");

    assert_eq!(extracted.layout.pictures_per_group, 2);
    assert_eq!(extracted.layout.group_count, 2);
    assert!(extracted.layout.has_second_variant);
    assert!(!extracted.layout.has_third_variant);
    assert_eq!(extracted.bitmap.frames[0], frame(0));
    assert_eq!(extracted.bitmap.frames[7], frame(7));
    assert_eq!(
        extracted.names,
        Some(
            ["A", "B", "C", "D", "E", "F", "G", "H"]
                .map(str::to_owned)
                .to_vec()
        )
    );
    assert!((extracted.zoom - 1.0).abs() < f32::EPSILON);
}

#[test]
fn extraction_omits_names_when_the_cache_mode_does_not_use_them() {
    let mut dialog = window();
    dialog.names_enabled = false;
    dialog.zoom_text = "2.5".to_owned();

    let extracted = dialog.extract().expect("valid mapping should extract");

    assert_eq!(extracted.names, None);
    assert!((extracted.zoom - 2.5).abs() < f32::EPSILON);
}

#[test]
fn accepted_commit_replaces_state_rebuilds_cache_and_refreshes() {
    let mut state = ComponentBitmapState {
        bitmap: Some(BitmapStrip {
            frame_width: 1,
            height: 1,
            frames: vec![frame(99)],
        }),
        names: Some(vec!["old".to_owned()]),
        ..ComponentBitmapState::default()
    };
    let refreshed = Cell::new(false);

    let accepted = state
        .commit_dialog(&window(), ModalResult::Accept, || refreshed.set(true))
        .expect("accepted mapping should commit");

    assert!(accepted);
    assert!(refreshed.get());
    assert_eq!(state.picture_count, 8);
    assert_eq!(state.name_count, 8);
    assert_eq!(
        state.preview_cache,
        (0_u8..8).map(frame).collect::<Vec<_>>()
    );
    assert!((state.zoom - 1.0).abs() < f32::EPSILON);
}

#[test]
fn cancel_keeps_caller_state_and_does_not_refresh() {
    let mut state = ComponentBitmapState {
        names: Some(vec!["old".to_owned()]),
        zoom: 3.0,
        ..ComponentBitmapState::default()
    };
    let before = state.clone();
    let refreshed = Cell::new(false);

    let accepted = state
        .commit_dialog(&window(), ModalResult::Cancel, || refreshed.set(true))
        .expect("cancel should not extract");

    assert!(!accepted);
    assert_eq!(state, before);
    assert!(!refreshed.get());
}

#[test]
fn failed_accepted_extraction_leaves_old_owned_objects_released() {
    let mut dialog = window();
    dialog.zoom_text = "invalid".to_owned();
    let mut state = ComponentBitmapState {
        bitmap: Some(BitmapStrip {
            frame_width: 1,
            height: 1,
            frames: vec![frame(99)],
        }),
        names: Some(vec!["old".to_owned()]),
        ..ComponentBitmapState::default()
    };

    let error = state
        .commit_dialog(&dialog, ModalResult::Accept, || {})
        .expect_err("invalid zoom should fail after release");

    assert_eq!(error, ExtractionError::InvalidZoom);
    assert_eq!(state.bitmap, None);
    assert_eq!(state.names, None);
}
