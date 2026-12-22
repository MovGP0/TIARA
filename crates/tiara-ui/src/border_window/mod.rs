//! Modeless page-border editor state and update logic.

use iced::Task;

const MILLIMETRES_PER_INCH: f64 = 25.4;
const MIN_FLOAT_EDIT_VALUE: f64 = -1.0e50;
const MAX_FLOAT_EDIT_VALUE: f64 = 1.0e50;

pub const PAGE_SETUP_SECTION: &str = "Diagram Page Setup";
pub const LEFT_MARGIN_KEY: &str = "LeftMargin";
pub const RIGHT_MARGIN_KEY: &str = "RightMargin";
pub const TOP_MARGIN_KEY: &str = "TopMargin";
pub const BOTTOM_MARGIN_KEY: &str = "BottomMargin";
pub const LIBRARY_EVALUATION: &str = "iced supplies the staged message and update path. The Rust standard library supplies floating-point parsing and arithmetic. Typed host effects retain the active-diagram margin write, page-setup persistence, layout propagation, and redraw boundary without a live window or an additional crate.";

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum LengthUnit {
    #[default]
    Millimetres,
    Inches,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PageDimensions {
    pub width_mm: f64,
    pub height_mm: f64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct NormalizedMargins {
    pub left: f64,
    pub right: f64,
    pub top: f64,
    pub bottom: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    CloseRequested,
    ExitClicked,
    FormCreated,
    FormShown,
    RefreshFromModel,
    UnitSelected(LengthUnit),
    LeftChanged(String),
    LeftExited,
    LeftIncremented,
    LeftDecremented,
    RightChanged(String),
    RightExited,
    RightSpinUp,
    RightSpinDown,
    TopChanged(String),
    TopExited,
    TopSpinUp,
    TopSpinDown,
    WidthHeightChanged(String),
    WidthHeightExited,
    WidthHeightSpinUp,
    WidthHeightSpinDown,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum UnitLabelPage {
    #[default]
    Millimetres,
    Inches,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowCloseAction {
    Hide,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarginEditError {
    InvalidNumber,
    OutOfRange,
}

pub trait BorderMarginEffects {
    fn set_active_left_margin(&mut self, normalized: f64);
    fn set_active_right_margin(&mut self, normalized: f64);
    fn set_active_top_margin(&mut self, normalized: f64);
    fn set_active_bottom_margin(&mut self, normalized: f64);
    fn write_page_setup_value(&mut self, section: &str, key: &str, value: f64);
    fn propagate_margins_and_redraw(&mut self, margins: NormalizedMargins);
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct BorderWindow {
    pub visible: bool,
    pub left_text: String,
    pub right_text: String,
    pub top_text: String,
    pub width_height_text: String,
    pub margins: NormalizedMargins,
    pub page_dimensions: PageDimensions,
    /// Process-wide display unit used by recovered conversion branches.
    pub unit: LengthUnit,
    /// Current `UnitCB` selection. The recovered change handler does not write
    /// the process-wide unit value.
    pub selected_unit: LengthUnit,
    pub unit_label_page: UnitLabelPage,
}

impl BorderWindow {
    /// Applies one iced message without requiring a live window.
    ///
    /// # Errors
    ///
    /// Returns the numeric conversion or range error from a left-field exit.
    pub fn update(
        &mut self,
        message: Message,
        effects: &mut impl BorderMarginEffects,
    ) -> Result<Task<Message>, MarginEditError> {
        match message {
            message @ (Message::LeftChanged(_)
            | Message::LeftExited
            | Message::LeftIncremented
            | Message::LeftDecremented) => self.update_left(message, effects)?,
            message @ (Message::RightChanged(_)
            | Message::RightExited
            | Message::RightSpinUp
            | Message::RightSpinDown) => self.update_right(message, effects)?,
            message @ (Message::TopChanged(_)
            | Message::TopExited
            | Message::TopSpinUp
            | Message::TopSpinDown) => self.update_top(message, effects)?,
            message @ (Message::WidthHeightChanged(_)
            | Message::WidthHeightExited
            | Message::WidthHeightSpinUp
            | Message::WidthHeightSpinDown) => self.update_width_height(message, effects)?,
            message => self.update_window(&message),
        }

        Ok(Task::none())
    }

    fn update_window(&mut self, message: &Message) {
        match message {
            Message::CloseRequested => {
                if self.form_close_action() == WindowCloseAction::Hide {
                    self.visible = false;
                }
            }
            Message::ExitClicked => self.hide_from_exit(),
            Message::FormCreated => self.initialize_unit_controls(),
            Message::FormShown => self.show_and_refresh_controls(),
            Message::RefreshFromModel => self.refresh_controls(),
            Message::UnitSelected(unit) => self.select_unit_and_refresh(*unit),
            Message::LeftChanged(_)
            | Message::LeftExited
            | Message::LeftIncremented
            | Message::LeftDecremented
            | Message::RightChanged(_)
            | Message::RightExited
            | Message::RightSpinUp
            | Message::RightSpinDown
            | Message::TopChanged(_)
            | Message::TopExited
            | Message::TopSpinUp
            | Message::TopSpinDown
            | Message::WidthHeightChanged(_)
            | Message::WidthHeightExited
            | Message::WidthHeightSpinUp
            | Message::WidthHeightSpinDown => {}
        }
    }

    fn update_left(
        &mut self,
        message: Message,
        effects: &mut impl BorderMarginEffects,
    ) -> Result<(), MarginEditError> {
        match message {
            Message::LeftChanged(value) => self.left_text = value,
            Message::LeftExited => self.commit_left_margin(effects)?,
            Message::LeftIncremented => self.increment_left_text()?,
            Message::LeftDecremented => self.decrement_left_text()?,
            _ => {}
        }
        Ok(())
    }

    fn update_right(
        &mut self,
        message: Message,
        effects: &mut impl BorderMarginEffects,
    ) -> Result<(), MarginEditError> {
        match message {
            Message::RightChanged(value) => self.right_text = value,
            Message::RightExited => self.commit_right_margin(effects)?,
            Message::RightSpinUp => self.decrement_right_text_on_spin_up()?,
            Message::RightSpinDown => self.increment_right_text_on_spin_down()?,
            _ => {}
        }
        Ok(())
    }

    fn update_top(
        &mut self,
        message: Message,
        effects: &mut impl BorderMarginEffects,
    ) -> Result<(), MarginEditError> {
        match message {
            Message::TopChanged(value) => self.top_text = value,
            Message::TopExited => self.commit_top_margin(effects)?,
            Message::TopSpinUp => self.decrement_top_text_on_spin_up()?,
            Message::TopSpinDown => self.increment_top_text_on_spin_down()?,
            _ => {}
        }
        Ok(())
    }

    fn update_width_height(
        &mut self,
        message: Message,
        effects: &mut impl BorderMarginEffects,
    ) -> Result<(), MarginEditError> {
        match message {
            Message::WidthHeightChanged(value) => self.width_height_text = value,
            Message::WidthHeightExited => self.commit_width_height_ratio(effects)?,
            Message::WidthHeightSpinUp => self.decrement_width_height_text_on_spin_up()?,
            Message::WidthHeightSpinDown => self.increment_width_height_text_on_spin_down()?,
            _ => {}
        }
        Ok(())
    }

    /// Implements Ghidra function `FUN_01a65f30` at `0x01A65F30`.
    ///
    /// The refresh converts normalized active-diagram margins to displayed
    /// left, right-edge, and top distances. It uses millimetres directly or
    /// divides those distances by 25.4 for inches. The width-to-height field is
    /// the physical usable width divided by physical usable height and is not
    /// unit-dependent. This method changes only staged control text.
    pub fn refresh_controls(&mut self) {
        let usable_width = (self.margins.right - self.margins.left) * self.page_dimensions.width_mm;
        let usable_height =
            (self.margins.bottom - self.margins.top) * self.page_dimensions.height_mm;
        let distance_scale = match self.unit {
            LengthUnit::Millimetres => 1.0,
            LengthUnit::Inches => MILLIMETRES_PER_INCH,
        };

        self.left_text =
            (self.margins.left * self.page_dimensions.width_mm / distance_scale).to_string();
        self.right_text = ((1.0 - self.margins.right) * self.page_dimensions.width_mm
            / distance_scale)
            .to_string();
        self.top_text =
            (self.margins.top * self.page_dimensions.height_mm / distance_scale).to_string();
        self.width_height_text = (usable_width / usable_height).to_string();
    }

    /// Implements Ghidra function `FUN_01a65d70` at `0x01A65D70`.
    ///
    /// The modeless Border Window selects the hide action for a title-bar close
    /// request. Its retained state is not destroyed or rolled back.
    #[must_use]
    pub const fn form_close_action(&self) -> WindowCloseAction {
        WindowCloseAction::Hide
    }

    /// Implements Ghidra function `FUN_01a66120` at `0x01A66120`.
    ///
    /// Exit hides the persistent modeless editor directly. It does not parse a
    /// numeric field, write a page setting, set a modal result, run a close
    /// query, copy values, destroy state, or roll back committed margins.
    pub const fn hide_from_exit(&mut self) {
        self.visible = false;
    }

    /// Implements Ghidra function `FUN_01a66330` at `0x01A66330`.
    ///
    /// Form creation selects item zero in the recovered `UnitCB` list and the
    /// matching millimetre label page. It does not refresh values, update the
    /// margin model, persist settings, relayout, or redraw.
    pub const fn initialize_unit_controls(&mut self) {
        self.selected_unit = LengthUnit::Millimetres;
        self.unit_label_page = UnitLabelPage::Millimetres;
    }

    /// Implements Ghidra function `FUN_01a66380` at `0x01A66380`.
    ///
    /// A `UnitCB` change selects the millimetre label page for item zero or the
    /// inch page for the other recovered item, then refreshes all control text.
    /// The numeric conversion still uses the separate process-wide unit mode;
    /// this handler does not update that value or any normalized margin.
    pub fn select_unit_and_refresh(&mut self, selected_unit: LengthUnit) {
        self.selected_unit = selected_unit;
        self.unit_label_page = match selected_unit {
            LengthUnit::Millimetres => UnitLabelPage::Millimetres,
            LengthUnit::Inches => UnitLabelPage::Inches,
        };
        self.refresh_controls();
    }

    /// Implements Ghidra function `FUN_01a66410` at `0x01A66410`.
    ///
    /// When the retained form is shown, the label notebook follows the
    /// process-wide unit mode and all control text is refreshed from normalized
    /// margins. The recovered handler does not change `UnitCB` selection,
    /// margin state, persistence, layout, or redraw.
    pub fn show_and_refresh_controls(&mut self) {
        self.unit_label_page = match self.unit {
            LengthUnit::Millimetres => UnitLabelPage::Millimetres,
            LengthUnit::Inches => UnitLabelPage::Inches,
        };
        self.refresh_controls();
    }

    /// Implements Ghidra function `FUN_01a66130` at `0x01A66130`.
    ///
    /// The left spin-button up event parses the staged `FloatEdit` value, adds
    /// exactly `1.0`, and writes only the staged text. Margin commit remains an
    /// independent focus-exit event.
    ///
    /// # Errors
    ///
    /// Returns the `FloatEdit` conversion or generic-range error without
    /// changing the staged text.
    pub fn increment_left_text(&mut self) -> Result<(), MarginEditError> {
        let value = parse_float_edit(&self.left_text)?;
        self.left_text = (value + 1.0).to_string();
        Ok(())
    }

    /// Implements Ghidra function `FUN_01a66170` at `0x01A66170`.
    ///
    /// The left spin-button down event parses the staged `FloatEdit` value,
    /// subtracts exactly `1.0`, and writes only the staged text. Margin commit
    /// remains an independent focus-exit event.
    ///
    /// # Errors
    ///
    /// Returns the `FloatEdit` conversion or generic-range error without
    /// changing the staged text.
    pub fn decrement_left_text(&mut self) -> Result<(), MarginEditError> {
        let value = parse_float_edit(&self.left_text)?;
        self.left_text = (value - 1.0).to_string();
        Ok(())
    }

    /// Implements Ghidra function `FUN_01a661b0` at `0x01A661B0`.
    ///
    /// The right spin-button up event parses the staged `FloatEdit` value,
    /// subtracts exactly `1.0`, and writes only the staged right-edge distance.
    /// The direction is reversed from the left spin-up handler. Margin commit
    /// remains an independent focus-exit event.
    ///
    /// # Errors
    ///
    /// Returns the `FloatEdit` conversion or generic-range error without
    /// changing the staged text.
    pub fn decrement_right_text_on_spin_up(&mut self) -> Result<(), MarginEditError> {
        let value = parse_float_edit(&self.right_text)?;
        self.right_text = (value - 1.0).to_string();
        Ok(())
    }

    /// Implements Ghidra function `FUN_01a661f0` at `0x01A661F0`.
    ///
    /// The right spin-button down event parses the staged `FloatEdit` value,
    /// adds exactly `1.0`, and writes only the staged right-edge distance. The
    /// direction is reversed from the left spin-down handler. Margin commit
    /// remains an independent focus-exit event.
    ///
    /// # Errors
    ///
    /// Returns the `FloatEdit` conversion or generic-range error without
    /// changing the staged text.
    pub fn increment_right_text_on_spin_down(&mut self) -> Result<(), MarginEditError> {
        let value = parse_float_edit(&self.right_text)?;
        self.right_text = (value + 1.0).to_string();
        Ok(())
    }

    /// Implements Ghidra function `FUN_01a66230` at `0x01A66230`.
    ///
    /// The top spin-button up event parses the staged `FloatEdit` value,
    /// subtracts exactly `1.0`, and writes only staged top-distance text. This
    /// preserves the recovered screen-direction convention. Margin commit
    /// remains an independent focus-exit event.
    ///
    /// # Errors
    ///
    /// Returns the `FloatEdit` conversion or generic-range error without
    /// changing the staged text.
    pub fn decrement_top_text_on_spin_up(&mut self) -> Result<(), MarginEditError> {
        let value = parse_float_edit(&self.top_text)?;
        self.top_text = (value - 1.0).to_string();
        Ok(())
    }

    /// Implements Ghidra function `FUN_01a66270` at `0x01A66270`.
    ///
    /// The top spin-button down event parses the staged `FloatEdit` value, adds
    /// exactly `1.0`, and writes only staged top-distance text. This preserves
    /// the recovered screen-direction convention. Margin commit remains an
    /// independent focus-exit event.
    ///
    /// # Errors
    ///
    /// Returns the `FloatEdit` conversion or generic-range error without
    /// changing the staged text.
    pub fn increment_top_text_on_spin_down(&mut self) -> Result<(), MarginEditError> {
        let value = parse_float_edit(&self.top_text)?;
        self.top_text = (value + 1.0).to_string();
        Ok(())
    }

    /// Implements Ghidra function `FUN_01a662b0` at `0x01A662B0`.
    ///
    /// The width-to-height spin-button up event parses the staged `FloatEdit`
    /// value, subtracts exactly `0.1`, and writes only staged ratio text. The
    /// bottom-margin commit remains an independent focus-exit event.
    ///
    /// # Errors
    ///
    /// Returns the `FloatEdit` conversion or generic-range error without
    /// changing the staged text.
    pub fn decrement_width_height_text_on_spin_up(&mut self) -> Result<(), MarginEditError> {
        let value = parse_float_edit(&self.width_height_text)?;
        self.width_height_text = (value - 0.1).to_string();
        Ok(())
    }

    /// Implements Ghidra function `FUN_01a662f0` at `0x01A662F0`.
    ///
    /// The width-to-height spin-button down event parses the staged `FloatEdit`
    /// value, adds exactly `0.1`, and writes only staged ratio text. The
    /// bottom-margin commit remains an independent focus-exit event.
    ///
    /// # Errors
    ///
    /// Returns the `FloatEdit` conversion or generic-range error without
    /// changing the staged text.
    pub fn increment_width_height_text_on_spin_down(&mut self) -> Result<(), MarginEditError> {
        let value = parse_float_edit(&self.width_height_text)?;
        self.width_height_text = (value + 0.1).to_string();
        Ok(())
    }

    /// Implements Ghidra function `FUN_01a65790` at `0x01A65790`.
    ///
    /// The staged left distance is parsed with the recovered generic
    /// `TFloatEdit` range. Millimetres divide by page width directly. Inches
    /// divide by page width converted to inches. A valid value updates the
    /// active normalized margin, writes `Diagram Page Setup/LeftMargin`, then
    /// propagates all margins and redraws the diagram.
    ///
    /// # Errors
    ///
    /// Returns [`MarginEditError::InvalidNumber`] when the staged text cannot
    /// be parsed. Returns [`MarginEditError::OutOfRange`] outside the inclusive
    /// recovered range `-1e50..=1e50`. No model or host effect changes first.
    pub fn commit_left_margin(
        &mut self,
        effects: &mut impl BorderMarginEffects,
    ) -> Result<(), MarginEditError> {
        let displayed_distance = parse_float_edit(&self.left_text)?;
        let page_width = match self.unit {
            LengthUnit::Millimetres => self.page_dimensions.width_mm,
            LengthUnit::Inches => self.page_dimensions.width_mm / MILLIMETRES_PER_INCH,
        };
        let normalized = displayed_distance / page_width;

        self.margins.left = normalized;
        effects.set_active_left_margin(normalized);
        effects.write_page_setup_value(PAGE_SETUP_SECTION, LEFT_MARGIN_KEY, normalized);
        effects.propagate_margins_and_redraw(self.margins);

        Ok(())
    }

    /// Implements Ghidra function `FUN_01a65910` at `0x01A65910`.
    ///
    /// The staged right distance is parsed with the recovered generic
    /// `TFloatEdit` range. The value is divided by the page width in the active
    /// display unit and subtracted from one. A valid value updates the active
    /// normalized right coordinate, writes `Diagram Page Setup/RightMargin`,
    /// then propagates all margins and redraws the diagram.
    ///
    /// # Errors
    ///
    /// Returns [`MarginEditError::InvalidNumber`] when the staged text cannot
    /// be parsed. Returns [`MarginEditError::OutOfRange`] outside the inclusive
    /// recovered range `-1e50..=1e50`. No model or host effect changes first.
    pub fn commit_right_margin(
        &mut self,
        effects: &mut impl BorderMarginEffects,
    ) -> Result<(), MarginEditError> {
        let displayed_distance = parse_float_edit(&self.right_text)?;
        let page_width = match self.unit {
            LengthUnit::Millimetres => self.page_dimensions.width_mm,
            LengthUnit::Inches => self.page_dimensions.width_mm / MILLIMETRES_PER_INCH,
        };
        let normalized = 1.0 - displayed_distance / page_width;

        self.margins.right = normalized;
        effects.set_active_right_margin(normalized);
        effects.write_page_setup_value(PAGE_SETUP_SECTION, RIGHT_MARGIN_KEY, normalized);
        effects.propagate_margins_and_redraw(self.margins);

        Ok(())
    }

    /// Implements Ghidra function `FUN_01a65ac0` at `0x01A65AC0`.
    ///
    /// The staged top distance is parsed with the recovered generic
    /// `TFloatEdit` range. Millimetres divide by page height directly. Inches
    /// divide by page height converted to inches. A valid value updates the
    /// active normalized top margin, writes `Diagram Page Setup/TopMargin`,
    /// then propagates all margins and redraws the diagram.
    ///
    /// # Errors
    ///
    /// Returns [`MarginEditError::InvalidNumber`] when the staged text cannot
    /// be parsed. Returns [`MarginEditError::OutOfRange`] outside the inclusive
    /// recovered range `-1e50..=1e50`. No model or host effect changes first.
    pub fn commit_top_margin(
        &mut self,
        effects: &mut impl BorderMarginEffects,
    ) -> Result<(), MarginEditError> {
        let displayed_distance = parse_float_edit(&self.top_text)?;
        let page_height = match self.unit {
            LengthUnit::Millimetres => self.page_dimensions.height_mm,
            LengthUnit::Inches => self.page_dimensions.height_mm / MILLIMETRES_PER_INCH,
        };
        let normalized = displayed_distance / page_height;

        self.margins.top = normalized;
        effects.set_active_top_margin(normalized);
        effects.write_page_setup_value(PAGE_SETUP_SECTION, TOP_MARGIN_KEY, normalized);
        effects.propagate_margins_and_redraw(self.margins);

        Ok(())
    }

    /// Implements Ghidra function `FUN_01a65c40` at `0x01A65C40`.
    ///
    /// The staged width-to-height ratio is dimensionless. The recovered
    /// formula converts normalized usable width to a physical height, divides
    /// that height by the page height, and adds the current top coordinate to
    /// derive the bottom coordinate. It does not add a zero-ratio guard.
    ///
    /// # Errors
    ///
    /// Returns [`MarginEditError::InvalidNumber`] when the staged text cannot
    /// be parsed. Returns [`MarginEditError::OutOfRange`] outside the inclusive
    /// recovered range `-1e50..=1e50`. No model or host effect changes first.
    pub fn commit_width_height_ratio(
        &mut self,
        effects: &mut impl BorderMarginEffects,
    ) -> Result<(), MarginEditError> {
        let ratio = parse_float_edit(&self.width_height_text)?;
        let usable_width = (self.margins.right - self.margins.left) * self.page_dimensions.width_mm;
        let normalized = usable_width / ratio / self.page_dimensions.height_mm + self.margins.top;

        self.margins.bottom = normalized;
        effects.set_active_bottom_margin(normalized);
        effects.write_page_setup_value(PAGE_SETUP_SECTION, BOTTOM_MARGIN_KEY, normalized);
        effects.propagate_margins_and_redraw(self.margins);

        Ok(())
    }
}

fn parse_float_edit(text: &str) -> Result<f64, MarginEditError> {
    let value = text
        .trim()
        .parse::<f64>()
        .map_err(|_| MarginEditError::InvalidNumber)?;

    if !(MIN_FLOAT_EDIT_VALUE..=MAX_FLOAT_EDIT_VALUE).contains(&value) {
        return Err(MarginEditError::OutOfRange);
    }

    Ok(value)
}

#[cfg(test)]
mod border_window_tests;
