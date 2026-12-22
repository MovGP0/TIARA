use serde::Serialize;
use tiara_core::diagram_persistence::tdr::{FourierSample, FourierView};
use tiara_core::fourier::CoefficientFormat;
use tiara_formats::numeric_format::{
    EngineeringScale, PrefixStyle, format_engineering_with_prefix,
};

/// Presentation owned by a published Fourier Series calculation.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub(in crate::editor) struct SeriesResult {
    pub x_label: String,
    #[serde(skip)]
    format: CoefficientFormat,
}

impl SeriesResult {
    pub(in crate::editor) fn new(format: CoefficientFormat, frequency: f64) -> Self {
        let frequency = format_engineering_with_prefix(
            frequency,
            Some(6),
            EngineeringScale::Automatic,
            PrefixStyle::Si,
        );
        Self {
            x_label: format!("Base frequency {frequency}Hz"),
            format,
        }
    }

    pub(in crate::editor) const fn views(&self) -> [FourierView; 2] {
        use FourierView as View;
        // The reader pairs selected by FUN_013DB650 and numbered by FUN_01ABD060.
        match self.format {
            CoefficientFormat::CosinePhase => [View::AMPLITUDE, View::PHASE],
            CoefficientFormat::ComplexPhase => [View::COMPLEX_AMPLITUDE, View::PHASE],
            CoefficientFormat::SineCosine => [View::COSINE, View::SINE],
            CoefficientFormat::RmsPhase => [View::RMS_AMPLITUDE, View::PHASE],
            CoefficientFormat::EffectiveComponents => {
                [View::EFFECTIVE_COSINE, View::EFFECTIVE_SINE]
            }
        }
    }
}

pub(in crate::editor) fn polar_sample(coordinate: f64, real: f64, imaginary: f64) -> FourierSample {
    FourierSample {
        coordinate,
        magnitude: real.hypot(imaginary),
        phase_radians: if real == 0.0 && imaginary == 0.0 {
            0.0
        } else {
            imaginary.atan2(real)
        },
    }
}

pub(in crate::editor) const fn series_title(view: FourierView) -> Option<&'static str> {
    use CoefficientFormat as Format;
    use FourierView as View;
    let (format, column) = match view {
        View::AMPLITUDE => (Format::CosinePhase, 0),
        View::COMPLEX_AMPLITUDE => (Format::ComplexPhase, 0),
        View::PHASE => (Format::CosinePhase, 1),
        View::COSINE => (Format::SineCosine, 0),
        View::SINE => (Format::SineCosine, 1),
        View::RMS_AMPLITUDE => (Format::RmsPhase, 0),
        View::EFFECTIVE_COSINE => (Format::EffectiveComponents, 0),
        View::EFFECTIVE_SINE => (Format::EffectiveComponents, 1),
        _ => return None,
    };
    Some(super::columns(format)[column])
}

/// Uses the saved reader selector for a computed or reopened chart.
pub(in crate::editor) fn series_points(
    view: FourierView,
    doubling_threshold: f64,
    samples: &[FourierSample],
) -> Result<Vec<Option<[f64; 2]>>, String> {
    use FourierView as View;
    use std::f64::consts::SQRT_2;
    let value: fn(FourierSample, f64) -> f64 = match view {
        View::AMPLITUDE => |bin, threshold| {
            if bin.coordinate > threshold {
                2.0 * bin.magnitude
            } else {
                bin.magnitude
            }
        },
        View::COMPLEX_AMPLITUDE => |bin, _| bin.magnitude,
        View::PHASE => |bin, _| bin.phase_radians.to_degrees(),
        View::RMS_AMPLITUDE => |bin, _| harmonic_factor(bin.coordinate, SQRT_2) * bin.magnitude,
        View::COSINE => |bin, _| harmonic_factor(bin.coordinate, 2.0) * real(bin),
        View::SINE => |bin, _| -2.0 * imaginary(bin),
        View::EFFECTIVE_COSINE => |bin, _| harmonic_factor(bin.coordinate, SQRT_2) * real(bin),
        View::EFFECTIVE_SINE => |bin, _| -SQRT_2 * imaginary(bin),
        other => {
            return Err(format!(
                "Fourier archive display 0x{:02X} is not available yet.",
                other.code()
            ));
        }
    };
    Ok(samples
        .iter()
        .map(|&sample| {
            let y = value(sample, doubling_threshold);
            (sample.coordinate.is_finite() && y.is_finite()).then_some([sample.coordinate, y])
        })
        .collect())
}

fn harmonic_factor(coordinate: f64, factor: f64) -> f64 {
    if coordinate == 0.0 { 1.0 } else { factor }
}

fn real(bin: FourierSample) -> f64 {
    bin.magnitude * bin.phase_radians.cos()
}

fn imaginary(bin: FourierSample) -> f64 {
    bin.magnitude * bin.phase_radians.sin()
}
