use super::*;

fn options(samples: u32) -> SpectrumOptions {
    SpectrumOptions {
        start: 0.0,
        stop: 2.0,
        samples,
        window: WindowFunction::Uniform,
        mode: SpectrumMode::Spectrum,
        endpoint_correction: true,
    }
}

fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() < 1e-10 * expected.abs().max(1.0),
        "{actual} vs {expected}"
    );
}

#[test]
fn spectrum_phase_uses_the_native_comparison_and_exact_turn_correction() {
    use std::f64::consts::{PI, TAU};

    for direction in [-1.0, 1.0] {
        for (excess, correction) in [(0.0005, 0.0), (0.002, TAU)] {
            let angle = direction * (PI + excess) / 2.0;
            let mut bins = [-angle, angle].map(|phase_radians| SpectrumBin {
                order: 0,
                frequency: 0.0,
                real: phase_radians.cos(),
                imaginary: phase_radians.sin(),
                magnitude: 1.0,
                phase_radians,
            });
            let original = bins;
            unwrap_spectrum_phase(&mut bins);
            assert_eq!(bins[0], original[0]);
            close(bins[1].phase_radians, direction.mul_add(-correction, angle));
            bins[1].phase_radians = angle;
            assert_eq!(bins, original);
        }
    }
}

#[test]
fn constant_endpoints_have_the_recovered_closed_form_quarter_bin_and_nyquist_terms()
-> Result<(), String> {
    for count in [128_u32, 256, 1024, 4096, 65_536] {
        let result = options(count).transform_samples(&vec![1.0; count as usize])?;
        close(result.bins[0].real, 1.0);
        close(result.bins[0].imaginary, 0.0);
        let pi = std::f64::consts::PI;
        let edge = (2.0 / pi) * (1.0 - 2.0 / pi) / f64::from(count);
        let quarter = result.bins[count as usize / 4];
        close(quarter.real, -edge);
        close(quarter.imaginary, -edge);
        let nyquist = result.bins[count as usize / 2];
        close(nyquist.real, 0.0);
        close(nyquist.imaginary, -2.0 / (pi * f64::from(count)));
    }
    Ok(())
}

#[test]
fn the_checkbox_is_distinct_from_absolute_time_phase_and_uses_untapered_endpoints()
-> Result<(), String> {
    let mut settings = options(128);
    settings.window = WindowFunction::Hanning;
    let samples = vec![1.0; 128];
    let result = settings.transform_samples(&samples)?;
    settings.start = 100.25;
    settings.stop = 102.25;
    let shifted = settings.transform_samples(&samples)?;
    assert_eq!(result.bins, shifted.bins);
    let pi = std::f64::consts::PI;
    let expected = -2.0 * (2.0 / pi) * (1.0 - 2.0 / pi) / 128.0;
    close(result.bins[32].real, expected);
    close(result.bins[32].imaginary, expected);
    settings.endpoint_correction = false;
    let uncorrected = settings.transform_samples(&samples)?;
    close(uncorrected.bins[32].magnitude, 0.0);
    assert!(result.bins[32].magnitude > 1e-3);
    Ok(())
}

#[test]
fn a_quarter_bin_cosine_uses_sinc_squared_and_both_endpoint_terms() -> Result<(), String> {
    let count = 128_u32;
    let samples: Vec<_> = (0..count)
        .map(|index| match index % 4 {
            0 => 1.0,
            2 => -1.0,
            _ => 0.0,
        })
        .collect();
    let result = options(count).transform_samples(&samples)?;
    // DFT/N is 1/2; last=0, first=1; sinc(pi/4)^2 = 8/pi^2.
    let pi = std::f64::consts::PI;
    let bin = result.bins[32];
    close(bin.real, 4.0 / (pi * pi));
    close(
        bin.imaginary,
        -(2.0 / pi) * (1.0 - 2.0 / pi) / f64::from(count),
    );
    close(bin.phase_radians, bin.imaginary.atan2(4.0 / (pi * pi)));
    Ok(())
}

