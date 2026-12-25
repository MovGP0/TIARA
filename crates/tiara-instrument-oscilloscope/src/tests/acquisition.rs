use super::*;

fn trace(scope: &Scope, index: usize) -> &Trace {
    scope.capture().unwrap().channels[index].as_ref().unwrap()
}

fn run_batch(scope: &mut Scope, signal: impl Fn(u32) -> [f64; 4]) -> Result<(), String> {
    let ticks = scope.settings().ticks(scope.last_ps)?;
    let frames = batch(scope.connections(), &ticks, signal)?;
    scope.update(&frames)
}

#[test]
fn coupling_ground_probe_gain_bias_and_labels_preserve_legacy_samples() -> Result<(), String> {
    let mut scope = Scope::new(probes(1)?)?;
    let mut settings = scope.settings();
    settings.channels[0].coupling = Coupling::Ac;
    settings.channels[1].coupling = Coupling::Ground;
    settings.channels[2].probe_ratio = 10.0;
    settings.channels[2].bias = 3.0;
    settings.channels[2].inverted = true;
    settings.channels[2].unit = Unit::A;
    settings.channels[2].label = serde_json::from_str("\"Motor Ω\"").unwrap();
    settings.channels[2].offset_volts = 100.0;
    settings.trigger.level_volts = 100.0;
    scope.configure(settings)?;
    run_batch(&mut scope, |i| {
        [4.0 + (TAU * f64::from(i) / 100.0).sin(), 8.0, 2.0, 5.0]
    })?;
    assert!(trace(&scope, 0).measurements.mean_volts.abs() < 0.01);
    close(trace(&scope, 0).raw[0], 4.0);
    close(trace(&scope, 1).measurements.max_volts, 0.0);
    close(trace(&scope, 1).raw[0], 8.0);
    close(trace(&scope, 2).measurements.mean_volts, -17.0);
    close(trace(&scope, 3).measurements.mean_volts, 5.0);
    let mut saved = serde_json::to_value(scope.settings()).unwrap();
    assert_eq!(saved["channels"][2]["label"], "Motor Ω");
    assert_eq!(saved["channels"][2]["unit"], "A");
    saved.as_object_mut().unwrap().remove("acquisition");
    saved["channels"][2] = serde_json::json!({"enabled":true,"voltsPerDiv":1.0,"offsetVolts":0.0});
    let legacy: Settings = serde_json::from_value(saved).unwrap();
    assert_eq!(legacy.channels[2], Settings::default().channels[2]);
    assert_eq!(legacy.acquisition, Acquisition::default());
    Ok(())
}

#[test]
fn bandwidth_step_and_frequency_response_are_confined_to_selected_inputs() -> Result<(), String> {
    for cycles in [5, 10, 20] {
        let mut scope = Scope::new(probes(1)?)?;
        let mut settings = scope.settings();
        settings.seconds_per_div = 50e-9;
        settings.channels[0].bandwidth_limit = true;
        settings.channels[1].bandwidth_limit = true;
        settings.trigger.level_volts = 100.0;
        scope.configure(settings)?;
        run_batch(&mut scope, |i| {
            let tone = (TAU * f64::from(i * cycles) / 500.0).sin();
            [tone, if i < 750 { 0.0 } else { 1.0 }, tone, 0.0]
        })?;
        let ratio =
            trace(&scope, 0).measurements.rms_volts / trace(&scope, 2).measurements.rms_volts;
        let expected = (f64::from(cycles) / 10.0).hypot(1.0).recip();
        assert!((ratio - expected).abs() < 0.003);
        close(
            trace(&scope, 1).volts[250],
            1.0 - (-TAU * 20e6 * 1e-9).exp(),
        );
        assert_eq!(trace(&scope, 0).raw, trace(&scope, 2).volts);
    }
    Ok(())
}

#[test]
fn deskew_trims_to_common_domain_and_interpolates_both_signs() -> Result<(), String> {
    let mut scope = Scope::new(probes(1)?)?;
    let mut settings = scope.settings();
    settings.seconds_per_div = 50e-9;
    settings.channels[0].skew_ns = 2.5;
    settings.channels[1].skew_ns = -1.5;
    settings.trigger.level_volts = 1e6;
    scope.configure(settings)?;
    run_batch(&mut scope, |i| {
        let x = f64::from(i);
        [x - 2.5, x + 1.5, x, 0.0]
    })?;
    assert_eq!(trace(&scope, 0).volts, trace(&scope, 2).volts);
    assert_eq!(trace(&scope, 1).volts, trace(&scope, 2).volts);
    close(trace(&scope, 0).raw[0] + 2.5, trace(&scope, 0).volts[0]);
    scope.reset();
    settings.channels[0].skew_ns = 100.0;
    scope.configure(settings)?;
    scope.update(&batch(scope.connections(), &[0, 1000, 2000], signals)?)?;
    assert!(scope.capture().is_none());
    settings.channels[0].skew_ns = 100.1;
    assert!(scope.configure(settings).is_err());
    Ok(())
}

