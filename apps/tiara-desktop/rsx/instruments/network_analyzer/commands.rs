use super::{
    controls::Query,
    limits::Limits,
    model::{Band, Extension},
};
use serde::Serialize;

#[derive(Clone, Serialize)]
pub(super) enum NetworkCommand {
    Sweep,
    Retry,
    Change(Patch),
    Control(Control),
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Patch {
    StartHz(f64),
    StopHz(f64),
    ReferenceOhms(f64),
    MarkersHz([f64; 2]),
    Format(String),
    Points(f64),
    Logarithmic(bool),
    Aperture(f64),
    Segments(Vec<Band>),
    Fixture(bool),
    ReferenceMarker(Option<usize>),
    #[serde(untagged)]
    Parameter {
        parameter: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        fixture: Option<bool>,
        format: &'static str,
    },
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) enum Control {
    Calibrate,
    Reset,
    StoreMemory,
    TraceMath(String),
    Extensions([Extension; 2]),
    Collect { port: usize, standard: &'static str },
    Apply(Option<&'static str>),
    FixMarker { marker: usize, fixed: bool },
    SearchMarker { marker: usize, search: Query },
    NetworkLimits(Limits),
}
