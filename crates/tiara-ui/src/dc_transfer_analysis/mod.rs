//! `Analysis > DC Analysis > DC Transfer Characteristic...`
//!
//! The dialog that says which source to sweep and between what values. Its
//! fields are the ones the recovered resource carries: the frame holds two
//! tabs, `Main sweep` and `Nested sweep`, each with a start, an end, a
//! number of points, an input to sweep and a sweep type, and the main one
//! also offers a hysteresis run.
//!
//! This is what `.DC` is written from - see
//! [`tiara_core::spice_netlist::Analysis::DcSweep`]. SPICE takes a step
//! rather than a count, so the count is turned into one across the range;
//! that is arithmetic on what the dialog holds and not a choice of its own.
//!
//! A logical request preserves both source ranges and the nested spacing.
//! The core runs one ordinary main sweep per nested value and labels every
//! resulting curve by that value. A logarithmic nested schedule is not
//! misrepresented as one linear SPICE directive.

use iced::widget::{Space, button, checkbox, column, pick_list, radio, row, text, text_input};
use iced::{Element, Length};

/// What the title bar says.
pub const TITLE: &str = "DC Transfer Characteristic";
/// No verified desktop capture is available for this surface yet.
pub const SCREENSHOT: &str = "";
/// The explicit choice that disables nesting without deleting its range.
pub const NO_NESTED_INPUT: &str = "(No nested sweep)";

/// The resource the controls were read from.
pub const FORM_RESOURCE: &str = "DCTransferDlg";

/// The handler behind OK.
pub const ORIGINAL_FUNCTION: Option<&str> = Some("012b32d0");

/// What the two tabs are called.
pub const TABS: [&str; 2] = ["Main sweep", "Nested sweep"];

/// How the sweep is spaced, as the resource offers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SweepType {
    /// Evenly spaced, which is what a DC transfer curve wants and what the
    /// resource starts on.
    #[default]
    Linear,
    /// Equal ratios between nested values. Main logarithmic execution is pending.
    Logarithmic,
}

impl SweepType {
    /// The two, in the order the radio group lists them.
    pub const ALL: [Self; 2] = [Self::Linear, Self::Logarithmic];

    /// What the resource calls it, ampersand removed.
    #[must_use]
    pub const fn caption(self) -> &'static str {
        match self {
            Self::Linear => "Linear",
            Self::Logarithmic => "Logarithmic",
        }
    }
}

/// One tab's worth of sweep.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sweep {
    pub start: String,
    pub end: String,
    pub points: String,
    pub input: String,
    pub sweep_type: SweepType,
}

impl Default for Sweep {
    fn default() -> Self {
        Self {
            start: "0".to_owned(),
            end: "5".to_owned(),
            points: "100".to_owned(),
            input: String::new(),
            sweep_type: SweepType::default(),
        }
    }
}

impl Sweep {
    fn validated_fields(
        &self,
        name: &str,
        sources: &[String],
    ) -> Result<(String, f64, f64, usize), String> {
        let matching: Vec<_> = sources
            .iter()
            .filter(|source| source.eq_ignore_ascii_case(self.input.trim()))
            .collect();
        if matching.len() != 1 {
            return Err(format!(
                "{name} input must name one available voltage or current source"
            ));
        }
        let read = |field: &str, value: &str| {
            tiara_core::expression::evaluate(value)
                .ok()
                .filter(|number| number.is_finite())
                .ok_or_else(|| format!("{name} {field} must be a finite number"))
        };
        let from = read("Start value", &self.start)?;
        let to = read("End value", &self.end)?;
        if from.partial_cmp(&to) == Some(std::cmp::Ordering::Equal) {
            return Err(format!(
                "{name} Start value and End value must be different"
            ));
        }
        let count = self
            .points
            .trim()
            .parse::<usize>()
            .ok()
            .filter(|count| (2..=tiara_core::dc_sweep::MAX_CASES).contains(count))
            .ok_or_else(|| {
                format!(
                    "{name} Number of points must be an integer between 2 and {}",
                    tiara_core::dc_sweep::MAX_CASES
                )
            })?;
        Ok((matching[0].clone(), from, to, count))
    }

