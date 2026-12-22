use super::*;

#[derive(Debug, Default)]
struct GridHost {
    visible: bool,
    writes: Vec<bool>,
}

impl GridVisibilityHost for GridHost {
    fn grid_visible(&mut self) -> bool {
        self.visible
    }

    fn set_grid_visible(&mut self, visible: bool) {
        self.visible = visible;
        self.writes.push(visible);
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum CloseStep {
    TearDown,
    Deferred(usize),
}

#[derive(Debug, Default)]
struct CloseHost {
    steps: Vec<CloseStep>,
}

impl EditorCloseHost for CloseHost {
    fn tear_down(&mut self) {
        self.steps.push(CloseStep::TearDown);
    }

    fn queue_deferred(&mut self, index: usize) {
        self.steps.push(CloseStep::Deferred(index));
    }
}

#[test]
fn close_tears_down_first_then_queues_both_deferred_callbacks() {
    let mut host = CloseHost::default();

    assert_eq!(close_schematic_editor(&mut host), CloseAction::Free);

    assert_eq!(
        host.steps,
        [
            CloseStep::TearDown,
            CloseStep::Deferred(0),
            CloseStep::Deferred(1)
        ]
    );
}

#[derive(Debug, Default)]
struct LayoutHost {
    steps: Vec<&'static str>,
}

impl EditorLayoutHost for LayoutHost {
    fn layout_component_panel(&mut self) {
        self.steps.push("component");
    }

    fn layout_editor_panel(&mut self) {
        self.steps.push("editor");
    }
}

#[test]
fn resize_lays_out_the_component_panel_before_the_editor_panel() {
    let mut host = LayoutHost::default();

    resize_schematic_editor(&mut host);

    assert_eq!(host.steps, ["component", "editor"]);
}

#[test]
fn the_wide_toolbar_section_needs_the_recovered_form_width() {
    assert!(!toolbar_layout(WIDE_TOOLBAR_THRESHOLD, 0, &[]).wide_section_visible);
    assert!(toolbar_layout(WIDE_TOOLBAR_THRESHOLD + 1, 0, &[]).wide_section_visible);
}

#[test]
fn a_child_stays_visible_only_while_it_fits_left_of_the_anchor() {
    let children = [
        ToolbarChild {
            left: 0,
            width: 40,
            exempt: false,
        },
        ToolbarChild {
            left: 40,
            width: 40,
            exempt: false,
        },
        ToolbarChild {
            left: 200,
            width: 40,
            exempt: true,
        },
    ];

    let layout = toolbar_layout(400, 70, &children);

    assert_eq!(layout.child_visibility, [Some(true), Some(false), None]);
}

#[derive(Debug, Default)]
struct SetHost {
    selected: usize,
    applied: Vec<usize>,
}

impl ComponentSetHost for SetHost {
    fn selected_component_set(&mut self) -> usize {
        self.selected
    }

    fn apply_component_set(&mut self, index: usize) {
        self.applied.push(index);
    }
}

#[test]
fn the_component_set_tab_is_forwarded_without_a_range_check() {
    let mut host = SetHost {
        selected: 99,
        applied: Vec::new(),
    };

    assert_eq!(component_set_changed(&mut host), 99);

    assert_eq!(host.applied, [99]);
}

#[test]
fn the_part_grid_select_cell_is_a_proven_no_op() {
    part_grid_cell_selected();
}

#[derive(Debug, Default)]
struct ZoomTimerHost {
    steps: Vec<&'static str>,
}

impl PendingZoomHost for ZoomTimerHost {
    fn apply_pending_zoom(&mut self) {
        self.steps.push("apply");
    }

    fn stop_zoom_timer(&mut self) {
        self.steps.push("stop");
    }
}

#[test]
fn the_zoom_timer_applies_before_it_stops() {
    let mut host = ZoomTimerHost::default();

    apply_pending_zoom(&mut host);

    assert_eq!(host.steps, ["apply", "stop"]);
}

#[derive(Debug, Default)]
struct SchemeHost {
    steps: Vec<&'static str>,
}

impl ColorSchemeTimerHost for SchemeHost {
    fn stop_scheme_timer(&mut self) {
        self.steps.push("stop");
    }

    fn clear_pending_scheme(&mut self) {
        self.steps.push("clear");
    }

    fn apply_document_scheme(&mut self) {
        self.steps.push("scheme");
    }

    fn apply_background_color(&mut self) {
        self.steps.push("background");
    }

    fn repaint_editor(&mut self) {
        self.steps.push("repaint");
    }
}

#[test]
fn the_scheme_timer_clears_its_pending_state_before_it_applies_anything() {
    let mut host = SchemeHost::default();

    apply_pending_color_scheme(&mut host);

    assert_eq!(
        host.steps,
        ["stop", "clear", "scheme", "background", "repaint"]
    );
}

#[test]
fn the_last_three_combo_entries_are_commands_and_the_rest_are_percentages() {
    assert_eq!(
        zoom_combo_choice(0, 6, "150 %", '%'),
        Some(ZoomChoice::Percentage(150.0))
    );
    assert_eq!(
        zoom_combo_choice(3, 6, "ignored", '%'),
        Some(ZoomChoice::Command(ZoomCommand::ZoomAll))
    );
    assert_eq!(
        zoom_combo_choice(4, 6, "ignored", '%'),
        Some(ZoomChoice::Command(ZoomCommand::Second))
    );
    assert_eq!(
        zoom_combo_choice(5, 6, "ignored", '%'),
        Some(ZoomChoice::Command(ZoomCommand::Last))
    );
}

#[test]
fn a_typed_percentage_is_clamped_and_unreadable_text_is_no_choice_at_all() {
    assert_eq!(
        zoom_combo_choice(0, 6, "5 %", '%'),
        Some(ZoomChoice::Percentage(MINIMUM_ZOOM_PERCENT))
    );
    assert_eq!(
        zoom_combo_choice(0, 6, "9000 %", '%'),
        Some(ZoomChoice::Percentage(MAXIMUM_ZOOM_PERCENT))
    );
    assert_eq!(zoom_combo_choice(0, 6, "abc", '%'), None);
}

#[derive(Debug, Clone, PartialEq)]
enum ZoomComboStep {
    Text(f64),
    Apply(f64),
    Command(ZoomCommand),
    Focus,
}

#[derive(Debug, Default)]
struct ZoomComboRecorder {
    current: f64,
    steps: Vec<ZoomComboStep>,
}

impl ZoomComboHost for ZoomComboRecorder {
    fn set_zoom_text(&mut self, percent: f64) {
        self.steps.push(ZoomComboStep::Text(percent));
    }

    fn apply_zoom_percentage(&mut self, percent: f64) {
        self.current = percent;
        self.steps.push(ZoomComboStep::Apply(percent));
    }

    fn run_zoom_command(&mut self, command: ZoomCommand) {
        self.steps.push(ZoomComboStep::Command(command));
    }

    fn current_zoom_percentage(&mut self) -> f64 {
        self.current
    }

    fn focus_editor(&mut self) {
        self.steps.push(ZoomComboStep::Focus);
    }
}

#[test]
fn a_percentage_entry_is_written_back_before_it_is_applied() {
    let mut host = ZoomComboRecorder::default();

    assert_eq!(
        zoom_combo_activated(0, 6, "200 %", '%', &mut host),
        Some(ZoomChoice::Percentage(200.0))
    );

    assert_eq!(
        host.steps,
        [
            ZoomComboStep::Text(200.0),
            ZoomComboStep::Apply(200.0),
            ZoomComboStep::Focus,
        ]
    );
}

#[test]
fn a_command_entry_writes_back_the_zoom_the_command_produced() {
    let mut host = ZoomComboRecorder {
        current: 63.0,
        steps: Vec::new(),
    };

    assert_eq!(
        zoom_combo_activated(3, 6, "ignored", '%', &mut host),
        Some(ZoomChoice::Command(ZoomCommand::ZoomAll))
    );

    assert_eq!(
        host.steps,
        [
            ZoomComboStep::Command(ZoomCommand::ZoomAll),
            ZoomComboStep::Text(63.0),
            ZoomComboStep::Focus,
        ]
    );
}

#[test]
fn unreadable_text_still_returns_the_focus_to_the_editor() {
    let mut host = ZoomComboRecorder::default();

    assert_eq!(zoom_combo_activated(0, 6, "abc", '%', &mut host), None);

    assert_eq!(host.steps, [ZoomComboStep::Focus]);
}

#[derive(Debug, Default)]
struct WheelHost {
    starts: usize,
}

impl WheelZoomHost for WheelHost {
    fn start_zoom_timer(&mut self) {
        self.starts += 1;
    }
}

#[test]
fn each_wheel_turn_overwrites_the_pending_zoom_and_restarts_the_timer() {
    let mut host = WheelHost::default();

    let first = wheel_zoom_requested(WheelPoint { x: 10, y: 20 }, 120, &mut host);
    let second = wheel_zoom_requested(WheelPoint { x: 11, y: 21 }, -120, &mut host);

    assert_eq!(first.delta, 120);
    assert_eq!(second.point, WheelPoint { x: 11, y: 21 });
    assert_eq!(second.delta, -120);
    assert_eq!(host.starts, 2);
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ScrollStep {
    Repaint,
    Position(ScrollBar, i32),
    View(i32, i32),
}

#[derive(Debug, Default)]
struct ScrollViewHost {
    positions: (i32, i32),
    steps: Vec<ScrollStep>,
}

impl EditorScrollHost for ScrollViewHost {
    fn start_repaint_timer(&mut self) {
        self.steps.push(ScrollStep::Repaint);
    }

    fn set_scroll_position(&mut self, bar: ScrollBar, position: i32) {
        match bar {
            ScrollBar::Horizontal => self.positions.0 = position,
            ScrollBar::Vertical => self.positions.1 = position,
        }
        self.steps.push(ScrollStep::Position(bar, position));
    }

    fn scroll_view_to(&mut self, horizontal: i32, vertical: i32) {
        self.steps.push(ScrollStep::View(horizontal, vertical));
    }

    fn scroll_positions(&mut self) -> (i32, i32) {
        self.positions
    }
}

#[test]
fn a_thumb_track_moves_the_bar_the_message_identifies() {
    let mut horizontal = ScrollViewHost::default();
    assert_eq!(
        editor_scrolled(
            HORIZONTAL_SCROLL_MESSAGE,
            THUMB_TRACK_CODE,
            42,
            &mut horizontal
        ),
        (42, 0)
    );
    assert_eq!(
        horizontal.steps,
        [
            ScrollStep::Repaint,
            ScrollStep::Position(ScrollBar::Horizontal, 42),
            ScrollStep::View(42, 0),
        ]
    );

    let mut vertical = ScrollViewHost::default();
    assert_eq!(
        editor_scrolled(0x115, THUMB_TRACK_CODE, 7, &mut vertical),
        (0, 7)
    );
    assert!(
        vertical
            .steps
            .contains(&ScrollStep::Position(ScrollBar::Vertical, 7))
    );
}

#[test]
fn any_other_scroll_code_leaves_both_bars_where_the_control_put_them() {
    let mut host = ScrollViewHost {
        positions: (5, 9),
        steps: Vec::new(),
    };

    assert_eq!(
        editor_scrolled(HORIZONTAL_SCROLL_MESSAGE, 1, 42, &mut host),
        (5, 9)
    );

    assert_eq!(host.steps, [ScrollStep::Repaint, ScrollStep::View(5, 9)]);
}

#[derive(Debug, Default)]
struct PartGridHost {
    refreshes: usize,
}

impl PartGridRefreshHost for PartGridHost {
    fn refresh_part_grid(&mut self) {
        self.refreshes += 1;
    }
}

#[derive(Debug, Default)]
struct SharedButtonHost {
    runs: usize,
}

impl SharedSpeedButtonHost for SharedButtonHost {
    fn run_shared_speed_button_command(&mut self) {
        self.runs += 1;
    }
}

#[test]
fn the_part_grid_scroll_and_shared_speed_buttons_forward_to_one_command_each() {
    let mut grid = PartGridHost::default();
    part_grid_scrolled(&mut grid);
    assert_eq!(grid.refreshes, 1);

    let mut buttons = SharedButtonHost::default();
    shared_speed_button_command(&mut buttons);
    shared_speed_button_command(&mut buttons);
    assert_eq!(buttons.runs, 2);
}

#[test]
fn only_enter_applies_the_typed_zoom_and_swallows_the_key() {
    let mut typing = ZoomComboRecorder::default();
    assert!(!zoom_combo_key_pressed(
        '1',
        0,
        6,
        "150 %",
        '%',
        &mut typing
    ));
    assert!(typing.steps.is_empty());

    let mut entered = ZoomComboRecorder::default();
    assert!(zoom_combo_key_pressed(
        '\r',
        0,
        6,
        "150 %",
        '%',
        &mut entered
    ));
    assert!(entered.steps.contains(&ZoomComboStep::Apply(150.0)));
}

const VIEW: SchematicRect = SchematicRect {
    left: 100,
    top: 100,
    right: 500,
    bottom: 400,
};

#[test]
fn an_object_past_an_edge_is_revealed_with_the_recovered_margin() {
    assert_eq!(
        reveal_offset(
            VIEW,
            SchematicRect {
                left: 520,
                top: 150,
                right: 560,
                bottom: 200,
            }
        ),
        Some((60 + REVEAL_MARGIN, 0))
    );

    assert_eq!(
        reveal_offset(
            VIEW,
            SchematicRect {
                left: 150,
                top: 40,
                right: 200,
                bottom: 80,
            }
        ),
        Some((0, -60 - REVEAL_MARGIN))
    );
}

#[test]
fn an_object_overflowing_both_ways_ends_up_showing_its_left_and_top_edges() {
    let offset = reveal_offset(
        VIEW,
        SchematicRect {
            left: 50,
            top: 50,
            right: 900,
            bottom: 900,
        },
    );

    assert_eq!(offset, Some((-50 - REVEAL_MARGIN, -50 - REVEAL_MARGIN)));
}

#[test]
fn an_object_already_inside_the_view_needs_no_offset() {
    assert_eq!(
        reveal_offset(
            VIEW,
            SchematicRect {
                left: 150,
                top: 150,
                right: 200,
                bottom: 200,
            }
        ),
        None
    );
}

#[derive(Debug, Default)]
struct RevealHost {
    already_visible: bool,
    object: Option<SchematicRect>,
    scrolled: Vec<SchematicRect>,
}

impl RevealObjectHost for RevealHost {
    fn visible_rect(&mut self) -> SchematicRect {
        VIEW
    }

    fn object_is_visible(&mut self, _visible: SchematicRect) -> bool {
        self.already_visible
    }

    fn object_bounds(&mut self) -> SchematicRect {
        self.object.unwrap_or(VIEW)
    }

    fn scroll_view_to_rect(&mut self, rect: SchematicRect) {
        self.scrolled.push(rect);
    }
}

#[test]
fn a_visible_object_is_never_scrolled_to() {
    let mut host = RevealHost {
        already_visible: true,
        ..RevealHost::default()
    };

    assert_eq!(reveal_object(&mut host), None);

    assert!(host.scrolled.is_empty());
}

#[test]
fn revealing_an_object_offsets_the_whole_visible_rectangle() {
    let mut host = RevealHost {
        object: Some(SchematicRect {
            left: 520,
            top: 150,
            right: 560,
            bottom: 200,
        }),
        ..RevealHost::default()
    };

    assert_eq!(reveal_object(&mut host), Some((110, 0)));

    assert_eq!(
        host.scrolled,
        [SchematicRect {
            left: 210,
            top: 100,
            right: 610,
            bottom: 400,
        }]
    );
}

#[test]
fn the_grid_button_writes_the_inverse_of_what_it_read() {
    let mut host = GridHost::default();

    assert!(toggle_grid(&mut host));
    assert!(!toggle_grid(&mut host));

    assert_eq!(host.writes, [true, false]);
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ToolStep {
    Install(EditorTool),
    Check(EditorTool),
}

#[derive(Debug, Default)]
struct ToolHost {
    steps: Vec<ToolStep>,
}

impl EditorToolHost for ToolHost {
    fn install_tool(&mut self, tool: EditorTool) {
        self.steps.push(ToolStep::Install(tool));
    }

    fn check_tool_button(&mut self, tool: EditorTool) {
        self.steps.push(ToolStep::Check(tool));
    }
}

#[test]
fn every_tool_button_installs_then_checks_its_own_tool() {
    let mut host = ToolHost::default();

    activate_zoom_window(&mut host);
    activate_optimization_target(&mut host);
    activate_select_object(&mut host);

    assert_eq!(
        host.steps,
        [
            ToolStep::Install(EditorTool::ZoomWindow),
            ToolStep::Check(EditorTool::ZoomWindow),
            ToolStep::Install(EditorTool::OptimizationTarget),
            ToolStep::Check(EditorTool::OptimizationTarget),
            ToolStep::Install(EditorTool::SelectObject),
            ToolStep::Check(EditorTool::SelectObject),
        ]
    );
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum ZoomStep {
    In(i32, i32),
    Out(i32, i32),
}

#[derive(Debug, Default)]
struct ZoomHost {
    size: (i32, i32),
    steps: Vec<ZoomStep>,
}

impl EditorZoomHost for ZoomHost {
    fn screen_size(&mut self) -> (i32, i32) {
        self.size
    }

    fn zoom_in_at(&mut self, x: i32, y: i32) {
        self.steps.push(ZoomStep::In(x, y));
    }

    fn zoom_out_at(&mut self, x: i32, y: i32) {
        self.steps.push(ZoomStep::Out(x, y));
    }
}

#[test]
fn both_zoom_commands_use_the_same_screen_centre() {
    let mut host = ZoomHost {
        size: (1920, 1080),
        steps: Vec::new(),
    };

    assert_eq!(zoom_in(&mut host), (960, 540));
    assert_eq!(zoom_out(&mut host), (960, 540));

    assert_eq!(
        host.steps,
        [ZoomStep::In(960, 540), ZoomStep::Out(960, 540)]
    );
}

#[derive(Debug, Default)]
struct ScrollHost {
    left: i32,
    visible: i32,
    total: i32,
    rtl: bool,
    writes: Vec<i32>,
}

impl PartGridScrollHost for ScrollHost {
    fn left_column(&mut self) -> i32 {
        self.left
    }

    fn set_left_column(&mut self, column: i32) {
        self.left = column;
        self.writes.push(column);
    }

    fn visible_columns(&mut self) -> i32 {
        self.visible
    }

    fn total_columns(&mut self) -> i32 {
        self.total
    }

    fn right_to_left(&mut self) -> bool {
        self.rtl
    }
}

fn scroll_host(left: i32, rtl: bool) -> ScrollHost {
    ScrollHost {
        left,
        visible: 4,
        total: 10,
        rtl,
        writes: Vec::new(),
    }
}

#[test]
fn the_arrows_move_the_expected_way_in_a_left_to_right_layout() {
    let mut host = scroll_host(3, false);

    assert!(scroll_part_grid_left(&mut host));
    assert_eq!(host.writes, [2]);

    assert!(scroll_part_grid_right(&mut host));
    assert_eq!(host.writes, [2, 3]);
}

#[test]
fn a_right_to_left_layout_reverses_both_arrows() {
    let mut host = scroll_host(3, true);

    assert!(scroll_part_grid_left(&mut host));
    assert_eq!(host.writes, [4]);

    assert!(scroll_part_grid_right(&mut host));
    assert_eq!(host.writes, [4, 3]);
}

#[test]
fn neither_arrow_can_scroll_past_the_list() {
    let mut at_start = scroll_host(0, false);
    assert!(!scroll_part_grid_left(&mut at_start));
    assert!(at_start.writes.is_empty());

    let mut at_end = scroll_host(6, false);
    assert!(!scroll_part_grid_right(&mut at_end));
    assert!(at_end.writes.is_empty());
}

#[derive(Debug, Default)]
struct SelectionHost {
    steps: Vec<&'static str>,
}

impl SelectionCommandHost for SelectionHost {
    fn rotate_selection_right(&mut self) {
        self.steps.push("rotate");
    }

    fn mirror_selection(&mut self) {
        self.steps.push("mirror");
    }
}

#[test]
fn the_transform_buttons_forward_to_their_own_shared_commands() {
    let mut host = SelectionHost::default();

    rotate_selection_right(&mut host);
    mirror_selection(&mut host);

    assert_eq!(host.steps, ["rotate", "mirror"]);
}
