//! Lossless absolute picoseconds for sparse DC bench measurements.
//! Existing JSON numbers remain readable. Values beyond JavaScript's
//! consecutive integer range travel as canonical decimal strings.
use serde::{Deserialize, Serialize, Serializer};

/// One million seconds leaves room for adding intervals without overflowing.
pub const LAST_TICK: u64 = 1_000_000_000_000_000_000;

/// Convert configured durations only. Accumulate and subtract ticks as integers.
///
/// # Errors
/// Rejects negative, nonfinite or out-of-range durations.
pub fn picoseconds(seconds: f64) -> Result<u64, String> {
    if !(0.0..=1_000_000.0).contains(&seconds) {
        return Err("DC duration must be between 0 and 1000000 seconds".into());
    }
    if let Ok(ticks) = super::picoseconds(seconds) {
        return Ok(ticks);
    }
    // For longer settings recover the shortest round-tripping decimal.
    // Multiplying a large f64 by 1e12 could move a decimal boundary by
    // many ticks, even for an entry as simple as 99999.1 s.
    let decimal = seconds.to_string();
    let (whole, fraction) = decimal.split_once('.').unwrap_or((&decimal, ""));
    let ticks = format!("{whole}{fraction:0<12}");
    ticks.parse().map_err(|_| "Invalid DC duration".into())
}

#[derive(Serialize, Deserialize)]
#[serde(untagged)]
enum Timestamp {
    Short(u64),
    Long(String),
}

impl Timestamp {
    fn new(tick: u64) -> Self {
        if tick <= super::LAST_TICK {
            Self::Short(tick)
        } else {
            Self::Long(tick.to_string())
        }
    }

    fn checked(self) -> Result<u64, &'static str> {
        match self {
            Self::Short(tick) if tick <= super::LAST_TICK => Ok(tick),
            Self::Long(s)
                if s.len() <= 19
                    && (s == "0" || !s.starts_with('0'))
                    && s.bytes().all(|b| b.is_ascii_digit()) =>
            {
                s.parse::<u64>()
                    .ok()
                    .filter(|&t| t <= LAST_TICK)
                    .ok_or("Tick outside DC range")
            }
            _ => Err("Use a safe integer or a decimal picosecond string"),
        }
    }
}

/// Serde adapter for an absolute DC timestamp.
///
/// # Errors
/// Forwards serialization failures.
#[allow(
    clippy::trivially_copy_pass_by_ref,
    reason = "Serde field adapter signature"
)]
pub fn serialize<S: Serializer>(tick: &u64, serializer: S) -> Result<S::Ok, S::Error> {
    Timestamp::new(*tick).serialize(serializer)
}

/// Serde adapter for an optional DC timestamp.
///
/// # Errors
/// Forwards serialization failures.
#[allow(clippy::ref_option, reason = "Serde field adapter signature")]
pub fn serialize_optional<S: Serializer>(
    tick: &Option<u64>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    tick.map(Timestamp::new).serialize(serializer)
}

/// Parse one exact tick.
///
/// # Errors
/// Rejects lossy JSON numbers and noncanonical or out-of-range strings.
pub fn deserialize<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<u64, D::Error> {
    Timestamp::deserialize(deserializer)?
        .checked()
        .map_err(serde::de::Error::custom)
}

/// Parse a read request without converting any integer through binary64.
///
/// # Errors
/// Invalid entries fail the entire batch before scheduling it.
pub fn deserialize_batch<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<u64>, D::Error> {
    Vec::<Timestamp>::deserialize(deserializer)?
        .into_iter()
        .map(|t| t.checked().map_err(serde::de::Error::custom))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn converts_durations_without_multiplying_long_decimal_values() -> Result<(), String> {
        for (seconds, ticks) in [
            (0., 0),
            (1e-12, 1),
            (1.6e-12, 2),
            (99999., 99_999_000_000_000_000),
            (99999.1, 99_999_100_000_000_000),
            (288_000., 288_000_000_000_000_000),
            (1e6, LAST_TICK),
        ] {
            assert_eq!(picoseconds(seconds)?, ticks);
        }
        for seconds in [-1e-15, f64::NAN, f64::INFINITY, 1_000_001.] {
            assert!(picoseconds(seconds).is_err());
        }
        Ok(())
    }

    #[test]
    fn adjacent_ticks_round_trip_at_the_json_boundary() -> Result<(), serde_json::Error> {
        let edge = super::super::LAST_TICK;
        for tick in [edge - 1, edge, edge + 1, edge + 2, LAST_TICK] {
            let value = serde_json::to_value(Timestamp::new(tick))?;
            assert_eq!(value.is_string(), tick > edge);
            assert_eq!(deserialize(value)?, tick);
        }
        Ok(())
    }
}
