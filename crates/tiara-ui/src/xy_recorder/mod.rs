use iced::widget::{button, checkbox, column, container, row, scrollable, text, text_input};
use iced::{Alignment, Element, Length};

use crate::shared::window_shell;

pub mod model;

#[cfg(test)]
mod xy_recorder_tests;

use model::{
    RecorderCanResizeInput, RecorderCreationConfig, RecorderDestroyHost, RecorderResizeInput,
    RecorderScreenInteractionHost, RecorderState, RecordingMode, ScreenDoubleClickInput,
    ScreenMouseDownInput, ScreenMouseMoveInput,
};

pub const TITLE: &str = "XY Recorder";
pub const SCREENSHOT: &str = "screenshots/XY_Recorder_Window.png";
pub const FORM_RESOURCE: &str = "XYRecorderWin";
pub const ORIGINAL_FUNCTION: Option<&str> = Some("01b590b0");
const STATUS: &str = "XY display";

#[derive(Debug)]
pub struct Window {
    values: Vec<String>,
    recorder: RecorderState,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            values: vec![String::new(); 6],
            recorder: RecorderState::default(),
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Created(RecorderCreationConfig),
    TextChanged(usize, String),
    HorizontalPositionKeyPressed {
        key: char,
        text: String,
    },
    HorizontalPositionExited(String),
    HorizontalPositionError,
    HorizontalPositionEnd,
    HorizontalPositionDown,
    HorizontalPositionUp,
    XSensitivityEnd,
    XSensitivityUp,
    XSensitivityDown,
    CursorLeftMouseDown {
        primary_button: bool,
    },
    CursorRightMouseDown {
        primary_button: bool,
    },
    CursorRightMouseUp {
        primary_button: bool,
    },
    CursorLeftMouseUp {
        primary_button: bool,
    },
    ChannelSelected(Option<usize>),
    XSourceSelected(Option<usize>),
    RecordingModeSelected(Option<RecordingMode>),
    RecordingIntervalUp,
    RecordingIntervalDown,
    RecordingIntervalKeyPressed {
        key: char,
        text: String,
    },
    RecordingIntervalExited(String),
    RecordingIntervalError,
    ChannelOnChanged(bool),
    YSensitivityDown,
    YSensitivityUp,
    YSensitivityEnd,
    Shown {
        current_width: u32,
        current_height: u32,
        saved_width: u32,
        saved_height: u32,
    },
    Hidden,
    CloseRequested,
    CloseQueried {
        application_exiting: bool,
        current_decision: bool,
    },
    VerticalPositionUp,
    VerticalPositionDown,
    VerticalPositionEnd,
    ScreenPaint {
        width: u32,
        height: u32,
        front_overlay_visible: bool,
    },
    Resized(RecorderResizeInput),
    CanResize(RecorderCanResizeInput),
    ScreenDoubleClicked(ScreenDoubleClickInput),
    Start,
    Stop,
    Erase,
    AutoScale,
    PreviousCurve,
    NextCurve,
    CursorOnChanged(bool),
    SelectCursorA,
    SelectCursorB,
    LoadData,
    SaveData,
    SelectYOverTime,
    SelectYOverX,
}

impl Window {
    pub fn destroy(&mut self, host: &mut impl RecorderDestroyHost) {
        self.recorder.destroy(host);
    }

    pub fn screen_mouse_down(
        &mut self,
        input: ScreenMouseDownInput,
        host: &mut impl RecorderScreenInteractionHost,
    ) {
        self.recorder.screen_mouse_down(input, host);
    }

    pub fn screen_mouse_move(
        &mut self,
        input: ScreenMouseMoveInput,
        host: &mut impl RecorderScreenInteractionHost,
    ) {
        self.recorder.screen_mouse_move(input, host);
    }

    pub fn screen_mouse_up(&mut self, host: &mut impl RecorderScreenInteractionHost) {
        self.recorder.screen_mouse_up(host);
    }

    const fn restore_horizontal_position(&mut self) {
        self.recorder.restore_horizontal_position_after_error();
    }

    fn restore_recording_interval(&mut self) {
        self.recorder.restore_recording_interval_after_error();
    }

