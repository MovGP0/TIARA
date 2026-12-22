use super::{CoefficientFormat, MAX_SAMPLES, resample, transform};

#[test]
fn recovered_series_formats_keep_nyquist_scaling_separate_from_spectral_power() -> Result<(), String>
{
    let samples = [2.0, -2.0, 2.0, -2.0, 2.0, -2.0, 2.0, -2.0];
    let result = transform(&samples, 0.0, 1.0, false)?;
    let bin = result.harmonics[4];
    close(bin.amplitude, 2.0);
    close(bin.rms, 2.0);
    close(
        bin.representation(CoefficientFormat::CosinePhase)[0].ok_or("Missing D")?,
        4.0,
    );
    close(
        bin.representation(CoefficientFormat::ComplexPhase)[0].ok_or("Missing C")?,
        2.0,
    );
    close(
        bin.representation(CoefficientFormat::SineCosine)[0].ok_or("Missing A")?,
        4.0,
    );
    close(
        bin.representation(CoefficientFormat::RmsPhase)[0].ok_or("Missing RMS")?,
        2.0 * std::f64::consts::SQRT_2,
    );
    close(
        bin.representation(CoefficientFormat::EffectiveComponents)[0]
            .ok_or("Missing effective A")?,
        2.0 * std::f64::consts::SQRT_2,
    );
    Ok(())
}

#[test]
fn recovered_thd_uses_complex_coefficients_even_at_nyquist() -> Result<(), String> {
    let samples: Vec<_> = (0..128)
        .map(|index| {
            let angle = std::f64::consts::TAU * f64::from(index) / 128.0;
            let nyquist = if index % 2 == 0 { 0.5 } else { -0.5 };
            angle.cos() + nyquist
        })
        .collect();
    let result = transform(&samples, 0.0, 1.0, false)?;
    // Each normalized complex coefficient has magnitude 0.5. The recovered
    // coefficient-grid publisher sums those magnitudes, without RMS weights.
    close(result.thd_percent(64)?.ok_or("Missing THD")?, 100.0);
    Ok(())
}

#[test]
fn every_reference_sample_count_preserves_a_known_two_tone_signal() -> Result<(), String> {
    for exponent in 7..=16 {
        let number = 1_u32 << exponent;
        let samples: Vec<_> = (0..number)
            .map(|index| {
                let angle = std::f64::consts::TAU * f64::from(index) / f64::from(number);
                (-3.0_f64).mul_add(
                    (5.0 * angle).sin(),
                    2.0_f64.mul_add((17.0 * angle).cos(), 1.0),
                )
            })
            .collect();
        let result = transform(&samples, 0.0, 0.25, false)?;
        close(result.harmonics[17].amplitude, 2.0);
        close(result.harmonics[5].amplitude, 3.0);
        close(
            result.harmonics[5]
                .phase_degrees
                .ok_or("Missing sine phase")?,
            90.0,
        );
        close(result.harmonics[17].frequency, 17.0 / 0.25);
        close(
            result.mean_square.ok_or("Missing signal power")?,
            1.0 + 4.0 / 2.0 + 9.0 / 2.0,
        );
    }
    Ok(())
}

#[test]
fn density_bins_integrate_to_power_and_energy() -> Result<(), String> {
    let samples: Vec<_> = (0..128)
        .map(|index| {
            let angle = std::f64::consts::TAU * f64::from(index) / 128.0;
            2.0_f64.mul_add(angle.cos(), 1.0)
        })
        .collect();
    let result = transform(&samples, 0.0, 4.0, true)?;
    let mut integrated_power = 0.0;
    let mut integrated_energy = 0.0;
    for order in 0..=64 {
        let density = result.density(order)?;
        integrated_power += density.power.ok_or("Missing density")? / 4.0;
        integrated_energy += density.energy.ok_or("Missing density")? / 4.0;
    }
    close(integrated_power, 1.0 + 2.0_f64.powi(2) / 2.0);
    close(integrated_energy, integrated_power * 4.0);
    assert!(result.density(65).is_err());
    let mut damaged = result;
    damaged.harmonics.clear();
    assert!(damaged.thd_percent(4).is_err());
    Ok(())
}

#[test]
fn transient_table_adapter_selects_the_named_output_and_refuses_other_domains() -> Result<(), String>
{
    use crate::simulator::Table;
    let table = Table {
        columns: vec!["time".into(), "V(out)".into(), "I(V1)".into()],
        rows: vec![vec![0.0, 5.0, 1.0], vec![1.0, 5.0, 2.0]],
    };
    let result = super::from_table(&table, "V(out)", 0.0, 1.0, 128, true)?;
    close(result.harmonics[0].real, 5.0);
    assert!(result.thd_percent(10)?.is_none());
    assert!(super::from_table(&table, "missing", 0.0, 1.0, 128, true).is_err());
    assert!(super::from_table(&table, "time", 0.0, 1.0, 128, true).is_err());
    let mut damaged = table.clone();
    damaged.columns[0] = "frequency".into();
    assert!(super::from_table(&damaged, "V(out)", 0.0, 1.0, 128, true).is_err());
    damaged = table.clone();
    damaged.rows[1].pop();
    assert!(super::from_table(&damaged, "V(out)", 0.0, 1.0, 128, true).is_err());
    damaged = table.clone();
    damaged.columns[2] = "V(out)".into();
    assert!(super::from_table(&damaged, "V(out)", 0.0, 1.0, 128, true).is_err());
    assert_eq!(table.columns[0], "time");
    Ok(())
}

