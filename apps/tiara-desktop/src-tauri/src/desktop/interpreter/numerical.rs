//! The Interpreter stores these records in the IPR. The Design Tool has
//! independent application preferences. Neither file grants write access.
use super::{DrawingPreferencesState, EditorState, ExitPending, Ordering, Session, State};
use crate::desktop::with_editor;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use tiara_format_ipr::Configuration;
use tiara_formats::numeric_format::NumericalFormat;

static NEXT: AtomicU64 = AtomicU64::new(1);
const STALE: &str = "Reopen Numerical format & Precisions for this document.";

#[derive(Debug, Clone, Copy, PartialEq, Deserialize, Serialize)]
pub(super) struct Values {
    notation: u8,
    angle: u8,
    complex: u8,
    imaginary: u8,
    precision: u8,
    step: f64,
    subdivisions: i32,
}

impl Default for Values {
    fn default() -> Self {
        Self::from_config(&DrawingPreferencesState::default().configuration(None))
    }
}

impl Values {
    fn from_config(cfg: &Configuration) -> Self {
        Self {
            notation: cfg.notation,
            angle: cfg.angle,
            complex: cfg.complex,
            imaginary: cfg.imaginary,
            precision: u8::try_from(cfg.precision).unwrap_or(u8::MAX),
            step: cfg.differentiation_step,
            subdivisions: cfg.integration_subdivisions,
        }
    }

    fn store(self, cfg: &mut Configuration) {
        cfg.notation = self.notation;
        cfg.angle = self.angle;
        cfg.complex = self.complex;
        cfg.imaginary = self.imaginary;
        cfg.precision = self.precision.into();
        cfg.differentiation_step = self.step;
        cfg.integration_subdivisions = self.subdivisions;
    }

    const fn display(self) -> Result<NumericalFormat, &'static str> {
        if self.notation > 2 || self.angle > 1 || self.complex > 1 || self.imaginary > 1 {
            return Err("Choose a supported notation, angle, complex format and imaginary unit.");
        }
        if self.precision > 12 {
            return Err("Display precision must be between 0 and 12.");
        }
        Ok(NumericalFormat {
            notation: self.notation,
            angle: self.angle,
            complex: self.complex,
            imaginary: self.imaginary,
            precision: self.precision,
        })
    }

    // The permission takes effect after integer parsing, before range
    // validation. Display and math are two distinct commit points.
    fn apply(&mut self, input: &Controls, session: &Session) -> Result<(), &'static str> {
        let precision = input
            .precision
            .trim()
            .parse::<i32>()
            .map_err(|_| "Display precision must be an integer.")?;
        session
            .allow_values
            .store(input.allow_component_values, Ordering::Release);
        let display = Self {
            notation: input.notation,
            angle: input.angle,
            complex: input.complex,
            imaginary: input.imaginary,
            precision: u8::try_from(precision).unwrap_or(u8::MAX),
            ..*self
        };
        display.display()?;
        *self = display;
        let step = input
            .differentiation_step
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|value| value.is_finite() && *value > 0.0)
            .ok_or("Differentiation step must be a positive finite number.")?;
        let subdivisions = input
            .integration_subdivisions
            .trim()
            .parse::<i32>()
            .ok()
            .filter(|n| *n > 0)
            .ok_or("Integration subdivisions must be a positive integer.")?;
        self.step = step;
        self.subdivisions = subdivisions;
        Ok(())
    }
}

pub(super) fn program_format(cfg: Option<&Configuration>) -> Result<NumericalFormat, String> {
    cfg.map_or_default(Values::from_config)
        .display()
        .map_err(String::from)
}

#[derive(Default)]
pub(super) struct Design {
    values: Values,
    path: Option<PathBuf>,
}

impl Session {
    pub(in crate::desktop) fn with_design_path(path: PathBuf) -> Self {
        let values = std::fs::read(&path)
            .ok()
            .and_then(|bytes| serde_json::from_slice::<Values>(&bytes).ok())
            .filter(|v| {
                v.display().is_ok() && v.step.is_finite() && v.step > 0.0 && v.subdivisions > 0
            })
            .unwrap_or_default();
        Self {
            design: std::sync::Mutex::new(Design {
                path: Some(path),
                values,
            }),
            ..Self::default()
        }
    }

