//! Single-tool `LinuxCNC` profile. Absolute work coordinates, board surface
//! Z=0, preselected cutter and work offset. This does not set up a machine,
//! plan isolation paths, check travel limits or determine suitable feeds.
use super::{Document, invalid};
use std::io::{self, Write};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Units {
    Millimetres,
    Inches,
}

impl Units {
    #[must_use]
    pub const fn mm(self) -> f64 {
        match self {
            Self::Millimetres => 1.0,
            Self::Inches => 25.4,
        }
    }
}

/// All distances and feed rates use the selected unit and minutes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Setup {
    pub units: Units,
    pub tool_diameter: f64,
    pub clearance_z: f64,
    pub cut_z: f64,
    pub plunge_feed: f64,
    pub cut_feed: f64,
    pub spindle_rpm: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cut {
    pub start: [f64; 2],
    /// A drill hit has no lateral motion.
    pub end: Option<[f64; 2]>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Job {
    pub setup: Setup,
    pub cuts: Vec<Cut>,
}

fn finite(n: f64) -> bool {
    n.is_finite() && (n == 0.0 || (1e-9..=1e7).contains(&n.abs()))
}

impl Job {
    /// # Errors
    /// Requires explicit, representable settings and at least one operation.
    pub fn validate(&self) -> io::Result<()> {
        let s = self.setup;
        if s.spindle_rpm == 0
            || ![
                s.tool_diameter,
                s.clearance_z,
                -s.cut_z,
                s.plunge_feed,
                s.cut_feed,
            ]
            .into_iter()
            .all(|n| n > 0.0 && finite(n))
        {
            return Err(invalid(
                "Expected a positive clearance, diameter, feeds, RPM and a negative cutting Z",
            ));
        }
        if self.cuts.is_empty() || self.cuts.len() > 75_000 {
            return Err(invalid("Invalid number of milling operations"));
        }
        for cut in &self.cuts {
            if cut.end == Some(cut.start)
                || !cut
                    .start
                    .into_iter()
                    .chain(cut.end.into_iter().flatten())
                    .all(finite)
            {
                return Err(invalid("Invalid milling path"));
            }
        }
        Ok(())
    }

    pub(super) fn encode(&self) -> io::Result<String> {
        self.validate()?;
        let mut out = Vec::new();
        let s = self.setup;
        writeln!(out, "(TIARA MILL 1 D{} F{})", s.tool_diameter, s.cut_feed)?;
        writeln!(
            out,
            "{}",
            match s.units {
                Units::Millimetres => "G21",
                Units::Inches => "G20",
            }
        )?;
        writeln!(out, "G17 G90 G94 G40 G80 G97 G61.1")?;
        writeln!(out, "G0 Z{}", s.clearance_z)?;
        writeln!(out, "M3 S{}", s.spindle_rpm)?;
        for cut in &self.cuts {
            writeln!(out, "G0 X{} Y{}", cut.start[0], cut.start[1])?;
            writeln!(out, "G1 Z{} F{}", s.cut_z, s.plunge_feed)?;
            if let Some([x, y]) = cut.end {
                writeln!(out, "G1 X{x} Y{y} F{}", s.cut_feed)?;
            }
            writeln!(out, "G0 Z{}", s.clearance_z)?;
        }
        out.extend(b"M5\nM2\n");
        String::from_utf8(out).map_err(io::Error::other)
    }
}

fn number(word: &str, letter: char) -> io::Result<f64> {
    word.strip_prefix(letter)
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| invalid("Invalid milling word"))
}

fn xy(words: &[&str]) -> io::Result<[f64; 2]> {
    let [_, x, y, ..] = words else {
        return Err(invalid("Expected an XY position"));
    };
    Ok([number(x, 'X')?, number(y, 'Y')?])
}

impl Document {
    /// Decode the explicit TIARA profile only. Other programs remain
    /// available through the general block parser. Never guess modal state.
    /// # Errors
    /// Reports other dialects, incomplete paths or unexpected instructions.
    pub fn job(&self) -> io::Result<Job> {
        let mut lines = self.source().lines();
        let err = || invalid("Expected TIARA milling profile 1");
        let header = lines
            .next()
            .and_then(|s| s.strip_prefix("(TIARA MILL 1 "))
            .and_then(|s| s.strip_suffix(')'))
            .ok_or_else(err)?;
        let (tool, feed) = header.split_once(' ').ok_or_else(err)?;
        let units = match lines.next() {
            Some("G20") => Units::Inches,
            Some("G21") => Units::Millimetres,
            _ => return Err(err()),
        };
        if lines.next() != Some("G17 G90 G94 G40 G80 G97 G61.1") {
            return Err(err());
        }
        let retract = lines.next().ok_or_else(err)?;
        let clearance_z = number(retract.strip_prefix("G0 ").ok_or_else(err)?, 'Z')?;
        let spindle_rpm = lines
            .next()
            .and_then(|l| l.strip_prefix("M3 S"))
            .and_then(|v| v.parse().ok())
            .ok_or_else(err)?;
        let mut cuts = Vec::new();
        let mut plunge = None;
        loop {
            let line = lines.next().ok_or_else(err)?;
            if line == "M5" {
                break;
            }
            let start = xy(&line.split_ascii_whitespace().collect::<Vec<_>>())?;
            let down = lines.next().ok_or_else(err)?;
            let (z, f) = down
                .strip_prefix("G1 ")
                .and_then(|l| l.split_once(' '))
                .ok_or_else(err)?;
            plunge = Some((number(z, 'Z')?, number(f, 'F')?));
            let next = lines.next().ok_or_else(err)?;
            let end = if next == retract {
                None
            } else {
                if lines.next() != Some(retract) {
                    return Err(err());
                }
                Some(xy(&next.split_ascii_whitespace().collect::<Vec<_>>())?)
            };
            cuts.push(Cut { start, end });
        }
        let (cut_z, plunge_feed) = plunge.ok_or_else(err)?;
        let setup = Setup {
            units,
            tool_diameter: number(tool, 'D')?,
            cut_feed: number(feed, 'F')?,
            spindle_rpm,
            clearance_z,
            cut_z,
            plunge_feed,
        };
        let job = Job { setup, cuts };
        // Compare every command and word, including all repeated feeds, modes,
        // retracts and the end marker. Do not lose precision through f32.
        if !job.encode()?.lines().eq(self.source().lines()) {
            return Err(err());
        }
        Ok(job)
    }
}
