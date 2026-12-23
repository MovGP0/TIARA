//! Native digital levels shared by stimulus records, PSG text and timing.
use std::fmt;
use std::str::FromStr;

/// Level codes shared by the PSG reader and writer. The two non-binary
/// states are distinct even when a particular device only accepts 0 and 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
#[repr(u8)]
pub enum PulseLevel {
    #[default]
    Low = 0,
    High = 1,
    DontCare = 2,
    HighImpedance = 3,
}

impl PulseLevel {
    pub const ALL: [Self; 4] = [Self::Low, Self::High, Self::DontCare, Self::HighImpedance];
}

// FUN_013f8440 renders the exact PSG spelling, including "Dontcare".
impl fmt::Display for PulseLevel {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Low => "Low",
            Self::High => "High",
            Self::DontCare => "Dontcare",
            Self::HighImpedance => "HighZ",
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParsePulseLevelError;

impl fmt::Display for ParsePulseLevelError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the pulse level is not Low, High, Dontcare, or HighZ")
    }
}

impl std::error::Error for ParsePulseLevelError {}

// FUN_013f8310 matches a complete, case-sensitive level token.
impl FromStr for PulseLevel {
    type Err = ParsePulseLevelError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "Low" => Ok(Self::Low),
            "High" => Ok(Self::High),
            "Dontcare" => Ok(Self::DontCare),
            "HighZ" => Ok(Self::HighImpedance),
            _ => Err(ParsePulseLevelError),
        }
    }
}

impl TryFrom<u8> for PulseLevel {
    type Error = ParsePulseLevelError;

    fn try_from(code: u8) -> Result<Self, Self::Error> {
        Self::ALL
            .get(usize::from(code))
            .copied()
            .ok_or(ParsePulseLevelError)
    }
}

impl From<bool> for PulseLevel {
    fn from(high: bool) -> Self {
        if high { Self::High } else { Self::Low }
    }
}
