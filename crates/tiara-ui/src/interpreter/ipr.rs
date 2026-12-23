//! Bridges the existing interpreter host contracts to the standalone IPR codec.
use super::{InterpreterConfiguration, IprDecoder, IprSerializer};
use crate::numerical_format::{AngleUnit, ComplexNotation, ImaginarySymbol, NumericalNotation};
use std::io::{Error, ErrorKind, Result};
use std::path::Path;
use tiara_format_ipr::{Configuration, Program};
use tiara_format_ports::{ExportMapper, ImportMapper};

pub struct Ipr;

fn unsupported() -> Error {
    Error::new(
        ErrorKind::InvalidData,
        "Unrepresentable interpreter settings",
    )
}

impl ImportMapper<Configuration, InterpreterConfiguration> for Ipr {
    type Error = Error;
    fn to_model(&self, cfg: &Configuration) -> Result<InterpreterConfiguration> {
        let mut model = InterpreterConfiguration::new(Vec::new());
        let n = &mut model.numerical.numerical;
        n.notation = match cfg.notation {
            0 => NumericalNotation::Scaled,
            1 => NumericalNotation::Fixed,
            2 => NumericalNotation::Exponential,
            _ => return Err(unsupported()),
        };
        n.angle = match cfg.angle {
            0 => AngleUnit::Degrees,
            1 => AngleUnit::Radians,
            _ => return Err(unsupported()),
        };
        n.complex = match cfg.complex {
            0 => ComplexNotation::Algebraic,
            1 => ComplexNotation::Polar,
            _ => return Err(unsupported()),
        };
        n.imaginary = match cfg.imaginary {
            0 => ImaginarySymbol::I,
            1 => ImaginarySymbol::J,
            _ => return Err(unsupported()),
        };
        n.displayed_precision = cfg.precision;
        let m = &mut model.numerical.math;
        m.differentiation_step = cfg.differentiation_step;
        m.integration_subdivisions = cfg.integration_subdivisions;
        m.internal_step = cfg.internal_step;
        m.internal_count = cfg.internal_count;
        if !matches!(cfg.drawing_type, 0..=3 | 5) {
            return Err(unsupported());
        }
        model.drawing.active_type = cfg.drawing_type;
        let p = &mut model.drawing.preferences;
        p.drawing_type = cfg.drawing_type;
        p.parameter_unit.clone_from(&cfg.parameter_unit);
        p.result_unit.clone_from(&cfg.result_unit);
        p.parameter_name.clone_from(&cfg.parameter_name);
        p.result_name.clone_from(&cfg.result_name);
        model.curve_label.clone_from(&cfg.curve_label);
        p.left_limit = cfg.left_limit;
        p.right_limit = cfg.right_limit;
        p.subdivisions = cfg.subdivisions;
        Ok(model)
    }
}

impl ExportMapper<InterpreterConfiguration, Configuration> for Ipr {
    type Error = Error;
    fn to_record(&self, model: &InterpreterConfiguration) -> Result<Configuration> {
        let n = model.numerical.numerical;
        let m = model.numerical.math;
        let p = &model.drawing.preferences;
        if p.drawing_type != model.drawing.active_type
            || !matches!(p.drawing_type, 0..=3 | 5)
            || m.internal_flag != 0
            || !p.retained_settings.is_empty()
        {
            return Err(unsupported());
        }
        Ok(Configuration {
            notation: match n.notation {
                NumericalNotation::Scaled => 0,
                NumericalNotation::Fixed => 1,
                NumericalNotation::Exponential => 2,
            },
            angle: u8::from(n.angle == AngleUnit::Radians),
            complex: u8::from(n.complex == ComplexNotation::Polar),
            imaginary: u8::from(n.imaginary == ImaginarySymbol::J),
            precision: n.displayed_precision,
            differentiation_step: m.differentiation_step,
            integration_subdivisions: m.integration_subdivisions,
            internal_step: m.internal_step,
            internal_count: m.internal_count,
            drawing_type: p.drawing_type,
            parameter_unit: p.parameter_unit.clone(),
            result_unit: p.result_unit.clone(),
            parameter_name: p.parameter_name.clone(),
            result_name: p.result_name.clone(),
            curve_label: model.curve_label.clone(),
            left_limit: p.left_limit,
            right_limit: p.right_limit,
            subdivisions: p.subdivisions,
        })
    }
}

impl IprDecoder for Ipr {
    type Error = Error;
    fn decode_program(
        &mut self,
        source: &str,
        configuration: &mut InterpreterConfiguration,
    ) -> Result<String> {
        let doc = Program::parse(source.as_bytes())?;
        if let Some(record) = doc.configuration {
            let mut mapped = self.to_model(&record)?;
            // Host handles have no on-disk representation.
            mapped.values = std::mem::take(&mut configuration.values);
            *configuration = mapped;
        }
        Ok(doc.source)
    }
}

impl IprSerializer for Ipr {
    type Error = Error;
    fn write_ipr(
        &mut self,
        path: &Path,
        program_lines: &[String],
        configuration: &InterpreterConfiguration,
        include_configuration: bool,
    ) -> Result<()> {
        let record = include_configuration
            .then(|| self.to_record(configuration))
            .transpose()?;
        let doc = Program::new(program_lines.join("\r\n"), record);
        tiara_formats::atomic_file::write(path, &doc.encode()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_round_trip_and_invalid_input_does_not_replace_state() -> Result<()> {
        let mut model = InterpreterConfiguration::new(vec![8]);
        let mut cfg = Ipr.to_record(&model)?;
        cfg.curve_label = "spectrum".into();
        cfg.drawing_type = 1;
        cfg.notation = 2;
        cfg.imaginary = 0;
        let source = |cfg: Configuration| -> Result<String> {
            String::from_utf8(Program::new("x=2\n".into(), Some(cfg)).encode()?)
                .map_err(Error::other)
        };
        assert_eq!(
            Ipr.decode_program(&source(cfg.clone())?, &mut model)?,
            "x=2\n"
        );
        assert_eq!(model.values(), [8]);
        assert_eq!(Ipr.to_record(&model)?, cfg);
        let before = model.clone();
        cfg.notation = 255;
        assert!(Ipr.decode_program(&source(cfg)?, &mut model).is_err());
        assert_eq!(before, model);
        model.numerical.math.internal_flag = 1;
        assert!(Ipr.to_record(&model).is_err());
        Ok(())
    }
}
