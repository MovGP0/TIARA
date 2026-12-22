use std::cell::Cell;
use std::path::{Path, PathBuf};

use super::*;

fn object(id: u64, selected: bool, kind: ObjectKind) -> ShapeObject {
    let mut value = ShapeObject::new(
        id,
        kind,
        Bounds {
            x: 0.0,
            y: 0.0,
            width: 1.0,
            height: 1.0,
        },
    );
    value.selected = selected;
    value
}

fn ids(window: &Window) -> Vec<u64> {
    window
        .document
        .current()
        .expect("current device")
        .objects
        .iter()
        .map(|item| item.id.0)
        .collect()
}

fn creation_options(arguments: &[&str]) -> CreationOptions {
    CreationOptions {
        directories: CatalogDirectories {
            main: PathBuf::from(r"C:\Tina"),
            shared: PathBuf::from(r"C:\Shared"),
            private: PathBuf::from(r"C:\Private"),
            application: PathBuf::from(r"C:\Application"),
        },
        active_screen_height: 768,
        zoom_scale: 3,
        snap_checked: true,
        grid_checked: false,
        pin_markers_checked: true,
        arguments: arguments.iter().map(|value| (*value).to_owned()).collect(),
    }
}

#[derive(Default)]
struct LocalizationSpy {
    forms: Vec<String>,
    failure: Option<String>,
}

#[derive(Default)]
struct LifecycleSpy {
    notifications: Vec<(u32, ShapeCloseNotification)>,
    failure: Option<String>,
}

#[derive(Default)]
struct HelpSpy {
    contents: Vec<(PathBuf, u32)>,
}

impl ShapeHelpPort for HelpSpy {
    fn open_about(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn open_contents(&mut self, relative_path: &Path, command: u32) -> Result<(), String> {
        self.contents.push((relative_path.to_owned(), command));
        Ok(())
    }
}

impl ShapeLifecyclePort for LifecycleSpy {
    fn notify_closed(
        &mut self,
        owner_handle: u32,
        notification: &ShapeCloseNotification,
    ) -> Result<(), String> {
        self.notifications
            .push((owner_handle, notification.clone()));
        if let Some(failure) = &self.failure {
            return Err(failure.clone());
        }
        Ok(())
    }
}

struct ObjectEditSpy {
    temporary_result: CommandAvailability,
    temporary_calls: Vec<ObjectId>,
    temporary_mouse_result: CommandAvailability,
    temporary_mouse_calls: Vec<ObjectId>,
    temporary_mouse_up_calls: Vec<(ObjectId, MouseButton, MouseModifiers, CanvasPoint)>,
    temporary_mouse_move_result: CommandAvailability,
    temporary_mouse_move_calls: Vec<(ObjectId, MouseModifiers, CanvasPoint)>,
    hit_id: Option<ObjectId>,
    hit_calls: Vec<(ObjectId, CanvasPoint)>,
    selectable: bool,
    hit_handle: Option<i32>,
    cursor: mouse::Interaction,
    cursor_calls: Vec<(ObjectId, CanvasPoint)>,
    edit_calls: Vec<ObjectId>,
    edit_result: Option<ShapeObject>,
}

impl ShapeObjectEditPort for ObjectEditSpy {
    fn temporary_double_click(&mut self, object: &ShapeObject) -> Result<bool, String> {
        self.temporary_calls.push(object.id);
        Ok(self.temporary_result == CommandAvailability::Enabled)
    }

    fn temporary_mouse_down(
        &mut self,
        object: &ShapeObject,
        _button: MouseButton,
        _modifiers: MouseModifiers,
        _screen_point: CanvasPoint,
    ) -> Result<bool, String> {
        self.temporary_mouse_calls.push(object.id);
        Ok(self.temporary_mouse_result == CommandAvailability::Enabled)
    }

    fn temporary_mouse_up(
        &mut self,
        object: &ShapeObject,
        button: MouseButton,
        modifiers: MouseModifiers,
        screen_point: CanvasPoint,
    ) -> Result<(), String> {
        self.temporary_mouse_up_calls
            .push((object.id, button, modifiers, screen_point));
        Ok(())
    }

    fn temporary_mouse_move(
        &mut self,
        object: &ShapeObject,
        modifiers: MouseModifiers,
        screen_point: CanvasPoint,
    ) -> Result<bool, String> {
        self.temporary_mouse_move_calls
            .push((object.id, modifiers, screen_point));
        Ok(self.temporary_mouse_move_result == CommandAvailability::Enabled)
    }

    fn hit_test(&mut self, object: &ShapeObject, point: CanvasPoint) -> bool {
        self.hit_calls.push((object.id, point));
        self.hit_id == Some(object.id)
    }

    fn can_select(&mut self, _object: &ShapeObject) -> bool {
        self.selectable
    }

    fn hit_handle(&mut self, _object: &ShapeObject, _point: CanvasPoint) -> Option<i32> {
        self.hit_handle
    }

    fn cursor_for(&mut self, object: &ShapeObject, point: CanvasPoint) -> mouse::Interaction {
        self.cursor_calls.push((object.id, point));
        self.cursor
    }