    pub fn update(&mut self, message: &Message) {
        if self.update_controls(message) {
            return;
        }
        if self.update_recording_controls(message) {
            return;
        }
        if self.update_window_lifecycle(message) {
            return;
        }
        self.update_acquisition(message);
    }

    fn update_controls(&mut self, message: &Message) -> bool {
        if self.update_setup(message) {
            return true;
        }
        if self.update_horizontal_controls(message) {
            return true;
        }
        self.update_cursor_controls(message)
    }

    fn update_setup(&mut self, message: &Message) -> bool {
        if self.update_creation(message) {
            return true;
        }
        self.update_text(message)
    }

    fn update_creation(&mut self, message: &Message) -> bool {
        match message {
            Message::Created(config) => {
                _ = self.recorder.create(config.clone());
                true
            }
            _ => false,
        }
    }

    fn update_text(&mut self, message: &Message) -> bool {
        match message {
            Message::TextChanged(index, value) => {
                if let Some(field) = self.values.get_mut(*index) {
                    field.clone_from(value);
                }
                true
            }
            _ => false,
        }
    }

    fn update_horizontal_controls(&mut self, message: &Message) -> bool {
        if self.update_horizontal_position_input(message) {
            return true;
        }
        self.update_horizontal_controls_after_input(message)
    }

    fn update_horizontal_controls_after_input(&mut self, message: &Message) -> bool {
        if self.update_horizontal_position_commit(message) {
            return true;
        }
        self.update_horizontal_controls_after_commit(message)
    }

    fn update_horizontal_controls_after_commit(&mut self, message: &Message) -> bool {
        if self.update_horizontal_position_step(message) {
            return true;
        }
        self.update_horizontal_sensitivity(message)
    }

    fn update_horizontal_sensitivity(&mut self, message: &Message) -> bool {
        if self.update_horizontal_sensitivity_up(message) {
            return true;
        }
        self.update_horizontal_sensitivity_down(message)
    }

    fn update_horizontal_position_input(&mut self, message: &Message) -> bool {
        match message {
            Message::HorizontalPositionKeyPressed { key, text } => {
                _ = self.recorder.horizontal_position_key_pressed(*key, text);
                true
            }
            Message::HorizontalPositionExited(text) => {
                self.recorder.horizontal_position_edit_exited(text);
                true
            }
            _ => false,
        }
    }

    fn update_horizontal_position_commit(&mut self, message: &Message) -> bool {
        match message {
            Message::HorizontalPositionError => {
                self.restore_horizontal_position();
                true
            }
            Message::HorizontalPositionEnd => {
                self.recorder.commit_horizontal_position();
                true
            }
            _ => false,
        }
    }

    fn update_horizontal_position_step(&mut self, message: &Message) -> bool {
        match message {
            Message::HorizontalPositionDown => {
                self.recorder.decrease_horizontal_position();
                true
            }
            Message::HorizontalPositionUp => {
                self.recorder.increase_horizontal_position();
                true
            }
            _ => false,
        }
    }

    fn update_horizontal_sensitivity_up(&mut self, message: &Message) -> bool {
        match message {
            Message::XSensitivityEnd => {
                self.recorder.commit_x_sensitivity();
                true
            }
            Message::XSensitivityUp => {
                self.recorder.increase_x_sensitivity();
                true
            }
            _ => false,
        }
    }

    fn update_horizontal_sensitivity_down(&mut self, message: &Message) -> bool {
        if matches!(message, Message::XSensitivityDown) {
            self.recorder.decrease_x_sensitivity();
            return true;
        }
        false
    }

    fn update_cursor_controls(&mut self, message: &Message) -> bool {
        if self.update_cursor_mouse_down(message) {
            return true;
        }
        self.update_cursor_controls_after_mouse_down(message)
    }

    fn update_cursor_controls_after_mouse_down(&mut self, message: &Message) -> bool {
        if self.update_cursor_mouse_up(message) {
            return true;
        }
        self.update_cursor_controls_after_mouse_up(message)
    }

    fn update_cursor_controls_after_mouse_up(&mut self, message: &Message) -> bool {
        if self.update_curve_selection(message) {
            return true;
        }
        self.update_cursor_selection(message)
    }

    fn update_cursor_selection(&mut self, message: &Message) -> bool {
        if self.update_cursor_state(message) {
            return true;
        }
        self.update_cursor_b_selection(message)
    }