#[test]
fn provider_modes_use_duration_and_window_gain_separately_from_psd_weights() -> Result<(), String> {
    for window in [
        WindowFunction::Uniform,
        WindowFunction::Hanning,
        WindowFunction::Flattop,
        WindowFunction::Blackman,
        WindowFunction::Hamming,
        WindowFunction::Bartlet,
    ] {
        let mut settings = options(128);
        settings.window = window;
        settings.endpoint_correction = false;
        for duration in [0.125, 2.0, 8.0] {
            settings.stop = duration;
            let spectrum = settings.transform_samples(&vec![3.0; 128])?;
            let mean = match window {
                WindowFunction::Uniform => 1.0,
                WindowFunction::Hanning | WindowFunction::Bartlet => 0.5,
                WindowFunction::Flattop => 1.0 / 4.6402,
                WindowFunction::Blackman => 0.42,
                WindowFunction::Hamming => 0.54,
            };
            close(
                spectrum.bins[0].magnitude,
                3.0 * mean * window.factors().amplitude_correction,
            );
            settings.mode = SpectrumMode::SpectralDensity;
            let density = settings.transform_samples(&vec![3.0; 128])?;
            for (bin, integral) in spectrum.bins.iter().zip(&density.bins) {
                close(integral.real, bin.real * duration);
                close(integral.imaginary, bin.imaginary * duration);
                close(integral.magnitude, bin.magnitude * duration);
            }
            close(
                spectrum.doubling_threshold,
                window.factors().doubling_threshold_bins / duration,
            );
            settings.mode = SpectrumMode::Spectrum;
        }
    }
    Ok(())
}

#[test]
fn table_resampling_precedes_correction_and_source_validation_stays_shared() -> Result<(), String> {
    let table = Table {
        columns: vec!["time".into(), "V(out)".into()],
        rows: vec![
            vec![0.0, 1.0],
            vec![0.5, 2.0],
            vec![1.0, 3.0],
            vec![2.0, 5.0],
        ],
    };
    let settings = options(128);
    let result = settings.transform_table(&table, "V(out)")?;
    let samples: Vec<_> = (0..128)
        .map(|index| 1.0 + f64::from(index) / 32.0)
        .collect();
    assert_eq!(result.bins, settings.transform_samples(&samples)?.bins);
    assert!(settings.transform_table(&table, "Missing").is_err());
    let invalid = Table {
        columns: vec!["frequency".into(), "V(out)".into()],
        ..table
    };
    assert!(settings.transform_table(&invalid, "V(out)").is_err());
    Ok(())
}

#[test]
fn invalid_inputs_and_unrepresentable_provider_values_are_refused() {
    let settings = options(128);
    assert!(settings.transform_samples(&[1.0; 127]).is_err());
    assert!(settings.transform_samples(&[f64::NAN; 128]).is_err());
    for (start, stop) in [(-1.0, 2.0), (0.0, 0.0), (0.0, f64::INFINITY)] {
        assert!(
            SpectrumOptions {
                start,
                stop,
                ..settings
            }
            .transform_samples(&[1.0; 128])
            .is_err()
        );
    }
    assert!(
        SpectrumOptions {
            samples: 127,
            ..settings
        }
        .transform_samples(&[1.0; 127])
        .is_err()
    );
    assert!(
        SpectrumOptions {
            stop: 1e308,
            mode: SpectrumMode::SpectralDensity,
            ..settings
        }
        .transform_samples(&[2.0; 128])
        .is_err()
    );
    close(phase(0.0, -0.0), 0.0);
    close(phase(-1.0, -0.0), std::f64::consts::PI);
}

#[test]
fn uncorrected_complex_bins_match_an_independent_direct_dft() -> Result<(), String> {
    let count = 128_u32;
    let samples: Vec<_> = (0..count)
        .map(|index| {
            let time = f64::from(index) / f64::from(count);
            let angle = std::f64::consts::TAU * time;
            (-0.7_f64).mul_add(
                (5.0 * angle).sin(),
                2.0_f64.mul_add((3.0 * angle).cos(), 3.0 + time),
            )
        })
        .collect();
    let settings = SpectrumOptions {
        endpoint_correction: false,
        mode: SpectrumMode::SpectralDensity,
        ..options(count)
    };
    let result = settings.transform_samples(&samples)?;
    for bin in result.bins {
        let mut expected = (0.0, 0.0);
        for (index, sample) in samples.iter().enumerate() {
            let angle = std::f64::consts::TAU
                * f64::from(bin.order)
                * f64::from(u32::try_from(index).unwrap())
                / f64::from(count);
            expected.0 += sample * angle.cos() * 2.0 / f64::from(count);
            expected.1 -= sample * angle.sin() * 2.0 / f64::from(count);
        }
        close(bin.real, expected.0);
        close(bin.imaginary, expected.1);
    }
    Ok(())
}