#[test]
fn depth_beyond_batch_keeps_trigger_position_and_rejects_unavailable_rates() -> Result<(), String> {
    let mut scope = Scope::new(probes(1)?)?;
    let mut settings = scope.settings();
    settings.seconds_per_div = 409.6e-6;
    settings.acquisition.depth = 4097;
    scope.configure(settings)?;
    for _ in 0..6 {
        run_batch(&mut scope, |i| [f64::from(i) - 511.0; 4])?;
    }
    let c = scope.capture().unwrap();
    close(c.step_seconds, 1e-6);
    close(c.trigger_seconds.unwrap() - c.start_seconds, 0.002_048);
    assert_eq!(trace(&scope, 0).volts.len(), 4097);
    settings.acquisition.depth = 32769;
    assert!(scope.configure(settings).is_err());
    settings.acquisition.depth = 32768;
    settings.seconds_per_div = 1e-10;
    assert!(settings.ticks(None).is_err());
    scope.reset();
    settings.seconds_per_div = 0.1;
    scope.configure(settings)?;
    scope.update(&batch(
        scope.connections(),
        &[0, 1_000_000_000_000],
        signals,
    )?)?;
    assert_eq!(trace(&scope, 0).volts.len(), 2);
    Ok(())
}

#[test]
fn peak_envelopes_keep_both_glitches_across_chunks_then_restore_normal() -> Result<(), String> {
    let mut scope = Scope::new(probes(1)?)?;
    let mut s = scope.settings();
    s.acquisition.mode = AcquisitionMode::Peak;
    s.acquisition.depth = 101;
    s.trigger.level_volts = 20.0;
    scope.configure(s)?;
    let frames = batch(scope.connections(), &s.ticks(None)?, |i| match i {
        441 => [9.0; 4],
        442 => [-8.0; 4],
        _ => [0.0; 4],
    })?;
    scope.update(&frames[..442])?;
    scope.update(&frames[442..])?;
    let trace = trace(&scope, 0);
    assert!(trace.volts.iter().all(|&x| x == 0.0));
    assert_eq!(trace.peaks.as_ref().unwrap()[10], Some([-8.0, 9.0]));
    scope.reset();
    scope.update(&batch(scope.connections(), &[0, 2_000_000_000], |i| {
        [f64::from(i); 4]
    })?)?;
    let envelope = scope.capture().unwrap().channels[0]
        .as_ref()
        .unwrap()
        .peaks
        .as_ref()
        .unwrap();
    assert_eq!(envelope.len(), 101);
    assert_eq!(envelope[0], Some([0.0, 0.0]));
    assert!(envelope[1..100].iter().all(Option::is_none));
    assert_eq!(envelope[100], Some([1.0, 1.0]));
    s.acquisition.mode = AcquisitionMode::Normal;
    scope.configure(s)?;
    run_batch(&mut scope, |_| [0.0; 4])?;
    assert!(
        scope.capture().unwrap().channels[0]
            .as_ref()
            .unwrap()
            .peaks
            .is_none()
    );
    Ok(())
}

#[test]
fn average_distinct_triggers_cancel_noise_and_reset_on_input_changes() -> Result<(), String> {
    let mut scope = Scope::new(probes(1)?)?;
    let mut s = scope.settings();
    s.acquisition.mode = AcquisitionMode::Average;
    s.acquisition.averages = 2;
    scope.configure(s)?;
    let frames = batch(scope.connections(), &s.ticks(None)?, |i| {
        [f64::from(i) - 500.0, 2.0, 0.0, 0.0]
    })?;
    scope.update(&frames)?;
    assert_eq!(scope.capture().unwrap().averaged, 1);
    assert!(scope.update(&frames).is_err());
    run_batch(&mut scope, |i| [f64::from(i) - 500.0, -2.0, 0.0, 0.0])?;
    assert_eq!(scope.capture().unwrap().averaged, 2);
    close(trace(&scope, 1).measurements.rms_volts, 0.0);
    s.channels[1].inverted = true;
    s.acquisition.averages = 65536;
    scope.configure(s)?;
    run_batch(&mut scope, |i| [f64::from(i) - 500.0, 2.0, 0.0, 0.0])?;
    assert_eq!(scope.capture().unwrap().averaged, 1);
    close(trace(&scope, 1).measurements.mean_volts, -2.0);
    s.acquisition.averages = 7;
    assert!(scope.configure(s).is_err());
    Ok(())
}