    fn update_cursor_mouse_down(&mut self, message: &Message) -> bool {
        match message {
            Message::CursorLeftMouseDown { primary_button } => {
                self.recorder.cursor_left_mouse_down(*primary_button);
                true
            }
            Message::CursorRightMouseDown { primary_button } => {
                self.recorder.cursor_right_mouse_down(*primary_button);
                true
            }
            _ => false,
        }
    }

    fn update_cursor_mouse_up(&mut self, message: &Message) -> bool {
        match message {
            Message::CursorRightMouseUp { primary_button } => {
                self.recorder.cursor_right_mouse_up(*primary_button);
                true
            }
            Message::CursorLeftMouseUp { primary_button } => {
                self.recorder.cursor_left_mouse_up(*primary_button);
                true
            }
            _ => false,
        }
    }

    fn update_curve_selection(&mut self, message: &Message) -> bool {
        match message {
            Message::PreviousCurve => {
                self.recorder.select_following_curve();
                true
            }
            Message::NextCurve => {
                self.recorder.select_preceding_curve();
                true
            }
            _ => false,
        }
    }

    fn update_cursor_state(&mut self, message: &Message) -> bool {
        match message {
            Message::CursorOnChanged(enabled) => {
                self.recorder.set_selected_cursor_enabled(*enabled);
                true
            }
            Message::SelectCursorA => {
                self.recorder.select_cursor_a(true);
                true
            }
            _ => false,
        }
    }

    const fn update_cursor_b_selection(&mut self, message: &Message) -> bool {
        if matches!(message, Message::SelectCursorB) {
            self.recorder.select_cursor_b(true);
            return true;
        }
        false
    }

    fn update_recording_controls(&mut self, message: &Message) -> bool {
        if self.update_recording_sources(message) {
            return true;
        }
        self.update_recording_controls_after_sources(message)
    }

    fn update_recording_controls_after_sources(&mut self, message: &Message) -> bool {
        if self.update_recording_mode_and_increase(message) {
            return true;
        }
        self.update_recording_controls_after_mode(message)
    }

    fn update_recording_controls_after_mode(&mut self, message: &Message) -> bool {
        if self.update_recording_interval_input(message) {
            return true;
        }
        self.update_recording_controls_after_interval_input(message)
    }

    fn update_recording_controls_after_interval_input(&mut self, message: &Message) -> bool {
        if self.update_recording_interval_commit(message) {
            return true;
        }
        self.update_recording_controls_after_interval_commit(message)
    }

    fn update_recording_controls_after_interval_commit(&mut self, message: &Message) -> bool {
        if self.update_channel_and_y_sensitivity(message) {
            return true;
        }
        self.update_y_sensitivity_commit(message)
    }

    fn update_recording_sources(&mut self, message: &Message) -> bool {
        match message {
            Message::ChannelSelected(index) => {
                self.recorder.select_y_channel_from_combo(*index);
                true
            }
            Message::XSourceSelected(index) => {
                self.recorder.select_x_source(*index);
                true
            }
            _ => false,
        }
    }

    fn update_recording_mode_and_increase(&mut self, message: &Message) -> bool {
        match message {
            Message::RecordingModeSelected(mode) => {
                self.recorder.select_recording_mode(*mode);
                true
            }
            Message::RecordingIntervalUp => {
                self.recorder.increase_recording_interval();
                true
            }
            _ => false,
        }
    }

    fn update_recording_interval_input(&mut self, message: &Message) -> bool {
        match message {
            Message::RecordingIntervalDown => {
                self.recorder.decrease_recording_interval();
                true
            }
            Message::RecordingIntervalKeyPressed { key, text } => {
                _ = self.recorder.recording_interval_key_pressed(*key, text);
                true
            }
            _ => false,
        }
    }

    fn update_recording_interval_commit(&mut self, message: &Message) -> bool {
        match message {
            Message::RecordingIntervalExited(text) => {
                self.recorder.recording_interval_edit_exited(text);
                true
            }
            Message::RecordingIntervalError => {
                self.restore_recording_interval();
                true
            }
            _ => false,
        }
    }

