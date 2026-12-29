//! Native generator programs travel alongside the deck. A text card alone
//! cannot supply interpreter source or access the host environment.
use super::{Error, Excitation, Waveform};
use crate::interpreter::{Bindings, Diagnostic, SignalProgram};
use crate::spice_netlist::{NATIVE_SIGNAL_CLAUSE, NativePrograms};
use std::{fmt, sync::Arc};

self_cell::self_cell!(
    struct Compiled {
        owner: String,
        #[covariant]
        dependent: SignalProgram,
    }
);

pub struct ProgramDrive {
    name: String,
    bias: f64,
    code: Compiled,
    bindings: Bindings,
}

impl fmt::Debug for ProgramDrive {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Signal").field(&self.name).finish()
    }
}

impl PartialEq for ProgramDrive {
    fn eq(&self, other: &Self) -> bool {
        // Only clones of a drive are guaranteed to share its circuit bindings.
        std::ptr::eq(self, other)
    }
}

fn failure(name: &str, detail: &str) -> Error {
    Error::DeviceConstraint {
        device: name.into(),
        detail: format!("Signal(t) {detail}"),
    }
}

fn diagnostic(name: &str, phase: &str, why: &Diagnostic) -> Error {
    failure(
        name,
        &format!(
            "{phase} at line {}, column {}: {}",
            why.line, why.column, why.message
        ),
    )
}

impl ProgramDrive {
    pub(super) fn at(&self, time: f64) -> Result<f64, Error> {
        let level = self
            .code
            .borrow_dependent()
            .at(time, &self.bindings)
            .map_err(|why| diagnostic(&self.name, &format!("evaluation at t={time:e} s"), &why))?;
        biased(&self.name, time, self.bias, level)
    }

    pub(super) fn derivative_error(&self) -> Error {
        failure(
            &self.name,
            "has no exact right derivative for this circuit constraint.",
        )
    }
}

pub fn biased(name: &str, time: f64, bias: f64, level: f64) -> Result<f64, Error> {
    let value = bias + level;
    if value.is_finite() {
        Ok(value)
    } else {
        Err(failure(
            name,
            &format!("overflows with DC bias at t={time:e} s."),
        ))
    }
}

pub fn read_with_programs(
    line: &str,
    programs: Option<&NativePrograms>,
) -> Result<Excitation, Error> {
    let Some(prefix) = line
        .trim_end()
        .strip_suffix(NATIVE_SIGNAL_CLAUSE)
        .filter(|s| s.ends_with(char::is_whitespace))
    else {
        return super::read(line);
    };
    let mut source = super::read(prefix)?;
    let name = prefix.split_whitespace().next().unwrap_or_default();
    let (programs, text) = programs
        .and_then(|p| Some((p, p.sources.get(name)?)))
        .ok_or_else(|| failure(name, "requires a native generator program."))?;
    let code = Compiled::try_new(text.clone(), |text| SignalProgram::compile(text))
        .map_err(|why| diagnostic(name, "compile error", &why))?;
    let mut bindings = Bindings::default();
    bindings.bind_inputs(&programs.inputs);
    source.waveform = Some(Waveform::Program(Arc::new(ProgramDrive {
        name: name.into(),
        bias: source.dc,
        code,
        bindings,
    })));
    Ok(source)
}
