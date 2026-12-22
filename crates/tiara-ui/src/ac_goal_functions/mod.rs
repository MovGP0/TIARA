use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use iced::widget::{button, checkbox, column, container, pick_list, row, text, text_input};
use iced::{Element, Length};
use tiara_core::goal_functions::{AcGoalKind, AcGoalRecord, AcGoalUnit};

pub const TITLE: &str = "AC Goal Functions";
const UNITS: [AcGoalUnit; 2] = [AcGoalUnit::Decibels, AcGoalUnit::Volts];
const HELP_CONTEXT: u32 = 0x47f;
const ACTIVE_PAGE_CONTENT_WIDTH: f32 = 150.0;

pub type SharedRecords = Rc<RefCell<Vec<AcGoalRecord>>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitConversionError {
    InvalidTargetValue,
}

impl fmt::Display for UnitConversionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Invalid AC goal target value")
    }
}

impl std::error::Error for UnitConversionError {}

#[derive(Debug, Clone, PartialEq, Eq)]
struct GoalEdits {
    checked: bool,
    values: [String; 3],
    unit: AcGoalUnit,
}

impl Default for GoalEdits {
    fn default() -> Self {
        Self {
            checked: false,
            values: std::array::from_fn(|_| "0".to_owned()),
            unit: AcGoalUnit::Decibels,
        }
    }
}

#[derive(Debug, Clone)]
pub enum Message {
    Checked(AcGoalKind, bool),
    PageChanged(Option<AcGoalKind>),
    ValueChanged(AcGoalKind, usize, String),
    UnitSelected(AcGoalKind, AcGoalUnit),
    NumericError(String),
    Ok,
}

#[derive(Debug, Clone)]
pub struct Window {
    records: SharedRecords,
    edits: [GoalEdits; 6],
    active_page: Option<AcGoalKind>,
    active_page_content_width: f32,
    ok_enabled: bool,
    help_context: u32,
    close_blocked: bool,
    last_error: Option<String>,
}

impl Window {
    /// Reimplements Ghidra function `FUN_013ea240` at `0x013EA240`.
    ///
    /// The window keeps the caller-supplied record collection. It does not
    /// make a private result copy. This is the iced state adapter for the
    /// recovered modal form constructor.
    #[must_use]
    pub fn new(records: SharedRecords) -> Self {
        let mut window = Self {
            records,
            edits: std::array::from_fn(|_| GoalEdits::default()),
            active_page: None,
            active_page_content_width: ACTIVE_PAGE_CONTENT_WIDTH,
            ok_enabled: false,
            help_context: HELP_CONTEXT,
            close_blocked: false,
            last_error: None,
        };
        window.initialize_from_records();
        window
    }

    pub fn update(&mut self, message: Message) {
        match message {
            Message::Checked(kind, checked) => {
                self.edits[kind.index()].checked = checked;
                self.synchronize_checklist_click(Some(kind.index()));
            }
            Message::PageChanged(active_page) => {
                self.apply_active_page_change(active_page);
            }
            Message::ValueChanged(kind, index, value) => {
                if let Some(target) = self.edits[kind.index()].values.get_mut(index) {
                    *target = value;
                }
            }
            Message::UnitSelected(kind, unit) => {
                if let Err(error) = self.convert_target_unit(kind, unit) {
                    self.report_numeric_error(error.to_string());
                }
            }
            Message::NumericError(message) => self.report_numeric_error(message),
            Message::Ok => {
                self.rebuild_records();
            }
        }
    }

    /// Reimplements Ghidra function `FUN_013ea400` at `0x013EA400`.
    ///
    /// Resets the six page editors, restores every caller-owned record, checks
    /// its corresponding goal, selects the first record's page or Center
    /// Frequency for an empty list, synchronizes OK enablement, and selects
    /// context Help ID 1151. Repeated records for one kind are applied in list
    /// order, so the last record supplies that page's displayed values.
    pub fn initialize_from_records(&mut self) {
        self.edits = std::array::from_fn(|_| GoalEdits::default());
        let existing_records = self.records.borrow().clone();
        let selected_index = existing_records
            .first()
            .map_or(AcGoalKind::CenterFrequency.index(), |record| {
                record.kind.index()
            });
        for record in existing_records {
            let edit = &mut self.edits[record.kind.index()];
            edit.checked = true;
            edit.unit = record.unit;
            for (target, value) in edit.values.iter_mut().zip(record.values) {
                *target = value.to_string();
            }
        }
        self.synchronize_checklist_click(Some(selected_index));
        self.help_context = HELP_CONTEXT;
    }

    /// Reimplements Ghidra function `FUN_013ea360` at `0x013EA360`.
    ///
    /// A valid selected checklist index activates the parameter page with the
    /// same index. An invalid selection clears the active page. The OK state
    /// depends on whether any goal is checked, not on the selected row.
    pub fn synchronize_checklist_click(&mut self, selected_index: Option<usize>) {
        self.active_page = selected_index
            .and_then(|index| AcGoalKind::ALL.get(index))
            .copied();
        self.ok_enabled = self.edits.iter().any(|edit| edit.checked);
    }

