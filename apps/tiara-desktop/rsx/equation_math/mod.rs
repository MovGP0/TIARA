//! SVG measurement and composition share the same parsed equation and font scales.
mod drawing;
mod metrics;
mod probes;
mod symbol;
mod wrap;

pub(super) use metrics::ScaledMetrics;
