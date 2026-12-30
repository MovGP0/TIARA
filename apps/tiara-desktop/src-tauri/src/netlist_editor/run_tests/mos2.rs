use super::*;

fn draft(state: &mut NetlistEditorState, family: &str, sign: f64) -> NetlistEditorInfo {
    let original = open(state, SOURCE);
    let (start, stop) = if sign > 0. { (1, 3) } else { (-3, -1) };
    let rail = 5. * sign;
    let gate = 2. * sign;
    let text = format!(
        "Narrow-channel amplifier
Vdd rail 0 {rail}
Rload rail out 1k
Vg gate 0 DC {gate} AC 1
Iprobe 0 out 0
M1 out gate 0 0 amp W=8u L=2.2u M=3
.model amp {family}(DELTA=2 VTO={sign} KP=50u PHI=.64
+ LEVEL=2 LD=.1u NEFF=1 TOX=25n KF=1e-27 AF=1.5)
.op
.dc Vg {start} {stop} 1
.ac LIN 2 1 10
.noise V(out) Iprobe LIN 2 1 100
.end"
    );
    change(
        state,
        &original,
        Command::Text {
            text,
            selection: None,
        },
    )
    .unwrap()
    .unwrap()
}

// Each parallel channel has its own edge fields. In saturation the
// narrow-channel correction increases both threshold and pinch-off slope.
fn saturation(gate: f64) -> (f64, f64) {
    let narrow = std::f64::consts::FRAC_PI_4 * 2. * 3. * 25e-9 / 8e-6;
    let overdrive = (gate.abs() - narrow.mul_add(0.64, 1.)).max(0.);
    let beta = 3. * 50e-6 * 8e-6 / 2e-6;
    let gm = beta * overdrive / (1. + narrow);
    (0.5 * gm * overdrive, gm)
}

fn index(columns: &[String], name: &str) -> usize {
    columns.iter().position(|v| v == name).unwrap()
}

#[test]
fn mirrored_drafts_publish_bias_dc_and_small_signal_gain() {
    for (family, sign) in [("NMOS", 1.), ("PMOS", -1.)] {
        let mut state = NetlistEditorState::default();
        let info = draft(&mut state, family, sign);
        let task = dispatch(&mut state, &info);
        let bias = state.finish_run(task).unwrap().unwrap();
        assert!(bias.modified && bias.can_undo);
        let report = bias.compilation.as_ref().unwrap();
        assert!(report.success, "{}", report.message);
        let out = report
            .voltages
            .as_ref()
            .unwrap()
            .iter()
            .find(|v| v.node == "out")
            .unwrap();
        let output = |gate| sign * saturation(gate).0.mul_add(-1000., 5.);
        // Allow for the reverse-biased drain junction and its numerical shunt.
        assert!((out.volts - output(2.)).abs() < 2e-8);

        let task = transfer(&mut state, &bias, None);
        let dc = state.finish_run(task).unwrap().unwrap();
        let report = dc.compilation.as_ref().unwrap();
        let Some(Transfer::Results { columns, rows }) = &report.transfer else {
            panic!("{}", report.message)
        };
        let col = index(columns, "V(out)");
        assert_eq!(rows.len(), 3);
        for row in rows {
            assert!((row[col] - output(row[0])).abs() < 2e-8);
        }

        let task = sweep(&mut state, &dc, None);
        let ac = state.finish_run(task).unwrap().unwrap();
        let report = ac.compilation.as_ref().unwrap();
        let Some(Transfer::AcResults { voltage, .. }) = &report.transfer else {
            panic!("{}", report.message)
        };
        let col = index(&voltage.columns, "V(out)");
        assert_eq!(voltage.rows.len(), 3);
        let gain = 1000. * saturation(2.).1;
        for (row, hz) in voltage.rows.iter().zip([1., 5.5, 10.]) {
            assert!((row[0] - hz).abs() < 1e-12);
            assert!((row[col] - gain).abs() < 2e-8);
        }
    }
}

#[test]
fn noise_resolves_channel_and_flicker_power_for_both_polarities() {
    let (amps, gm) = saturation(2.);
    let thermal = 4. * 1.380_649e-23 * 300.15 * (2. / 3.) * gm;
    let oxide = 3.9 * 8.854_187_818_8e-12 / 25e-9;
    let flicker = 1e-27 * amps.powf(1.5) / (3. * 8e-6 * 2e-6 * oxide * oxide);
    for (family, sign) in [("NMOS", 1.), ("PMOS", -1.)] {
        let mut state = NetlistEditorState::default();
        let info = draft(&mut state, family, sign);
        let command = Command::Noise {
            text: info.text,
            generation: info.generation,
        };
        let run = state
            .prepare_analysis_command(&info.session, info.revision, command, None)
            .unwrap()
            .solve();
        let report = state.finish_run(run).unwrap().unwrap().compilation.unwrap();
        let Some(Transfer::NoiseResults { columns, rows, .. }) = report.transfer else {
            panic!("{}", report.message)
        };
        let channel = index(&columns, "M1 channel [V/√Hz]");
        let flicker_col = index(&columns, "M1 flicker [V/√Hz]");
        let gain = index(&columns, "Transimpedance [Ω]");
        assert_eq!(rows.len(), 2);
        for (row, hz) in rows.iter().zip([1., 100.]) {
            let power = |col: usize| (row[col].unwrap() / row[gain].unwrap()).powi(2);
            assert!((power(channel) / thermal - 1.).abs() < 1e-9);
            assert!((power(flicker_col) * hz / flicker - 1.).abs() < 1e-9);
        }
    }
}

#[test]
fn invalid_effective_charge_selects_only_the_edited_value_and_clears_dc() {
    let mut state = NetlistEditorState::default();
    let info = draft(&mut state, "NMOS", 1.);
    let task = transfer(&mut state, &info, None);
    let dc = state.finish_run(task).unwrap().unwrap();
    assert!(dc.compilation.as_ref().unwrap().transfer.is_some());
    let text = dc.text.replace("NEFF=1", "NEFF=0");
    let start = text.find("NEFF=0").unwrap() + "NEFF=".len();
    let bad = change(
        &mut state,
        &dc,
        Command::Text {
            text,
            selection: None,
        },
    )
    .unwrap()
    .unwrap();
    let task = transfer(&mut state, &bad, None);
    let reply = state.finish_run(task).unwrap().unwrap();
    let report = reply.compilation.unwrap();
    assert!(!report.success && report.transfer.is_none());
    assert_eq!(reply.selection.start..reply.selection.end, start..start + 1);
}