    /// Reimplements Ghidra function `FUN_013ea980` at `0x013EA980`.
    ///
    /// Selects the tag-paired target edit for the goal page and converts its
    /// current value to dB or linear volts. The four frequency goals use their
    /// second edit; Maximum and Minimum use their first edit. The radio state
    /// is updated before numeric validation, as it is by the VCL control.
    ///
    /// # Errors
    ///
    /// Returns an error when the target edit does not contain a finite value
    /// in the recovered numeric range. The recovered handler has no local
    /// conversion-error recovery.
    pub fn convert_target_unit(
        &mut self,
        kind: AcGoalKind,
        unit: AcGoalUnit,
    ) -> Result<f64, UnitConversionError> {
        let edit = &mut self.edits[kind.index()];
        edit.unit = unit;
        let target_index = target_value_index(kind);
        let value = parse_number(&edit.values[target_index])
            .ok_or(UnitConversionError::InvalidTargetValue)?;
        let converted = match unit {
            AcGoalUnit::Decibels if value > 0.0 => 20.0 * value.log10(),
            AcGoalUnit::Decibels => -100.0,
            AcGoalUnit::Volts => ((value / 20.0) * std::f64::consts::LN_10)
                .clamp(-300.0, 300.0)
                .exp(),
        };
        edit.values[target_index] = converted.to_string();
        Ok(converted)
    }

    /// Reimplements Ghidra function `FUN_013ea690` at `0x013EA690`.
    ///
    /// It destructively clears the shared list, adds one record for each
    /// selected AC goal, and sets the close guard for invalid numeric input or
    /// a non-positive primary value on a frequency goal.
    pub fn rebuild_records(&mut self) {
        self.records.borrow_mut().clear();
        self.last_error = None;

        for kind in AcGoalKind::ALL {
            let edit = self.edits[kind.index()].clone();
            if !edit.checked {
                continue;
            }

            let mut values = [0.0; 5];
            for (index, value) in edit.values.iter().take(kind.parameter_count()).enumerate() {
                match parse_number(value) {
                    Some(parsed) => values[index] = parsed,
                    None => self.report_numeric_error(format!("Invalid {kind} value")),
                }
            }
            if kind.requires_positive_primary() && values[0] <= 0.0 {
                self.report_numeric_error(format!("{kind} must be greater than zero"));
            }

            self.records
                .borrow_mut()
                .push(AcGoalRecord::new(kind, values, edit.unit));
        }
    }

    /// Reimplements Ghidra function `FUN_013eaab0` at `0x013EAAB0`.
    ///
    /// One close request is rejected after validation reports an error. The
    /// guard then resets so corrected input can be checked again.
    pub const fn query_close(&mut self) -> bool {
        let can_close = !self.close_blocked;
        self.close_blocked = false;
        can_close
    }

    /// Reimplements Ghidra function `FUN_013eaa90` at `0x013EAA90`.
    ///
    /// Routes a numeric edit's recovered error text through the dialog's
    /// first-error latch. Later errors remain blocked until the close query
    /// clears the latch.
    pub fn report_numeric_error(&mut self, message: String) {
        if !self.close_blocked {
            self.last_error = Some(message);
        }
        self.close_blocked = true;
    }

    /// Reimplements Ghidra function `FUN_013eaad0` at `0x013EAAD0`.
    ///
    /// Applies the recovered width of 150 to the active page content. The C
    /// handler assumes an active page. Rust returns `false` for a missing page
    /// and leaves the current state unchanged.
    pub const fn apply_active_page_change(&mut self, active_page: Option<AcGoalKind>) -> bool {
        let Some(active_page) = active_page else {
            return false;
        };
        self.active_page = Some(active_page);
        self.active_page_content_width = ACTIVE_PAGE_CONTENT_WIDTH;
        true
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let mut checklist = column![text(TITLE).size(24)].spacing(10);
        for kind in AcGoalKind::ALL {
            let edit = &self.edits[kind.index()];
            checklist = checklist.push(
                checkbox(kind.to_string(), edit.checked)
                    .on_toggle(move |checked| Message::Checked(kind, checked)),
            );
        }

        let parameters: Element<'_, Message> = self.active_page.map_or_else(
            || text("").into(),
            |kind| {
                let edit = &self.edits[kind.index()];
                let mut fields = row![].spacing(8);
                for (index, parameter) in edit.values[..kind.parameter_count()].iter().enumerate() {
                    fields = fields.push(
                        text_input("0", parameter)
                            .on_input(move |value| Message::ValueChanged(kind, index, value))
                            .width(Length::FillPortion(2)),
                    );
                }
                fields = fields.push(
                    pick_list(UNITS, Some(edit.unit), move |unit| {
                        Message::UnitSelected(kind, unit)
                    })
                    .width(Length::Shrink),
                );
                fields.into()
            },
        );
        let parameters = container(parameters).width(Length::Fixed(self.active_page_content_width));

        let mut ok_button = button("OK");
        if self.ok_enabled {
            ok_button = ok_button.on_press(Message::Ok);
        }

        let mut goals = column![row![checklist, parameters].spacing(12)].spacing(10);

        goals = goals.push(self.last_error.as_ref().map_or_else(
            || text(""),
            |error| text(error).style(iced::widget::text::danger),
        ));
        goals = goals.push(ok_button);

        container(goals).padding(16).width(Length::Fill).into()
    }
}

const fn target_value_index(kind: AcGoalKind) -> usize {
    match kind {
        AcGoalKind::CenterFrequency
        | AcGoalKind::LowPass
        | AcGoalKind::BandPass
        | AcGoalKind::HighPass => 1,
        AcGoalKind::Maximum | AcGoalKind::Minimum => 0,
    }
}

fn parse_number(value: &str) -> Option<f64> {
    value
        .trim()
        .parse::<f64>()
        .ok()
        .filter(|number| number.is_finite() && number.abs() <= 1.0e50)
}

#[cfg(test)]
mod ac_goal_functions_tests;
