use super::*;

#[derive(Debug, Default)]
struct EditHost {
    selected: Option<NavigatorItem>,
    applied: Vec<(NavigatorItem, bool)>,
    accepts: bool,
    asked: Vec<NavigatorItem>,
}

impl ComponentBarEditHost for EditHost {
    fn selected_item(&mut self) -> Option<NavigatorItem> {
        self.selected
    }

    fn apply_properties(&mut self, item: NavigatorItem, validate: bool) {
        self.applied.push((item, validate));
    }
}

impl NavigatorSelectionHost for EditHost {
    fn selected_item(&mut self) -> Option<NavigatorItem> {
        self.selected
    }

    fn accepts_selection_change(&mut self, item: NavigatorItem) -> bool {
        self.asked.push(item);
        self.accepts
    }
}

#[derive(Debug, Default)]
struct IconHost {
    images: Vec<Option<ImageList>>,
    indents: Vec<u32>,
}

impl NavigatorIconHost for IconHost {
    fn set_tree_images(&mut self, images: Option<ImageList>) {
        self.images.push(images);
    }

    fn set_tree_indent(&mut self, indent: u32) {
        self.indents.push(indent);
    }
}

#[derive(Debug, Default)]
struct HelpHost {
    resolved: Vec<PathBuf>,
    shown: Vec<(u32, PathBuf)>,
}

impl ComponentBarHelpHost for HelpHost {
    fn resolve_localized_help(&mut self, base_path: &Path) -> PathBuf {
        self.resolved.push(base_path.to_path_buf());
        base_path.with_extension("de.chm")
    }

    fn show_help_context(&mut self, context: u32, help_file: &Path) {
        self.shown.push((context, help_file.to_path_buf()));
    }
}

#[derive(Debug, Default)]
struct PanelHost {
    visibility: Vec<bool>,
}

impl NewFilePanelHost for PanelHost {
    fn set_new_file_panel_visible(&mut self, visible: bool) {
        self.visibility.push(visible);
    }
}

#[test]
fn both_property_edits_apply_the_panel_to_the_selected_item_with_validation() {
    let mut host = EditHost {
        selected: Some(NavigatorItem(4)),
        ..EditHost::default()
    };

    assert!(apply_edited_properties(&mut host));
    assert!(apply_edited_properties(&mut host));

    assert_eq!(
        host.applied,
        [(NavigatorItem(4), true), (NavigatorItem(4), true)]
    );
}

#[test]
fn a_property_edit_without_a_selection_applies_nothing() {
    let mut host = EditHost::default();

    assert!(!apply_edited_properties(&mut host));

    assert!(host.applied.is_empty());
}

#[test]
fn the_selection_gate_asks_the_shared_check_for_the_item_being_left() {
    let mut accepted = EditHost {
        selected: Some(NavigatorItem(9)),
        accepts: true,
        ..EditHost::default()
    };
    assert!(allow_navigator_selection_change(&mut accepted));
    assert_eq!(accepted.asked, [NavigatorItem(9)]);

    let mut rejected = EditHost {
        selected: Some(NavigatorItem(9)),
        accepts: false,
        ..EditHost::default()
    };
    assert!(!allow_navigator_selection_change(&mut rejected));

    let mut empty = EditHost::default();
    assert!(!allow_navigator_selection_change(&mut empty));
    assert!(empty.asked.is_empty());
}

#[test]
fn hiding_the_icons_also_narrows_the_indent_but_showing_them_does_not_restore_it() {
    let mut host = IconHost::default();

    toggle_navigator_icons(false, ImageList(1), &mut host);
    toggle_navigator_icons(true, ImageList(1), &mut host);

    assert_eq!(host.images, [None, Some(ImageList(1))]);
    assert_eq!(host.indents, [ICONLESS_TREE_INDENT]);
}

#[test]
fn help_resolves_the_localized_file_and_shows_the_fixed_context() {
    let mut host = HelpHost::default();

    let resolved = open_component_bar_help(Path::new(r"C:\TINA\HELP"), &mut host);

    assert_eq!(host.resolved, [Path::new(r"C:\TINA\HELP").join(HELP_FILE)]);
    assert_eq!(host.shown, [(HELP_CONTEXT, resolved)]);
}

#[test]
fn closing_the_new_file_panel_only_hides_it() {
    let mut host = PanelHost::default();

    close_new_file_panel(&mut host);

    assert_eq!(host.visibility, [false]);
}

#[derive(Debug, Default)]
struct PropertyHost {
    selected: Option<NavigatorItem>,
    applied: usize,
    icon_choice: i32,
    stored_icon: Option<i32>,
    names: Vec<String>,
}

impl ComponentBarEditHost for PropertyHost {
    fn selected_item(&mut self) -> Option<NavigatorItem> {
        self.selected
    }

    fn apply_properties(&mut self, _item: NavigatorItem, validate: bool) {
        assert!(validate);
        self.applied += 1;
    }
}

impl IconChoiceHost for PropertyHost {
    fn icon_choice_index(&mut self) -> i32 {
        self.icon_choice
    }

    fn set_stored_icon_index(&mut self, index: i32) {
        self.stored_icon = Some(index);
    }
}

impl ItemNameHost for PropertyHost {
    fn set_item_name(&mut self, name: &str) {
        self.names.push(name.to_owned());
    }
}

fn property_host() -> PropertyHost {
    PropertyHost {
        selected: Some(NavigatorItem(1)),
        ..PropertyHost::default()
    }
}

#[test]
fn the_icon_choice_is_stored_before_the_property_apply_runs() {
    let mut host = PropertyHost {
        icon_choice: 5,
        ..property_host()
    };

    assert!(choose_navigator_icon(&mut host));

    assert_eq!(host.stored_icon, Some(5));
    assert_eq!(host.applied, 1);
}

#[test]
fn a_library_part_is_stored_untrimmed_and_a_blank_choice_keeps_the_name() {
    let mut host = property_host();

    assert!(choose_library_macro_part(" R1 ", &mut host));
    assert!(choose_library_macro_part("   ", &mut host));

    assert_eq!(host.names, [" R1 ".to_owned()]);
    assert_eq!(host.applied, 2);
}

#[test]
fn a_library_group_loses_exactly_one_character_at_each_end() {
    assert_eq!(undelimited_group_name("[Passives]"), "Passives");
    assert_eq!(undelimited_group_name("[]"), "");
    assert_eq!(undelimited_group_name("x"), "");
    assert_eq!(undelimited_group_name(""), "");

    let mut host = property_host();
    assert!(choose_library_macro_group("[Passives]", &mut host));
    assert!(choose_library_macro_group("  ", &mut host));

    assert_eq!(host.names, ["Passives".to_owned()]);
    assert_eq!(host.applied, 2);
}

#[derive(Debug, Default)]
struct TabHost {
    widths: Vec<u32>,
}

impl PropertyTabHost for TabHost {
    fn set_property_control_width(&mut self, width: u32) {
        self.widths.push(width);
    }
}

#[test]
fn every_property_tab_change_forces_the_same_control_width() {
    let mut host = TabHost::default();

    resize_property_control(&mut host);
    resize_property_control(&mut host);

    assert_eq!(
        host.widths,
        [PROPERTY_CONTROL_WIDTH, PROPERTY_CONTROL_WIDTH]
    );
}

#[derive(Debug, Default)]
struct LoadHost {
    loads: Vec<Option<NavigatorItem>>,
}

impl NavigatorLoadHost for LoadHost {
    fn load_item_properties(&mut self, item: Option<NavigatorItem>) {
        self.loads.push(item);
    }
}

#[test]
fn the_navigator_change_forwards_the_reported_node_including_none() {
    let mut host = LoadHost::default();

    load_selected_navigator_item(Some(NavigatorItem(3)), &mut host);
    load_selected_navigator_item(None, &mut host);

    assert_eq!(host.loads, [Some(NavigatorItem(3)), None]);
}

#[derive(Debug, Default)]
struct ScrollHost {
    enabled: Vec<bool>,
    steps: Vec<ScrollDirection>,
}

impl NavigatorScrollHost for ScrollHost {
    fn set_scroll_timer_enabled(&mut self, enabled: bool) {
        self.enabled.push(enabled);
    }

    fn scroll_step(&mut self, direction: ScrollDirection) {
        self.steps.push(direction);
    }
}

