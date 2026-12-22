//! Telling the range controls what the numbers in them are measured in.
//!
//! The same three controls serve every kind of analysis, so what they are
//! labelled with has to be settled each time rather than drawn once. The unit
//! is not stored anywhere: it is asked of the analysis and written onto the
//! labels, which is why a kind of analysis nobody thought of leaves the labels
//! saying whatever the last one did.

/// What the range check says before its unit is added.
///
/// Part of Ghidra function `FUN_01306720` at `0x01306720`.
pub const LOCAL_RANGE_CAPTION: &str = "Use local range";

/// What an axis is measured in.
///
/// Part of Ghidra function `FUN_01306720` at `0x01306720`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AxisUnit {
    /// Recovered mode 0: seconds, as a transient analysis measures.
    Time,
    /// Recovered mode 1: volts or amps, without saying which.
    Level,
    /// Recovered mode 2: hertz.
    Frequency,
}

impl AxisUnit {
    /// Which unit a recovered mode means, where it means one.
    ///
    /// Part of Ghidra function `FUN_01306720` at `0x01306720`.
    ///
    /// Only three modes are answered. Any other leaves every label as it was,
    /// which is not the same as clearing them: the labels keep whatever the
    /// last analysis put there.
    #[must_use]
    pub const fn from_mode(mode: i32) -> Option<Self> {
        match mode {
            0 => Some(Self::Time),
            1 => Some(Self::Level),
            2 => Some(Self::Frequency),
            _ => None,
        }
    }

    /// What is written on its own beside the range boxes.
    ///
    /// The volts-or-amps and hertz labels survived as literals. The seconds
    /// one is an untyped constant that did not, and is written here the way
    /// the other two are written — which the suffix the same branch appends
    /// agrees with.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Time => "[s]",
            Self::Level => "[V|A]",
            Self::Frequency => "[Hz]",
        }
    }

    /// What is added to the end of the range check's caption.
    ///
    /// The same label with a space in front, so the caption reads as a
    /// sentence rather than as two things pushed together.
    #[must_use]
    pub const fn caption_suffix(self) -> &'static str {
        match self {
            Self::Time => " [s]",
            Self::Level => " [V|A]",
            Self::Frequency => " [Hz]",
        }
    }
}

/// Implements part of Ghidra function `FUN_01306720` at `0x01306720`.
///
/// What the range check reads for one kind of analysis.
///
/// The caption is set to the plain text first and the unit appended to
/// whatever is then there — read back off the control rather than built from
/// the constant — so a caption something else has changed in between comes
/// back with the unit on the end of that instead.
#[must_use]
pub fn range_caption(unit: AxisUnit) -> String {
    format!("{LOCAL_RANGE_CAPTION}{}", unit.caption_suffix())
}

/// The three controls the units are written onto.
///
/// Part of Ghidra function `FUN_01306720` at `0x01306720`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RangeControl {
    /// The range check itself, at offset `0x898`.
    Check,
    /// The label beside the lower bound, at `0x868`.
    Lower,
    /// The label beside the upper bound, at `0x870`.
    Upper,
}

impl RangeControl {
    /// All three, in the order they are written to and refreshed.
    pub const ALL: [Self; 3] = [Self::Check, Self::Lower, Self::Upper];
}

/// What labelling the range controls needs of the window.
///
/// Part of Ghidra function `FUN_01306720` at `0x01306720`.
pub trait RangeUnitHost {
    /// Which of the recovered modes the analysis is.
    fn analysis_mode(&mut self) -> i32;

    /// Puts a caption on one control.
    fn set_caption(&mut self, control: RangeControl, text: &str);

    /// Reads one back.
    fn caption(&self, control: RangeControl) -> String;

    /// Makes one control take account of what it now says.
    fn refresh(&mut self, control: RangeControl);
}

/// Implements Ghidra function `FUN_01306720` at `0x01306720`.
///
/// Labels the range controls for whatever analysis is being run.
///
/// The mode is asked for once per branch rather than once in total — three
/// times over before the third is reached — which costs nothing while the
/// answer is settled and would matter if it were not.
///
/// Every control is refreshed at the end whether or not anything was written
/// to it, so a mode that matched nothing still redraws all three.
pub fn label_range_controls<Host: RangeUnitHost>(host: &mut Host) {
    host.set_caption(RangeControl::Check, LOCAL_RANGE_CAPTION);

    if let Some(unit) = AxisUnit::from_mode(host.analysis_mode()) {
        let caption = format!(
            "{}{}",
            host.caption(RangeControl::Check),
            unit.caption_suffix()
        );
        host.set_caption(RangeControl::Check, &caption);
        host.set_caption(RangeControl::Lower, unit.label());
        host.set_caption(RangeControl::Upper, unit.label());
    }

    for control in RangeControl::ALL {
        host.refresh(control);
    }
}

#[cfg(test)]
#[path = "range_axis_units_tests.rs"]
mod range_axis_units_tests;