    fn edit_object(&mut self, object: &ShapeObject) -> Result<Option<ShapeObject>, String> {
        self.edit_calls.push(object.id);
        Ok(self.edit_result.clone())
    }
}

fn object_edit_spy(hit_id: Option<ObjectId>) -> ObjectEditSpy {
    ObjectEditSpy {
        temporary_result: CommandAvailability::Enabled,
        temporary_calls: Vec::new(),
        temporary_mouse_result: CommandAvailability::Enabled,
        temporary_mouse_calls: Vec::new(),
        temporary_mouse_up_calls: Vec::new(),
        temporary_mouse_move_result: CommandAvailability::Enabled,
        temporary_mouse_move_calls: Vec::new(),
        hit_id,
        hit_calls: Vec::new(),
        selectable: true,
        hit_handle: None,
        cursor: mouse::Interaction::Idle,
        cursor_calls: Vec::new(),
        edit_calls: Vec::new(),
        edit_result: None,
    }
}

impl ShapeLocalizationPort for LocalizationSpy {
    fn localize_form(&mut self, form_resource: &str) -> Result<(), String> {
        self.forms.push(form_resource.to_owned());
        if let Some(failure) = &self.failure {
            return Err(failure.clone());
        }
        Ok(())
    }
}

#[test]
fn fun_01793d80_localizes_shape_edit_before_enabling_the_draw_timer() {
    let mut window = Window::default();
    let mut localization = LocalizationSpy::default();

    window.on_show(&mut localization).expect("localization");

    assert_eq!(localization.forms, vec![FORM_RESOURCE]);
    assert!(window.draw_timer_enabled);
}

#[test]
fn fun_01793d80_preserves_timer_state_when_localization_fails() {
    let mut window = Window::default();
    let mut localization = LocalizationSpy {
        forms: Vec::new(),
        failure: Some("missing localization".to_owned()),
    };

    let error = window
        .on_show(&mut localization)
        .expect_err("localization failure");

    assert_eq!(error, "missing localization");
    assert!(!window.draw_timer_enabled);
}

#[test]
fn fun_01799dc0_applies_edit_shortcuts_only_outside_text_inputs() {
    let mut window = Window::default();
    window.document.current_mut().expect("device").objects =
        vec![object(1, true, ObjectKind::Line)];

    assert_eq!(
        window.key_down(ShapeEditorKey::M, keyboard::Modifiers::empty(), true),
        KeyDownOutcome::Ignored
    );
    assert_eq!(
        window.document.current().expect("device").objects[0].rotation_quarter_turns,
        0
    );
    assert_eq!(
        window.key_down(ShapeEditorKey::M, keyboard::Modifiers::empty(), false),
        KeyDownOutcome::RotatedLeft(1)
    );
    assert_eq!(
        window.document.current().expect("device").objects[0].rotation_quarter_turns,
        -1
    );
}

#[test]
fn fun_01799dc0_builds_ten_name_groups_for_shift_control_q() {
    let mut window = Window::default();
    window.document.filename = PathBuf::from("symbols.ddb");
    window.document.devices = (1..=12)
        .map(|index| Device {
            name: format!("D{index}"),
            objects: Vec::new(),
            library_path: PathBuf::new(),
            properties: DeviceProperties::default(),
        })
        .collect();

    let outcome = window.key_down(
        ShapeEditorKey::Q,
        keyboard::Modifiers::SHIFT | keyboard::Modifiers::CTRL,
        true,
    );

    let KeyDownOutcome::ExportShapeList(export) = outcome else {
        panic!("expected shape-list export");
    };
    assert_eq!(export.title, "*** symbols.ddb - shape list *** ");
    assert_eq!(export.file_name, PathBuf::from("symbols.ddb.list"));
    assert_eq!(export.name_groups.len(), 2);
    assert_eq!(export.name_groups[0].len(), 10);
    assert_eq!(export.name_groups[1], ["D11", "D12"]);
}

#[test]
fn fun_01799dc0_cycles_only_one_selected_bitmap_and_redraws() {
    let mut window = Window::default();
    let mut bitmap = object(1, true, ObjectKind::Bitmap);
    bitmap.bitmap_frame_count = 3;
    bitmap.bitmap_frame_index = 2;
    window.document.current_mut().expect("device").objects = vec![bitmap];

    assert_eq!(
        window.key_down(ShapeEditorKey::V, keyboard::Modifiers::empty(), false),
        KeyDownOutcome::CycledBitmapFrame
    );
    let document = &window.document;
    assert_eq!(
        document.current().expect("device").objects[0].bitmap_frame_index,
        0
    );
    assert_eq!(document.redraw_generation, 1);
}

#[test]
fn fun_01796710_paints_color_swatches_and_disables_the_timer() {
    let mut window = Window {
        object_color: NativeColor(0x0012_3456),
        fill_color: NativeColor(0xffff_fffe),
        draw_timer_enabled: true,
        ..Window::default()
    };

    window.draw_timer_tick();

    assert_eq!(
        window.object_color_swatch,
        Some(ColorSwatch {
            border_color: NativeColor(0),
            border_style: 2,
            fill_color: NativeColor(0x0012_3456),
            inset: 1,
        })
    );
    assert_eq!(
        window.fill_color_swatch,
        Some(ColorSwatch {
            border_color: NativeColor(0),
            border_style: 2,
            fill_color: NativeColor(0xff00_000f),
            inset: 1,
        })
    );
    assert!(!window.draw_timer_enabled);

    window.fill_color = NativeColor(0x00ab_cdef);
    window.draw_timer_tick();
    assert_eq!(
        window.fill_color_swatch.expect("fill swatch").fill_color,
        NativeColor(0x00ab_cdef)
    );
}

#[test]
fn fun_0179a1f0_repaints_both_swatches_without_disabling_the_timer() {
    let mut window = Window {
        object_color: NativeColor(0x0012_3456),
        fill_color: NativeColor(0xffff_fffe),
        draw_timer_enabled: true,
        ..Window::default()
    };

    window.on_paint();

    assert_eq!(
        window
            .object_color_swatch
            .expect("object swatch")
            .fill_color,
        NativeColor(0x0012_3456)
    );
    assert_eq!(
        window.fill_color_swatch.expect("fill swatch").fill_color,
        NativeColor(0xff00_000f)
    );
    assert!(window.draw_timer_enabled);
}

#[test]
fn fun_0179b930_refreshes_the_active_title_for_both_editor_modes() {
    let mut window = Window::default();
    window.document.current_mut().expect("device").name = "Amplifier".to_owned();
    window.document.filename = PathBuf::from("catalog.ddb");

    window.on_activate("Schematic Symbol Editor");

    assert_eq!(window.window_title, "<Amplifier> - Schematic Symbol Editor");
    assert_eq!(
        window.title_plan,
        Some(EditorTitlePlan {
            device_name: "Amplifier".to_owned(),
            library_name: None,
            application_name: "Schematic Symbol Editor".to_owned(),
        })
    );

    window.modal.embedded = true;
    window.on_activate("Schematic Symbol Editor");

    assert_eq!(
        window.window_title,
        "<Amplifier / catalog.ddb> - Schematic Symbol Editor"
    );
}

#[test]
fn fun_0179b940_allows_clean_close_and_preserves_dirty_cancel() {
    let mut window = Window::default();
    let mut host = HostSpy {
        guard: Some(UnsavedDecision::Cancel),
        ..HostSpy::default()
    };

    assert!(window.close_query(&mut host).expect("clean close"));

    window.document.dirty = true;
    assert!(!window.close_query(&mut host).expect("dirty cancel"));

    host.guard = Some(UnsavedDecision::Proceed);
    assert!(window.close_query(&mut host).expect("dirty proceed"));
}

#[test]
fn fun_0179bf80_starts_a_dirty_detached_device_without_inserting_it() {
    let mut window = Window::default();
    window.document.current_mut().expect("device").objects =
        vec![object(1, true, ObjectKind::Line)];
    window.document.rotate_selected(true);
    assert!(window.document.can_undo());
    let library_devices = window.document.devices.clone();

    window.new_device();

    assert_eq!(window.document.devices, library_devices);
    assert_eq!(window.document.current_device, None);
    assert_eq!(window.document.current(), Some(&Device::default()));
    assert!(window.document.dirty);
    assert!(!window.document.can_undo());
    assert_eq!(window.document.redraw_generation, 2);
}

#[test]
fn fun_0179bfb0_opens_the_list_selection_and_preserves_minus_one() {
    let mut window = Window::default();
    window.document.devices.push(Device {
        name: "Second".to_owned(),
        objects: Vec::new(),
        library_path: PathBuf::new(),
        properties: DeviceProperties::default(),
    });

    assert!(window.edit_device(Some(1)));
    assert_eq!(window.document.current_device, Some(1));
    assert_eq!(window.document.current().expect("device").name, "Second");

    assert!(window.edit_device(None));
    assert_eq!(window.document.current_device, None);
    assert_eq!(window.document.current(), Some(&Device::default()));
    assert!(!window.document.dirty);
    assert!(!window.edit_device(Some(99)));
}

#[test]
fn fun_0179bfe0_enables_edit_only_for_a_list_selection() {
    assert_eq!(
        Window::edit_device_availability(None),
        CommandAvailability::Disabled
    );
    assert_eq!(
        Window::edit_device_availability(Some(0)),
        CommandAvailability::Enabled
    );
}

#[test]
fn fun_0179c020_commits_a_valid_detached_device_with_an_alternate_name() {
    let mut window = Window::default();
    window.edit_device(None);
    window.document.current_mut().expect("working device").name = "Device1".to_owned();
    let mut host = HostSpy::default();
    let mut names = ImportSpy {
        decisions: vec![DuplicateDecision::Alternate("Device2".to_owned())],
    };

    assert!(
        window
            .update_device(&mut host, &mut names)
            .expect("update device")
    );

    assert_eq!(window.document.devices.len(), 2);
    assert_eq!(window.document.current_device, Some(1));
    assert_eq!(window.document.current().expect("device").name, "Device2");
    assert!(window.document.detached_device.is_none());
    assert!(window.document.dirty);
}

#[test]
fn fun_0179c190_disables_update_for_the_detached_minus_one_index() {
    let mut window = Window::default();
    assert_eq!(
        window.update_device_availability(),
        CommandAvailability::Enabled
    );

    window.edit_device(None);

    assert_eq!(
        window.update_device_availability(),
        CommandAvailability::Disabled
    );
}

#[test]
fn fun_0179c1c0_adds_the_detached_device_with_its_library_path() {
    let mut window = Window::default();
    window.document.filename = PathBuf::from("catalog.ddb");
    window.edit_device(None);
    window.document.current_mut().expect("working device").name = "NewDevice".to_owned();
    let mut host = HostSpy::default();
    let mut names = ImportSpy {
        decisions: Vec::new(),
    };

    assert!(
        window
            .add_device(&mut host, &mut names)
            .expect("add device")
    );

    assert_eq!(window.document.devices.len(), 2);
    assert_eq!(window.document.current_device, Some(1));
    let device = window.document.current().expect("device");
    assert_eq!(device.name, "NewDevice");
    assert_eq!(device.library_path, Path::new("catalog.ddb"));
    assert!(window.document.detached_device.is_none());
    assert!(window.document.dirty);
}

struct DeleteDeviceSpy {
    confirmed: bool,
    names: Vec<String>,
}

impl ShapeDeviceDeletePort for DeleteDeviceSpy {
    fn confirm_delete(&mut self, device_name: &str) -> Result<bool, String> {
        self.names.push(device_name.to_owned());
        Ok(self.confirmed)
    }
}

#[test]
fn fun_0179c300_deletes_after_confirmation_and_preserves_current_by_name() {
    let mut window = Window::default();
    window.document.devices.push(Device {
        name: "Second".to_owned(),
        objects: Vec::new(),
        library_path: PathBuf::new(),
        properties: DeviceProperties::default(),
    });
    window.document.current_device = Some(1);
    let mut confirmation = DeleteDeviceSpy {
        confirmed: true,
        names: Vec::new(),
    };

    assert!(
        window
            .delete_device(Some(0), &mut confirmation)
            .expect("delete device")
    );

    assert_eq!(confirmation.names, ["Device1"]);
    assert_eq!(window.document.devices.len(), 1);
    assert_eq!(window.document.current_device, Some(0));
    assert_eq!(window.document.current().expect("device").name, "Second");
    assert!(window.document.dirty);
}

#[test]
fn fun_0179c550_enables_delete_only_for_a_list_selection() {
    assert_eq!(
        Window::delete_device_availability(None),
        CommandAvailability::Disabled
    );
    assert_eq!(
        Window::delete_device_availability(Some(0)),
        CommandAvailability::Enabled
    );
}

struct DevicePropertiesSpy {
    update: Option<DevicePropertyUpdate>,
}

impl ShapeDevicePropertiesPort for DevicePropertiesSpy {
    fn edit_device_properties(
        &mut self,
        _name: &str,
        _properties: &DeviceProperties,
    ) -> Result<Option<DevicePropertyUpdate>, String> {
        Ok(self.update.take())
    }
}

#[test]
fn fun_0179c590_applies_all_accepted_device_property_fields() {
    let mut window = Window::default();
    window.on_activate("Schematic Symbol Editor");
    let properties = DeviceProperties {
        default_reference_designator: "U".to_owned(),
        animated_only: true,
        capabilities: DeviceCapabilities {
            can_rotate: true,
            can_mirror: false,
        },
        show_pcb_pin_numbers: true,
    };
    let mut port = DevicePropertiesSpy {
        update: Some(DevicePropertyUpdate {
            name: "Amplifier".to_owned(),
            properties: properties.clone(),
        }),
    };

    assert!(
        window
            .edit_device_properties(&mut port)
            .expect("device properties")
    );

    let device = window.document.current().expect("device");
    assert_eq!(device.name, "Amplifier");
    assert_eq!(device.properties, properties);
    assert_eq!(window.window_title, "<Amplifier> - Schematic Symbol Editor");
    assert!(window.document.dirty);
}

#[test]
fn fun_0179d9e0_builds_all_standard_options_and_inverse_selection() {
    let mut window = Window {
        standard_index: 4,
        ..Window::default()
    };
    window.standard_snapshots.push(StandardSnapshot {
        standard_index: 9,
        device: Device::default(),
    });

    let plan = window.standard_drop_down_plan();

    assert_eq!(plan.options.len(), 12);
    assert_eq!(plan.selected_combo_index, Some(5));
    assert_eq!(
        plan.options[5],
        StandardOption {
            combo_index: 5,
            standard_index: 4,
            group: 1,
            variant: 1,
            has_device_data: true,
            selected: true,
        }
    );
    assert!(plan.options[3].has_device_data);
    assert_eq!(plan.options[3].standard_index, 9);
}

#[test]
fn fun_0179dbf0_clears_search_and_restores_active_text_color() {
    let mut window = Window {
        device_search_text: "Quick search".to_owned(),
        device_search_color: NativeColor(0xff00_000f),
        ..Window::default()
    };

    window.device_search_enter();

    assert!(window.device_search_text.is_empty());
    assert_eq!(window.device_search_color, NativeColor(0xff00_0008));
}

#[test]
fn fun_0179dc30_restores_the_inactive_search_placeholder() {
    let mut window = Window {
        device_search_text: "Amplifier".to_owned(),
        device_search_color: NativeColor(0xff00_0008),
        ..Window::default()
    };

    window.device_search_exit();

    assert_eq!(window.device_search_text, "Search");
    assert_eq!(window.device_search_color, NativeColor(0xff00_0010));
}

#[test]
fn fun_0179de40_searches_exact_prefix_retry_and_fallback_rows() {
    let mut window = Window::default();
    window.document.devices = ["Alpha", "Beta", "*Gamma"]
        .into_iter()
        .map(|name| Device {
            name: name.to_owned(),
            ..Device::default()
        })
        .collect();

    assert_eq!(window.device_search_changed("be", true, "*"), Some(1));
    assert_eq!(window.device_search_changed("gamma", true, "*"), Some(2));
    assert_eq!(window.device_search_changed("missing", true, "*"), Some(0));
    assert_eq!(window.device_search_changed("Alpha", false, "*"), None);
    assert_eq!(window.device_search_selection, Some(0));
}

#[test]
fn fun_0179f700_clamps_drop_and_moves_the_active_device() {
    let mut window = Window::default();
    window.document.devices = ["Alpha", "Beta", "Gamma"]
        .into_iter()
        .map(|name| Device {
            name: name.to_owned(),
            ..Device::default()
        })
        .collect();
    window.document.current_device = Some(0);
    window.document.sort_by_name = true;

    assert!(window.device_list_drop(Some(0), 99));

    assert_eq!(
        window
            .document
            .devices
            .iter()
            .map(|device| device.name.as_str())
            .collect::<Vec<_>>(),
        ["Beta", "Gamma", "Alpha"]
    );
    assert_eq!(window.document.current_device, Some(2));
    assert_eq!(window.device_search_selection, Some(2));
    assert!(!window.document.sort_by_name);
    assert!(window.document.dirty);
    assert!(!window.device_list_drop(Some(0), -1));
}

#[test]
fn fun_0179f830_controls_drag_auto_scroll_in_thirty_pixel_bands() {
    let mut window = Window::default();
    let size = CanvasSize {
        width: 200.0,
        height: 120.0,
    };

    assert!(window.device_list_drag_over(CanvasPoint { x: 20.0, y: 10.0 }, size));
    assert!(window.device_drag_auto_scroll.is_some());
    assert_eq!(
        window.device_drag_auto_scroll,
        Some(DeviceListAutoScroll::Up)
    );

    window.device_list_drag_over(CanvasPoint { x: 20.0, y: 110.0 }, size);
    assert_eq!(
        window.device_drag_auto_scroll,
        Some(DeviceListAutoScroll::Up)
    );

    window.device_list_drag_over(CanvasPoint { x: 20.0, y: 60.0 }, size);
    assert!(window.device_drag_auto_scroll.is_none());
    assert_eq!(window.device_drag_auto_scroll, None);

    window.device_list_drag_over(CanvasPoint { x: 20.0, y: 110.0 }, size);
    assert_eq!(
        window.device_drag_auto_scroll,
        Some(DeviceListAutoScroll::Down)
    );

    window.device_list_drag_over(CanvasPoint { x: 0.0, y: 110.0 }, size);
    assert!(window.device_drag_auto_scroll.is_none());
}

#[test]
fn fun_0179fa10_moves_the_visible_device_rows_in_the_stored_direction() {
    let mut window = Window::default();
    window.document.devices = (0..5).map(|_| Device::default()).collect();
    window.device_list_top_index = 2;
    window.device_drag_auto_scroll = Some(DeviceListAutoScroll::Up);

    assert!(window.device_list_auto_scroll_tick(2));
    assert_eq!(window.device_list_top_index, 1);

    window.device_drag_auto_scroll = Some(DeviceListAutoScroll::Down);
    assert!(window.device_list_auto_scroll_tick(2));
    assert_eq!(window.device_list_top_index, 2);
    assert!(window.device_list_auto_scroll_tick(2));
    assert_eq!(window.device_list_top_index, 3);
    assert!(!window.device_list_auto_scroll_tick(2));
    assert_eq!(
        window.device_drag_auto_scroll,
        Some(DeviceListAutoScroll::Down)
    );

    window.device_drag_auto_scroll = None;
    assert!(!window.device_list_auto_scroll_tick(2));
    assert_eq!(window.device_list_top_index, 3);
}

#[test]
fn fun_0179fa30_moves_the_selected_device_up_and_updates_active_state() {
    let mut window = Window::default();
    window.document.devices = ["Alpha", "Beta", "Gamma"]
        .into_iter()
        .map(|name| Device {
            name: name.to_owned(),
            ..Device::default()
        })
        .collect();
    window.document.current_device = Some(2);
    window.document.sort_by_name = true;

    assert!(window.move_device_up(Some(2)));
    assert_eq!(
        window
            .document
            .devices
            .iter()
            .map(|device| device.name.as_str())
            .collect::<Vec<_>>(),
        ["Alpha", "Gamma", "Beta"]
    );
    assert_eq!(window.document.current_device, Some(1));
    assert_eq!(window.device_search_selection, Some(1));
    assert!(!window.document.sort_by_name);
    assert!(window.document.dirty);
    assert!(!window.move_device_up(Some(0)));
    assert!(!window.move_device_up(Some(99)));
    assert!(!window.move_device_up(None));
}

#[test]
fn fun_0179fc90_enables_move_up_only_after_the_first_row() {
    assert_eq!(
        Window::move_device_up_availability(None),
        CommandAvailability::Disabled
    );
    assert_eq!(
        Window::move_device_up_availability(Some(0)),
        CommandAvailability::Disabled
    );
    assert_eq!(
        Window::move_device_up_availability(Some(1)),
        CommandAvailability::Enabled
    );
}

#[test]
fn fun_0179fb50_moves_the_selected_device_down_and_updates_active_state() {
    let mut window = Window::default();
    window.document.devices = ["Alpha", "Beta", "Gamma"]
        .into_iter()
        .map(|name| Device {
            name: name.to_owned(),
            ..Device::default()
        })
        .collect();
    window.document.current_device = Some(0);
    window.document.sort_by_name = true;

    assert!(window.move_device_down(Some(0)));
    assert_eq!(
        window
            .document
            .devices
            .iter()
            .map(|device| device.name.as_str())
            .collect::<Vec<_>>(),
        ["Beta", "Alpha", "Gamma"]
    );
    assert_eq!(window.document.current_device, Some(1));
    assert_eq!(window.device_search_selection, Some(1));
    assert!(!window.document.sort_by_name);
    assert!(window.document.dirty);
    assert!(!window.move_device_down(Some(2)));
    assert!(!window.move_device_down(Some(99)));
    assert!(!window.move_device_down(None));
}

#[test]
fn fun_0179fce0_enables_move_down_only_before_the_final_row() {
    let mut window = Window::default();
    window.document.devices = (0..3).map(|_| Device::default()).collect();

    assert_eq!(
        window.move_device_down_availability(None),
        CommandAvailability::Disabled
    );
    assert_eq!(
        window.move_device_down_availability(Some(2)),
        CommandAvailability::Disabled
    );
    assert_eq!(
        window.move_device_down_availability(Some(1)),
        CommandAvailability::Enabled
    );
    assert_eq!(
        window.move_device_down_availability(Some(99)),
        CommandAvailability::Disabled
    );
}

#[test]
fn fun_01798160_builds_indexed_text_and_adjusted_preview_plan() {
    let mut window = Window::default();
    window.document.devices.push(Device {
        name: "Comparator".to_owned(),
        objects: Vec::new(),
        library_path: PathBuf::new(),
        properties: DeviceProperties::default(),
    });
    let bounds = Bounds {
        x: 10.0,
        y: 20.0,
        width: 120.0,
        height: 80.0,
    };

    let plan = window
        .device_list_item_draw_plan(1, bounds, 6.0)
        .expect("device draw plan");

    assert_eq!(plan.background, bounds);
    assert_eq!(plan.text, "Comparator");
    assert_eq!(plan.text_origin, CanvasPoint { x: 12.0, y: 20.0 });
    assert_eq!(
        plan.preview,
        DevicePreviewRequest {
            device_index: 1,
            bounds: Bounds {
                x: 10.0,
                y: 14.0,
                width: 120.0,
                height: 86.0,
            },
        }
    );
    assert!(window.device_list_item_draw_plan(99, bounds, 6.0).is_none());
}

#[test]
fn fun_0179fd60_builds_a_selected_owner_draw_drag_image_plan() {
    let mut window = Window::default();
    window.document.devices.push(Device {
        name: "Comparator".to_owned(),
        ..Device::default()
    });

    let plan = window
        .device_list_drag_start_plan(Some(1), 123.0, 28.0, 6.0)
        .expect("device drag plan");

    assert_eq!(plan.selected_index, 1);
    assert_eq!(
        plan.image_size,
        CanvasSize {
            width: 121.0,
            height: 28.0,
        }
    );
    assert_eq!(
        plan.transparent_color_sample,
        CanvasPoint { x: 0.0, y: 0.0 }
    );
    assert_eq!(plan.item.text, "Comparator");
    assert!((plan.item.background.width - 121.0).abs() < f32::EPSILON);
    assert!((plan.item.preview.bounds.y + 6.0).abs() < f32::EPSILON);
    assert!(
        window
            .device_list_drag_start_plan(None, 123.0, 28.0, 6.0)
            .is_none()
    );
    assert!(
        window
            .device_list_drag_start_plan(Some(99), 123.0, 28.0, 6.0)
            .is_none()
    );
}

#[test]
fn fun_01798c70_maps_combo_index_and_snapshots_only_on_change() {
    let mut window = Window::default();
    window.document.current_mut().expect("device").name = "Current".to_owned();
    window
        .document
        .append_objects(vec![object(1, false, ObjectKind::Line)], true);
    assert!(window.document.can_undo());

    assert!(window.standard_changed(5));

    assert_eq!(window.standard_index, 4);
    assert_eq!(window.standard_snapshots.len(), 1);
    assert_eq!(window.standard_snapshots[0].standard_index, -1);
    assert_eq!(window.standard_snapshots[0].device.name, "Current");
    assert!(!window.document.can_undo());
    let generation = window.document.redraw_generation;

    assert!(!window.standard_changed(5));
    assert_eq!(window.standard_snapshots.len(), 1);
    assert_eq!(window.document.redraw_generation, generation);

    assert!(window.standard_changed(3));
    assert_eq!(window.standard_index, 9);
    assert_eq!(window.standard_snapshots[1].standard_index, 4);
}

#[test]
fn fun_01793db0_updates_idle_commands_for_one_selected_object() {
    let mut window = Window::default();
    window
        .document
        .append_objects(vec![object(9, true, ObjectKind::Pin { variant: 2 })], true);
    let queried = Cell::new(false);

    window.on_idle(true, true, |selected| {
        queried.set(true);
        selected.id == ObjectId(9)
    });

    assert!(queried.get());
    assert_eq!(
        window.idle_commands,
        IdleCommandState {
            selection_while_idle: CommandAvailability::Enabled,
            selection: CommandAvailability::Enabled,
            single_eligible_selection: CommandAvailability::Enabled,
            external_while_idle: CommandAvailability::Enabled,
            undo: CommandAvailability::Enabled,
            redo: CommandAvailability::Disabled,
        }
    );
    assert_eq!(window.temporary_idle_generation, 0);
}

#[test]
fn fun_01793db0_blocks_idle_only_commands_and_ticks_temporary_interaction() {
    let mut window = Window::default();
    window.document.current_mut().expect("device").objects = vec![
        object(1, true, ObjectKind::Line),
        object(2, true, ObjectKind::Rectangle),
    ];
    window.document.temporary_object = Some(object(3, false, ObjectKind::Other));
    let queried = Cell::new(false);

    window.on_idle(true, true, |_| {
        queried.set(true);
        true
    });

    assert!(!queried.get());
    assert_eq!(
        window.idle_commands.selection_while_idle,
        CommandAvailability::Disabled
    );
    assert_eq!(window.idle_commands.selection, CommandAvailability::Enabled);
    assert_eq!(
        window.idle_commands.single_eligible_selection,
        CommandAvailability::Disabled
    );
    assert_eq!(
        window.idle_commands.external_while_idle,
        CommandAvailability::Disabled
    );
    assert_eq!(window.temporary_idle_generation, 1);
}

#[test]
fn fun_01793db0_reports_redo_and_requires_both_external_conditions() {
    let mut window = Window::default();
    window
        .document
        .append_objects(vec![object(4, false, ObjectKind::Line)], true);
    assert!(window.undo());

    window.on_idle(true, false, |_| true);

    assert_eq!(
        window.idle_commands.external_while_idle,
        CommandAvailability::Disabled
    );
    assert_eq!(window.idle_commands.undo, CommandAvailability::Disabled);
    assert_eq!(window.idle_commands.redo, CommandAvailability::Enabled);
    assert_eq!(
        window.idle_commands.selection,
        CommandAvailability::Disabled
    );
}

#[test]
fn fun_01794230_releases_owned_state_before_notifying_the_owner() {
    let mut window = Window::default();
    window.document.filename = PathBuf::from("catalog.ddb");
    window.document.current_mut().expect("device").name = "OpAmp".to_owned();
    window
        .document
        .append_objects(vec![object(4, false, ObjectKind::Line)], true);
    window.document.temporary_object = Some(object(5, false, ObjectKind::Other));
    window.supplementary_objects = vec![object(6, false, ObjectKind::Rectangle)];
    window.custom_colors = vec![NativeColor(7)];
    window.catalog_directories.main = PathBuf::from("main");
    window.configuration_path = PathBuf::from("tina.ini");
    window.draw_timer_enabled = true;
    window.temporary_idle_generation = 9;
    window.owner_handle = Some(123);
    let mut lifecycle = LifecycleSpy::default();

    window
        .on_destroy(&mut lifecycle)
        .expect("owner notification");

    assert_eq!(
        lifecycle.notifications,
        vec![(
            123,
            ShapeCloseNotification {
                library: PathBuf::from("catalog.ddb"),
                shape: "OpAmp".to_owned(),
            }
        )]
    );
    assert!(window.document.devices.is_empty());
    assert!(window.document.current_device.is_none());
    assert!(window.document.temporary_object.is_none());
    assert!(!window.document.can_undo());
    assert!(!window.document.can_redo());
    assert!(window.supplementary_objects.is_empty());
    assert!(window.custom_colors.is_empty());
    assert_eq!(window.catalog_directories, CatalogDirectories::default());
    assert!(window.configuration_path.as_os_str().is_empty());
    assert!(!window.draw_timer_enabled);
    assert_eq!(window.temporary_idle_generation, 0);
    assert!(window.owner_handle.is_none());
}

#[test]
fn fun_01794230_skips_notification_without_an_owner() {
    let mut window = Window::default();
    let mut lifecycle = LifecycleSpy::default();

    window.on_destroy(&mut lifecycle).expect("destroy");

    assert!(lifecycle.notifications.is_empty());
    assert!(window.document.devices.is_empty());
}

#[test]
fn fun_01794230_reports_notification_failure_after_cleanup() {
    let mut window = Window {
        owner_handle: Some(99),
        ..Window::default()
    };
    let mut lifecycle = LifecycleSpy {
        notifications: Vec::new(),
        failure: Some("owner unavailable".to_owned()),
    };

    let error = window
        .on_destroy(&mut lifecycle)
        .expect_err("notification failure");

    assert_eq!(error, "owner unavailable");
    assert!(window.document.devices.is_empty());
    assert!(window.owner_handle.is_none());
}

#[test]
fn fun_01794ef0_consumes_double_click_suppression_without_dispatch() {
    let mut window = Window {
        suppress_next_mouse_down: true,
        ..Window::default()
    };
    let mut editor = object_edit_spy(None);

    window
        .editor_mouse_down(
            MouseButton::Left,
            MouseModifiers::default(),
            CanvasPoint { x: 4.0, y: 6.0 },
            &mut editor,
        )
        .expect("suppressed mouse down");

    assert!(!window.suppress_next_mouse_down);
    assert!(editor.hit_calls.is_empty());
    assert!(editor.temporary_mouse_calls.is_empty());
    assert_eq!(window.editor_drag, EditorDrag::None);
}

#[test]
fn fun_017950b0_forwards_mouse_up_only_to_a_temporary_interaction() {
    let mut window = Window::default();
    let mut editor = object_edit_spy(None);
    let modifiers = MouseModifiers {
        shift: true,
        control: false,
    };
    let point = CanvasPoint { x: 12.0, y: 18.0 };

    window
        .editor_mouse_up(MouseButton::Right, modifiers, point, &mut editor)
        .expect("no-op mouse up");
    assert!(editor.temporary_mouse_up_calls.is_empty());

    window.document.temporary_object = Some(object(44, false, ObjectKind::Other));
    window
        .editor_mouse_up(MouseButton::Right, modifiers, point, &mut editor)
        .expect("forwarded mouse up");

    assert_eq!(
        editor.temporary_mouse_up_calls,
        vec![(ObjectId(44), MouseButton::Right, modifiers, point)]
    );
}

#[test]
fn fun_017950f0_updates_relative_status_hover_cursor_and_magnifier() {
    let mut window = Window::default();
    let mut origin = object(1, false, ObjectKind::SensingRectangle);
    origin.bounds.x = 3.0;
    origin.bounds.y = 4.0;
    window.document.current_mut().expect("device").objects = vec![
        origin,
        object(2, false, ObjectKind::Rectangle),
        object(3, false, ObjectKind::Line),
    ];
    window.viewport.scale = 2.0;
    let mut editor = object_edit_spy(Some(ObjectId(2)));
    editor.cursor = mouse::Interaction::Pointer;

    window
        .editor_mouse_move(
            MouseModifiers::default(),
            CanvasPoint { x: 40.0, y: 50.0 },
            CanvasSize {
                width: 80.0,
                height: 60.0,
            },
            &mut editor,
        )
        .expect("mouse move");

    assert_eq!(window.coordinate_status, " X: 17  Y: 21");
    assert_eq!(window.hover_cursor, Some(mouse::Interaction::Pointer));
    assert_eq!(editor.hit_calls[0].0, ObjectId(3));
    assert_eq!(editor.hit_calls[1].0, ObjectId(2));
    assert_eq!(
        editor.cursor_calls,
        vec![(ObjectId(2), CanvasPoint { x: 20.0, y: 25.0 })]
    );
    assert_eq!(
        window.magnifier,
        Some(MagnifierPlan {
            source: Bounds {
                x: 20.0,
                y: 30.0,
                width: 40.0,
                height: 40.0,
            },
            destination: Bounds {
                x: 0.0,
                y: 0.0,
                width: 80.0,
                height: 60.0,
            },
            crosshair_center: CanvasPoint { x: 40.0, y: 40.0 },
            crosshair_near_offset: 2.0,
            crosshair_far_offset: 3.0,
        })
    );
}

#[test]
fn fun_017950f0_rejected_temporary_move_preserves_status_but_updates_magnifier() {
    let mut window = Window {
        coordinate_status: "unchanged".to_owned(),
        hover_cursor: Some(mouse::Interaction::Grab),
        ..Window::default()
    };
    window.document.temporary_object = Some(object(8, false, ObjectKind::Other));
    let mut editor = object_edit_spy(None);
    editor.temporary_mouse_move_result = CommandAvailability::Disabled;

    window
        .editor_mouse_move(
            MouseModifiers {
                shift: true,
                control: false,
            },
            CanvasPoint { x: 9.0, y: 11.0 },
            CanvasSize {
                width: 40.0,
                height: 40.0,
            },
            &mut editor,
        )
        .expect("temporary move");

    assert_eq!(window.coordinate_status, "unchanged");
    assert_eq!(window.hover_cursor, Some(mouse::Interaction::Grab));
    assert!(editor.hit_calls.is_empty());
    assert!(editor.cursor_calls.is_empty());
    assert_eq!(editor.temporary_mouse_move_calls[0].0, ObjectId(8));
    assert!(window.magnifier.is_some());
}

#[test]
fn fun_01794ef0_uses_hit_handle_for_selected_object_move() {
    let mut window = Window::default();
    window.document.current_mut().expect("device").objects =
        vec![object(5, true, ObjectKind::Rectangle)];
    window.viewport.scale = 2.0;
    let mut editor = object_edit_spy(Some(ObjectId(5)));
    editor.hit_handle = Some(3);

    window
        .editor_mouse_down(
            MouseButton::Left,
            MouseModifiers::default(),
            CanvasPoint { x: 20.0, y: 30.0 },
            &mut editor,
        )
        .expect("mouse down");

    assert_eq!(
        window.editor_drag,
        EditorDrag::MoveSelection {
            origin: CanvasPoint { x: 10.0, y: 15.0 },
            handle: Some(3),
        }
    );
    assert_eq!(editor.hit_calls[0].1, CanvasPoint { x: 10.0, y: 15.0 });
    assert_eq!(ids(&window), vec![5]);
}

#[test]
fn fun_01794ef0_applies_shift_toggle_and_control_rectangle_rules() {
    let mut window = Window::default();
    window.document.current_mut().expect("device").objects = vec![
        object(1, true, ObjectKind::Line),
        object(2, true, ObjectKind::Rectangle),
    ];
    let mut editor = object_edit_spy(Some(ObjectId(2)));

    window
        .editor_mouse_down(
            MouseButton::Left,
            MouseModifiers {
                shift: true,
                control: false,
            },
            CanvasPoint { x: 8.0, y: 9.0 },
            &mut editor,
        )
        .expect("shift toggle");
    assert!(!window.document.current().expect("device").objects[1].selected);
    assert_eq!(window.editor_drag, EditorDrag::None);

    editor.hit_id = None;
    window
        .editor_mouse_down(
            MouseButton::Left,
            MouseModifiers {
                shift: true,
                control: true,
            },
            CanvasPoint { x: 3.0, y: 4.0 },
            &mut editor,
        )
        .expect("control rectangle");
    assert!(window.document.current().expect("device").objects[0].selected);
    assert_eq!(
        window.editor_drag,
        EditorDrag::SelectionRectangle {
            origin: CanvasPoint { x: 3.0, y: 4.0 },
        }
    );
}

#[test]
fn fun_01794dd0_edits_topmost_hit_and_moves_flagged_pins_to_the_end() {
    let mut window = Window::default();
    let mut first_pin = object(1, false, ObjectKind::Pin { variant: 0 });
    first_pin.pin_flags = 4;
    let second_pin = object(2, false, ObjectKind::Pin { variant: 1 });
    window.document.current_mut().expect("device").objects = vec![
        first_pin,
        second_pin.clone(),
        object(3, false, ObjectKind::Rectangle),
    ];
    window.viewport.scale = 2.0;
    let mut update = second_pin;
    update.id = ObjectId(200);
    update.name = "Edited pin".to_owned();
    update.pin_flags = 4;
    let mut editor = object_edit_spy(Some(ObjectId(2)));
    editor.edit_result = Some(update);

    let accepted = window
        .editor_double_click(CanvasPoint { x: 20.0, y: 40.0 }, &mut editor)
        .expect("object edit");

    assert!(accepted);
    assert_eq!(editor.hit_calls.len(), 2);
    assert_eq!(editor.hit_calls[0].0, ObjectId(3));
    assert_eq!(
        editor.hit_calls[1],
        (ObjectId(2), CanvasPoint { x: 10.0, y: 20.0 })
    );
    assert_eq!(editor.edit_calls, vec![ObjectId(2)]);
    assert_eq!(ids(&window), vec![3, 1, 2]);
    assert_eq!(
        window
            .document
            .current()
            .expect("device")
            .objects
            .last()
            .expect("edited pin")
            .name,
        "Edited pin"
    );
    assert!(window.document.dirty);
    assert!(window.document.can_undo());
    assert!(window.suppress_next_mouse_down);
    assert_eq!(window.cursor_refresh_generation, 1);
}

#[test]
fn fun_01794dd0_stops_when_temporary_interaction_rejects_the_event() {
    let mut window = Window::default();
    window.document.current_mut().expect("device").objects =
        vec![object(1, false, ObjectKind::Line)];
    window.document.temporary_object = Some(object(9, false, ObjectKind::Other));
    let mut editor = object_edit_spy(Some(ObjectId(1)));
    editor.temporary_result = CommandAvailability::Disabled;

    let accepted = window
        .editor_double_click(CanvasPoint { x: 1.0, y: 2.0 }, &mut editor)
        .expect("temporary interaction");

    assert!(!accepted);
    assert_eq!(editor.temporary_calls, vec![ObjectId(9)]);
    assert!(editor.hit_calls.is_empty());
    assert!(editor.edit_calls.is_empty());
    assert!(!window.document.can_undo());
    assert!(!window.suppress_next_mouse_down);
    assert_eq!(window.cursor_refresh_generation, 0);
}

#[test]
fn fun_01794dd0_records_undo_and_refreshes_after_a_cancelled_editor() {
    let mut window = Window::default();
    window.document.current_mut().expect("device").objects =
        vec![object(7, false, ObjectKind::Text)];
    let mut editor = object_edit_spy(Some(ObjectId(7)));

    let accepted = window
        .editor_double_click(CanvasPoint { x: 5.0, y: 6.0 }, &mut editor)
        .expect("cancelled editor");

    assert!(!accepted);
    assert!(window.document.can_undo());
    assert!(!window.document.dirty);
    assert!(window.suppress_next_mouse_down);
    assert_eq!(window.cursor_refresh_generation, 1);
}

#[test]
fn fun_01792af0_resets_owned_state_and_builds_dialog_configuration() {
    let mut window = Window::default();
    window.document.filename = PathBuf::from("OLD.DDB");
    window.document.dirty = true;
    window.document.temporary_object = Some(object(7, false, ObjectKind::Line));
    window.supplementary_objects = vec![object(8, false, ObjectKind::Rectangle)];
    window.object_color = NativeColor(12);
    window.fill_color = NativeColor(13);
    window.fill_enabled = true;

    let plan = window
        .on_create(creation_options(&[]))
        .expect("valid creation options");

    assert_eq!(window.document.filename, Path::new("NONAME.DDB"));
    assert!(!window.document.dirty);
    assert!(window.document.temporary_object.is_none());
    assert!(window.supplementary_objects.is_empty());
    assert_eq!(window.object_color, NativeColor(0));
    assert_eq!(window.fill_color, NativeColor(0xffff_fffe));
    assert!(!window.fill_enabled);
    assert!(window.interaction.snap);
    assert!(!window.visibility.grid);
    assert!(window.visibility.pin_markers);
    assert_eq!(window.viewport.zoom_index, 2);
    assert!((window.viewport.scale - 3.0).abs() < f32::EPSILON);
    assert_eq!(
        window.configuration_path,
        PathBuf::from(r"C:\Application").join("tina.ini")
    );
    assert_eq!(plan.open_dialog.name, "OpenDDBDlg");
    assert_eq!(plan.open_dialog.title, "Open");
    assert_eq!(
        plan.import_dialog.filter,
        "Device Database (*.ddb)|*.ddb|TINA Macro (*.tsm)|*.tsm"
    );
    assert_eq!(plan.save_dialog.native_options, Some(0x0008_0106));
    assert_eq!(
        plan.open_dialog
            .places
            .iter()
            .map(|place| place.label)
            .collect::<Vec<_>>(),
        vec![
            "Private catalog folder",
            "Shared catalog folder",
            "Main Tina folder"
        ]
    );
    assert_eq!(
        plan.save_dialog.initial_folders,
        vec![
            PathBuf::from(r"C:\Private").join("SPICELIB"),
            PathBuf::from(r"C:\Shared").join("SPICELIB"),
            PathBuf::from(r"C:\Tina").join("SPICELIB"),
        ]
    );
    assert!(plan.compact_control_visible);
    assert!(plan.command_controls_visible);
    assert_eq!(plan.startup, StartupRequests::default());
}

#[test]
fn fun_01792af0_parses_case_insensitive_startup_switches_and_last_values() {
    let mut window = Window::default();
    let mut options = creation_options(&[
        "/open",
        "first.ddb",
        "/EDIT",
        "Device A",
        "/OPEN",
        "second.ddb",
        "/create",
        "Part^B1^L2",
        "/handle",
        "42",
        "/EDIT",
    ]);
    options.active_screen_height = 499;
    options.zoom_scale = 8;

    let plan = window.on_create(options).expect("valid startup arguments");

    assert_eq!(plan.startup.open, Some(PathBuf::from("second.ddb")));
    assert_eq!(plan.startup.create.as_deref(), Some("Part^B1^L2"));
    assert_eq!(plan.startup.edit.as_deref(), Some("Device A"));
    assert_eq!(plan.startup.owner_handle, Some(42));
    assert!(!plan.compact_control_visible);
    assert!(!plan.command_controls_visible);
    assert_eq!(window.viewport.zoom_index, 4);
    assert!((window.viewport.scale - 8.0).abs() < f32::EPSILON);
}

#[test]
fn fun_01792af0_rejects_an_invalid_owner_handle_after_initialization() {
    let mut window = Window::default();
    window.document.filename = PathBuf::from("KEEP.DDB");

    let error = window
        .on_create(creation_options(&["/HANDLE", "not-a-number"]))
        .expect_err("invalid owner handle");

    assert_eq!(
        error,
        CreationError::InvalidOwnerHandle("not-a-number".to_owned())
    );
    assert_eq!(window.document.filename, Path::new("NONAME.DDB"));
    assert_eq!(window.fill_color, NativeColor(0xffff_fffe));
}

#[test]
fn fun_0179d9f0_and_layer_steps_keep_stable_order() {
    let mut window = Window::default();
    window.document.current_mut().expect("device").objects = vec![
        object(1, false, ObjectKind::Other),
        object(2, true, ObjectKind::Other),
        object(3, true, ObjectKind::Other),
        object(4, false, ObjectKind::Other),
    ];
    window.bring_to_front();
    assert_eq!(ids(&window), vec![1, 4, 2, 3]);
    window.undo();
    window.bring_forward();
    assert_eq!(ids(&window), vec![1, 4, 2, 3]);
    window.send_backward();
    assert_eq!(ids(&window), vec![1, 2, 3, 4]);
    window.send_to_back();
    assert_eq!(ids(&window), vec![2, 3, 1, 4]);
}

#[test]
fn fun_01795980_protects_objects_and_empty_undo_still_redraws() {
    let mut window = Window::default();
    window.document.current_mut().expect("device").objects = vec![
        object(1, true, ObjectKind::Protected),
        object(2, true, ObjectKind::Line),
    ];
    assert_eq!(window.delete_selected(), 1);
    assert_eq!(ids(&window), vec![1]);
    assert!(window.undo());
    let generation = window.document.redraw_generation;
    assert!(!window.undo());
    assert_eq!(window.document.redraw_generation, generation + 1);
}

#[test]
fn fun_01794dc0_is_an_exact_no_op_and_tools_and_zoom_are_typed() {
    let mut window = Window::default();
    let generation = window.document.redraw_generation;
    window.paint_box_click();
    assert_eq!(window.document.redraw_generation, generation);
    window.select_pin_tool(27);
    assert_eq!(window.tool, Tool::Pin(27));
    window.zoom_8x();
    assert!((window.viewport.scale - 8.0).abs() < f32::EPSILON);
    window.toggle_grid();
    assert!(window.visibility.grid);
}

#[test]
fn fun_017949a0_scales_scroll_axes_recenters_and_selects_the_zoom_state() {
    let mut window = Window::default();
    let mut shape = object(1, false, ObjectKind::Rectangle);
    shape.bounds = Bounds {
        x: 10.0,
        y: 20.0,
        width: 30.0,
        height: 40.0,
    };
    window.document.current_mut().expect("device").objects = vec![shape];

    window.zoom_factor_changed(2);

    assert_eq!(window.viewport.zoom_index, 2);
    assert!((window.viewport.scale - 3.0).abs() < f32::EPSILON);
    assert_eq!(window.viewport.scroll_extent, 4_800);
    assert_eq!(window.viewport.scroll_step, 24);
    assert_eq!(window.viewport.center, Some((25.0, 40.0)));
    assert_eq!(
        window.viewport.fit_bounds,
        Some(Bounds {
            x: 10.0,
            y: 20.0,
            width: 30.0,
            height: 40.0,
        })
    );

    window.zoom_factor_changed(99);

    assert_eq!(window.viewport.zoom_index, 4);
    assert!((window.viewport.scale - 8.0).abs() < f32::EPSILON);
    assert_eq!(window.viewport.scroll_extent, 12_800);
    assert_eq!(window.viewport.scroll_step, 64);
}

#[test]
fn fun_01791b80_builds_grid_and_layered_object_paint_order() {
    let mut window = Window::default();
    let inside_bounds = Bounds {
        x: 10.0,
        y: 10.0,
        width: 5.0,
        height: 5.0,
    };
    let mut primary_shape = object(1, false, ObjectKind::Line);
    primary_shape.bounds = inside_bounds;
    let mut pin = object(2, false, ObjectKind::Pin { variant: 0 });
    pin.bounds = inside_bounds;
    let mut hidden = object(3, false, ObjectKind::Rectangle);
    hidden.bounds = inside_bounds;
    hidden.hidden = true;
    let mut protected = object(4, false, ObjectKind::Protected);
    protected.bounds = inside_bounds;
    let mut marker = object(5, false, ObjectKind::Other);
    marker.bounds = inside_bounds;
    marker.marker_role = Some(MarkerRole::Primary);
    window.document.current_mut().expect("device").objects =
        vec![primary_shape, pin, hidden, protected, marker];

    let mut supplementary_pin = object(8, false, ObjectKind::Pin { variant: 1 });
    supplementary_pin.bounds = inside_bounds;
    let mut supplementary_shape = object(9, false, ObjectKind::Ellipse);
    supplementary_shape.bounds = inside_bounds;
    let mut supplementary_hidden = object(10, false, ObjectKind::Arc);
    supplementary_hidden.bounds = inside_bounds;
    supplementary_hidden.hidden = true;
    window.supplementary_objects =
        vec![supplementary_pin, supplementary_shape, supplementary_hidden];
    let mut temporary = object(11, false, ObjectKind::CursorRectangle);
    temporary.bounds = inside_bounds;
    window.document.temporary_object = Some(temporary);
    window.visibility.grid = true;
    window.visibility.pin_markers = true;

    let plan = window.editor_paint_plan(PaintContext {
        width: 100.0,
        height: 80.0,
        horizontal_scroll: 16.0,
        vertical_scroll: 8.0,
        scale_x: 2.0,
        scale_y: 2.0,
    });

    assert_eq!(
        plan.viewport,
        Bounds {
            x: 8.0,
            y: 4.0,
            width: 50.0,
            height: 40.0,
        }
    );
    assert_eq!(plan.grid_lines.len(), 17);
    assert_eq!(plan.grid_color, NativeColor(0x0000_ffff));
    assert_eq!(plan.grid_native_style, 4);
    let item = |id, layer| PaintItem {
        id: ObjectId(id),
        layer,
        native_mode: 4,
    };
    assert_eq!(
        plan.items,
        vec![
            item(1, PaintLayer::PrimaryShape),
            item(5, PaintLayer::PrimaryShape),
            item(2, PaintLayer::PrimaryPin),
            item(9, PaintLayer::SupplementaryShape),
            item(10, PaintLayer::SupplementaryShape),
            item(8, PaintLayer::SupplementaryPin),
            item(5, PaintLayer::Marker(MarkerRole::Primary)),
            item(11, PaintLayer::Temporary),
        ]
    );
    assert_eq!(plan.device_bounds, Some(inside_bounds));
    assert_eq!(plan.bounds_color, NativeColor(0x0000_8000));
    assert_eq!(plan.restored_pen_color, NativeColor(0x00ff_0000));
}

#[derive(Default)]
struct FillColorSpy {
    loaded: Vec<NativeColor>,
    choice: Option<ColorChoice>,
    choose_inputs: Vec<(NativeColor, Vec<NativeColor>)>,
    saved: Vec<Vec<NativeColor>>,
}

impl ShapeFillColorPort for FillColorSpy {
    fn load_custom_colors(&mut self) -> Result<Vec<NativeColor>, String> {
        Ok(self.loaded.clone())
    }