#[test]
fn ending_a_drag_stops_the_timer_without_clearing_the_direction() {
    let mut host = ScrollHost::default();

    end_navigator_drag(&mut host);
    tick_navigator_scroll(ScrollDirection(2), &mut host);
    tick_navigator_scroll(ScrollDirection(2), &mut host);

    assert_eq!(host.enabled, [false]);
    assert_eq!(host.steps, [ScrollDirection(2), ScrollDirection(2)]);
}

#[derive(Debug, Default)]
struct HintHost {
    item: Option<usize>,
    lines: Vec<String>,
}

impl NavigatorHintHost for HintHost {
    fn navigator_item_at_cursor(&mut self) -> Option<usize> {
        self.item
    }

    fn registry_line(&mut self, index: usize) -> String {
        self.lines.get(index).cloned().unwrap_or_default()
    }
}

#[test]
fn a_navigator_hint_over_an_item_shows_its_registry_line() {
    let mut host = HintHost {
        item: Some(1),
        lines: vec!["first".to_owned(), "id_component=R".to_owned()],
    };
    let mut request = HintRequest {
        over_navigator: true,
        text: "designed hint".to_owned(),
        timing: 0,
    };

    assert!(resolve_navigator_hint(&mut request, &mut host));

    assert_eq!(request.text, "id_component=R");
    assert_eq!(request.timing, NAVIGATOR_HINT_TIMING);
}

#[test]
fn hints_for_other_controls_and_gaps_between_items_are_left_untouched() {
    let mut host = HintHost {
        item: Some(0),
        lines: vec!["first".to_owned()],
    };
    let mut other = HintRequest {
        over_navigator: false,
        text: "button hint".to_owned(),
        timing: 7,
    };
    assert!(!resolve_navigator_hint(&mut other, &mut host));
    assert_eq!(other.text, "button hint");
    assert_eq!(other.timing, 7);

    let mut empty_host = HintHost::default();
    let mut gap = HintRequest {
        over_navigator: true,
        text: "designed hint".to_owned(),
        timing: 7,
    };
    assert!(!resolve_navigator_hint(&mut gap, &mut empty_host));
    assert_eq!(gap.text, "designed hint");
    assert_eq!(gap.timing, 7);
}

#[derive(Debug, Default)]
struct MenuHost {
    hit: Option<NavigatorItem>,
    selected: Option<NavigatorItem>,
    popups: Vec<ScreenPoint>,
}

impl NavigatorMenuHost for MenuHost {
    fn item_at(&mut self, _point: ClientPoint) -> Option<NavigatorItem> {
        self.hit
    }

    fn selected_item(&mut self) -> Option<NavigatorItem> {
        self.selected
    }

    fn client_to_screen(&mut self, point: ClientPoint) -> ScreenPoint {
        ScreenPoint {
            x: point.x + 10,
            y: point.y + 20,
        }
    }

    fn show_navigator_menu(&mut self, at: ScreenPoint) {
        self.popups.push(at);
    }
}

const CLICK: ClientPoint = ClientPoint { x: 40, y: 60 };

#[test]
fn the_navigator_popup_opens_only_on_the_already_selected_item() {
    let mut matching = MenuHost {
        hit: Some(NavigatorItem(2)),
        selected: Some(NavigatorItem(2)),
        ..MenuHost::default()
    };
    assert!(open_navigator_menu(
        MouseButton::Right,
        CLICK,
        &mut matching
    ));
    assert_eq!(matching.popups, [ScreenPoint { x: 50, y: 80 }]);

    let mut different = MenuHost {
        hit: Some(NavigatorItem(3)),
        selected: Some(NavigatorItem(2)),
        ..MenuHost::default()
    };
    assert!(!open_navigator_menu(
        MouseButton::Right,
        CLICK,
        &mut different
    ));
    assert!(different.popups.is_empty());

    let mut empty = MenuHost::default();
    assert!(!open_navigator_menu(MouseButton::Right, CLICK, &mut empty));
    assert!(empty.popups.is_empty());
}

#[test]
fn other_mouse_buttons_never_open_the_navigator_popup() {
    let mut host = MenuHost {
        hit: Some(NavigatorItem(2)),
        selected: Some(NavigatorItem(2)),
        ..MenuHost::default()
    };

    assert!(!open_navigator_menu(MouseButton::Left, CLICK, &mut host));
    assert!(!open_navigator_menu(MouseButton::Middle, CLICK, &mut host));

    assert!(host.popups.is_empty());
}

#[derive(Debug, Default)]
struct LabelEditHost {
    editing: bool,
    cancels: usize,
}

impl NavigatorEditHost for LabelEditHost {
    fn is_editing_label(&mut self) -> bool {
        self.editing
    }

    fn cancel_label_edit(&mut self) {
        self.cancels += 1;
        self.editing = false;
    }
}

#[test]
fn escape_cancels_only_an_active_label_edit() {
    let mut editing = LabelEditHost {
        editing: true,
        cancels: 0,
    };
    assert!(cancel_navigator_label_edit(true, &mut editing));
    assert_eq!(editing.cancels, 1);
    assert!(!cancel_navigator_label_edit(true, &mut editing));

    let mut idle = LabelEditHost::default();
    assert!(!cancel_navigator_label_edit(true, &mut idle));
    assert_eq!(idle.cancels, 0);

    let mut other_key = LabelEditHost {
        editing: true,
        cancels: 0,
    };
    assert!(!cancel_navigator_label_edit(false, &mut other_key));
    assert_eq!(other_key.cancels, 0);
}

const SIZE: NavigatorClientSize = NavigatorClientSize {
    width: 200,
    height: 300,
};

#[test]
fn a_drag_near_an_edge_starts_the_matching_scroll_direction() {
    assert_eq!(
        decide_drag_scroll(ClientPoint { x: 20, y: 5 }, SIZE, false),
        DragScrollDecision::Start(SCROLL_UP)
    );
    assert_eq!(
        decide_drag_scroll(ClientPoint { x: 20, y: 290 }, SIZE, false),
        DragScrollDecision::Start(SCROLL_DOWN)
    );
}

#[test]
fn a_running_timer_is_left_alone_and_the_middle_stops_it() {
    assert_eq!(
        decide_drag_scroll(ClientPoint { x: 20, y: 5 }, SIZE, true),
        DragScrollDecision::Continue
    );
    assert_eq!(
        decide_drag_scroll(ClientPoint { x: 20, y: 150 }, SIZE, true),
        DragScrollDecision::Stop
    );
}

#[test]
fn the_recovered_bounds_test_measures_the_height_against_the_horizontal_value() {
    // Well inside the navigator vertically, but the recovered comparison
    // rejects the point once its horizontal value reaches the height.
    assert_eq!(
        decide_drag_scroll(ClientPoint { x: 0, y: 150 }, SIZE, false),
        DragScrollDecision::Stop
    );
    assert_eq!(
        decide_drag_scroll(ClientPoint { x: 20, y: 0 }, SIZE, false),
        DragScrollDecision::Stop
    );
    let tall = NavigatorClientSize {
        width: 200,
        height: 50,
    };
    assert_eq!(
        decide_drag_scroll(ClientPoint { x: 60, y: 10 }, tall, false),
        DragScrollDecision::Stop
    );
}

#[derive(Debug, Default)]
struct CommitHost {
    selected: Option<NavigatorItem>,
    accepts: bool,
    saves: bool,
    save_calls: usize,
}

impl ComponentBarCommitHost for CommitHost {
    fn selected_item(&mut self) -> Option<NavigatorItem> {
        self.selected
    }

    fn accepts_selection_change(&mut self, _item: NavigatorItem) -> bool {
        self.accepts
    }

    fn save_registry(&mut self) -> bool {
        self.save_calls += 1;
        self.saves
    }
}

#[test]
fn accept_requires_a_valid_item_and_a_successful_save() {
    let mut ready = CommitHost {
        selected: Some(NavigatorItem(1)),
        accepts: true,
        saves: true,
        save_calls: 0,
    };
    assert!(accept_component_bar(&mut ready));
    assert_eq!(ready.save_calls, 1);

    let mut invalid = CommitHost {
        selected: Some(NavigatorItem(1)),
        ..CommitHost::default()
    };
    assert!(!accept_component_bar(&mut invalid));
    assert_eq!(invalid.save_calls, 0);

    let mut failing_save = CommitHost {
        selected: Some(NavigatorItem(1)),
        accepts: true,
        ..CommitHost::default()
    };
    assert!(!accept_component_bar(&mut failing_save));
    assert_eq!(failing_save.save_calls, 1);
}

