//! Sampling is local to one complete program run. Curves are published together.
use super::{Expr, Frame, Result, Runtime, Token, finite};

#[derive(Debug)]
pub struct Options {
    pub differentiation_step: f64,
    pub integration_subdivisions: u32,
    pub drawing: Option<Drawing>,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            differentiation_step: 0.01,
            integration_subdivisions: 100,
            drawing: None,
        }
    }
}

#[derive(Debug)]
pub struct Drawing {
    pub parameter: String,
    pub left: f64,
    pub right: f64,
    pub subdivisions: u32,
    pub logarithmic: bool,
}

#[derive(Debug)]
pub struct Trace {
    pub label: String,
    pub points: Vec<[f64; 2]>,
}

#[derive(Debug)]
pub struct Report {
    pub output: String,
    pub traces: Vec<Trace>,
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
            .ok_or_else(|| at.error("Draw needs a real Lin-Lin or Log-Lin sweep. Complex and Fourier plots are unavailable."))?;
        if self.sampling != 0 {
            return Err(at.error("A sampled function cannot draw other curves."));
        }
        drawing.validate(at)?;
        if self.traces.len() >= 64 {
            return Err(at.error("Draw supports up to 64 curves per run."));
        }
        let parameter = drawing.parameter.to_ascii_lowercase();
        let mut sample = frame.clone();
        let mut points = Vec::<[f64; 2]>::with_capacity(drawing.subdivisions as usize + 1);
        self.sampling += 1;
        for i in 0..=drawing.subdivisions {
            self.step(at)?;
            let x = finite(at, drawing.sample(i))?;
            if points.last().is_some_and(|previous| x <= previous[0]) {
                return Err(at.error("Draw subdivisions are too close to distinguish."));
            }
            sample.locals.insert(parameter.clone(), x.into());
            let y = self.value(expr, &sample).map_err(|mut diagnostic| {
                diagnostic.message =
                    format!("Draw {label} at {parameter} = {x}: {}", diagnostic.message);
                diagnostic
            })?;
            if y.im != 0.0 {
                return Err(at.error(
                    "Draw needs a real value. Select Re, Im, Abs or Arc for complex results.",
                ));
            }
            points.push([x, finite(at, y.re)?]);
        }
        self.sampling -= 1;
        self.traces.push(Trace {
            label: label.to_owned(),
            points,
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
        crate::interpreter::run_with_options(
            source,
            false,
            &AtomicBool::new(false),
            &Options {
                drawing: Some(Drawing {
                    parameter: "t".to_owned(),
                    left,
                    right,
                    subdivisions,
                    logarithmic,
                }),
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
        assert_eq!(decay.label, "Decay");
        assert_eq!(rise.points.len(), 101);
        assert_eq!(rise.points[0][0].to_bits(), 0.0_f64.to_bits());
        assert_eq!(rise.points[100][0].to_bits(), 20e-6_f64.to_bits());
        assert!((rise.points[10][1] - (1.0 - (-1.0_f64).exp())).abs() < 1e-12);
        assert!((decay.points[10][1] - (-0.5_f64).exp()).abs() < 1e-12);
        Ok(())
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