    fn choose_fill_color(
        &mut self,
        current: NativeColor,
        custom_colors: &[NativeColor],
    ) -> Result<Option<ColorChoice>, String> {
        self.choose_inputs.push((current, custom_colors.to_vec()));
        Ok(self.choice.clone())
    }

    fn save_custom_colors(&mut self, custom_colors: &[NativeColor]) -> Result<(), String> {
        self.saved.push(custom_colors.to_vec());
        Ok(())
    }
}

#[test]
fn fun_01792630_left_click_applies_fill_and_persists_the_palette() {
    let mut window = Window::default();
    window.document.current_mut().expect("device").objects =
        vec![object(1, true, ObjectKind::Rectangle)];
    let loaded = vec![NativeColor(1), NativeColor(2)];
    let accepted = vec![NativeColor(3), NativeColor(4)];
    let mut port = FillColorSpy {
        loaded: loaded.clone(),
        choice: Some(ColorChoice {
            color: NativeColor(0x0012_3456),
            custom_colors: accepted.clone(),
        }),
        ..FillColorSpy::default()
    };

    assert_eq!(
        window.fill_color_mouse_down(MouseButton::Left, &mut port),
        Ok(1)
    );

    assert!(window.fill_enabled);
    assert_eq!(window.fill_color, NativeColor(0x0012_3456));
    assert_eq!(window.custom_colors, accepted);
    assert_eq!(
        window.document.current().expect("device").objects[0].fill_color,
        NativeColor(0x0012_3456)
    );
    assert_eq!(port.choose_inputs, vec![(NativeColor(0xffff_fffe), loaded)]);
    assert_eq!(port.saved, vec![accepted]);
}

#[test]
fn fun_01792630_cancel_and_other_are_no_ops_while_right_click_disables_fill() {
    let mut window = Window {
        fill_enabled: true,
        fill_color: NativeColor(0x0012_3456),
        ..Window::default()
    };
    window.document.current_mut().expect("device").objects =
        vec![object(1, true, ObjectKind::Rectangle)];
    let mut port = FillColorSpy::default();
    let generation = window.document.redraw_generation;

    assert_eq!(
        window.fill_color_mouse_down(MouseButton::Left, &mut port),
        Ok(0)
    );
    assert_eq!(window.document.redraw_generation, generation);
    assert_eq!(
        window.fill_color_mouse_down(MouseButton::Other, &mut port),
        Ok(0)
    );
    assert_eq!(
        window.fill_color_mouse_down(MouseButton::Right, &mut port),
        Ok(1)
    );
    assert!(!window.fill_enabled);
    assert_eq!(window.fill_color, NativeColor(0xffff_fffe));
    assert_eq!(
        window.document.current().expect("device").objects[0].fill_color,
        NativeColor(0xffff_fffe)
    );
    assert!(port.saved.is_empty());
}

#[test]
fn fun_01794980_rotates_temporary_object_without_marking_document_dirty() {
    let mut window = Window::default();
    window.document.temporary_object = Some(object(8, false, ObjectKind::Line));
    assert_eq!(window.rotate_left(), 1);
    assert_eq!(
        window
            .document
            .temporary_object
            .as_ref()
            .map(|object| object.rotation_quarter_turns),
        Some(-1)
    );
    assert!(!window.document.dirty);
}

#[test]
fn fun_01799c30_embedded_pen_width_is_an_exact_no_op() {
    let mut window = Window::default();
    window.modal.embedded = true;
    assert_eq!(window.set_pen_width(3), 0);
    assert_eq!(window.line_width, 1);
    assert!(!window.document.dirty);
}

#[derive(Default)]
struct HostSpy {
    guard: Option<UnsavedDecision>,
    validation_error: Option<String>,
    commits: usize,
}

impl ShapeHostPort for HostSpy {
    fn guard_unsaved(&mut self) -> Result<UnsavedDecision, String> {
        Ok(self.guard.unwrap_or(UnsavedDecision::Proceed))
    }

