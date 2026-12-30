//! Reciprocal ideal transformers implement the change of basis at each end.
//! Each series chain adds W[k,i] V[i] to give the mode voltage. Its current
//! is the negative of the current entering the line. The primary currents
//! therefore sum to `Wᵀ I_mode` on the original terminals, including the return.
use super::{BoundLine, Element, LineModel};
use std::sync::Arc;
use tiara_spice::cpl::Mode;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Ports {
    pins: Arc<[String]>,
    windings: Vec<Winding>,
}

#[derive(Clone, Debug, PartialEq)]
struct Winding {
    label: String,
    output: String,
    previous: String,
    signal: usize,
    reference: usize,
    ratio: f64,
}

impl BoundLine {
    pub(crate) fn modal(name: String, pins: Arc<[String]>, mode: &Mode) -> Self {
        let n = mode.weights.len();
        let mut windings = Vec::new();
        let [near, far] = [0, n + 1].map(|start| {
            let mut previous = String::from("0");
            for (i, &ratio) in mode.weights.iter().enumerate() {
                if ratio == 0. {
                    continue;
                }
                let signal = start + i;
                let output = format!("{name}#node{signal}");
                windings.push(Winding {
                    label: format!("{name}#w{signal}"),
                    output: output.clone(),
                    previous,
                    signal,
                    reference: start + n,
                    ratio,
                });
                previous = output;
            }
            previous
        });
        let mut line = Self::new(
            name,
            [near, "0".into(), far, "0".into()],
            LineModel::Ideal {
                impedance: mode.impedance,
                delay: mode.delay,
            },
        );
        line.transform = Some(Box::new(Ports { pins, windings }));
        line
    }

    pub(crate) fn pins(&self) -> &[String] {
        self.transform.as_ref().map_or(&self.nodes[..], |t| &t.pins)
    }

    pub(crate) fn unknowns(&self) -> usize {
        // Two line currents, one node and current per winding.
        2 + self.transform.as_ref().map_or(0, |t| 2 * t.windings.len())
    }

    pub(crate) fn load<'a>(&'a self, devices: &mut Vec<(&'a str, &'a str, &'a str, Element<'a>)>) {
        if let Some(t) = &self.transform {
            for w in &t.windings {
                devices.push((
                    &w.label,
                    &w.output,
                    &w.previous,
                    Element::Transformer(&t.pins[w.signal], &t.pins[w.reference], w.ratio),
                ));
            }
        }
        devices.push(self.device());
    }
}
