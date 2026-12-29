//! Structured locations accompany the original design-rule messages so the
//! editor can navigate directly, even with spaces or punctuation in net names.
use super::{Layer, Layout, Owner, Plane, inspect};
use serde::Serialize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DrcKind {
    Placement,
    Collision,
    Clearance,
    Edge,
    Width,
    Unrouted,
    Dangling,
    Incomplete,
}

/// Indices are zero-based and belong to this exact layout revision. A physical
/// pad index disambiguates compound pads whose lands have the same number.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum DrcTarget {
    Package {
        reference: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        pad: Option<usize>,
    },
    Track {
        track: usize,
        #[serde(skip_serializing_if = "Option::is_none")]
        segment: Option<usize>,
        #[serde(skip_serializing_if = "Option::is_none")]
        point: Option<usize>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DrcIssue {
    pub kind: DrcKind,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub layer: Option<Layer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub net: Option<String>,
    pub targets: Vec<DrcTarget>,
}

impl DrcIssue {
    pub(super) const fn incomplete(message: String) -> Self {
        Self {
            kind: DrcKind::Incomplete,
            message,
            layer: None,
            net: None,
            targets: Vec::new(),
        }
    }

    pub(super) fn placement<const N: usize>(message: String, references: [&str; N]) -> Self {
        Self {
            kind: DrcKind::Placement,
            message,
            net: None,
            layer: None,
            targets: references
                .into_iter()
                .map(|reference| DrcTarget::Package {
                    reference: reference.to_owned(),
                    pad: None,
                })
                .collect(),
        }
    }
}

impl Plane {
    pub(super) const fn layer(self) -> Option<Layer> {
        match self {
            Self::Outer(layer) => Some(layer),
            Self::Inner => None,
        }
    }
}

impl Owner {
    pub(super) fn target(self, layout: &Layout) -> DrcTarget {
        match self {
            Self::Pad(i, j) => DrcTarget::Package {
                reference: layout.parts[i].reference.clone(),
                pad: Some(j),
            },
            Self::Track(i, j) => DrcTarget::Track {
                track: i,
                segment: Some(j),
                point: None,
            },
        }
    }
}

impl Layout {
    /// Locate design-rule violations without modifying the board. A malformed
    /// layout or exhausted check budget is explicitly reported as incomplete.
    #[must_use]
    pub fn diagnostics(&self) -> Vec<DrcIssue> {
        match self.validate() {
            Ok(()) => inspect(self, true).into_values().collect(),
            Err(error) => vec![DrcIssue::incomplete(error)],
        }
    }
}
