#[cfg(target_arch = "wasm32")]
mod controls;
#[cfg(target_arch = "wasm32")]
pub use controls::*;
use serde::Deserialize;
#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Mode {
    Dc,
    AcRms,
    TotalRms,
    Frequency,
}

impl Mode {
    const fn title(self) -> &'static str {
        match self {
            Self::Dc => "DC",
            Self::AcRms => "AC RMS",
            Self::TotalRms => "AC + DC RMS",
            Self::Frequency => "Frequency",
        }
    }

    pub const fn ac(self) -> bool {
        matches!(self, Self::AcRms | Self::Frequency)
    }
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Statistic {
    Maximum,
    Minimum,
    Average,
    Present,
}

#[derive(Deserialize)]
struct Statistics {
    selected: Statistic,
    count: u64,
    minimum: f64,
    maximum: f64,
    average: f64,
}

impl Statistics {
    const fn value(&self, present: Option<f64>) -> Option<f64> {
        match self.selected {
            Statistic::Maximum => Some(self.maximum),
            Statistic::Minimum => Some(self.minimum),
            Statistic::Average => Some(self.average),
            Statistic::Present => present,
        }
    }

    fn caption(&self, held: bool) -> String {
        let name = match self.selected {
            Statistic::Maximum => "MAX",
            Statistic::Minimum => "MIN",
            Statistic::Average => "AVG",
            Statistic::Present => "Present",
        };
        let suffix = if self.count == 1 { "" } else { "s" };
        let paused = if held { " · Paused" } else { "" };
        format!("{name} · {} reading{suffix}{paused}", self.count)
    }
}

#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
enum Measurement {
    Open,
    Waiting,
    Frequency {
        hertz: f64,
    },
    Value {
        #[serde(alias = "amperes", rename = "volts")]
        amount: f64,
    },
}

impl Measurement {
    const fn value(&self) -> Option<f64> {
        match *self {
            Self::Open | Self::Waiting => None,
            Self::Frequency { hertz } => Some(hertz),
            Self::Value { amount } => Some(amount),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counter_only_in_ac_modes() -> Result<(), serde_json::Error> {
        for (wire, title, ac) in [
            ("dc", "DC", false),
            ("acRms", "AC RMS", true),
            ("totalRms", "AC + DC RMS", false),
            ("frequency", "Frequency", true),
        ] {
            let mode: Mode = serde_json::from_value(serde_json::json!(wire))?;
            assert_eq!(mode.title(), title);
            assert_eq!(mode.ac(), ac);
        }
        Ok(())
    }

    #[test]
    fn sample_contract() -> Result<(), serde_json::Error> {
        for (wire, expected) in [
            (r#"{"type":"value","volts":-1.0}"#, Some(-1.0)),
            (r#"{"type":"value","amperes":0.0}"#, Some(0.0)),
            (r#"{"type":"frequency","hertz":50}"#, Some(50.0)),
            (r#"{"type":"waiting"}"#, None),
            (r#"{"type":"open"}"#, None),
        ] {
            let item: Measurement = serde_json::from_str(wire)?;
            assert_eq!(item.value(), expected);
        }
        Ok(())
    }

    #[test]
    fn held_statistics_keep_their_count() {
        let stats = Statistics {
            selected: Statistic::Average,
            count: 1,
            minimum: 1.0,
            maximum: 3.0,
            average: 2.0,
        };
        assert_eq!(stats.value(Some(3.0)), Some(2.0));
        assert_eq!(stats.caption(true), "AVG · 1 reading · Paused");
    }
}