    fn validated_range(
        &self,
        name: &str,
        sources: &[String],
    ) -> Result<(tiara_core::spice_netlist::DcSweepRange, usize), String> {
        if self.sweep_type != SweepType::Linear {
            return Err(format!(
                "{name}: logarithmic DC spacing is not supported yet"
            ));
        }
        let (source, from, to, count) = self.validated_fields(name, sources)?;
        let intervals =
            u32::try_from(count - 1).map_err(|_| format!("{name} has too many points"))?;
        let increment = (to - from) / f64::from(intervals);
        if !increment.is_finite() || increment.abs() <= 0.0 {
            return Err(format!("{name} increment cannot be represented"));
        }
        Ok((
            tiara_core::spice_netlist::DcSweepRange {
                source,
                from: from.to_string(),
                to: to.to_string(),
                step: increment.to_string(),
            },
            count,
        ))
    }

    fn validated_nested(
        &self,
        sources: &[String],
    ) -> Result<(tiara_core::dc_sweep::NestedSweep, usize), String> {
        use tiara_core::dc_sweep::{LogarithmicRange, NestedSweep};
        if self.sweep_type == SweepType::Linear {
            return self
                .validated_range("Nested sweep", sources)
                .map(|(range, count)| (NestedSweep::Linear(range), count));
        }
        let (source, from, to, points) = self.validated_fields("Nested sweep", sources)?;
        Ok((
            NestedSweep::Logarithmic(LogarithmicRange {
                source,
                from: from.to_string(),
                to: to.to_string(),
                points,
            }),
            points,
        ))
    }
}

/// The dialog.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Window {
    main: Sweep,
    nested: Sweep,
    showing: usize,
    hysteresis: bool,
    fine_dc: bool,
    /// The sources the sheet offers to sweep, for the input list.
    sources: Vec<String>,
    error: Option<String>,
}

/// What can happen in it.
#[derive(Debug, Clone)]
pub enum Message {
    TabChosen(usize),
    StartChanged(String),
    EndChanged(String),
    PointsChanged(String),
    InputChosen(String),
    SweepTypeSelected(SweepType),
    HysteresisToggled(bool),
    FineDcToggled(bool),
    Accepted,
    Cancelled,
    HelpRequested,
}

impl Window {
    /// The tab being shown, which the fields belong to.
    #[must_use]
    pub const fn showing(&self) -> usize {
        self.showing
    }

    #[must_use]
    pub const fn main(&self) -> &Sweep {
        &self.main
    }

    #[must_use]
    pub const fn nested(&self) -> &Sweep {
        &self.nested
    }

    #[must_use]
    pub const fn hysteresis(&self) -> bool {
        self.hysteresis
    }

    /// Whether the validated request includes a nested source.
    #[must_use]
    pub fn nested_is_written(&self) -> bool {
        matches!(
            self.asking(),
            Ok(tiara_core::dc_sweep::Request {
                nested: Some(_),
                ..
            })
        )
    }

    /// Offers the sources a sheet has, for the input list.
    pub fn offer_sources(&mut self, sources: Vec<String>) {
        if self.main.input.is_empty() {
            if let Some(first) = sources.first() {
                first.clone_into(&mut self.main.input);
            }
        }
        self.sources = sources;
    }

    pub(crate) fn refresh_sources(&mut self, sources: Vec<String>) {
        self.sources = sources;
    }

    pub(crate) fn set_error(&mut self, error: String) {
        self.error = Some(error);
    }

    /// What the dialog is asking a simulator for.
    /// # Errors
    ///
    /// Returns a named field error or a named unsupported option.
    pub fn asking(&self) -> Result<tiara_core::dc_sweep::Request, String> {
        use tiara_core::dc_sweep::Request;
        let (main, main_count) = self.main.validated_range("Main sweep", &self.sources)?;
        if self.hysteresis {
            return Err("Hysteresis DC runs are not supported yet".to_owned());
        }
        if self.fine_dc {
            return Err("Fine DC is not supported yet".to_owned());
        }
        if self.nested.input.is_empty() {
            let request = Request { main, nested: None };
            request.validate()?;
            return Ok(request);
        }
        let (nested, nested_count) = self.nested.validated_nested(&self.sources)?;
        if main_count
            .checked_mul(nested_count)
            .is_none_or(|count| count > tiara_core::dc_sweep::MAX_CASES)
        {
            return Err(format!(
                "The combined sweep must not exceed {} cases",
                tiara_core::dc_sweep::MAX_CASES
            ));
        }
        let request = Request {
            main,
            nested: Some(nested),
        };
        request.validate()?;
        Ok(request)
    }

