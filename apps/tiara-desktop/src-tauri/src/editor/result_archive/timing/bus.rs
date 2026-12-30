//! Sample only at actual member transitions. Keep the provider's bit order
//! independent of the reversed word shown by the timing viewer.
use super::{DigitalState, NewDigitalSamples, TimingResult, seconds, state, tdr, timing};
use std::io::{self, Error, ErrorKind};

pub(super) struct Trace {
    members: Vec<String>,
    transitions: Vec<tdr::DigitalBusTransition>,
}

impl Trace {
    pub(super) fn new(result: &TimingResult, group: &timing::Bus) -> io::Result<Self> {
        if !(1..=100).contains(&group.members.len()) {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                format!("{} has an unsupported bus width", group.name),
            ));
        }
        let mut streams = Vec::new();
        let mut members = Vec::new();
        for (name, net) in &group.members {
            let edges = result
                .nets
                .get(net)
                .filter(|edges| !edges.is_empty())
                .ok_or_else(|| {
                    Error::new(
                        ErrorKind::InvalidInput,
                        format!(
                            "{} member {name} has no transitions for net {net}",
                            group.name
                        ),
                    )
                })?;
            streams.push(edges.as_slice());
            members.push(name.clone());
        }
        let mut states = vec![DigitalState::Unavailable; streams.len()];
        let mut transitions = Vec::new();
        while let Some(tick) = streams
            .iter()
            .filter_map(|s| s.first().map(|edge| edge.at_ps))
            .min()
        {
            // Different bits switching together form one word. Consume at
            // most one event per bit so repeated same-tick states survive.
            for (stream, level) in streams.iter_mut().zip(&mut states) {
                if let Some((edge, rest)) = stream.split_first()
                    && edge.at_ps == tick
                {
                    *level = state(edge.level);
                    *stream = rest;
                }
            }
            transitions.push(tdr::DigitalBusTransition {
                time: seconds(tick),
                states: states.clone(),
            });
        }
        Ok(Self {
            members,
            transitions,
        })
    }

    pub(super) fn samples(&self) -> NewDigitalSamples<'_> {
        NewDigitalSamples::Bus {
            members: &self.members,
            // The default native display shows every bit. Edits to the
            // checked members belong to the curve, never to the raw data.
            selector: b"",
            transitions: &self.transitions,
        }
    }
}