#[test]
fn a_time_step_that_collapses_in_the_middle_is_refused() {
    let start = 1.0_f64;
    let stop = f64::from_bits(start.to_bits() + 96);
    // Each nominal step is 0.75 ULP. Endpoint-only checks miss repeated times.
    assert!(transform(&[1.0; 128], start, stop, true).is_err());
    assert!(resample(&[[start, 0.0], [stop, 1.0]], start, stop, 128).is_err());
}

fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 1e-10 * expected.abs().max(1.0),
        "{actual} != {expected}"
    );
}

#[test]
fn analytic_harmonics_preserve_coefficients_phase_rms_energy_and_distortion() -> Result<(), String>
{
    let samples: Vec<_> = (0..128)
        .map(|index| {
            let angle = std::f64::consts::TAU * f64::from(index) / 128.0;
            2.0_f64.mul_add(
                (3.0 * angle).cos(),
                3.0_f64.mul_add(angle.sin(), 4.0_f64.mul_add(angle.cos(), 3.0)),
            )
        })
        .collect();
    let result = transform(&samples, 0.0, 2.0, true)?;
    let dc = result.harmonics[0];
    close(dc.real, 3.0);
    close(dc.amplitude, 3.0);
    close(dc.rms, 3.0);
    let fundamental = result.harmonics[1];
    close(fundamental.frequency, 0.5);
    close(fundamental.real, 2.0);
    close(fundamental.imaginary, -1.5);
    close(fundamental.cosine, 4.0);
    close(fundamental.sine, 3.0);
    close(fundamental.amplitude, 5.0);
    close(fundamental.rms, 5.0 / 2.0_f64.sqrt());
    close(
        fundamental.phase_degrees.ok_or("Missing phase")?,
        (-3.0_f64).atan2(4.0).to_degrees(),
    );
    close(result.harmonics[3].amplitude, 2.0);
    let mean_square = [
        3.0_f64.powi(2),
        4.0_f64.powi(2) / 2.0,
        3.0_f64.powi(2) / 2.0,
        2.0_f64.powi(2) / 2.0,
    ]
    .iter()
    .sum();
    close(result.mean_square.ok_or("Missing power")?, mean_square);
    close(result.energy.ok_or("Missing energy")?, mean_square * 2.0);
    close(
        result.thd_percent(3)?.ok_or("Missing THD")?,
        2.0 / 5.0 * 100.0,
    );
    close(result.thd_percent(1)?.ok_or("Missing THD")?, 0.0);
    assert!(result.thd_percent(0).is_err());
    assert!(result.thd_percent(65).is_err());
    for format in [
        CoefficientFormat::CosinePhase,
        CoefficientFormat::ComplexPhase,
        CoefficientFormat::SineCosine,
        CoefficientFormat::RmsPhase,
        CoefficientFormat::EffectiveComponents,
    ] {
        let [first, second] = fundamental.representation(format);
        let expected = match format {
            CoefficientFormat::CosinePhase => [5.0, (-3.0_f64).atan2(4.0).to_degrees()],
            CoefficientFormat::ComplexPhase => [2.5, (-3.0_f64).atan2(4.0).to_degrees()],
            CoefficientFormat::SineCosine => [4.0, 3.0],
            CoefficientFormat::RmsPhase => {
                [5.0 / 2.0_f64.sqrt(), (-3.0_f64).atan2(4.0).to_degrees()]
            }
            CoefficientFormat::EffectiveComponents => [4.0 / 2.0_f64.sqrt(), 3.0 / 2.0_f64.sqrt()],
        };
        close(first.ok_or("Missing coefficient")?, expected[0]);
        close(second.ok_or("Missing coefficient")?, expected[1]);
    }
    Ok(())
}

#[test]
fn phase_correction_uses_absolute_time_instead_of_the_sample_window_origin() -> Result<(), String> {
    let start = 0.125;
    let phase = std::f64::consts::PI / 6.0;
    let samples: Vec<_> = (0..128)
        .map(|index| {
            let time = start + f64::from(index) / 128.0;
            std::f64::consts::TAU.mul_add(time, phase).cos()
        })
        .collect();
    let relative = transform(&samples, start, start + 1.0, false)?;
    let absolute = transform(&samples, start, start + 1.0, true)?;
    close(
        relative.harmonics[1].phase_degrees.ok_or("Missing phase")?,
        std::f64::consts::TAU.mul_add(start, phase).to_degrees(),
    );
    close(
        absolute.harmonics[1].phase_degrees.ok_or("Missing phase")?,
        phase.to_degrees(),
    );
    close(absolute.harmonics[1].amplitude, 1.0);
    close(
        relative.energy.ok_or("Missing energy")?,
        absolute.energy.ok_or("Missing energy")?,
    );
    Ok(())
}

