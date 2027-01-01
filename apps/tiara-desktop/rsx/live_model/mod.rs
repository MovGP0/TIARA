//! Reconcile live diagrams by unique plot and curve identities. Keep the
//! large numeric arrays in the browser, reading only traces with cursors.
mod samples;
mod states;
mod text;

use serde::Deserialize;
use std::collections::BTreeMap;

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
struct Identity {
    title: String,
    x_label: String,
    y_label: String,
    logarithmic: bool,
}

#[derive(Deserialize)]
struct Plot {
    #[serde(flatten)]
    identity: Identity,
    curves: Vec<String>,
}

#[derive(Deserialize)]
struct LiveQuery {
    previous: Vec<Plot>,
    next: Vec<Plot>,
    frequency: bool,
    states: BTreeMap<usize, states::State>,
    pages: Option<BTreeMap<usize, Vec<text::Label>>>,
    groups: Option<Vec<Vec<usize>>>,
}

fn unique<T>(items: &[T], matches: impl Fn(&T) -> bool) -> Option<usize> {
    let mut candidates = items.iter().enumerate().filter(|(_, item)| matches(item));
    let (index, _) = candidates.next()?;
    candidates.next().is_none().then_some(index)
}

struct Mapping {
    from: usize,
    to: usize,
    curves: BTreeMap<usize, usize>,
    length: usize,
    unchanged: bool,
}

impl LiveQuery {
    fn mapping(&self, from: usize) -> Option<Mapping> {
        let old = self.previous.get(from)?;
        let same = |plot: &Plot| plot.identity == old.identity;
        unique(&self.previous, same)?;
        let to = unique(&self.next, same)?;
        let new = &self.next[to];
        let curves: BTreeMap<_, _> = old
            .curves
            .iter()
            .enumerate()
            .filter_map(|(index, name)| {
                unique(&old.curves, |other| name == other)?;
                Some((index, unique(&new.curves, |other| name == other)?))
            })
            .collect();
        let length = new.curves.len();
        let unchanged = old.curves.len() == length
            && curves.len() == length
            && curves.iter().all(|(before, after)| before == after);
        Some(Mapping {
            from,
            to,
            curves,
            length,
            unchanged,
        })
    }
}
