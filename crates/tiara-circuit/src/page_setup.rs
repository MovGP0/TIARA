//! What a printed sheet is laid out on.
//!
//! `File > Page Setup...` chooses the paper, the way round it is, and how
//! much of it is left blank at the edges. The original hands that to
//! Windows' own page dialog; the port keeps it itself, because it has to
//! draw the page as well as print it and the two have to agree.
//!
//! Everything is in millimetres, which is what paper is measured in
//! everywhere the sizes below come from, and turned into the units a drawing
//! needs only when something is drawn.

use serde::{Deserialize, Serialize};

/// How many of a drawing's units make one millimetre.
///
/// A drawing is written in points, as every printable document is: seventy
/// two to the inch, and twenty five point four millimetres to the inch.
pub const UNITS_PER_MM: f32 = 72.0 / 25.4;

/// A size of paper, by the name people ask for it by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Paper {
    /// 210 by 297 millimetres, which is what most of the world prints on.
    #[default]
    A4,
    /// 297 by 420.
    A3,
    /// 148 by 210.
    A5,
    /// 216 by 279, which is what North America prints on.
    Letter,
    /// 216 by 356.
    Legal,
    /// 279 by 432.
    Tabloid,
}

impl Paper {
    /// Every size, in the order a list should offer them.
    pub const ALL: [Self; 6] = [
        Self::A4,
        Self::A3,
        Self::A5,
        Self::Letter,
        Self::Legal,
        Self::Tabloid,
    ];

    /// What it is called.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::A4 => "A4",
            Self::A3 => "A3",
            Self::A5 => "A5",
            Self::Letter => "Letter",
            Self::Legal => "Legal",
            Self::Tabloid => "Tabloid",
        }
    }

    /// How wide and tall it is in millimetres, the short way up.
    #[must_use]
    pub const fn size(self) -> (f32, f32) {
        match self {
            Self::A4 => (210.0, 297.0),
            Self::A3 => (297.0, 420.0),
            Self::A5 => (148.0, 210.0),
            Self::Letter => (215.9, 279.4),
            Self::Legal => (215.9, 355.6),
            Self::Tabloid => (279.4, 431.8),
        }
    }

    /// The size by its name, where the name is one of these.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|paper| paper.name().eq_ignore_ascii_case(name))
    }
}

/// Which way round the paper goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Orientation {
    /// Taller than it is wide.
    #[default]
    Portrait,
    /// Wider than it is tall, which is how most circuits go on.
    Landscape,
}

impl Orientation {
    /// Both, in the order a pair of buttons should offer them.
    pub const ALL: [Self; 2] = [Self::Portrait, Self::Landscape];

    /// What it is called.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Portrait => "Portrait",
            Self::Landscape => "Landscape",
        }
    }
}

/// How much of each edge is left blank, in millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Margins {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl Default for Margins {
    fn default() -> Self {
        // Ten millimetres all round, which every printer can manage and
        // which is what a schematic wants: enough to hold, not so much that
        // the circuit shrinks.
        Self {
            left: 10.0,
            top: 10.0,
            right: 10.0,
            bottom: 10.0,
        }
    }
}

/// The page a circuit is printed on.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct PageSetup {
    pub paper: Paper,
    pub orientation: Orientation,
    pub margins: Margins,
}

impl PageSetup {
    /// How wide and tall the page is in millimetres, the way round it is
    /// set.
    #[must_use]
    pub const fn size(&self) -> (f32, f32) {
        let (across, down) = self.paper.size();
        match self.orientation {
            Orientation::Portrait => (across, down),
            Orientation::Landscape => (down, across),
        }
    }

    /// The part of the page that may be drawn on, in millimetres: where it
    /// starts and how big it is.
    ///
    /// Margins wider than the paper would leave nothing, so what is left is
    /// never less than nothing.
    #[must_use]
    pub fn printable(&self) -> (f32, f32, f32, f32) {
        let (across, down) = self.size();
        let width = (across - self.margins.left - self.margins.right).max(0.0);
        let height = (down - self.margins.top - self.margins.bottom).max(0.0);
        (self.margins.left, self.margins.top, width, height)
    }

    /// How wide and tall the page is in drawing units.
    #[must_use]
    pub fn size_in_units(&self) -> (f32, f32) {
        let (across, down) = self.size();
        (across * UNITS_PER_MM, down * UNITS_PER_MM)
    }
}

#[cfg(test)]
#[path = "page_setup_tests.rs"]
mod page_setup_tests;
