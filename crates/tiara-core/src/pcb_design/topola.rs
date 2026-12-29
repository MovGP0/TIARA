//! A Specctra round trip for a separately installed Topola router.
//! Only generated identifiers and geometry cross the process boundary.
use super::{BTreeSet, EPS, Layer, Layout, Track, checks};

mod design;
mod session;
#[cfg(test)]
mod tests;

/// One immutable routing request. A session is interpreted against the
/// exact pad geometry and net table used to build the design.
pub struct Topola {
    board: Layout,
    nets: Vec<String>,
    selected: BTreeSet<String>,
    layer: Layer,
    obstacles: usize,
    design: Vec<u8>,
    commands: Vec<u8>,
}

impl Topola {
    /// Prepare a single face for routing. Existing copper on the other
    /// face remains in the project throughout the operation.
    ///
    /// # Errors
    /// Refuses unplaced parts, oversized boards and occupied routing layers.
    pub fn prepare(layout: &Layout, layer: Layer, selection: &[String]) -> Result<Self, String> {
        let selected = layout.routing_selection(layer, selection)?;
        if layout.parts.iter().any(|part| part.at.is_none()) {
            return Err("Place all packages before using Topola.".into());
        }
        if layout.tracks.iter().any(|track| track.layer == layer) {
            return Err("Topola needs an empty routing face. Choose another face or use the built-in router to extend existing tracks.".into());
        }
        let pads = layout.parts.iter().flat_map(|part| &part.pads);
        if pads.clone().count() > 1024 {
            return Err("Topola routing currently supports up to 1024 pads.".into());
        }
        let nets: Vec<_> = pads
            .filter_map(|pad| pad.net.as_ref())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .cloned()
            .collect();
        let (design, commands, obstacles) = design::write(layout, &nets, layer, &selected)?;
        Ok(Self {
            board: layout.clone(),
            nets,
            selected: selection.iter().cloned().collect(),
            layer,
            obstacles,
            design,
            commands,
        })
    }

    #[must_use]
    pub fn design(&self) -> &[u8] {
        &self.design
    }

    #[must_use]
    pub fn commands(&self) -> &[u8] {
        &self.commands
    }

    /// Apply only checked wire geometry. The caller must still check that the
    /// PCB session and revision have not changed during external routing.
    ///
    /// # Errors
    /// Rejects unsupported output, changed widths, disconnected candidates,
    /// clearance violations and any route that fails to connect new pads.
    pub fn finish(self, bytes: &[u8]) -> Result<Layout, String> {
        let tracks = session::read(bytes, &self.nets, self.layer, self.obstacles)?;
        if tracks
            .iter()
            .any(|track| !self.selected.contains(&track.net))
        {
            return Err("Topola returned copper on a net outside the selection.".into());
        }
        validate_proposal(self.board, tracks)
    }
}

fn islands(layout: &Layout) -> Result<std::collections::BTreeMap<&str, usize>, String> {
    let copper = checks::copper(layout);
    let groups = checks::analyze(layout, &copper, &mut checks::Report::default())?;
    Ok(groups
        .into_iter()
        .map(|(name, group)| (name, group.len()))
        .collect())
}

fn validate_proposal(mut layout: Layout, tracks: Vec<Track>) -> Result<Layout, String> {
    if tracks.is_empty() {
        return Err("Topola did not return any routed tracks.".into());
    }
    let routed_nets: Vec<_> = {
        let counts = islands(&layout)?;
        let widths = layout.rules.widths();
        let mut routed = BTreeSet::new();
        for track in &tracks {
            let width = widths
                .get(track.net.as_str())
                .copied()
                .unwrap_or(layout.rules.width);
            if (track.width - width).abs() > EPS {
                return Err(format!(
                    "Topola returned a different width for {}.",
                    track.net
                ));
            }
            if routed.insert(&track.net) && counts.get(track.net.as_str()).copied().unwrap_or(0) < 2
            {
                return Err(format!("Topola added unnecessary copper to {}.", track.net));
            }
        }
        routed.into_iter().cloned().collect()
    };
    layout.tracks.extend(tracks);
    layout.validate()?;
    if let Some(problem) = checks::routing_issues(&layout).first() {
        return Err(format!("Topola routing rejected. {problem}"));
    }
    let after = islands(&layout)?;
    for net in routed_nets {
        if after.get(net.as_str()) != Some(&1) {
            return Err(format!("Topola left separate copper islands on {net}."));
        }
    }
    Ok(layout)
}
