use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VideoStandard {
    Ntsc,
    Pal,
    P480,
    P576,
    P720,
    P1080,
    I1080,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum VideoSync {
    All,
    Line,
    Odd,
    Even,
}

impl VideoStandard {
    const fn lines(self) -> u16 {
        match self {
            Self::Ntsc | Self::P480 => 525,
            Self::Pal | Self::P576 => 625,
            Self::P720 => 750,
            Self::P1080 | Self::I1080 => 1125,
        }
    }
    fn period(self, rate: u16) -> f64 {
        let fields = if self == Self::I1080 { 2.0 } else { 1.0 };
        fields * 1e12 / (f64::from(self.lines()) * f64::from(rate))
    }
    pub(super) fn validate(
        self,
        rate: u16,
        sync: VideoSync,
        line: u16,
        dt: f64,
    ) -> Result<(), String> {
        let valid = match self {
            Self::Ntsc => rate == 30,
            Self::Pal => rate == 25,
            Self::P480 => rate == 60,
            Self::P576 => rate == 50,
            Self::P720 | Self::P1080 => matches!(rate, 24 | 25 | 30 | 50 | 60),
            Self::I1080 => matches!(rate, 50 | 60),
        };
        if !valid
            || !(1..=self.lines()).contains(&line)
            || (matches!(sync, VideoSync::Odd | VideoSync::Even)
                && !matches!(self, Self::Ntsc | Self::Pal))
        {
            return Err("Invalid video standard, field or scan line".into());
        }
        if dt * 32.0 > self.period(rate) {
            return Err("Video sync requires at least 32 samples per line".into());
        }
        Ok(())
    }
}

#[derive(Default, Debug, Clone)]
pub(super) struct Sync {
    horizontal: Option<f64>,
    vertical: Option<(f64, bool)>,
    broad: Option<f64>,
}

// Simulated composite sync: narrow horizontal pulses and broad vertical
// pulses. A field starts in phase or half a line out of phase relative to
// the last locked horizontal pulse. A lone edge cannot establish sync.
impl Sync {
    pub(super) fn pulse(
        &mut self,
        standard: VideoStandard,
        rate: u16,
        sync: VideoSync,
        line: u16,
        begin: f64,
        end: f64,
    ) -> Option<f64> {
        let period = standard.period(rate);
        let width = (end - begin) / period;
        if (0.28..=0.56).contains(&width) {
            let previous = self.broad.replace(begin);
            let last = self.horizontal?;
            if previous.is_some_and(|p| begin - p < period * 1.5) {
                return None;
            }
            let delta = (begin - last) / period;
            if !(0.42..=6.1).contains(&delta) {
                self.vertical = None;
                return None;
            }
            let even = (delta.fract() - 0.5).abs() < 0.1;
            if !even && (delta - delta.round()).abs() > 0.1 {
                return None;
            }
            self.vertical = Some((begin, even));
            let first = if even {
                standard.lines().div_ceil(2) + 1
            } else {
                1
            };
            return match sync {
                VideoSync::Even if even => Some(end),
                VideoSync::Odd if !even => Some(end),
                VideoSync::Line if line == first => Some(end),
                _ => None,
            };
        }
        if !(0.025..=0.15).contains(&width) {
            return None;
        }
        let last = self.horizontal.replace(begin)?;
        let gap = (begin - last) / period;
        if (gap - 1.0).abs() > 0.1 {
            if !(0.4..=0.6).contains(&gap) && self.broad.is_none_or(|b| begin - b > period * 6.0) {
                self.vertical = None;
            }
            return None;
        }
        if sync == VideoSync::All {
            return Some(end);
        }
        let (origin, even) = self.vertical?;
        let first = if even {
            standard.lines().div_ceil(2) + 1
        } else {
            1
        };
        let position = (begin - origin) / period + f64::from(first);
        (sync == VideoSync::Line && (position - f64::from(line)).abs() < 0.15).then_some(end)
    }
}