    fn validate_device(&mut self, _device: Option<&Device>) -> Result<(), String> {
        self.validation_error.clone().map_or(Ok(()), Err)
    }

    fn request_close(&mut self) -> Result<(), String> {
        Ok(())
    }

    fn commit_embedded(&mut self, _device: Option<&Device>) -> Result<(), String> {
        self.commits += 1;
        Ok(())
    }

    fn edit_attributes(&mut self, object: &ShapeObject) -> Result<Option<ShapeObject>, String> {
        Ok(Some(object.clone()))
    }

    fn apply_synchronization(
        &mut self,
        _device_index: usize,
        _values: &SynchronizationValues,
    ) -> Result<(), String> {
        Ok(())
    }
}

#[derive(Default)]
struct FileSpy {
    open: Option<PathBuf>,
    save: Option<PathBuf>,
    bytes: Vec<u8>,
    writes: usize,
}

impl ShapeFilePort for FileSpy {
    fn choose_open(&mut self) -> Result<Option<PathBuf>, String> {
        Ok(self.open.clone())
    }

    fn choose_save(&mut self, _current: &Path) -> Result<Option<PathBuf>, String> {
        Ok(self.save.clone())
    }

    fn read(&mut self, _path: &Path) -> Result<Vec<u8>, String> {
        Ok(self.bytes.clone())
    }

