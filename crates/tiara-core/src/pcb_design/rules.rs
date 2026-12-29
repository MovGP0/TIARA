//! Project rules use millimetres. Templates omit electrical assignments.
use super::{BTreeMap, BTreeSet, CLEARANCE, Layout, MAX_SHAPES, TRACK_WIDTH, name};
use serde::{Deserialize, Serialize};

#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Layer {
    #[default]
    Front,
    Back,
}

impl Layer {
    pub(super) const fn kicad(self) -> &'static str {
        match self {
            Self::Front => "F.Cu",
            Self::Back => "B.Cu",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NetClass {
    pub name: String,
    pub width: f64,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct NetRule {
    pub net: String,
    pub class: Option<String>,
    pub width: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    /// One front layer, two outer faces, or two faces plus two inner layers.
    pub layers: u8,
    pub grid: f64,
    pub clearance: f64,
    pub width: f64,
    pub classes: Vec<NetClass>,
    pub nets: Vec<NetRule>,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            layers: 1,
            grid: 0.25,
            clearance: CLEARANCE,
            width: TRACK_WIDTH,
            classes: Vec::new(),
            nets: Vec::new(),
        }
    }
}

fn dimension(mm: f64) -> Result<(), String> {
    if !(0.001..=100.0).contains(&mm) {
        return Err("Grid, clearance and track widths must be between 0.001 and 100 mm.".into());
    }
    Ok(())
}

impl Rules {
    pub(super) fn check_layer(&self, layer: Layer) -> Result<(), String> {
        if self.layers == 1 && layer == Layer::Back {
            return Err("Back tracks require at least two copper layers. Remove them before switching to one layer.".into());
        }
        Ok(())
    }

    pub(super) fn validate(&self, nets: &BTreeSet<&str>) -> Result<(), String> {
        if !matches!(self.layers, 1 | 2 | 4) {
            return Err("Choose one, two or four copper layers.".into());
        }
        dimension(self.grid)?;
        dimension(self.clearance)?;
        dimension(self.width)?;
        if self.classes.len() > 128 || self.nets.len() > MAX_SHAPES {
            return Err("Too many PCB net classes or assignments.".into());
        }
        let mut names = BTreeSet::new();
        for class in &self.classes {
            if !name(&class.name)
                || class.name.len() > 64
                || !names.insert(class.name.to_lowercase())
            {
                return Err(
                    "Use unique net class names of 1 to 64 bytes without surrounding spaces."
                        .into(),
                );
            }
            dimension(class.width)?;
        }
        let mut assigned = BTreeSet::new();
        for rule in &self.nets {
            if !nets.contains(rule.net.as_str()) || !assigned.insert(&rule.net) {
                return Err(format!(
                    "Unknown or repeated PCB net assignment: {}.",
                    rule.net
                ));
            }
            if let Some(class) = &rule.class
                && !self.classes.iter().any(|entry| entry.name == *class)
            {
                return Err(format!("Unknown PCB net class {class} for {}.", rule.net));
            }
            if let Some(width) = rule.width {
                dimension(width)?;
            }
        }
        Ok(())
    }

    fn effective(&self, rule: &NetRule) -> f64 {
        rule.width
            .or_else(|| {
                let name = rule.class.as_deref()?;
                self.classes
                    .iter()
                    .find(|class| class.name == name)
                    .map(|class| class.width)
            })
            .unwrap_or(self.width)
    }

    /// An explicit override wins over the class and then the board default.
    #[must_use]
    pub fn width_for(&self, net: &str) -> f64 {
        self.nets
            .iter()
            .find(|rule| rule.net == net)
            .map_or(self.width, |rule| self.effective(rule))
    }

    /// Resolve once before visiting the tracks of a populated board.
    #[must_use]
    pub fn widths(&self) -> BTreeMap<&str, f64> {
        self.nets
            .iter()
            .map(|rule| (rule.net.as_str(), self.effective(rule)))
            .collect()
    }
}

impl Layout {
    pub(super) fn routing_selection<'a>(
        &self,
        layer: Layer,
        nets: &'a [String],
    ) -> Result<BTreeSet<&'a str>, String> {
        self.validate()?;
        self.rules.check_layer(layer)?;
        let names: BTreeSet<_> = self
            .parts
            .iter()
            .flat_map(|part| &part.pads)
            .filter_map(|pad| pad.net.as_deref())
            .collect();
        let selected: BTreeSet<_> = nets.iter().map(String::as_str).collect();
        if selected.is_empty() || selected.len() != nets.len() || !selected.is_subset(&names) {
            return Err("Select one or more distinct nets on this board.".into());
        }
        Ok(selected)
    }

    /// Add routes for selected nets on a single face, retaining existing copper.
    /// # Errors
    /// Refuses unplaced parts, invalid selections and searches exceeding the routing budget.
    pub fn route_selected(&mut self, layer: Layer, nets: &[String]) -> Result<(), String> {
        let selected = self.routing_selection(layer, nets)?;
        super::routing::selected(self, layer, &selected)
    }

    pub(super) fn apply_rules(&mut self, rules: &Rules, resize: bool) -> Result<(), String> {
        let nets = self
            .parts
            .iter()
            .flat_map(|part| &part.pads)
            .filter_map(|pad| pad.net.as_deref())
            .collect();
        rules.validate(&nets)?;
        for track in &self.tracks {
            rules.check_layer(track.layer)?;
        }
        if resize {
            let widths = rules.widths();
            for track in &mut self.tracks {
                track.width = widths
                    .get(track.net.as_str())
                    .copied()
                    .unwrap_or(rules.width);
            }
        }
        self.rules.clone_from(rules);
        Ok(())
    }
}

/// Reusable board setup without component identities or copper.
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct BoardTemplate {
    pub width: f64,
    pub height: f64,
    pub rules: Rules,
    pub auto_place: bool,
    pub auto_route: bool,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct File {
    format: String,
    template: BoardTemplate,
}

const FORMAT: &str = "TIARA-PCB-TEMPLATE-1";

impl BoardTemplate {
    fn validate(&self) -> Result<(), String> {
        if ![self.width, self.height]
            .iter()
            .all(|mm| (1.0..=2000.0).contains(mm))
        {
            return Err("Template dimensions must be between 1 and 2000 mm.".into());
        }
        if !self.rules.nets.is_empty() {
            return Err("A board template cannot contain project net assignments.".into());
        }
        if self.auto_route && !self.auto_place {
            return Err("Template autorouting requires automatic placement.".into());
        }
        self.rules.validate(&BTreeSet::new())
    }

    /// Read and validate a versioned TIARA board template.
    /// # Errors
    /// Rejects oversized, malformed or unsupported setups before use.
    pub fn decode(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > 128 * 1024 {
            return Err("PCB template exceeds 128 KiB.".into());
        }
        let file: File = serde_json::from_slice(bytes)
            .map_err(|why| format!("Cannot read PCB template: {why}"))?;
        if file.format != FORMAT {
            return Err("Unsupported PCB template version.".into());
        }
        file.template.validate()?;
        Ok(file.template)
    }

    /// Save a standalone TIARA board template.
    /// # Errors
    /// Rejects invalid dimensions, electrical assignments or malformed rules.
    pub fn encode(&self) -> Result<Vec<u8>, String> {
        self.validate()?;
        serde_json::to_vec_pretty(&File {
            format: FORMAT.into(),
            template: self.clone(),
        })
        .map_err(|why| format!("Cannot save PCB template: {why}"))
    }
}