#[derive(Debug, Default)]
struct CloseHost {
    confirm: bool,
    asked: Vec<String>,
}

impl ComponentBarCloseHost for CloseHost {
    fn localize(&mut self, message_id: u16) -> String {
        format!("message:{message_id:#06x}")
    }

    fn confirm_discard(&mut self, message: &str) -> bool {
        self.asked.push(message.to_owned());
        self.confirm
    }
}

#[test]
fn an_accepted_dialog_closes_without_the_discard_confirmation() {
    let mut host = CloseHost::default();

    assert!(query_component_bar_close(ACCEPTED_MODAL_RESULT, &mut host));

    assert!(host.asked.is_empty());
}

#[test]
fn every_other_close_asks_and_obeys_the_answer() {
    let mut yes = CloseHost {
        confirm: true,
        asked: Vec::new(),
    };
    assert!(query_component_bar_close(0, &mut yes));
    assert_eq!(
        yes.asked,
        [format!("message:{DISCARD_CHANGES_MESSAGE_ID:#06x}")]
    );

    let mut no = CloseHost::default();
    assert!(!query_component_bar_close(2, &mut no));
    assert_eq!(no.asked.len(), 1);
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ResetCall {
    Panel(bool),
    Busy(bool),
    ReloadIcons,
    Choices(Vec<String>),
    Pending,
    ReloadFile(usize),
    Navigator,
}

#[derive(Debug, Default)]
struct ResetHost {
    calls: Vec<ResetCall>,
    images: Option<IconImageList>,
    icons: usize,
    files: usize,
    selected_file: usize,
}

impl ComponentBarResetHost for ResetHost {
    fn set_new_file_panel_visible(&mut self, visible: bool) {
        self.calls.push(ResetCall::Panel(visible));
    }

    fn set_busy_cursor(&mut self, busy: bool) {
        self.calls.push(ResetCall::Busy(busy));
    }

    fn reload_icon_images(&mut self) -> Option<IconImageList> {
        self.calls.push(ResetCall::ReloadIcons);
        self.images
    }

    fn icon_count(&mut self, _images: IconImageList) -> usize {
        self.icons
    }

    fn set_icon_choices(&mut self, choices: Vec<String>) {
        self.calls.push(ResetCall::Choices(choices));
    }

    fn rebuild_pending_state(&mut self) {
        self.calls.push(ResetCall::Pending);
    }

    fn registry_file_count(&mut self) -> usize {
        self.files
    }

    fn selected_registry_file(&mut self) -> usize {
        self.selected_file
    }

    fn reload_registry_file(&mut self, index: usize) {
        self.calls.push(ResetCall::ReloadFile(index));
    }

    fn rebuild_navigator(&mut self) {
        self.calls.push(ResetCall::Navigator);
    }
}

#[test]
fn reset_reloads_icons_and_the_current_file_between_busy_cursor_calls() {
    let mut host = ResetHost {
        images: Some(IconImageList(1)),
        icons: 3,
        files: 2,
        selected_file: 1,
        ..ResetHost::default()
    };

    reset_component_bar(true, &mut host);

    assert_eq!(
        host.calls,
        [
            ResetCall::Panel(false),
            ResetCall::Busy(true),
            ResetCall::ReloadIcons,
            ResetCall::Choices(vec!["0".to_owned(), "1".to_owned(), "2".to_owned()]),
            ResetCall::Pending,
            ResetCall::ReloadFile(1),
            ResetCall::Navigator,
            ResetCall::Busy(false),
        ]
    );
}

#[derive(Debug, Default)]
struct DropHost {
    selected: Option<NavigatorItem>,
    target: Option<NavigatorItem>,
    flags: u32,
    moves: Vec<(NavigatorItem, Option<NavigatorItem>, DropPlacement)>,
}

impl NavigatorDropHost for DropHost {
    fn selected_item(&mut self) -> Option<NavigatorItem> {
        self.selected
    }

    fn item_at(&mut self, _point: ClientPoint) -> Option<NavigatorItem> {
        self.target
    }

    fn hit_test_flags(&mut self, _point: ClientPoint) -> u32 {
        self.flags
    }

    fn move_item(
        &mut self,
        source: NavigatorItem,
        target: Option<NavigatorItem>,
        placement: DropPlacement,
    ) {
        self.moves.push((source, target, placement));
    }
}

#[test]
fn the_right_hand_hit_test_bit_selects_insertion_after_the_target() {
    let mut after = DropHost {
        selected: Some(NavigatorItem(1)),
        target: Some(NavigatorItem(2)),
        flags: HIT_TEST_RIGHT_OF_ITEM | 4,
        ..DropHost::default()
    };
    assert!(drop_navigator_item(CLICK, &mut after));
    assert_eq!(
        after.moves,
        [(
            NavigatorItem(1),
            Some(NavigatorItem(2)),
            DropPlacement::After
        )]
    );

    let mut before = DropHost {
        selected: Some(NavigatorItem(1)),
        target: Some(NavigatorItem(2)),
        flags: 4,
        ..DropHost::default()
    };
    assert!(drop_navigator_item(CLICK, &mut before));
    assert_eq!(
        before.moves,
        [(
            NavigatorItem(1),
            Some(NavigatorItem(2)),
            DropPlacement::Before
        )]
    );
}

#[test]
fn a_drop_without_a_dragged_item_moves_nothing() {
    let mut host = DropHost {
        target: Some(NavigatorItem(2)),
        ..DropHost::default()
    };

    assert!(!drop_navigator_item(CLICK, &mut host));

    assert!(host.moves.is_empty());
}

#[test]
fn the_create_file_command_needs_an_open_panel_and_a_name_with_content() {
    assert!(!refresh_idle_commands(false, "bar.ini", 0).create_file_enabled);
    assert!(!refresh_idle_commands(true, "   ", 0).create_file_enabled);
    assert!(refresh_idle_commands(true, " bar.ini ", 0).create_file_enabled);
}

#[test]
fn the_two_registry_file_commands_are_complementary() {
    let first = refresh_idle_commands(false, "", 0);
    assert!(first.first_file_command_enabled);
    assert!(!first.later_file_command_enabled);

    let later = refresh_idle_commands(false, "", 3);
    assert!(!later.first_file_command_enabled);
    assert!(later.later_file_command_enabled);
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum GroupCall {
    Panel(bool),
    Append,
    Rebuild(NavigatorItem),
    Modified(i32),
}

#[derive(Debug, Default)]
struct GroupHost {
    selected: Option<NavigatorItem>,
    accepts: bool,
    file: i32,
    calls: Vec<GroupCall>,
}

impl AddGroupHost for GroupHost {
    fn selected_item(&mut self) -> Option<NavigatorItem> {
        self.selected
    }

    fn accepts_selection_change(&mut self, _item: NavigatorItem) -> bool {
        self.accepts
    }

    fn set_new_file_panel_visible(&mut self, visible: bool) {
        self.calls.push(GroupCall::Panel(visible));
    }

    fn append_group_entry(&mut self) -> NavigatorItem {
        self.calls.push(GroupCall::Append);
        NavigatorItem(77)
    }

    fn rebuild_navigator_selecting(&mut self, item: NavigatorItem) {
        self.calls.push(GroupCall::Rebuild(item));
    }

    fn selected_registry_file(&mut self) -> i32 {
        self.file
    }

    fn mark_registry_file_modified(&mut self, index: i32) {
        self.calls.push(GroupCall::Modified(index));
    }
}

#[test]
fn adding_a_group_hides_the_panel_appends_and_selects_the_new_entry() {
    let mut host = GroupHost {
        selected: Some(NavigatorItem(1)),
        accepts: true,
        file: 2,
        calls: Vec::new(),
    };

    assert!(add_component_group(&mut host));

    assert_eq!(
        host.calls,
        [
            GroupCall::Panel(false),
            GroupCall::Append,
            GroupCall::Rebuild(NavigatorItem(77)),
            GroupCall::Modified(2),
        ]
    );
}

#[test]
fn a_rejected_selection_stops_the_add_before_anything_changes() {
    let mut host = GroupHost {
        selected: Some(NavigatorItem(1)),
        ..GroupHost::default()
    };

    assert!(!add_component_group(&mut host));

    assert!(host.calls.is_empty());
}

#[test]
fn adding_a_group_with_nothing_selected_skips_validation_entirely() {
    let mut host = GroupHost::default();

    assert!(add_component_group(&mut host));

    assert_eq!(
        host.calls,
        [
            GroupCall::Panel(false),
            GroupCall::Append,
            GroupCall::Rebuild(NavigatorItem(77)),
            GroupCall::Modified(0),
        ]
    );
}

#[derive(Debug, Default)]
struct BrowseHost {
    chosen: Option<PathBuf>,
    macro_name: String,
    files: Vec<PathBuf>,
    names: Vec<String>,
    applied: usize,
}

impl ComponentBarEditHost for BrowseHost {
    fn selected_item(&mut self) -> Option<NavigatorItem> {
        Some(NavigatorItem(1))
    }

    fn apply_properties(&mut self, _item: NavigatorItem, _validate: bool) {
        self.applied += 1;
    }
}

impl FileMacroBrowseHost for BrowseHost {
    fn choose_macro_file(&mut self) -> Option<PathBuf> {
        self.chosen.clone()
    }

    fn set_macro_file_text(&mut self, path: &Path) {
        self.files.push(path.to_path_buf());
    }

    fn read_macro_name(&mut self, _path: &Path) -> String {
        self.macro_name.clone()
    }

    fn set_item_name(&mut self, name: &str) {
        self.names.push(name.to_owned());
    }
}

#[test]
fn browsing_adopts_the_file_and_a_macro_name_with_content() {
    let mut host = BrowseHost {
        chosen: Some(PathBuf::from("amp.tsm")),
        macro_name: "Amplifier".to_owned(),
        ..BrowseHost::default()
    };

    assert!(browse_file_macro(&mut host));

    assert_eq!(host.files, [PathBuf::from("amp.tsm")]);
    assert_eq!(host.names, ["Amplifier".to_owned()]);
    assert_eq!(host.applied, 1);
}

#[test]
fn a_blank_macro_name_keeps_the_item_name_and_cancel_changes_nothing() {
    let mut blank = BrowseHost {
        chosen: Some(PathBuf::from("amp.tsm")),
        macro_name: "  ".to_owned(),
        ..BrowseHost::default()
    };
    assert!(browse_file_macro(&mut blank));
    assert!(blank.names.is_empty());
    assert_eq!(blank.applied, 1);

    let mut cancelled = BrowseHost::default();
    assert!(!browse_file_macro(&mut cancelled));
    assert!(cancelled.files.is_empty());
    assert_eq!(cancelled.applied, 0);
}

#[test]
fn the_new_file_panel_opens_and_closes_without_touching_its_contents() {
    let mut host = PanelHost::default();

    open_new_file_panel(&mut host);
    close_new_file_panel(&mut host);

    assert_eq!(host.visibility, [true, false]);
}

#[derive(Debug, Default)]
struct HintWindowHost {
    hides: usize,
}

impl FileNameHintHost for HintWindowHost {
    fn hide_file_name_hint(&mut self) {
        self.hides += 1;
    }
}

#[test]
fn any_key_press_hides_the_invalid_character_balloon() {
    let mut host = HintWindowHost::default();

    hide_new_file_name_hint(&mut host);
    hide_new_file_name_hint(&mut host);

    assert_eq!(host.hides, 2);
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum DeleteCall {
    Panel(bool),
    Confirm(String),
    Delete(NavigatorItem),
}

#[derive(Debug, Default)]
struct DeleteHost {
    selected: Option<NavigatorItem>,
    protected: bool,
    confirm: bool,
    calls: Vec<DeleteCall>,
}

impl DeleteItemHost for DeleteHost {
    fn selected_item(&mut self) -> Option<NavigatorItem> {
        self.selected
    }

    fn is_protected(&mut self, _item: NavigatorItem) -> bool {
        self.protected
    }

    fn set_new_file_panel_visible(&mut self, visible: bool) {
        self.calls.push(DeleteCall::Panel(visible));
    }

    fn localize(&mut self, message_id: u16) -> String {
        format!("message:{message_id:#06x}")
    }

    fn confirm(&mut self, message: &str) -> bool {
        self.calls.push(DeleteCall::Confirm(message.to_owned()));
        self.confirm
    }

    fn delete_item(&mut self, item: NavigatorItem) {
        self.calls.push(DeleteCall::Delete(item));
    }
}

#[test]
fn deleting_confirms_first_and_removes_only_on_yes() {
    let mut yes = DeleteHost {
        selected: Some(NavigatorItem(8)),
        confirm: true,
        ..DeleteHost::default()
    };
    assert!(delete_navigator_item(&mut yes));
    assert_eq!(
        yes.calls,
        [
            DeleteCall::Panel(false),
            DeleteCall::Confirm(format!("message:{DELETE_ITEM_MESSAGE_ID:#06x}")),
            DeleteCall::Delete(NavigatorItem(8)),
        ]
    );

    let mut no = DeleteHost {
        selected: Some(NavigatorItem(8)),
        ..DeleteHost::default()
    };
    assert!(!delete_navigator_item(&mut no));
    assert_eq!(no.calls.len(), 2);
}

#[test]
fn a_protected_item_is_a_silent_no_op_that_leaves_the_panel_alone() {
    let mut host = DeleteHost {
        selected: Some(NavigatorItem(8)),
        protected: true,
        confirm: true,
        calls: Vec::new(),
    };

    assert!(!delete_navigator_item(&mut host));

    assert!(host.calls.is_empty());
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum DefaultsCall {
    Restore(PathBuf),
    Reset,
}

#[derive(Debug, Default)]
struct DefaultsHost {
    selected: Option<NavigatorItem>,
    accepts: bool,
    calls: Vec<DefaultsCall>,
}

impl FactoryDefaultsHost for DefaultsHost {
    fn selected_item(&mut self) -> Option<NavigatorItem> {
        self.selected
    }

    fn accepts_selection_change(&mut self, _item: NavigatorItem) -> bool {
        self.accepts
    }

    fn restore_factory_registry(&mut self, backup: &Path) {
        self.calls.push(DefaultsCall::Restore(backup.to_path_buf()));
    }

    fn reset_without_pending_rebuild(&mut self) {
        self.calls.push(DefaultsCall::Reset);
    }
}

#[test]
fn factory_defaults_restores_the_backup_then_resets_without_the_pending_rebuild() {
    let mut host = DefaultsHost {
        selected: Some(NavigatorItem(1)),
        accepts: true,
        calls: Vec::new(),
    };

    assert!(restore_factory_defaults(
        Path::new(r"C:\ProgramData\TINA"),
        &mut host
    ));

    assert_eq!(
        host.calls,
        [
            DefaultsCall::Restore(PathBuf::from(r"C:\ProgramData\TINA\COMPREGY.bak")),
            DefaultsCall::Reset,
        ]
    );
}

#[test]
fn factory_defaults_stops_on_a_rejected_selection() {
    let mut host = DefaultsHost {
        selected: Some(NavigatorItem(1)),
        ..DefaultsHost::default()
    };

    assert!(!restore_factory_defaults(Path::new("."), &mut host));

    assert!(host.calls.is_empty());
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum FileCall {
    Confirm(String),
    Delete(i32),
    Remove(i32),
    Select(i32),
    Reset,
}

#[derive(Debug, Default)]
struct FileHost {
    selected: i32,
    names: Vec<String>,
    confirm: bool,
    calls: Vec<FileCall>,
}

impl RegistryFileHost for FileHost {
    fn selected_registry_file(&mut self) -> i32 {
        self.selected
    }

    fn registry_file_name(&mut self, index: i32) -> String {
        self.names
            .get(usize::try_from(index).unwrap_or(0))
            .cloned()
            .unwrap_or_default()
    }

    fn confirm(&mut self, message: &str) -> bool {
        self.calls.push(FileCall::Confirm(message.to_owned()));
        self.confirm
    }

    fn delete_registry_file(&mut self, index: i32) {
        self.calls.push(FileCall::Delete(index));
    }

    fn remove_registry_file_entry(&mut self, index: i32) {
        self.calls.push(FileCall::Remove(index));
    }

    fn select_registry_file(&mut self, index: i32) {
        self.calls.push(FileCall::Select(index));
    }

    fn reset(&mut self) {
        self.calls.push(FileCall::Reset);
    }
}

#[test]
fn deleting_a_registry_file_names_it_and_selects_the_previous_one() {
    let mut host = FileHost {
        selected: 2,
        names: vec!["core".to_owned(), "extra".to_owned(), "mine".to_owned()],
        confirm: true,
        calls: Vec::new(),
    };

    assert!(delete_registry_file(&mut host));

    assert_eq!(
        host.calls,
        [
            FileCall::Confirm("mine will be deleted. Continue?".to_owned()),
            FileCall::Delete(2),
            FileCall::Remove(2),
            FileCall::Select(1),
            FileCall::Reset,
        ]
    );
}

#[test]
fn the_first_registry_file_can_never_be_deleted_and_no_changes_nothing() {
    let mut first = FileHost {
        selected: 0,
        confirm: true,
        ..FileHost::default()
    };
    assert!(!delete_registry_file(&mut first));
    assert!(first.calls.is_empty());

    let mut declined = FileHost {
        selected: 1,
        names: vec!["core".to_owned(), "extra".to_owned()],
        ..FileHost::default()
    };
    assert!(!delete_registry_file(&mut declined));
    assert_eq!(declined.calls.len(), 1);
}

#[test]
fn switching_registry_files_runs_the_shared_reset_path() {
    let mut host = FileHost::default();

    change_registry_file(&mut host);

    assert_eq!(host.calls, [FileCall::Reset]);
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum TeardownCall {
    HideHint,
    ReleaseHint,
    ReleaseRegistry,
    Busy(bool),
    Rebuild,
}

#[derive(Debug, Default)]
struct TeardownHost {
    calls: Vec<TeardownCall>,
}

impl ComponentBarTeardownHost for TeardownHost {
    fn hide_file_name_hint(&mut self) {
        self.calls.push(TeardownCall::HideHint);
    }

    fn release_hint_window(&mut self) {
        self.calls.push(TeardownCall::ReleaseHint);
    }

    fn release_registry_objects(&mut self) {
        self.calls.push(TeardownCall::ReleaseRegistry);
    }

    fn set_busy_cursor(&mut self, busy: bool) {
        self.calls.push(TeardownCall::Busy(busy));
    }

    fn rebuild_component_bar(&mut self) {
        self.calls.push(TeardownCall::Rebuild);
    }
}

#[test]
fn destroy_releases_everything_then_rebuilds_the_live_bar() {
    let mut host = TeardownHost::default();

    destroy_component_bar_editor(&mut host);

    assert_eq!(
        host.calls,
        [
            TeardownCall::HideHint,
            TeardownCall::ReleaseHint,
            TeardownCall::ReleaseRegistry,
            TeardownCall::Busy(true),
            TeardownCall::Rebuild,
            TeardownCall::Busy(false),
        ]
    );
}

#[test]
fn the_duplicate_command_refuses_a_group_and_the_button_needs_shift() {
    let item = Some(NavigatorItem(5));

    assert_eq!(
        plan_component_add(AddCommandSource::DuplicateMenuItem, item, true, true, false),
        AddPlan::Blocked
    );
    assert_eq!(
        plan_component_add(
            AddCommandSource::DuplicateMenuItem,
            item,
            false,
            true,
            false
        ),
        AddPlan::BesideAsCopy(NavigatorItem(5))
    );
    assert_eq!(
        plan_component_add(AddCommandSource::ToolbarButton, item, false, true, false),
        AddPlan::BesideWithDefaults(NavigatorItem(5))
    );
    assert_eq!(
        plan_component_add(AddCommandSource::ToolbarButton, item, false, true, true),
        AddPlan::BesideAsCopy(NavigatorItem(5))
    );
    assert_eq!(
        plan_component_add(AddCommandSource::ToolbarButton, item, true, true, true),
        AddPlan::IntoGroup(NavigatorItem(5))
    );
}

#[test]
fn an_empty_or_rejected_selection_blocks_every_add_source() {
    for source in [
        AddCommandSource::ToolbarButton,
        AddCommandSource::DuplicateMenuItem,
    ] {
        assert_eq!(
            plan_component_add(source, None, false, true, true),
            AddPlan::Blocked
        );
        assert_eq!(
            plan_component_add(source, Some(NavigatorItem(1)), false, false, true),
            AddPlan::Blocked
        );
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum AddCall {
    Panel(bool),
    Insert(NavigatorItem, bool, ComponentEntry),
    Icon(NavigatorItem, String),
    Rebuild(NavigatorItem),
    Modified(i32),
}

#[derive(Debug, Default)]
struct AddHost {
    selected: Option<NavigatorItem>,
    is_group: bool,
    accepts: bool,
    shift: bool,
    file: i32,
    calls: Vec<AddCall>,
}

impl AddComponentHost for AddHost {
    fn selected_item(&mut self) -> Option<NavigatorItem> {
        self.selected
    }

    fn accepts_selection_change(&mut self, _item: NavigatorItem) -> bool {
        self.accepts
    }

    fn is_group(&mut self, _item: NavigatorItem) -> bool {
        self.is_group
    }

    fn shift_held(&mut self) -> bool {
        self.shift
    }

    fn set_new_file_panel_visible(&mut self, visible: bool) {
        self.calls.push(AddCall::Panel(visible));
    }

    fn entry_of(&mut self, _item: NavigatorItem) -> ComponentEntry {
        ComponentEntry {
            name: "Resistor".to_owned(),
            value: "R".to_owned(),
            flag: false,
        }
    }

    fn default_component_entry(&mut self) -> ComponentEntry {
        ComponentEntry {
            name: "New".to_owned(),
            value: "New".to_owned(),
            flag: true,
        }
    }

    fn insert_entry(
        &mut self,
        anchor: NavigatorItem,
        inside: bool,
        entry: ComponentEntry,
    ) -> NavigatorItem {
        self.calls.push(AddCall::Insert(anchor, inside, entry));
        NavigatorItem(99)
    }

    fn assign_icon(&mut self, item: NavigatorItem, name: &str) {
        self.calls.push(AddCall::Icon(item, name.to_owned()));
    }

    fn rebuild_navigator_selecting(&mut self, item: NavigatorItem) {
        self.calls.push(AddCall::Rebuild(item));
    }

    fn selected_registry_file(&mut self) -> i32 {
        self.file
    }

    fn mark_registry_file_modified(&mut self, index: i32) {
        self.calls.push(AddCall::Modified(index));
    }
}

#[test]
fn a_duplicate_copies_the_selected_entry_beside_it() {
    let mut host = AddHost {
        selected: Some(NavigatorItem(5)),
        accepts: true,
        shift: true,
        file: 1,
        ..AddHost::default()
    };

    assert!(add_component(AddCommandSource::ToolbarButton, &mut host));

    assert_eq!(
        host.calls,
        [
            AddCall::Panel(false),
            AddCall::Insert(
                NavigatorItem(5),
                false,
                ComponentEntry {
                    name: "Resistor".to_owned(),
                    value: "R".to_owned(),
                    flag: false,
                }
            ),
            AddCall::Icon(NavigatorItem(99), "Resistor".to_owned()),
            AddCall::Rebuild(NavigatorItem(99)),
            AddCall::Modified(1),
        ]
    );
}

#[test]
fn a_group_receives_a_fresh_default_entry_inside_it() {
    let mut host = AddHost {
        selected: Some(NavigatorItem(5)),
        is_group: true,
        accepts: true,
        ..AddHost::default()
    };

    assert!(add_component(AddCommandSource::ToolbarButton, &mut host));

    assert!(host.calls.contains(&AddCall::Insert(
        NavigatorItem(5),
        true,
        ComponentEntry {
            name: "New".to_owned(),
            value: "New".to_owned(),
            flag: true,
        }
    )));
}

#[test]
fn a_blocked_add_leaves_even_the_new_file_panel_alone() {
    let mut host = AddHost {
        selected: Some(NavigatorItem(5)),
        is_group: true,
        accepts: true,
        ..AddHost::default()
    };

    assert!(!add_component(
        AddCommandSource::DuplicateMenuItem,
        &mut host
    ));

    assert!(host.calls.is_empty());
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum CreateCall {
    Panel(bool),
    AddTab(String),
    Select(i32),
    Register(PathBuf),
    Modified(i32),
    ClearName,
    Tabs(bool),
    Reset,
}

#[derive(Debug, Default)]
struct CreateHost {
    typed: String,
    existing: Option<i32>,
    private: bool,
    calls: Vec<CreateCall>,
}

impl CreateRegistryFileHost for CreateHost {
    fn set_new_file_panel_visible(&mut self, visible: bool) {
        self.calls.push(CreateCall::Panel(visible));
    }

    fn typed_file_name(&mut self) -> String {
        self.typed.clone()
    }

    fn registry_file_index(&mut self, _name: &str) -> Option<i32> {
        self.existing
    }

    fn add_registry_file_tab(&mut self, name: &str) -> i32 {
        self.calls.push(CreateCall::AddTab(name.to_owned()));
        3
    }

    fn select_registry_file(&mut self, index: i32) {
        self.calls.push(CreateCall::Select(index));
    }

    fn private_selected(&mut self) -> bool {
        self.private
    }

    fn register_empty_registry(&mut self, path: &Path) {
        self.calls.push(CreateCall::Register(path.to_path_buf()));
    }

    fn mark_registry_file_modified(&mut self, index: i32) {
        self.calls.push(CreateCall::Modified(index));
    }

    fn clear_typed_file_name(&mut self) {
        self.calls.push(CreateCall::ClearName);
    }

    fn set_registry_tabs_visible(&mut self, visible: bool) {
        self.calls.push(CreateCall::Tabs(visible));
    }

    fn reset(&mut self) {
        self.calls.push(CreateCall::Reset);
    }
}

#[test]
fn a_new_registry_file_lands_in_the_directory_the_radio_selects() {
    let mut private_host = CreateHost {
        typed: "mine".to_owned(),
        private: true,
        ..CreateHost::default()
    };
    assert!(create_registry_file(
        Path::new(r"C:\Private"),
        Path::new(r"C:\Shared"),
        &mut private_host
    ));
    assert!(
        private_host
            .calls
            .contains(&CreateCall::Register(PathBuf::from(r"C:\Private\mine.tcr")))
    );

    let mut shared_host = CreateHost {
        typed: "ours".to_owned(),
        ..CreateHost::default()
    };
    assert!(create_registry_file(
        Path::new(r"C:\Private"),
        Path::new(r"C:\Shared"),
        &mut shared_host
    ));
    assert!(
        shared_host
            .calls
            .contains(&CreateCall::Register(PathBuf::from(r"C:\Shared\ours.tcr")))
    );
}

#[test]
fn a_duplicate_file_name_is_skipped_silently_but_still_closes_the_panel() {
    let mut host = CreateHost {
        typed: "mine".to_owned(),
        existing: Some(1),
        ..CreateHost::default()
    };

    assert!(!create_registry_file(
        Path::new(r"C:\Private"),
        Path::new(r"C:\Shared"),
        &mut host
    ));

    assert_eq!(
        host.calls,
        [
            CreateCall::Panel(false),
            CreateCall::ClearName,
            CreateCall::Tabs(true),
            CreateCall::Reset,
        ]
    );
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum DrawCall {
    Background(DrawRect),
    Icon(i32, i32, i32, bool),
}

#[derive(Debug, Default)]
struct DrawHost {
    calls: Vec<DrawCall>,
}

impl IconDrawHost for DrawHost {
    fn fill_background(&mut self, rect: DrawRect) {
        self.calls.push(DrawCall::Background(rect));
    }

    fn draw_icon(&mut self, index: i32, x: i32, y: i32, transparent: bool) {
        self.calls.push(DrawCall::Icon(index, x, y, transparent));
    }
}

#[test]
fn an_icon_row_paints_the_background_then_the_icon_inset_by_one_pixel() {
    let mut host = DrawHost::default();
    let rect = DrawRect {
        left: 4,
        top: 20,
        right: 40,
        bottom: 36,
    };

    draw_icon_combo_item(7, rect, &mut host);

    assert_eq!(
        host.calls,
        [DrawCall::Background(rect), DrawCall::Icon(7, 5, 21, true)]
    );
}

fn entry(raw: &str, value: &str, keep_raw: bool, tag: &str) -> RegistryEntry {
    RegistryEntry {
        raw: raw.to_owned(),
        value: value.to_owned(),
        keep_raw,
        tag: tag.to_owned(),
    }
}

#[test]
fn the_serializer_writes_the_header_then_one_line_per_entry() {
    let lines = serialize_registry(&[entry("; note", "ignored", false, "comment")]);

    assert_eq!(
        lines,
        [
            REGISTRY_HEADER_LINES[0].to_owned(),
            REGISTRY_HEADER_LINES[1].to_owned(),
            REGISTRY_HEADER_LINES[2].to_owned(),
            "; note".to_owned(),
        ]
    );
}

#[test]
fn a_section_header_entry_gets_a_blank_line_before_it() {
    let lines = serialize_registry(&[
        entry("id_group=A", "id_group=Edited", false, GROUP_TAG),
        entry("[Passives]", "ignored", false, "section"),
    ]);

    assert_eq!(&lines[3..], ["id_group=Edited", "", "[Passives]"]);
}

#[test]
fn only_tagged_entries_without_the_keep_raw_flag_write_their_edited_value() {
    let lines = serialize_registry(&[
        entry("id_group=A", "id_group=Edited", false, GROUP_TAG),
        entry("id_component=R", "id_component=Edited", true, COMPONENT_TAG),
        entry("other=1", "other=Edited", false, "other"),
    ]);

    assert_eq!(
        &lines[3..],
        ["id_group=Edited", "id_component=R", "other=1"]
    );
}

#[derive(Debug, Default)]
struct KeyHost {
    shown: Vec<String>,
}

impl FileNameKeyHost for KeyHost {
    fn localize(&mut self, message_id: u16) -> String {
        format!("message:{message_id:#06x}")
    }

    fn show_file_name_hint(&mut self, message: &str) {
        self.shown.push(message.to_owned());
    }
}

#[test]
fn a_rejected_character_is_swallowed_and_named_in_the_balloon() {
    let mut host = KeyHost::default();

    assert!(reject_invalid_file_name_key('?', r#"\/?"<>|"#, &mut host));

    assert_eq!(
        host.shown,
        [format!(
            "message:{INVALID_FILE_NAME_MESSAGE_ID:#06x}{INVALID_FILE_NAME_CHARACTER_LIST}"
        )]
    );
}

#[test]
fn an_accepted_character_passes_through_and_shows_nothing() {
    let mut host = KeyHost::default();

    assert!(!reject_invalid_file_name_key('a', r#"\/?"<>|"#, &mut host));

    assert!(host.shown.is_empty());
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum CreateStep {
    Blend(u8),
    Hint,
    Help(u32),
    Lists,
    Load(usize, PathBuf),
    Tab(String),
    TabsVisible(bool),
    Select(i32),
    Reset,
    Icons,
    Parts(String),
    Groups,
    Group(i32),
    NoDoubleBuffer,
}

#[derive(Debug, Default)]
struct CreateSessionHost {
    files: Vec<PathBuf>,
    steps: Vec<CreateStep>,
}

impl ComponentBarCreateHost for CreateSessionHost {
    fn localize(&mut self, message_id: u16) -> String {
        format!("m{message_id:#06x}")
    }

    fn blend_form_colors(&mut self, weight: u8) {
        self.steps.push(CreateStep::Blend(weight));
    }

    fn create_hint_window(&mut self) {
        self.steps.push(CreateStep::Hint);
    }

    fn set_help_context(&mut self, context: u32) {
        self.steps.push(CreateStep::Help(context));
    }

    fn create_private_lists(&mut self) {
        self.steps.push(CreateStep::Lists);
    }

    fn registry_files(&mut self) -> Vec<PathBuf> {
        self.files.clone()
    }

    fn load_registry_file(&mut self, index: usize, path: &Path) {
        self.steps.push(CreateStep::Load(index, path.to_path_buf()));
    }

    fn add_registry_file_tab(&mut self, name: &str) {
        self.steps.push(CreateStep::Tab(name.to_owned()));
    }

    fn set_registry_tabs_visible(&mut self, visible: bool) {
        self.steps.push(CreateStep::TabsVisible(visible));
    }

    fn select_registry_file(&mut self, index: i32) {
        self.steps.push(CreateStep::Select(index));
    }

    fn reset(&mut self) {
        self.steps.push(CreateStep::Reset);
    }

    fn apply_navigator_icon_setting(&mut self) {
        self.steps.push(CreateStep::Icons);
    }

    fn fill_library_part_choices(&mut self, all_entry: &str) {
        self.steps.push(CreateStep::Parts(all_entry.to_owned()));
    }

    fn fill_library_group_choices(&mut self) {
        self.steps.push(CreateStep::Groups);
    }

    fn select_library_group(&mut self, index: i32) {
        self.steps.push(CreateStep::Group(index));
    }

    fn disable_double_buffering(&mut self) {
        self.steps.push(CreateStep::NoDoubleBuffer);
    }
}

#[test]
fn create_builds_the_three_templates_with_their_recovered_tails() {
    let mut host = CreateSessionHost::default();

    let templates = create_component_bar_editor(&mut host);

    assert_eq!(
        templates,
        ComponentBarTemplates {
            new_component: format!("m{NEW_COMPONENT_MESSAGE_ID:#06x}{NEW_COMPONENT_SUFFIX}"),
            new_group: format!("m{NEW_GROUP_MESSAGE_ID:#06x}{NEW_GROUP_SUFFIX}"),
            shared_caption: format!("m{SHARED_CAPTION_MESSAGE_ID:#06x}"),
        }
    );
}

#[test]
fn create_loads_every_registry_file_and_names_its_tab_after_the_stem() {
    let mut host = CreateSessionHost {
        files: vec![
            PathBuf::from(r"C:\Shared\COMPREGY.tcr"),
            PathBuf::from(r"C:\Private\mine.tcr"),
        ],
        steps: Vec::new(),
    };

    drop(create_component_bar_editor(&mut host));

    assert_eq!(
        host.steps,
        [
            CreateStep::Blend(FORM_COLOR_BLEND_WEIGHT),
            CreateStep::Hint,
            CreateStep::Help(HELP_CONTEXT),
            CreateStep::Lists,
            CreateStep::Load(0, PathBuf::from(r"C:\Shared\COMPREGY.tcr")),
            CreateStep::Tab("COMPREGY".to_owned()),
            CreateStep::Load(1, PathBuf::from(r"C:\Private\mine.tcr")),
            CreateStep::Tab("mine".to_owned()),
            CreateStep::TabsVisible(true),
            CreateStep::Select(0),
            CreateStep::Reset,
            CreateStep::Icons,
            CreateStep::Parts(ALL_PARTS_ENTRY.to_owned()),
            CreateStep::Groups,
            CreateStep::Group(0),
            CreateStep::NoDoubleBuffer,
        ]
    );
}

#[test]
fn a_single_registry_file_never_shows_the_tab_strip() {
    let mut host = CreateSessionHost {
        files: vec![PathBuf::from(r"C:\Shared\COMPREGY.tcr")],
        steps: Vec::new(),
    };

    drop(create_component_bar_editor(&mut host));

    assert!(
        !host
            .steps
            .iter()
            .any(|step| matches!(step, CreateStep::TabsVisible(_)))
    );
    assert!(host.steps.contains(&CreateStep::Select(0)));
}

#[derive(Debug, Default)]
struct PopupHost {
    selected: Option<NavigatorItem>,
    is_group: bool,
    names: Vec<(NavigatorItem, String)>,
    parent: Option<NavigatorItem>,
    groups: Vec<RegistryGroup>,
    files: Vec<String>,
    current_file: usize,
    texts: Vec<String>,
}

impl NavigatorPopupHost for PopupHost {
    fn selected_item(&mut self) -> Option<NavigatorItem> {
        self.selected
    }

    fn is_group(&mut self, _item: NavigatorItem) -> bool {
        self.is_group
    }

    fn item_name(&mut self, item: NavigatorItem) -> String {
        self.names
            .iter()
            .find(|(candidate, _)| *candidate == item)
            .map(|(_, name)| name.clone())
            .unwrap_or_default()
    }

    fn parent_of(&mut self, _item: NavigatorItem) -> Option<NavigatorItem> {
        self.parent
    }

    fn current_file_groups(&mut self) -> Vec<RegistryGroup> {
        self.groups.clone()
    }

    fn registry_file_names(&mut self) -> Vec<String> {
        self.files.clone()
    }

    fn selected_registry_file(&mut self) -> usize {
        self.current_file
    }

    fn registry_file_text(&mut self, index: usize) -> String {
        self.texts.get(index).cloned().unwrap_or_default()
    }

    fn translate_group_id(&mut self, id: &str) -> String {
        format!("translated:{id}")
    }
}

fn group(name: &str, entry_index: usize) -> RegistryGroup {
    RegistryGroup {
        name: name.to_owned(),
        entry_index,
    }
}

#[test]
fn the_popup_offers_every_group_but_disables_the_one_the_item_is_in() {
    let mut host = PopupHost {
        selected: Some(NavigatorItem(5)),
        parent: Some(NavigatorItem(9)),
        names: vec![(NavigatorItem(9), "Passives".to_owned())],
        groups: vec![group("Passives", 0), group("Sources", 4)],
        files: vec!["core".to_owned()],
        texts: vec![String::new()],
        ..PopupHost::default()
    };

    let model = build_navigator_menu(&mut host).expect("a selection exists");

    assert_eq!(
        model.groups,
        [
            MenuGroupCommand {
                caption: "Passives".to_owned(),
                enabled: false,
                entry_index: 0,
            },
            MenuGroupCommand {
                caption: "Sources".to_owned(),
                enabled: true,
                entry_index: 4,
            },
        ]
    );
    assert!(model.duplicate_enabled);
    assert!(model.separator_visible);
}

#[test]
fn a_selected_group_measures_against_itself_and_gets_no_file_submenus() {
    let mut host = PopupHost {
        selected: Some(NavigatorItem(9)),
        is_group: true,
        names: vec![(NavigatorItem(9), "Passives".to_owned())],
        groups: vec![group("Passives", 0), group("Sources", 4)],
        files: vec!["core".to_owned(), "extra".to_owned()],
        texts: vec![String::new(), "[!Other]".to_owned()],
        ..PopupHost::default()
    };

    let model = build_navigator_menu(&mut host).expect("a selection exists");

    assert!(!model.groups[0].enabled);
    assert!(model.groups[1].enabled);
    assert!(model.files.is_empty());
    assert!(!model.duplicate_enabled);
}

#[test]
fn other_files_contribute_their_cross_file_group_headers() {
    let mut host = PopupHost {
        selected: Some(NavigatorItem(5)),
        parent: Some(NavigatorItem(9)),
        names: vec![(NavigatorItem(9), "Passives".to_owned())],
        files: vec!["core".to_owned(), "extra".to_owned()],
        current_file: 0,
        texts: vec![
            "[!Skipped]".to_owned(),
            "; comment\r\n[!Other]\r\n[!id_group_5]\r\n[Plain]\r\n[!]\r\n".to_owned(),
        ],
        ..PopupHost::default()
    };

    let model = build_navigator_menu(&mut host).expect("a selection exists");

    assert_eq!(
        model.files,
        [MenuFileSubmenu {
            caption: "extra".to_owned(),
            groups: vec!["Other".to_owned(), "translated:id_group_5".to_owned()],
        }]
    );
}

#[test]
fn a_popup_without_a_selection_builds_nothing() {
    let mut host = PopupHost::default();

    assert!(build_navigator_menu(&mut host).is_none());
}

#[test]
fn the_separator_stays_hidden_when_nothing_was_added() {
    let mut host = PopupHost {
        selected: Some(NavigatorItem(5)),
        parent: Some(NavigatorItem(9)),
        files: vec!["core".to_owned()],
        texts: vec![String::new()],
        ..PopupHost::default()
    };

    let model = build_navigator_menu(&mut host).expect("a selection exists");

    assert!(model.groups.is_empty());
    assert!(model.files.is_empty());
    assert!(!model.separator_visible);
}

#[test]
fn reset_survives_a_missing_image_list_and_an_empty_file_list() {
    let mut host = ResetHost::default();

    reset_component_bar(false, &mut host);

    assert_eq!(
        host.calls,
        [
            ResetCall::Panel(false),
            ResetCall::Busy(true),
            ResetCall::ReloadIcons,
            ResetCall::Choices(Vec::new()),
            ResetCall::Navigator,
            ResetCall::Busy(false),
        ]
    );
}

/// A window holding one group and one component in it.
fn a_rack() -> Window {
    Window::holding(vec![
        RackItem::group(NavigatorItem(1), "Basic"),
        RackItem::component(
            NavigatorItem(2),
            Some(NavigatorItem(1)),
            ComponentEntry {
                name: "Resistor".to_owned(),
                value: "R".to_owned(),
                flag: false,
            },
        ),
    ])
}

#[test]
fn the_window_opens_on_nothing_chosen_and_nothing_changed() {
    let window = Window::default();
    assert_eq!(window.selected(), None);
    assert!(!window.is_modified());
    assert_eq!(window.modal_result(), None);
    assert!(window.items().is_empty());
}

#[test]
fn adding_without_a_selection_does_nothing_at_all() {
    let mut window = a_rack();
    let plan = window.add(AddCommandSource::ToolbarButton, false);

    assert_eq!(plan, AddPlan::Blocked);
    assert_eq!(window.items().len(), 2);
    assert!(!window.is_modified());
}

#[test]
fn adding_on_a_group_puts_the_new_line_inside_it() {
    let mut window = a_rack();
    window.update(Message::ItemChosen(NavigatorItem(1)));

    let plan = window.add(AddCommandSource::ToolbarButton, false);
    assert_eq!(plan, AddPlan::IntoGroup(NavigatorItem(1)));

    let made = window.selected().unwrap();
    let line = window.items().iter().find(|i| i.id == made).unwrap();
    assert_eq!(line.parent, Some(NavigatorItem(1)));
    assert!(!line.is_group);
    assert!(window.is_modified());
}

#[test]
fn adding_on_a_component_puts_the_new_line_beside_it() {
    let mut window = a_rack();
    window.update(Message::ItemChosen(NavigatorItem(2)));

    let plan = window.add(AddCommandSource::ToolbarButton, false);
    assert_eq!(plan, AddPlan::BesideWithDefaults(NavigatorItem(2)));

    let made = window.selected().unwrap();
    let line = window.items().iter().find(|i| i.id == made).unwrap();
    // Beside means in the same group, and nameless until it is named.
    assert_eq!(line.parent, Some(NavigatorItem(1)));
    assert!(line.entry.name.is_empty());
}

#[test]
fn holding_shift_copies_the_line_instead_of_making_a_blank_one() {
    let mut window = a_rack();
    window.update(Message::ItemChosen(NavigatorItem(2)));

    let plan = window.add(AddCommandSource::ToolbarButton, true);
    assert_eq!(plan, AddPlan::BesideAsCopy(NavigatorItem(2)));

    let made = window.selected().unwrap();
    let line = window.items().iter().find(|i| i.id == made).unwrap();
    assert_eq!(line.entry.name, "Resistor");
    assert_eq!(line.entry.value, "R");
}

#[test]
fn duplicating_a_group_is_refused_because_there_is_nothing_to_duplicate() {
    let mut window = a_rack();
    window.update(Message::ItemChosen(NavigatorItem(1)));

    let plan = window.add(AddCommandSource::DuplicateMenuItem, false);
    assert_eq!(plan, AddPlan::Blocked);
    assert_eq!(window.items().len(), 2);
}

#[test]
fn deleting_a_group_takes_what_is_inside_it_as_well() {
    let mut window = a_rack();
    window.update(Message::ItemChosen(NavigatorItem(1)));
    window.update(Message::Delete);

    assert!(window.items().is_empty());
    assert_eq!(window.selected(), None);
}

#[test]
fn typing_a_name_names_the_line_that_is_chosen() {
    let mut window = a_rack();
    window.update(Message::ItemChosen(NavigatorItem(2)));
    window.update(Message::NameChanged("Capacitor".to_owned()));

    let line = window
        .items()
        .iter()
        .find(|i| i.id == NavigatorItem(2))
        .unwrap();
    assert_eq!(line.entry.name, "Capacitor");
}

#[test]
fn the_new_file_command_waits_for_a_name_with_something_in_it() {
    let mut window = Window::default();
    // Closed, so nothing can be created.
    assert!(!window.idle_commands().create_file_enabled);

    window.update(Message::NewFilePressed);
    assert!(!window.idle_commands().create_file_enabled);

    // A name of spaces is no name.
    window.update(Message::NewFileNameChanged("   ".to_owned()));
    assert!(!window.idle_commands().create_file_enabled);

    window.update(Message::NewFileNameChanged("  mine  ".to_owned()));
    assert!(window.idle_commands().create_file_enabled);

    window.update(Message::CreateFile);
    assert_eq!(window.files.len(), 2);
    assert_eq!(window.files[1], "mine");
    assert_eq!(window.selected_file, 1);
    // And the panel closes behind it.
    assert!(!window.new_file_panel_visible);
}

#[test]
fn the_two_file_commands_follow_which_file_is_showing() {
    let mut window = Window::default();
    let first = window.idle_commands();
    assert!(first.first_file_command_enabled);
    assert!(!first.later_file_command_enabled);

    window.update(Message::NewFilePressed);
    window.update(Message::NewFileNameChanged("mine".to_owned()));
    window.update(Message::CreateFile);

    let later = window.idle_commands();
    assert!(!later.first_file_command_enabled);
    assert!(later.later_file_command_enabled);
}

#[test]
fn the_three_property_pages_are_the_ones_the_form_names() {
    let mut window = a_rack();
    assert_eq!(PROPERTY_PAGES.len(), 3);

    window.update(Message::PageChosen(2));
    assert_eq!(window.page, 2);
    // A page that is not there is ignored.
    window.update(Message::PageChosen(7));
    assert_eq!(window.page, 2);
}

#[test]
fn the_buttons_at_the_foot_answer_the_window() {
    let mut window = a_rack();
    window.update(Message::Ok);
    assert_eq!(window.modal_result(), Some(ACCEPTED_MODAL_RESULT));

    let mut cancelled = a_rack();
    cancelled.update(Message::Cancel);
    assert_eq!(cancelled.modal_result(), Some(0));
}

#[test]
fn update_routes_every_component_bar_message_group() {
    let mut properties = a_rack();
    properties.update(Message::ItemChosen(NavigatorItem(2)));
    properties.update(Message::NameChanged("Capacitor".to_owned()));
    properties.update(Message::HelpChanged("42".to_owned()));
    properties.update(Message::HotkeyChanged("Ctrl+C".to_owned()));
    properties.update(Message::IconChanged("capacitor".to_owned()));
    properties.update(Message::FileMacroNameChanged("C".to_owned()));
    properties.update(Message::LibraryPartChanged("CAP".to_owned()));
    properties.update(Message::LibraryGroupChanged("Basic".to_owned()));

    assert_eq!(properties.name, "Capacitor");
    assert_eq!(properties.help_id, "42");
    assert_eq!(properties.hotkey, "Ctrl+C");
    assert_eq!(properties.icon, "capacitor");
    assert_eq!(properties.file_macro_name, "C");
    assert_eq!(properties.library_part, "CAP");
    assert_eq!(properties.library_group, "Basic");

    properties.update(Message::PageChosen(1));
    properties.update(Message::FileChosen(0));
    properties.update(Message::FileChosen(usize::MAX));
    properties.update(Message::ShowIconsToggled(false));
    assert_eq!(properties.page, 1);
    assert_eq!(properties.selected_file, 0);
    assert!(!properties.show_icons);

    let mut items = a_rack();
    items.update(Message::ItemChosen(NavigatorItem(1)));
    items.update(Message::AddComponent);
    items.update(Message::AddGroup);
    assert!(items.items.len() >= 3);
    items.update(Message::Delete);
    items.update(Message::Reset);
    assert!(items.items.is_empty());

    let mut defaults = a_rack();
    defaults.update(Message::Default);
    assert!(defaults.items.is_empty());

    let mut files = Window::default();
    files.update(Message::NewFilePressed);
    files.update(Message::NewFileNameChanged("shared".to_owned()));
    files.update(Message::ScopeChosen(FileScope::Shared));
    files.update(Message::CreateFile);
    assert_eq!(files.files.last().map(String::as_str), Some("shared"));
    assert_eq!(files.scope, FileScope::Shared);

    files.update(Message::NewFilePressed);
    files.update(Message::NewFileNameChanged("discarded".to_owned()));
    files.update(Message::ClosePanel);
    assert!(!files.new_file_panel_visible);
    assert!(files.new_file_name.is_empty());

    files.update(Message::Help);
    assert_eq!(files.modal_result(), None);
}

#[test]
fn navigator_builds_selected_nested_and_new_file_states() {
    let mut window = a_rack();
    window.files.push("mine".to_owned());
    window.selected_file = 1;
    window.selected = Some(NavigatorItem(2));
    window.show_icons = true;
    window.new_file_panel_visible = true;
    window.new_file_name = "next".to_owned();

    let navigator = window.navigator();
    drop(navigator);

    window.items[1].entry.name.clear();
    window.show_icons = false;
    window.new_file_panel_visible = false;
    let navigator_without_icons = window.navigator();
    drop(navigator_without_icons);

    assert_eq!(window.items[1].parent, Some(NavigatorItem(1)));
    assert!(window.items[1].entry.name.is_empty());
}