    fn write(&mut self, _path: &Path, bytes: &[u8]) -> Result<(), String> {
        self.bytes = bytes.to_vec();
        self.writes += 1;
        Ok(())
    }
}

struct CodecSpy {
    fail_encode: bool,
}

impl ShapeCodec for CodecSpy {
    fn decode(&self, _bytes: &[u8]) -> Result<Vec<Device>, String> {
        Ok(vec![Device {
            name: "Loaded".to_owned(),
            objects: vec![object(9, false, ObjectKind::Line)],
            library_path: PathBuf::new(),
            properties: DeviceProperties::default(),
        }])
    }

    fn encode(&self, _devices: &[Device]) -> Result<Vec<u8>, String> {
        if self.fail_encode {
            Err("encode".to_owned())
        } else {
            Ok(vec![1, 2, 3])
        }
    }
}

#[test]
fn fun_01795b80_guard_cancel_preserves_document_and_open_replaces_it() {
    let mut window = Window::default();
    window.document.dirty = true;
    let mut host = HostSpy {
        guard: Some(UnsavedDecision::Cancel),
        ..HostSpy::default()
    };
    let mut files = FileSpy {
        open: Some(PathBuf::from("loaded.ddb")),
        ..FileSpy::default()
    };
    let codec = CodecSpy { fail_encode: false };
    assert!(!window.open(&mut host, &mut files, &codec).expect("cancel"));
    assert_eq!(window.document.filename, Path::new("NONAME.DDB"));
    host.guard = Some(UnsavedDecision::Proceed);
    assert!(window.open(&mut host, &mut files, &codec).expect("open"));
    assert_eq!(window.document.filename, Path::new("loaded.ddb"));
    assert_eq!(ids(&window), vec![9]);
}

#[test]
fn fun_01795cf0_validates_and_updates_state_only_after_write() {
    let mut window = Window::default();
    window.document.dirty = true;
    let mut host = HostSpy::default();
    let mut files = FileSpy {
        save: Some(PathBuf::from("saved.ddb")),
        ..FileSpy::default()
    };
    assert!(
        window
            .save(&mut host, &mut files, &CodecSpy { fail_encode: false })
            .expect("save")
    );
    assert_eq!(files.writes, 1);
    assert!(!window.document.dirty);
    assert_eq!(window.document.filename, Path::new("saved.ddb"));
}

#[derive(Default)]
struct ClipboardSpy {
    writes: usize,
    read: Option<Vec<u8>>,
}

impl ShapeClipboardPort for ClipboardSpy {
    fn write(&mut self, payload: ClipboardPayload) -> Result<(), String> {
        assert_eq!(payload.application_format, payload.secondary_format);
        self.writes += 1;
        Ok(())
    }

