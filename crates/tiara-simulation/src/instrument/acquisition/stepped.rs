use super::{Connection, MAX_SOURCE_STEPS};
use crate::instrument::DcElement;
use std::collections::BTreeSet;

/// One fixed pair of leads. Each entry holds until the next absolute tick.
/// A released lead draws zero current and leaves the circuit to set its voltage.
#[derive(Debug)]
pub struct SteppedVoltage {
    pub connection: Connection,
    pub levels: Vec<(u64, Option<f64>)>,
}

impl SteppedVoltage {
    pub(super) fn at(&self, tick: u64) -> DcElement {
        let i = self.levels.partition_point(|(at, _)| *at <= tick);
        self.levels[i - 1]
            .1
            .map_or(DcElement::Amperes(0.), DcElement::Volts)
    }
}

pub(super) fn breakpoints(
    held: &[SteppedVoltage],
    start: u64,
    end: u64,
) -> Result<Vec<u64>, String> {
    let mut stops = BTreeSet::new();
    for source in held {
        if source.levels.first().is_none_or(|(t, _)| *t != start)
            || source.levels.windows(2).any(|p| p[0].0 >= p[1].0)
            || source
                .levels
                .iter()
                .any(|(t, v)| *t > end || v.is_some_and(|x| !x.is_finite()))
        {
            return Err("Invalid stepped voltage schedule".into());
        }
        for &(edge, _) in source.levels.iter().skip(1) {
            if edge - 1 > start {
                stops.insert(edge - 1);
            }
            stops.insert(edge);
            if stops.len() as u64 > MAX_SOURCE_STEPS {
                return Err("Too many voltage edges. Reduce the observation window".into());
            }
        }
    }
    Ok(stops.into_iter().collect())
}
