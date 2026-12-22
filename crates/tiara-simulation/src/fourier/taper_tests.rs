use super::WindowFunction;

const WINDOWS: [WindowFunction; 6] = [
    WindowFunction::Uniform,
    WindowFunction::Hanning,
    WindowFunction::Flattop,
    WindowFunction::Blackman,
    WindowFunction::Hamming,
    WindowFunction::Bartlet,
];

fn close(actual: f64, expected: f64) {
    assert!(
        (actual - expected).abs() <= 1e-10 * expected.abs().max(1.0),
        "{actual} != {expected}"
    );
}

// Closed-form DFT/N of a constant multiplied by each periodic window.
// These coefficients also give convolution expectations for a mixed signal.
fn coefficient(window: WindowFunction, order: i32, samples: i32) -> f64 {
    let wrapped = order.rem_euclid(samples);
    let order = wrapped.min(samples - wrapped);
    match window {
        WindowFunction::Uniform => {
            if order == 0 {
                1.0
            } else {
                0.0
            }
        }
        WindowFunction::Hanning => match order {
            0 => 0.5,
            1 => -0.25,
            _ => 0.0,
        },
        WindowFunction::Flattop => {
            (match order {
                0 => 1.0,
                1 => -0.965,
                2 => 0.645,
                3 => -0.194,
                4 => 0.0161,
                _ => 0.0,
            }) / 4.6402
        }
        WindowFunction::Blackman => match order {
            0 => 0.42,
            1 => -0.25,
            2 => 0.04,
            _ => 0.0,
        },
        WindowFunction::Hamming => match order {
            0 => 0.54,
            1 => -0.23,
            _ => 0.0,
        },
        WindowFunction::Bartlet => {
            if order == 0 {
                0.5
            } else if order % 2 == 0 {
                0.0
            } else {
                let denominator = f64::from(samples)
                    * (std::f64::consts::PI * f64::from(order) / f64::from(samples)).sin();
                -2.0 / denominator.powi(2)
            }
        }
    }
}

#[test]
fn constant_window_spectra_match_analytic_coefficients_for_every_reference_count()
-> Result<(), String> {
    for exponent in 7..=16 {
        let samples = 1_i32 << exponent;
        let values = vec![1.0; usize::try_from(samples).map_err(|error| error.to_string())?];
        for window in WINDOWS {
            let result = window.transform(&values, 0.0, 4.0, false)?;
            assert_eq!(result.window, window);
            for bin in &result.transform.harmonics {
                let order = i32::try_from(bin.order).map_err(|error| error.to_string())?;
                close(bin.real, coefficient(window, order, samples));
                close(bin.imaginary, 0.0);
                close(bin.frequency, f64::from(order) / 4.0);
            }
        }
    }
    Ok(())
}

#[test]
fn windowed_mixtures_match_frequency_convolution_and_absolute_phase() -> Result<(), String> {
    let samples = 128;
    let values: Vec<_> = (0..samples)
        .map(|index| {
            let angle = std::f64::consts::TAU * f64::from(index) / f64::from(samples);
            (-3.0_f64).mul_add(
                (5.0 * angle).sin(),
                2.0_f64.mul_add((7.0 * angle).cos(), 0.75),
            )
        })
        .collect();
    for window in WINDOWS {
        for corrected in [false, true] {
            let result = window.transform(&values, 0.25, 1.25, corrected)?;
            for bin in &result.transform.harmonics {
                let order = i32::try_from(bin.order).map_err(|error| error.to_string())?;
                let real = 0.75_f64.mul_add(
                    coefficient(window, order, samples),
                    coefficient(window, order - 7, samples),
                ) + coefficient(window, order + 7, samples);
                let imaginary = 1.5
                    * (coefficient(window, order - 5, samples)
                        - coefficient(window, order + 5, samples));
                let angle = if corrected {
                    -std::f64::consts::TAU * 0.25 * f64::from(order)
                } else {
                    0.0
                };
                close(
                    bin.real,
                    real.mul_add(angle.cos(), -imaginary * angle.sin()),
                );
                close(
                    bin.imaginary,
                    real.mul_add(angle.sin(), imaginary * angle.cos()),
                );
            }
        }
    }
    Ok(())
}

