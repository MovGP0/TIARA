//! Sampling is local to one complete program run. Curves are published together.
use super::{BTreeMap, Complex64, Expr, Frame, Result, Runtime, Token, finite};
use std::f64::consts::TAU;
use tiara_formats::numeric_format::NumericalFormat;

#[derive(Debug)]
pub struct Options {
    pub differentiation_step: f64,
    pub integration_subdivisions: u32,
    /// Text output only. None keeps the original unrounded representation.
    pub format: Option<NumericalFormat>,
    pub drawing: Option<Drawing>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            differentiation_step: 0.01,
            integration_subdivisions: 100,
            format: None,
            drawing: None,
        }
    }
}

/// The frequency projections evaluate the expression once per sample at
/// `s = j·2πf`. Grid spacing is independent of the amplitude scale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Projection {
    Real,
    Magnitude,
    Bode,
}

#[derive(Debug)]
pub struct Drawing {
    pub parameter: String,
    pub left: f64,
    pub right: f64,
    pub subdivisions: u32,
    pub logarithmic: bool,
    pub projection: Projection,
}

#[derive(Debug)]
pub struct Trace {
    pub label: String,
    /// X is in Hz for frequency sweeps. Zero gain is −∞ in dB.
    pub points: Vec<[f64; 2]>,
    /// Principal phase at each frequency, with `NaN` for undefined phase at zero gain.
    pub phase_degrees: Option<Vec<f64>>,
}

#[derive(Debug)]
pub struct Report {
    pub output: String,
    pub traces: Vec<Trace>,
    /// Final global assignments keyed by lowercase identifier. Values retain
    /// full precision and exclude read-only inputs and function locals.
    pub assignments: BTreeMap<String, Complex64>,
}

impl Drawing {
    pub(super) fn validate(&self, at: Token<'_>) -> Result<()> {
        let first = self.parameter.as_bytes().first();
        if self.parameter.len() > 128
            || !first.is_some_and(|c| c.is_ascii_alphabetic() || *c == b'_')
            || !self
                .parameter
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'_')
        {
            return Err(at.error("Draw needs a valid parameter name in Drawing Preferences."));
        }
        if !self.left.is_finite()
            || !self.right.is_finite()
            || self.left >= self.right
            || (self.logarithmic && self.left <= 0.0)
        {
            return Err(
                at.error("Draw needs increasing finite limits and positive logarithmic limits.")
            );
        }
        if self.projection != Projection::Real && self.left < 0.0 {
            return Err(at.error("Draw needs nonnegative frequencies."));
        }
        if !(1..=16_384).contains(&self.subdivisions) {
            return Err(at.error("Draw needs between 1 and 16,384 subdivisions."));
        }
        Ok(())
    }

    fn sample(&self, i: u32) -> f64 {
        // Preserve the exact user-entered endpoints even on log grids.
        if i == 0 {
            return self.left;
        }
        if i == self.subdivisions {
            return self.right;
        }
        let f = f64::from(i) / f64::from(self.subdivisions);
        let interpolate = |lo: f64, hi: f64| (1.0 - f).mul_add(lo, f * hi);
        if self.logarithmic {
            interpolate(self.left.ln(), self.right.ln()).exp()
        } else {
            interpolate(self.left, self.right)
        }
    }
}

