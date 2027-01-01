#[cfg(target_arch = "wasm32")]
mod controls;
#[cfg(target_arch = "wasm32")]
pub(crate) use controls::*;
use serde::Deserialize;
#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Mode {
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

    pub(crate) const fn ac(self) -> bool {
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
}

impl Statistics {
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
    fn held_statistics_keep_their_count() {
        let stats = Statistics {
            selected: Statistic::Average,
            count: 1,
        };
        assert_eq!(stats.caption(true), "AVG · 1 reading · Paused");
    }
}
