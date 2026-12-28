//! An IPR owns its drawing settings independently of View > Options.
use super::{
    DrawingPreferencesAction, DrawingPreferencesReply, DrawingPreferencesState, DrawingType, Owner,
    Preferences,
};
use tiara_core::interpreter::{Drawing, Options, Projection};
use tiara_format_ipr::Configuration;

impl DrawingPreferencesState {
    pub(crate) fn for_program(config: Option<&Configuration>) -> Result<Self, String> {
        let Some(cfg) = config else {
            return Ok(Self::default());
        };
        let drawing_type = DrawingType::ALL
            .into_iter()
            .find(|ty| *ty as u8 == cfg.drawing_type)
            .ok_or_else(|| format!("Unsupported IPR drawing type {}.", cfg.drawing_type))?;
        let preferences = Preferences {
            drawing_type,
            parameter_unit: cfg.parameter_unit.clone(),
            result_unit: cfg.result_unit.clone(),
            parameter_name: cfg.parameter_name.clone(),
            result_name: cfg.result_name.clone(),
            left_limit: cfg.left_limit,
            right_limit: cfg.right_limit,
            subdivisions: cfg.subdivisions,
            retained_settings: Vec::new(),
        };
        Ok(Self {
            owner: Owner {
                active_type: cfg.drawing_type,
                preferences,
            },
            active: None,
        })
    }

    // The shared dialog accepts a wider range of input than IPR can encode.
    // Keep an invalid edit in the dialog, away from the save checkpoint.
    pub(crate) fn change_program(
        &mut self,
        id: &str,
        action: DrawingPreferencesAction,
    ) -> Result<DrawingPreferencesReply, String> {
        if let DrawingPreferencesAction::Accept { controls } = &action {
            let limits = [&controls.left_limit, &controls.right_limit];
            let labels = [
                &controls.result_name,
                &controls.parameter_name,
                &controls.result_unit,
                &controls.parameter_unit,
            ];
            if limits
                .iter()
                .any(|text| text.parse::<f64>().is_ok_and(|value| !value.is_finite()))
                || labels.iter().any(|text| text.contains(['\r', '\n']))
            {
                let active = self
                    .active
                    .as_mut()
                    .filter(|s| s.id == id)
                    .ok_or("This Drawing Preferences dialog is no longer open.")?;
                active.controls = controls.clone();
                return Ok(DrawingPreferencesReply {
                    info: Some(active.info()),
                    error: Some(
                        "IPR drawing limits must be finite and labels must fit on one line.".into(),
                    ),
                });
            }
        }
        self.change(id, action)
    }

    pub(crate) fn configuration(&self, original: Option<&Configuration>) -> Configuration {
        let prefs = &self.owner.preferences;
        let defaults = Options::default();
        Configuration {
            drawing_type: prefs.drawing_type as u8,
            parameter_unit: prefs.parameter_unit.clone(),
            result_unit: prefs.result_unit.clone(),
            parameter_name: prefs.parameter_name.clone(),
            result_name: prefs.result_name.clone(),
            left_limit: prefs.left_limit,
            right_limit: prefs.right_limit,
            subdivisions: prefs.subdivisions,
            // Defaults from the standalone Interpreter, only for a new program.
            notation: original.map_or(0, |cfg| cfg.notation),
            angle: original.map_or(1, |cfg| cfg.angle),
            complex: original.map_or(0, |cfg| cfg.complex),
            imaginary: original.map_or(1, |cfg| cfg.imaginary),
            precision: original.map_or(4, |cfg| cfg.precision),
            differentiation_step: original.map_or(defaults.differentiation_step, |cfg| {
                cfg.differentiation_step
            }),
            integration_subdivisions: original.map_or(100, |cfg| cfg.integration_subdivisions),
            internal_step: original.map_or(0.000_02, |cfg| cfg.internal_step),
            internal_count: original.map_or(100, |cfg| cfg.internal_count),
            curve_label: original.map_or_else(String::new, |cfg| cfg.curve_label.clone()),
        }
    }

    pub(crate) fn execution_options(&self, original: Option<&Configuration>) -> Options {
        let prefs = &self.owner.preferences;
        let mut options = Options::default();
        if let Some(cfg) = original {
            options.differentiation_step = cfg.differentiation_step;
            options.integration_subdivisions =
                u32::try_from(cfg.integration_subdivisions).unwrap_or_default();
        }
        // The impedance example uses "s" for the Laplace variable and "f"
        // for its frequency unit. An ordinary x [Hz] sweep is still real.
        let laplace = prefs.parameter_name.eq_ignore_ascii_case("s")
            && ["f", "Hz"]
                .iter()
                .any(|unit| prefs.parameter_unit.trim().eq_ignore_ascii_case(unit));
        let projection = match prefs.drawing_type {
            DrawingType::Fourier => return options,
            DrawingType::Bode => Projection::Bode,
            DrawingType::AmplitudeAndPhase => Projection::Magnitude,
            DrawingType::LinearLinear | DrawingType::LogarithmicLinear => {
                if laplace {
                    Projection::Magnitude
                } else {
                    Projection::Real
                }
            }
        };
        options.drawing = Some(Drawing {
            parameter: prefs.parameter_name.clone(),
            left: prefs.left_limit,
            right: prefs.right_limit,
            subdivisions: u32::try_from(prefs.subdivisions).unwrap_or_default(),
            logarithmic: matches!(
                prefs.drawing_type,
                DrawingType::LogarithmicLinear | DrawingType::Bode
            ),
            projection,
        });
        options
    }
}