impl Runtime<'_> {
    pub(super) fn draw(
        &mut self,
        at: Token<'_>,
        expr: &Expr<'_>,
        label: &str,
        frame: &Frame,
    ) -> Result<()> {
        let drawing = self
            .options
            .drawing
            .as_ref()
            .ok_or_else(|| at.error("Draw needs a supported sweep in Drawing Preferences. Fourier plots are unavailable."))?;
        if self.sampling != 0 {
            return Err(at.error("A sampled function cannot draw other curves."));
        }
        drawing.validate(at)?;
        if self.traces.len() >= 64 {
            return Err(at.error("Draw supports up to 64 curves per run."));
        }
        let parameter = drawing.parameter.to_ascii_lowercase();
        let mut sample = frame.clone();
        let count = drawing.subdivisions as usize + 1;
        let mut points = Vec::<[f64; 2]>::with_capacity(count);
        let mut phase_degrees =
            (drawing.projection != Projection::Real).then(|| Vec::with_capacity(count));
        self.sampling += 1;
        for i in 0..=drawing.subdivisions {
            self.step(at)?;
            let x = finite(at, drawing.sample(i))?;
            if points.last().is_some_and(|previous| x <= previous[0]) {
                return Err(at.error("Draw subdivisions are too close to distinguish."));
            }
            let argument = match drawing.projection {
                Projection::Real => x.into(),
                Projection::Magnitude | Projection::Bode => {
                    Complex64::new(0.0, finite(at, TAU * x)?)
                }
            };
            sample.locals.insert(parameter.clone(), argument);
            let y = self.value(expr, &sample).map_err(|mut diagnostic| {
                let coordinate = if phase_degrees.is_some() {
                    format!("{x} Hz")
                } else {
                    format!("{parameter} = {x}")
                };
                diagnostic.message =
                    format!("Draw {label} at {coordinate}: {}", diagnostic.message);
                diagnostic
            })?;
            let value = if let Some(phase) = &mut phase_degrees {
                let magnitude = finite(at, y.norm())?;
                phase.push(if magnitude == 0.0 {
                    f64::NAN
                } else {
                    y.arg().to_degrees()
                });
                if drawing.projection == Projection::Bode {
                    20.0 * magnitude.log10()
                } else {
                    magnitude
                }
            } else {
                if y.im != 0.0 {
                    return Err(at.error(
                        "Draw needs a real value. Select Re, Im, Abs or Arc for complex results.",
                    ));
                }
                finite(at, y.re)?
            };
            points.push([x, value]);
        }
        self.sampling -= 1;
        self.traces.push(Trace {
            label: label.to_owned(),
            points,
            phase_degrees,
        });
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicBool;

    fn plot(
        source: &str,
        left: f64,
        right: f64,
        subdivisions: u32,
        logarithmic: bool,
    ) -> Result<Report> {
        sweep(
            source,
            Drawing {
                parameter: "t".to_owned(),
                left,
                right,
                subdivisions,
                logarithmic,
                projection: Projection::Real,
            },
        )
    }

    fn sweep(source: &str, drawing: Drawing) -> Result<Report> {
        crate::interpreter::run_with_options(
            source,
            false,
            &AtomicBool::new(false),
            &Options {
                drawing: Some(drawing),
                ..Options::default()
            },
        )
    }

    #[test]
    fn rc_overlay_uses_the_values_at_each_draw_statement_and_restores_t() -> Result<()> {
        let result = plot(
            "T:=42; R:=1k; C:=2n; Draw(1-exp(-t/(R*C)), Rise); R:=2k; Draw(exp(-T/(R*C)), Decay); t=",
            0.0,
            20e-6,
            100,
            false,
        )?;
        assert_eq!(result.output, "t = [42]");
        assert_eq!(result.traces.len(), 2);
        let rise = &result.traces[0];
        let decay = &result.traces[1];
        assert_eq!(rise.label, "Rise");
        assert!(rise.phase_degrees.is_none());
        assert_eq!(decay.label, "Decay");
        assert_eq!(rise.points.len(), 101);
        assert_eq!(rise.points[0][0].to_bits(), 0.0_f64.to_bits());
        assert_eq!(rise.points[100][0].to_bits(), 20e-6_f64.to_bits());
        assert!((rise.points[10][1] - (1.0 - (-1.0_f64).exp())).abs() < 1e-12);
        assert!((decay.points[10][1] - (-0.5_f64).exp()).abs() < 1e-12);
        Ok(())
    }

    #[test]
    fn bode_overlay_preserves_hz_and_local_parameter_for_two_rc_filters() -> Result<()> {
        let report = sweep(
            "s:=17; R:=1k; C:=1u; Draw(1/(1+s*R*C),A); R:=2k; Draw(1/(1+s*R*C),B); s=",
            Drawing {
                parameter: "S".into(),
                left: 50.0,
                right: 5000.0,
                subdivisions: 2,
                logarithmic: true,
                projection: Projection::Bode,
            },
        )?;
        assert_eq!(report.output, "s = [17]");
        assert_eq!(report.traces.len(), 2);
        for (trace, rc) in report.traces.iter().zip([0.001, 0.002]) {
            let Some(phase) = &trace.phase_degrees else {
                panic!("Missing Bode phase")
            };
            assert_eq!(trace.points.len(), 3);
            assert_eq!(phase.len(), 3);
            for (([x, gain], angle), hz) in
                trace.points.iter().zip(phase).zip([50.0, 500.0, 5000.0])
            {
                let ratio = TAU * hz * rc;
                assert!((x - hz).abs() < 1e-10);
                let expected_db = -10.0 * ratio.mul_add(ratio, 1.0).log10();
                assert!((gain - expected_db).abs() < 1e-11);
                assert!((angle + ratio.atan().to_degrees()).abs() < 1e-11);
            }
        }
        Ok(())
    }

    #[test]
    fn rl_impedance_matches_rectangular_solution_on_a_linear_grid() -> Result<()> {
        let report = sweep(
            "Function Z(u); Begin Z:=u*L+Replus(R,R+u*L); End; R:=10; L:=0.01; Draw(Z(s),Impedance)",
            Drawing {
                parameter: "s".into(),
                left: 0.0,
                right: 1000.0,
                subdivisions: 2,
                logarithmic: false,
                projection: Projection::Magnitude,
            },
        )?;
        let trace = &report.traces[0];
        let Some(phase) = &trace.phase_degrees else {
            panic!("Missing impedance phase")
        };
        assert_eq!(trace.points.len(), 3);
        assert_eq!(phase.len(), 3);
        for (([x, magnitude], angle), hz) in
            trace.points.iter().zip(phase).zip([0.0, 500.0, 1000.0])
        {
            let reactance = TAU * hz * 0.01;
            // jX + R(R + jX)/(2R + jX), after multiplying by the conjugate.
            let denominator = reactance.mul_add(reactance, 400.0);
            let re = 10.0 * reactance.mul_add(reactance, 200.0) / denominator;
            let im = reactance * (1.0 + 100.0 / denominator);
            assert!((x - hz).abs() < 1e-10);
            assert!((magnitude - re.hypot(im)).abs() < 1e-11);
            assert!((angle - im.atan2(re).to_degrees()).abs() < 1e-11);
        }
        Ok(())
    }

    #[test]
    fn zero_gain_keeps_its_frequency_and_undefined_phase() -> Result<()> {
        for projection in [Projection::Magnitude, Projection::Bode] {
            let report = sweep(
                "Draw(s,Response)",
                Drawing {
                    parameter: "s".into(),
                    left: 0.0,
                    right: 1.0,
                    subdivisions: 1,
                    logarithmic: false,
                    projection,
                },
            )?;
            let trace = &report.traces[0];
            let Some(phase) = &trace.phase_degrees else {
                panic!("Missing phase")
            };
            let zero = if projection == Projection::Bode {
                f64::NEG_INFINITY
            } else {
                0.0
            };
            assert_eq!(trace.points[0][0].to_bits(), 0.0_f64.to_bits());
            assert_eq!(trace.points[0][1].to_bits(), zero.to_bits());
            assert!(phase[0].is_nan());
            assert!((phase[1] - 90.0).abs() < 1e-12);
        }
        Ok(())
    }

    #[test]
    fn invalid_frequencies_and_failed_overlays_abort_the_run() {
        let settings = || Drawing {
            parameter: "s".into(),
            left: 0.0,
            right: 1.0,
            subdivisions: 2,
            logarithmic: false,
            projection: Projection::Magnitude,
        };
        for invalid in [
            Drawing {
                left: -1.0,
                ..settings()
            },
            Drawing {
                logarithmic: true,
                ..settings()
            },
            Drawing {
                right: f64::MAX,
                ..settings()
            },
        ] {
            assert!(sweep("Draw(s,A)", invalid).is_err());
        }
        assert!(matches!(
            sweep("Draw(s,A); Draw(1/s,B)", settings()),
            Err(error) if error.message.contains("Draw B at 0 Hz")
        ));
        assert!(plot("Draw(j*t,Complex)", 1.0, 2.0, 1, false).is_err());
    }

    #[test]
    fn log_sampling_and_failed_runs_do_not_publish_incomplete_traces() -> Result<()> {
        let report = plot("Draw(t^2,Power)", 0.1, 10.0, 2, true)?;
        assert!((report.traces[0].points[1][1] - 1.0).abs() < 1e-12);
        for source in [
            "Draw(t,Ok); Draw(1/(t-2),Bad)",
            "Draw(t,A); 1/0",
            "X:=1; Function f(z); Begin X:=2; f:=z; End; Draw(f(t),A)",
            "Function f(z); Begin Draw(t,A); f:=z; End; Draw(f(t),B)",
            "For i:=1 To 65 Do Draw(t,A)",
        ] {
            assert!(plot(source, 1.0, 3.0, 2, false).is_err(), "{source}");
        }
        for (lo, hi, n, log) in [
            (0.0, 1.0, 2, true),
            (1.0, 0.0, 2, false),
            (0.0, 1.0, 0, false),
            (1.0, 1.0 + f64::EPSILON, 2, false),
            (0.0, 2.0, u32::MAX, false),
        ] {
            assert!(plot("Draw(t,Y)", lo, hi, n, log).is_err());
        }
        Ok(())
    }
}