    /// Whether it has been told enough to ask for anything.
    #[must_use]
    pub fn can_ask(&self) -> bool {
        self.asking().is_ok()
    }

    const fn showing_mut(&mut self) -> &mut Sweep {
        if self.showing == 0 {
            &mut self.main
        } else {
            &mut self.nested
        }
    }

    pub fn update(&mut self, message: Message) {
        self.error = None;
        match message {
            Message::TabChosen(at) => self.showing = at.min(TABS.len() - 1),
            Message::StartChanged(value) => self.showing_mut().start = value,
            Message::EndChanged(value) => self.showing_mut().end = value,
            Message::PointsChanged(value) => self.showing_mut().points = value,
            Message::InputChosen(value) => {
                self.showing_mut().input = if value == NO_NESTED_INPUT {
                    String::new()
                } else {
                    value
                }
            }
            Message::SweepTypeSelected(chosen) => self.showing_mut().sweep_type = chosen,
            Message::HysteresisToggled(on) => self.hysteresis = on,
            Message::FineDcToggled(on) => self.fine_dc = on,
            Message::Accepted | Message::Cancelled | Message::HelpRequested => {}
        }
    }

    #[must_use]
    pub fn view(&self) -> Element<'_, Message> {
        let shown = if self.showing == 0 {
            &self.main
        } else {
            &self.nested
        };

        let tabs = TABS
            .iter()
            .enumerate()
            .fold(row![].spacing(6), |laid, (at, caption)| {
                laid.push(button(text(*caption).size(12)).on_press(Message::TabChosen(at)))
            });

        let field = |caption: &'static str, value: &str, on_input: fn(String) -> Message| {
            row![
                text(caption).width(Length::Fixed(120.0)).size(12),
                text_input("", value).on_input(on_input).size(12).padding(4),
            ]
            .spacing(8)
            .align_y(iced::Alignment::Center)
        };

        let sweep = SweepType::ALL.iter().fold(
            row![text("Sweep type").size(12)].spacing(12),
            |laid, choice| {
                laid.push(radio(
                    choice.caption(),
                    *choice,
                    Some(shown.sweep_type),
                    Message::SweepTypeSelected,
                ))
            },
        );

        let mut offered = self.sources.clone();
        let chosen = if self.showing == 1 {
            offered.insert(0, NO_NESTED_INPUT.to_owned());
            Some(if shown.input.is_empty() {
                NO_NESTED_INPUT.to_owned()
            } else {
                shown.input.clone()
            })
        } else {
            (!shown.input.is_empty()).then(|| shown.input.clone())
        };
        let input = row![
            text("Input").width(Length::Fixed(120.0)).size(12),
            pick_list(offered, chosen, Message::InputChosen).text_size(12),
        ]
        .spacing(8)
        .align_y(iced::Alignment::Center);

        column![
            tabs,
            field("Start value", &shown.start, Message::StartChanged),
            field("End value", &shown.end, Message::EndChanged),
            field("Number of points", &shown.points, Message::PointsChanged),
            sweep,
            input,
            checkbox("Enable hysteresis run", self.hysteresis)
                .on_toggle(Message::HysteresisToggled)
                .size(14),
            checkbox("Enable fine DC", self.fine_dc)
                .on_toggle(Message::FineDcToggled)
                .size(14),
            Space::with_height(Length::Fixed(8.0)),
            row![
                button(text("OK").size(12)).on_press(Message::Accepted),
                button(text("Cancel").size(12)).on_press(Message::Cancelled),
                button(text("Help").size(12)).on_press(Message::HelpRequested),
            ]
            .spacing(8),
            text(self.error.as_deref().unwrap_or_default()).size(12),
        ]
        .spacing(8)
        .padding(12)
        .into()
    }
}

#[cfg(test)]
mod dc_transfer_analysis_tests;