    fn design_settings(&self) -> Result<std::sync::MutexGuard<'_, Design>, String> {
        self.design
            .lock()
            .map_err(|_| "Cannot access Design Tool preferences.".into())
    }

    pub(in crate::desktop) fn design_format(&self) -> Result<NumericalFormat, String> {
        self.design_settings()?
            .values
            .display()
            .map_err(String::from)
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Controls {
    notation: u8,
    angle: u8,
    complex: u8,
    imaginary: u8,
    precision: String,
    differentiation_step: String,
    integration_subdivisions: String,
    allow_component_values: bool,
}

#[derive(Serialize)]
pub struct Dialog {
    session: String,
    controls: Controls,
}

#[derive(Serialize)]
pub struct Reply {
    changed: bool,
    #[serde(rename = "permissionChanged")]
    permission_changed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    error: Option<String>,
}

#[tauri::command]
pub fn open_numerical_format(
    state: EditorState<'_>,
    interpreter: State<'_, Session>,
    exiting: State<'_, ExitPending>,
    owner: Option<String>,
) -> Result<Dialog, String> {
    let _operation = interpreter.begin(&exiting)?;
    let design = owner
        .as_deref()
        .map(|id| {
            with_editor(&state, |editor| {
                editor.check_design_owner(id)?;
                Ok(interpreter.design_settings()?.values)
            })
        })
        .transpose()?;
    let session = format!("numerical-{}", NEXT.fetch_add(1, Ordering::Relaxed));
    let mut doc = interpreter.lock()?;
    let cfg = doc.program.configuration.as_ref();
    let values = design.unwrap_or_else(|| cfg.map_or_default(Values::from_config));
    let precision = if design.is_none() {
        cfg.map_or_else(|| i32::from(values.precision), |c| c.precision)
    } else {
        values.precision.into()
    };
    doc.dialog = Some((session.clone(), owner));
    drop(doc);
    Ok(Dialog {
        session,
        controls: Controls {
            notation: values.notation,
            angle: values.angle,
            complex: values.complex,
            imaginary: values.imaginary,
            precision: precision.to_string(),
            differentiation_step: values.step.to_string(),
            integration_subdivisions: values.subdivisions.to_string(),
            allow_component_values: interpreter.allow_values.load(Ordering::Acquire),
        },
    })
}

#[tauri::command]
pub fn change_numerical_format(
    state: EditorState<'_>,
    interpreter: State<'_, Session>,
    exiting: State<'_, ExitPending>,
    owner: Option<String>,
    session: String,
    controls: Option<Controls>,
) -> Result<Reply, String> {
    let _operation = interpreter.begin(&exiting)?;
    let key = (session, owner);
    let mut reply = Reply {
        changed: false,
        permission_changed: false,
        error: None,
    };
    if interpreter.lock()?.dialog.as_ref() != Some(&key) {
        return if controls.is_none() {
            Ok(reply)
        } else {
            Err(STALE.into())
        };
    }
    let permission = interpreter.allow_values.load(Ordering::Acquire);
    if let Some(input) = controls {
        if let Some(id) = &key.1 {
            with_editor(&state, |editor| {
                editor.check_design_owner(id)?;
                let mut design = interpreter.design_settings()?;
                let mut next = design.values;
                reply.error = next.apply(&input, &interpreter).err().map(String::from);
                if next != design.values {
                    if let Some(path) = &design.path {
                        let data = serde_json::to_vec(&next).map_err(|e| e.to_string())?;
                        tiara_formats::atomic_file::write(path, &data)
                            .map_err(|e| e.to_string())?;
                    }
                    design.values = next;
                    editor.set_design_format(next.display()?);
                    reply.changed = true;
                }
                drop(design);
                Ok(())
            })?;
        } else {
            let mut doc = interpreter.lock()?;
            let config = &mut doc.program.configuration;
            let mut next = config.as_ref().map_or_default(Values::from_config);
            let original = next;
            reply.error = next.apply(&input, &interpreter).err().map(String::from);
            if next != original || (config.is_none() && reply.error.is_none()) {
                next.store(
                    config.get_or_insert_with(|| {
                        DrawingPreferencesState::default().configuration(None)
                    }),
                );
                interpreter.dirty.store(true, Ordering::Release);
                reply.changed = true;
            }
            drop(doc);
        }
        interpreter.lock()?.proposal = None;
        reply.permission_changed = permission != interpreter.allow_values.load(Ordering::Acquire);
    }
    if reply.error.is_none() {
        interpreter.lock()?.dialog = None;
    }
    Ok(reply)
}