#[test]
fn recovered_factors_retain_the_exact_typed_constants_without_psd_substitution()
-> Result<(), String> {
    let expected = [
        (0x3ff0_0000_0000_0000, 0x3ff0_0000_0000_0000),
        (0x4000_0000_0000_0000, 0x4000_0000_0000_0000),
        (0x4012_8f90_96bb_98c8, 0x400c_7ae1_47ae_147b),
        (0x4003_0c2f_837b_4a23, 0x4002_28f5_c28f_5c29),
        (0x3ffd_a12d_7731_8fc5, 0x3ffc_f5c2_8f5c_28f6),
        (0x4000_0000_0000_0000, 0x4000_0000_0000_0000),
    ];
    for (window, (gain, threshold)) in WINDOWS.into_iter().zip(expected) {
        let factors = window.factors();
        assert_eq!(factors.amplitude_correction.to_bits(), gain);
        assert_eq!(factors.doubling_threshold_bins.to_bits(), threshold);
        let result = window.transform(&[1.0; 128], 0.0, 1.0, false)?;
        close(
            result.transform.harmonics[0].real,
            coefficient(window, 0, 128),
        );
    }
    // These source constants deliberately differ from exact coherent gains.
    assert_ne!(
        WindowFunction::Blackman
            .factors()
            .amplitude_correction
            .to_bits(),
        (1.0_f64 / 0.42).to_bits()
    );
    assert_ne!(
        WindowFunction::Hamming
            .factors()
            .amplitude_correction
            .to_bits(),
        (1.0_f64 / 0.54).to_bits()
    );
    Ok(())
}

#[test]
fn tapered_energy_and_density_refer_to_the_samples_before_gain_correction() -> Result<(), String> {
    // The Hann window has DC=1/2 and conjugate bins -1/4. Mean square is 3/8.
    let result = WindowFunction::Hanning.transform(&[2.0; 128], 0.0, 4.0, false)?;
    let transform = result.transform;
    close(
        transform.mean_square.ok_or("Missing mean square")?,
        4.0 * 3.0 / 8.0,
    );
    close(
        transform.energy.ok_or("Missing energy")?,
        4.0 * 4.0 * 3.0 / 8.0,
    );
    let power: f64 = (0..=64)
        .map(|order| {
            transform
                .density(order)
                .and_then(|value| value.power.ok_or_else(|| "Missing power".into()))
        })
        .collect::<Result<Vec<_>, _>>()?
        .iter()
        .sum::<f64>()
        / 4.0;
    close(power, 4.0 * 3.0 / 8.0);
    Ok(())
}

#[test]
fn table_adapter_resamples_the_named_signal_before_tapering() -> Result<(), String> {
    use crate::simulator::Table;
    let table = Table {
        columns: vec!["time".into(), "V(out)".into(), "I(V1)".into()],
        rows: vec![vec![0.0, 5.0, 1.0], vec![1.0, 5.0, 3.0]],
    };
    for window in WINDOWS {
        let result =
            super::super::from_table_windowed(&table, "V(out)", 0.0, 1.0, 128, false, window)?;
        close(
            result.transform.harmonics[0].real,
            5.0 * coefficient(window, 0, 128),
        );
        assert!(
            super::super::from_table_windowed(&table, "missing", 0.0, 1.0, 128, false, window)
                .is_err()
        );
        assert!(
            super::super::from_table_windowed(&table, "V(out)", 0.0, 2.0, 128, false, window)
                .is_err()
        );
    }
    let result = super::super::from_table_windowed(
        &table,
        "I(V1)",
        0.0,
        1.0,
        128,
        false,
        WindowFunction::Hanning,
    )?;
    // The periodic Hann is symmetric around t=1/2, so the weighted linear ramp
    // 1+2t has mean (1+2*1/2)/2 = 1.
    close(result.transform.harmonics[0].real, 1.0);
    let uniform = super::super::from_table(&table, "I(V1)", 0.0, 1.0, 128, false)?;
    let values: Vec<_> = (0..128)
        .map(|index| 2.0_f64.mul_add(f64::from(index) / 128.0, 1.0))
        .collect();
    let direct = super::super::transform(&values, 0.0, 1.0, false)?;
    assert_eq!(
        serde_json::to_value(uniform).map_err(|error| error.to_string())?,
        serde_json::to_value(direct).map_err(|error| error.to_string())?
    );
    Ok(())
}

#[test]
fn invalid_windows_and_hidden_nonfinite_samples_are_refused() {
    for window in WINDOWS {
        assert!(window.transform(&[1.0; 127], 0.0, 1.0, false).is_err());
        assert!(window.transform(&[], 0.0, 1.0, false).is_err());
        assert!(window.transform(&[1.0; 128], 1.0, 1.0, false).is_err());
        assert!(
            window
                .transform(&[1.0; 128], 0.0, f64::INFINITY, false)
                .is_err()
        );
        for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let mut samples = [1.0; 128];
            samples[0] = value;
            assert!(window.transform(&samples, 0.0, 1.0, false).is_err());
        }
    }
}
