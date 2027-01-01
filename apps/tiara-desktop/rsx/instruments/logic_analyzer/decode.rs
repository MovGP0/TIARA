use super::{
    parallel::{Config, Word},
    timing::{Level, Transition},
};
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
pub fn parallel_events(channels: &str, config: &str) -> Result<String, JsError> {
    let channels: Vec<Vec<Transition>> = serde_json::from_str(channels)?;
    let config: Config = serde_json::from_str(config)?;
    Ok(serde_json::to_string(&config.decode(&channels))?)
}

fn ticks(data: &[&[Transition]], clock: Option<&[Transition]>, falling: bool) -> Vec<f64> {
    if let Some(clock) = clock {
        return clock
            .windows(2)
            .filter_map(|pair| {
                let transition = (pair[0].level, pair[1].level, falling);
                matches!(
                    transition,
                    (Level::High, Level::Low, true) | (Level::Low, Level::High, false)
                )
                .then_some(pair[1].at_ps)
            })
            .collect();
    }
    let mut times: Vec<_> = data
        .iter()
        .flat_map(|lane| lane.iter().map(|edge| edge.at_ps))
        .collect();
    times.sort_unstable_by(f64::total_cmp);
    times.dedup();
    times
}

fn display(bits: &str, radix: u8) -> String {
    if radix == 2 {
        return bits.to_owned();
    }
    let Ok(value) = u16::from_str_radix(bits, 2) else {
        return bits.to_owned();
    };
    match radix {
        8 => format!("{value:o}"),
        10 => value.to_string(),
        _ => format!("{value:X}"),
    }
}

impl Config {
    pub(super) fn decode(&self, channels: &[Vec<Transition>]) -> Vec<Word> {
        let lane = |index: usize| channels.get(index).map_or(&[][..], Vec::as_slice);
        let mut data: Vec<_> = self.lanes.iter().copied().map(lane).collect();
        if data.iter().any(|edges| edges.is_empty()) {
            return vec![];
        }
        if !self.msb_first {
            data.reverse();
        }
        ticks(&data, self.clock.map(lane), self.falling)
            .into_iter()
            .map(|at_ps| {
                let bits: String = data
                    .iter_mut()
                    .map(|edges| {
                        // All changes at the same clock tick settle before sampling the word.
                        while edges.len() > 1 && edges[1].at_ps <= at_ps {
                            *edges = &edges[1..];
                        }
                        match edges[0].level {
                            Level::High => {
                                if self.inverted {
                                    '0'
                                } else {
                                    '1'
                                }
                            }
                            Level::Low => {
                                if self.inverted {
                                    '1'
                                } else {
                                    '0'
                                }
                            }
                            Level::DontCare => 'X',
                            Level::HighImpedance => 'Z',
                        }
                    })
                    .collect();
                let value = display(&bits, self.radix);
                Word { at_ps, bits, value }
            })
            .collect()
    }
}