    fn read(&mut self) -> Result<Option<Vec<u8>>, String> {
        Ok(self.read.clone())
    }
}

#[test]
fn fun_01798cf0_cut_deletes_even_when_serialization_fails() {
    let mut window = Window::default();
    window.document.current_mut().expect("device").objects =
        vec![object(1, true, ObjectKind::Line)];
    let error = window
        .cut(
            &mut ClipboardSpy::default(),
            &CodecSpy { fail_encode: true },
        )
        .expect_err("copy must fail");
    assert_eq!(error, "encode");
    assert!(ids(&window).is_empty());
}

#[test]
fn fun_01798fe0_absent_clipboard_is_no_op_and_supported_data_is_undoable() {
    let mut window = Window::default();
    let codec = CodecSpy { fail_encode: false };
    assert_eq!(
        window
            .paste(&mut ClipboardSpy::default(), &codec)
            .expect("empty"),
        0
    );
    let mut clipboard = ClipboardSpy {
        read: Some(vec![7]),
        ..ClipboardSpy::default()
    };
    assert_eq!(window.paste(&mut clipboard, &codec).expect("paste"), 1);
    assert_eq!(ids(&window), vec![9]);
    assert!(window.undo());
    assert!(ids(&window).is_empty());
}

struct ImportSpy {
    decisions: Vec<DuplicateDecision>,
}

impl ShapeImportPort for ImportSpy {
    fn select_source(&mut self) -> Result<Option<Vec<Device>>, String> {
        Ok(Some(vec![
            Device {
                name: "Added".to_owned(),
                objects: Vec::new(),
                library_path: PathBuf::new(),
                properties: DeviceProperties::default(),
            },
            Device {
                name: "Device1".to_owned(),
                objects: Vec::new(),
                library_path: PathBuf::new(),
                properties: DeviceProperties::default(),
            },
            Device {
                name: "Skipped".to_owned(),
                objects: Vec::new(),
                library_path: PathBuf::new(),
                properties: DeviceProperties::default(),
            },
        ]))
    }