#[test]
fn segment_archive_counts_edges_once_times_out_and_stops_at_memory_bound() -> Result<(), String> {
    let mut scope = Scope::new(probes(1)?)?;
    let mut s = scope.settings();
    s.acquisition.mode = AcquisitionMode::Segments;
    s.acquisition.frame_limit = 2;
    scope.configure(s)?;
    run_batch(&mut scope, |i| [f64::from(i) - 500.0; 4])?;
    run_batch(&mut scope, |_| [-1.0; 4])?;
    run_batch(&mut scope, |i| [f64::from(i) - 500.0; 4])?;
    let status = scope.frame_status();
    assert_eq!(status.times.len(), 2);
    close(status.times[1] - status.times[0], 2002.0 * DT);
    assert_eq!(status.previews.len(), 2);
    assert_eq!(scope.mode(), Mode::Stop);
    scope.select_frame(Some(0))?;
    assert_eq!(
        scope.capture().unwrap().trigger_seconds,
        Some(status.times[0])
    );
    scope.reset();
    s.acquisition.timeout_seconds = 0.001;
    scope.configure(s)?;
    scope.run();
    run_batch(&mut scope, |_| [1.0; 4])?;
    assert_eq!(scope.frame_status().reason, Some("Trigger timeout"));
    assert!(scope.frame_status().times.is_empty());
    scope.reset();
    s.acquisition.depth = 32768;
    s.acquisition.timeout_seconds = 0.0;
    s.acquisition.frame_limit = 1024;
    scope.configure(s)?;
    scope.run();
    for _ in 0..35 {
        run_batch(&mut scope, |i| [if i % 10 < 5 { -1.0 } else { 1.0 }; 4])?;
    }
    assert_eq!(scope.mode(), Mode::Stop);
    assert_eq!(scope.frame_status().reason, Some("Frame memory full"));
    assert_eq!(
        scope.frame_status().times.len(),
        scope.frame_status().capacity
    );
    Ok(())
}

#[test]
fn roll_follows_irregular_time_and_recovers_from_rewind() -> Result<(), String> {
    let mut scope = Scope::new(probes(1)?)?;
    let mut s = scope.settings();
    s.acquisition.mode = AcquisitionMode::Roll;
    s.seconds_per_div = 0.1;
    s.trigger.auto = false;
    assert!(s.ticks(None)?.len() < 50);
    scope.configure(s)?;
    scope.update(&batch(
        scope.connections(),
        &[0, 100_000_000_000, 600_000_000_000],
        |i| [f64::from(i); 4],
    )?)?;
    close(trace(&scope, 0).measurements.mean_volts, 4.0 / 3.0);
    scope.stop();
    scope.update(&batch(scope.connections(), &[700_000_000_000], signals)?)?;
    assert_eq!(trace(&scope, 0).volts.len(), 3);
    scope.run();
    scope.update(&batch(scope.connections(), &[1_200_000_000_000], |_| {
        [3.0; 4]
    })?)?;
    assert_eq!(trace(&scope, 0).volts, [2.0, 3.0]);
    assert_eq!(
        scope
            .capture()
            .unwrap()
            .times_seconds
            .as_ref()
            .unwrap()
            .len(),
        2
    );
    scope.update(&batch(scope.connections(), &[0, 10], |_| [8.0; 4])?)?;
    assert_eq!(trace(&scope, 0).volts, [8.0, 8.0]);
    scope.reset();
    assert!(scope.capture().is_none());
    Ok(())
}

#[test]
fn independent_timed_recording_replays_without_moving_the_clock() -> Result<(), String> {
    let mut a = Scope::new(probes(1)?)?;
    let mut b = Scope::new(probes(2)?)?;
    let mut s = a.settings();
    s.acquisition.frame_limit = 2;
    s.acquisition.interval_seconds = 0.006;
    a.configure(s)?;
    a.record_frames()?;
    b.record_frames()?;
    for n in 1..=3 {
        run_batch(&mut a, |_| [f64::from(n); 4])?;
        run_batch(&mut b, |_| [42.0; 4])?;
        if n == 1 {
            b.stop_frames();
        }
    }
    assert_eq!(a.frame_status().times.len(), 2);
    assert_eq!(b.frame_status().times.len(), 1);
    let last = a.last_ps;
    a.stop();
    for (i, y) in [(0, 1.0), (1, 3.0), (0, 1.0)] {
        a.select_frame(Some(i))?;
        close(trace(&a, 0).volts[0], y);
        assert_eq!(a.last_ps, last);
    }
    assert!(a.select_frame(Some(2)).is_err());
    assert_eq!(b.mode(), Mode::Run);
    a.clear_frames();
    assert_eq!(b.frame_status().times.len(), 1);
    Ok(())
}