    fn update_channel_and_y_sensitivity(&mut self, message: &Message) -> bool {
        match message {
            Message::ChannelOnChanged(enabled) => {
                self.recorder.set_selected_channel_enabled(*enabled);
                true
            }
            Message::YSensitivityDown => {
                self.recorder.decrease_y_sensitivity();
                true
            }
            _ => false,
        }
    }

    fn update_y_sensitivity_commit(&mut self, message: &Message) -> bool {
        match message {
            Message::YSensitivityUp => {
                self.recorder.increase_y_sensitivity();
                true
            }
            Message::YSensitivityEnd => {
                self.recorder.commit_y_sensitivity();
                true
            }
            _ => false,
        }
    }

    fn update_window_lifecycle(&mut self, message: &Message) -> bool {
        if self.update_window_visibility(message) {
            return true;
        }
        self.update_window_lifecycle_after_visibility(message)
    }

    fn update_window_lifecycle_after_visibility(&mut self, message: &Message) -> bool {
        if self.update_window_close(message) {
            return true;
        }
        self.update_window_lifecycle_after_close(message)
    }

    fn update_window_lifecycle_after_close(&mut self, message: &Message) -> bool {
        if self.update_vertical_position_step(message) {
            return true;
        }
        self.update_window_lifecycle_after_vertical_step(message)
    }

    fn update_window_lifecycle_after_vertical_step(&mut self, message: &Message) -> bool {
        if self.update_vertical_position_and_paint(message) {
            return true;
        }
        self.update_window_geometry(message)
    }

    fn update_window_geometry(&mut self, message: &Message) -> bool {
        if self.update_window_size(message) {
            return true;
        }
        self.update_screen_double_click(message)
    }

    const fn update_window_visibility(&mut self, message: &Message) -> bool {
        match message {
            Message::Shown {
                current_width,
                current_height,
                saved_width,
                saved_height,
            } => {
                self.recorder
                    .show(*current_width, *current_height, *saved_width, *saved_height);
                true
            }
            Message::Hidden => {
                self.recorder.hide();
                true
            }
            _ => false,
        }
    }

    fn update_window_close(&mut self, message: &Message) -> bool {
        match message {
            Message::CloseRequested => {
                _ = self.recorder.close();
                true
            }
            Message::CloseQueried {
                application_exiting,
                current_decision,
            } => {
                _ = self
                    .recorder
                    .query_close(*application_exiting, *current_decision);
                true
            }
            _ => false,
        }
    }

    fn update_vertical_position_step(&mut self, message: &Message) -> bool {
        match message {
            Message::VerticalPositionUp => {
                self.recorder.increase_vertical_position();
                true
            }
            Message::VerticalPositionDown => {
                self.recorder.decrease_vertical_position();
                true
            }
            _ => false,
        }
    }

    fn update_vertical_position_and_paint(&mut self, message: &Message) -> bool {
        match message {
            Message::VerticalPositionEnd => {
                self.recorder.commit_vertical_position();
                true
            }
            Message::ScreenPaint {
                width,
                height,
                front_overlay_visible,
            } => {
                _ = self
                    .recorder
                    .paint_screen(*width, *height, *front_overlay_visible);
                true
            }
            _ => false,
        }
    }

    fn update_window_size(&mut self, message: &Message) -> bool {
        match message {
            Message::Resized(input) => {
                _ = self.recorder.resize(*input);
                true
            }
            Message::CanResize(input) => {
                _ = self.recorder.can_resize(*input);
                true
            }
            _ => false,
        }
    }

    const fn update_screen_double_click(&mut self, message: &Message) -> bool {
        if let Message::ScreenDoubleClicked(input) = message {
            _ = self.recorder.screen_double_clicked(*input);
            return true;
        }
        false
    }

    fn update_acquisition(&mut self, message: &Message) {
        if self.update_acquisition_state(message) {
            return;
        }
        if self.update_display_actions(message) {
            return;
        }
        if self.update_data_actions(message) {
            return;
        }
        self.update_plot_mode(message);
    }

    fn update_acquisition_state(&mut self, message: &Message) -> bool {
        match message {
            Message::Start => {
                self.recorder.start_acquisition();
                true
            }
            Message::Stop => {
                self.recorder.stop_acquisition();
                true
            }
            _ => false,
        }
    }