    fn select_devices(&mut self, _devices: &[Device]) -> Result<Option<Vec<usize>>, String> {
        Ok(Some(vec![0, 1, 2]))
    }

    fn resolve_duplicate(&mut self, _name: &str) -> Result<DuplicateDecision, String> {
        Ok(self.decisions.remove(0))
    }
}

#[test]
fn fun_0179ac90_stop_preserves_earlier_import_mutations() {
    let mut window = Window::default();
    let mut import = ImportSpy {
        decisions: vec![DuplicateDecision::Stop],
    };
    assert_eq!(window.import_devices(&mut import).unwrap_or_default(), 1);
    assert!(window.document.dirty);
    assert!(
        window
            .document
            .devices
            .iter()
            .any(|device| device.name == "Added")
    );
    assert!(
        !window
            .document
            .devices
            .iter()
            .any(|device| device.name == "Skipped")
    );
}

#[test]
fn fun_0179cea0_validation_failure_keeps_modal_open_and_cancel_sets_two() {
    let mut window = Window::default();
    window.modal.embedded = true;
    let mut host = HostSpy {
        validation_error: Some("invalid".to_owned()),
        ..HostSpy::default()
    };
    assert!(window.accept_embedded(&mut host).is_err());
    assert_eq!(window.modal.result, None);
    assert_eq!(host.commits, 0);
    window.cancel_embedded();
    assert_eq!(window.modal.result, Some(2));
}

#[test]
fn fun_017a0070_reports_zero_for_no_current_device() {
    let mut window = Window::default();
    window.document.current_device = None;
    assert_eq!(window.device_position_status(), "0 of 1 devices");
}

#[test]
fn fun_0179ff10_copies_the_application_hint_without_transformation() {
    let mut window = Window {
        hint_status: "Previous hint".to_owned(),
        ..Window::default()
    };

    window.application_hint_changed("Move down the selected device");

    assert_eq!(window.hint_status, "Move down the selected device");
    window.application_hint_changed("");
    assert!(window.hint_status.is_empty());
}

#[test]
fn fun_017a0640_handles_context_help_and_suppresses_the_default_path() {
    let window = Window::default();
    let mut help = HelpSpy::default();

    let outcome = window.handle_help(0x4321, &mut help).expect("help request");

    assert_eq!(help.contents, [(PathBuf::from("SHAPED.CHM"), 0x4321)]);
    assert_eq!(
        outcome,
        HelpEventOutcome {
            handled: true,
            call_default_help: false,
        }
    );
}

#[test]
fn document_pin_order_updates_only_changed_pins_and_is_undoable() {
    let mut window = Window::default();
    let mut first = object(1, false, ObjectKind::Pin { variant: 0 });
    first.pin_order = 8;
    let mut second = object(2, false, ObjectKind::Pin { variant: 1 });
    second.pin_order = 9;
    window.document.current_mut().expect("device").objects =
        vec![first, second, object(3, false, ObjectKind::Rectangle)];

    assert!(
        window
            .document
            .set_pin_order(&[ObjectId(2), ObjectId(3), ObjectId(1)])
    );
    let objects = &window.document.current().expect("device").objects;
    assert_eq!(objects[0].pin_order, 2);
    assert_eq!(objects[1].pin_order, 0);
    assert!(window.document.dirty);
    assert!(window.document.undo());

    window.document.current_device = None;
    assert!(!window.document.set_pin_order(&[ObjectId(1)]));
}

#[test]
fn document_replacement_updates_only_matching_changed_objects() {
    let mut window = Window::default();
    let first = object(1, false, ObjectKind::Line);
    let second = object(2, false, ObjectKind::Rectangle);
    window.document.current_mut().expect("device").objects = vec![first.clone(), second.clone()];
    let mut changed = second;
    changed.name = "Changed".to_owned();

    assert_eq!(
        window.document.replace_objects(
            &[
                first.clone(),
                changed.clone(),
                object(99, false, ObjectKind::Line),
            ],
            true,
        ),
        1
    );
    assert_eq!(
        window.document.current().expect("device").objects[1],
        changed
    );
    assert!(window.document.dirty);
    assert_eq!(window.document.replace_objects(&[first], false), 0);

    window.document.current_device = None;
    assert_eq!(window.document.replace_objects(&[], true), 0);
}

#[test]
fn convert_covers_unsaved_cancel_file_cancel_and_success() {
    let codec = CodecSpy { fail_encode: false };
    let mut window = Window::default();
    window.document.dirty = true;
    let mut host = HostSpy {
        guard: Some(UnsavedDecision::Cancel),
        ..HostSpy::default()
    };
    let mut files = FileSpy {
        open: Some(PathBuf::from("source.ddb")),
        ..FileSpy::default()
    };
    assert!(
        !window
            .convert(&mut host, &mut files, &codec)
            .expect("cancel")
    );

    host.guard = Some(UnsavedDecision::Proceed);
    files.open = None;
    assert!(
        !window
            .convert(&mut host, &mut files, &codec)
            .expect("file cancel")
    );

    files.open = Some(PathBuf::from("source.ddb"));
    assert!(
        window
            .convert(&mut host, &mut files, &codec)
            .expect("convert")
    );
    assert_eq!(window.document.filename, Path::new("NONAME.DDB"));
    assert_eq!(ids(&window), vec![9]);
}

#[test]
fn editor_mouse_down_covers_temporary_rejection_and_selection_rules() {
    let point = CanvasPoint { x: 4.0, y: 6.0 };

    let mut temporary_window = Window::default();
    temporary_window.document.temporary_object = Some(object(9, false, ObjectKind::Line));
    let mut temporary_editor = object_edit_spy(Some(ObjectId(1)));
    temporary_editor.temporary_mouse_result = CommandAvailability::Disabled;
    temporary_window
        .editor_mouse_down(
            MouseButton::Left,
            MouseModifiers::default(),
            point,
            &mut temporary_editor,
        )
        .expect("temporary rejection");
    assert!(temporary_editor.hit_calls.is_empty());

    let mut rejected_window = Window::default();
    rejected_window
        .document
        .current_mut()
        .expect("device")
        .objects = vec![object(1, true, ObjectKind::Line)];
    let mut rejected_editor = object_edit_spy(Some(ObjectId(1)));
    rejected_editor.selectable = false;
    rejected_window
        .editor_mouse_down(
            MouseButton::Left,
            MouseModifiers::default(),
            point,
            &mut rejected_editor,
        )
        .expect("selection rejection");
    assert!(!rejected_window.document.current().expect("device").objects[0].selected);

    let mut control_window = Window::default();
    control_window
        .document
        .current_mut()
        .expect("device")
        .objects = vec![object(2, false, ObjectKind::Rectangle)];
    let mut control_editor = object_edit_spy(Some(ObjectId(2)));
    control_window
        .editor_mouse_down(
            MouseButton::Left,
            MouseModifiers {
                shift: false,
                control: true,
            },
            point,
            &mut control_editor,
        )
        .expect("control rectangle");
    assert!(matches!(
        control_window.editor_drag,
        EditorDrag::SelectionRectangle { .. }
    ));

    let mut shift_window = Window::default();
    shift_window.document.current_mut().expect("device").objects =
        vec![object(3, false, ObjectKind::Rectangle)];
    let mut shift_editor = object_edit_spy(Some(ObjectId(3)));
    shift_window
        .editor_mouse_down(
            MouseButton::Left,
            MouseModifiers {
                shift: true,
                control: false,
            },
            point,
            &mut shift_editor,
        )
        .expect("shift selection");
    assert_eq!(ids(&shift_window), vec![3]);
    assert!(shift_window.document.current().expect("device").objects[0].selected);
    assert!(matches!(
        shift_window.editor_drag,
        EditorDrag::MoveSelection { handle: None, .. }
    ));
}

#[test]
fn update_routes_line_width_tool_redraw_and_command_messages() {
    let mut window = Window::default();
    window.document.current_mut().expect("device").objects =
        vec![object(1, true, ObjectKind::Line)];

    window.update(Message::LineWidthSelected(4));
    assert_eq!(window.line_width, 4);
    assert_eq!(
        window.document.current().expect("device").objects[0].line_width,
        4
    );

    window.update(Message::ToolSelected(Tool::Polygon));
    assert_eq!(window.tool, Tool::Polygon);

    let redraw_generation = window.document.redraw_generation;
    window.update(Message::Redraw);
    assert_eq!(
        window.document.redraw_generation,
        redraw_generation.saturating_add(1)
    );

    window.update(Message::CommandSelected);
    assert_eq!(window.tool, Tool::Polygon);
}