#[test]
fn dc_and_nyquist_are_not_doubled_and_zero_fundamental_has_no_thd() -> Result<(), String> {
    let samples: Vec<_> = (0..8)
        .map(|index| if index % 2 == 0 { 2.0 } else { -2.0 })
        .collect();
    let result = transform(&samples, 0.0, 2.0, true)?;
    close(result.harmonics[4].amplitude, 2.0);
    close(result.harmonics[4].real, 2.0);
    close(result.harmonics[4].rms, 2.0);
    close(result.mean_square.ok_or("Missing power")?, 4.0);
    close(result.energy.ok_or("Missing energy")?, 8.0);
    assert!(result.thd_percent(4)?.is_none());
    let dc = transform(&[3.0; 128], 0.0, 1.0, true)?;
    close(dc.harmonics[0].amplitude, 3.0);
    assert!(dc.thd_percent(8)?.is_none());
    let zero = transform(&[0.0; 128], 0.0, 1.0, true)?;
    assert!(
        zero.harmonics
            .iter()
            .all(|harmonic| harmonic.phase_degrees.is_none())
    );
    close(zero.energy.ok_or("Missing zero energy")?, 0.0);
    Ok(())
}

#[test]
fn the_full_sample_count_preserves_an_impulse_and_parseval_energy() -> Result<(), String> {
    let mut samples = vec![0.0; MAX_SAMPLES];
    samples[0] = 1.0;
    let result = transform(&samples, 0.0, 1.0, false)?;
    assert_eq!(result.harmonics.len(), MAX_SAMPLES / 2 + 1);
    let expected = 1.0 / f64::from(u32::try_from(MAX_SAMPLES).map_err(|_| "Sample count")?);
    for harmonic in &result.harmonics {
        close(harmonic.real, expected);
        close(harmonic.imaginary, 0.0);
    }
    close(result.energy.ok_or("Missing energy")?, expected);
    Ok(())
}

#[test]
fn resampling_is_half_open_linear_and_does_not_modify_the_source() -> Result<(), String> {
    let points = [[0.0, 3.0], [0.3, 3.6], [0.8, 4.6], [1.0, 5.0]];
    let original = points;
    let samples = resample(&points, 0.0, 1.0, 8)?;
    for (index, actual) in samples.iter().enumerate() {
        close(
            *actual,
            3.0 + 2.0 * f64::from(u32::try_from(index).map_err(|_| "Sample index")?) / 8.0,
        );
    }
    close(samples[7], 4.75);
    assert_eq!(points, original);
    let extreme = resample(&[[0.0, -f64::MAX], [1.0, f64::MAX]], 0.0, 1.0, 2)?;
    assert!(extreme.iter().all(|value| value.is_finite()));
    close(extreme[1], 0.0);
    Ok(())
}

#[test]
fn invalid_or_uncovered_data_is_refused_before_a_transform_can_be_used() {
    for samples in [
        vec![],
        vec![1.0],
        vec![1.0; 3],
        vec![1.0; MAX_SAMPLES * 2],
        vec![f64::NAN; 128],
        vec![f64::INFINITY; 128],
    ] {
        assert!(transform(&samples, 0.0, 1.0, true).is_err());
    }
    for (start, stop) in [
        (1.0, 0.0),
        (0.0, 0.0),
        (f64::NAN, 1.0),
        (0.0, f64::INFINITY),
        (1e20, 1e20 + 1.0),
        (0.0, f64::MIN_POSITIVE * f64::EPSILON),
    ] {
        assert!(transform(&[1.0; 128], start, stop, true).is_err());
    }
    for points in [
        vec![],
        vec![[0.0, 1.0]],
        vec![[0.0, 1.0], [0.0, 2.0]],
        vec![[1.0, 1.0], [0.0, 2.0]],
        vec![[0.0, f64::NAN], [1.0, 2.0]],
        vec![[0.1, 1.0], [1.0, 2.0]],
        vec![[0.0, 1.0], [0.9, 2.0]],
    ] {
        assert!(resample(&points, 0.0, 1.0, 128).is_err());
    }
}

#[test]
fn numeric_limits_keep_representable_coefficients_and_name_unrepresentable_energy()
-> Result<(), String> {
    let large = transform(&[1e200; 128], 0.0, 1.0, true)?;
    close(large.harmonics[0].real / 1e200, 1.0);
    assert!(large.mean_square.is_none());
    assert!(large.energy.is_none());
    let small = transform(&[1e-200; 128], 0.0, 1.0, true)?;
    close(small.harmonics[0].real / 1e-200, 1.0);
    assert!(small.mean_square.is_none());
    assert!(small.energy.is_none());
    let finite_energy = transform(&[1e200; 128], 0.0, 1e-200, true)?;
    close(
        finite_energy.energy.ok_or("Missing finite energy")? / 1e200,
        1.0,
    );
    Ok(())
}