    fn update_display_actions(&mut self, message: &Message) -> bool {
        match message {
            Message::Erase => {
                self.recorder.erase_display();
                true
            }
            Message::AutoScale => {
                self.recorder.auto_scale();
                true
            }
            _ => false,
        }
    }

    fn update_data_actions(&mut self, message: &Message) -> bool {
        match message {
            Message::LoadData => {
                self.recorder.data_load_clicked();
                true
            }
            Message::SaveData => {
                self.recorder.data_save_clicked();
                true
            }
            _ => false,
        }
    }

    fn update_plot_mode(&mut self, message: &Message) {
        match message {
            Message::SelectYOverTime => self.recorder.select_y_over_time(),
            Message::SelectYOverX => self.recorder.select_y_over_x(),
            _ => unreachable!("all other messages are handled before plot mode routing"),
        }
    }
    /// Builds the controls associated with `SCREENSHOT` and `FORM_RESOURCE`.
    /// `ORIGINAL_FUNCTION` preserves the recovered function connection when available.
    pub fn view(&self) -> Element<'_, Message> {
        let menu = window_shell::empty_menu();
        let toolbar = recorder_toolbar();
        let body: Element<'_, Message> = row![
            container(scrollable(
                column![
                    row![
                        button("A").on_press(Message::SelectCursorA),
                        button("B").on_press(Message::SelectCursorB),
                        button("Previous").on_press(Message::PreviousCurve),
                        button("Next").on_press(Message::NextCurve),
                    ]
                    .spacing(4),
                    checkbox("Cursor On", self.recorder.cursor_on())
                        .on_toggle(Message::CursorOnChanged),
                    row![
                        text("Cursor A").width(Length::FillPortion(2)),
                        text_input("", &self.values[0])
                            .on_input(move |value| Message::TextChanged(0, value))
                            .width(Length::FillPortion(3)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    row![
                        text("Cursor B").width(Length::FillPortion(2)),
                        text_input("", &self.values[1])
                            .on_input(move |value| Message::TextChanged(1, value))
                            .width(Length::FillPortion(3)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    checkbox("Channel On", self.recorder.channel_on())
                        .on_toggle(Message::ChannelOnChanged),
                    row![
                        button("Y/T").on_press(Message::SelectYOverTime),
                        button("Y/X").on_press(Message::SelectYOverX),
                        text(self.recorder.plot_mode().horizontal_label()),
                    ]
                    .spacing(4)
                    .align_y(Alignment::Center),
                    row![
                        button("Export Data").on_press(Message::SaveData),
                        button("Load Data").on_press(Message::LoadData),
                    ]
                    .spacing(4),
                    row![
                        text("XA").width(Length::FillPortion(2)),
                        text_input("", &self.values[2])
                            .on_input(move |value| Message::TextChanged(2, value))
                            .width(Length::FillPortion(3)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    row![
                        text("XB").width(Length::FillPortion(2)),
                        text_input("", &self.values[3])
                            .on_input(move |value| Message::TextChanged(3, value))
                            .width(Length::FillPortion(3)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    row![
                        text("YA").width(Length::FillPortion(2)),
                        text_input("", &self.values[4])
                            .on_input(move |value| Message::TextChanged(4, value))
                            .width(Length::FillPortion(3)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                    row![
                        text("YB").width(Length::FillPortion(2)),
                        text_input("", &self.values[5])
                            .on_input(move |value| Message::TextChanged(5, value))
                            .width(Length::FillPortion(3)),
                    ]
                    .spacing(8)
                    .align_y(Alignment::Center),
                ]
                .spacing(8)
            ))
            .padding(8)
            .width(Length::Fixed(300.0))
            .height(Length::Fill),
            window_shell::surface("XY Recorder display surface"),
        ]
        .spacing(6)
        .padding(6)
        .width(Length::Fill)
        .height(Length::Fill)
        .into();

        window_shell::frame(TITLE, menu, toolbar, body, STATUS)
    }
}

fn recorder_toolbar<'a>() -> Element<'a, Message> {
    container(
        row![
            button("Auto").on_press(Message::AutoScale),
            button("Erase").on_press(Message::Erase),
            button("Start").on_press(Message::Start),
            button("Stop").on_press(Message::Stop),
        ]
        .spacing(4),
    )
    .padding([3, 6])
    .width(Length::Fill)
    .into()
}
