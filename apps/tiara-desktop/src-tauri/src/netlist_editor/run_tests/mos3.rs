//! Native Netlist Editor commands for the Spice3f5 Level 3 channel.
use super::*;

const POLARITIES: [(&str, f64); 2] = [("NMOS", 1.), ("PMOS", -1.)];

fn draft(
    state: &mut NetlistEditorState,
    family: &str,
    sign: f64,
    fingers: u8,
) -> NetlistEditorInfo {
    let original = open(state, SOURCE);
    let (start, stop) = if sign > 0. { (1, 3) } else { (-3, -1) };
    let text = format!(
        "Masked common source
Vdd rail 0 {rail}
Rload rail out 1k
Vg gate 0 DC {gate} AC 1
Iprobe 0 out 0
M1 out gate 0 0 amp W=9u L=1.5u M={fingers}
.model amp {family}(THETA=.25 VTO={threshold} KP=50u XL=1u WD=1u XW=1u
+ LD=.25u DELVT0={shift} LEVEL=3 TOX=25n KF=1e-27 AF=1.5)
.op
.dc Vg {start} {stop} 1
.ac LIN 2 1 10
.noise V(out) Iprobe LIN 2 1 100
.end",
        rail = 5. * sign,
        gate = 2. * sign,
        threshold = 0.8 * sign,
        shift = 0.2 * sign,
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

// The mask gives W = 9 - 2 × 1 + 1 and L = 1.5 - 2 × 0.25 + 1 micrometres.
// The signed threshold and offset add to ±1 V. All conducting points are
// saturated, with current proportional to u²/(1 + THETA × u).
fn saturation(gate: f64, fingers: u8) -> (f64, f64) {
    let beta = f64::from(fingers) * 50e-6 * 8. / 2.;
    let overdrive = (gate.abs() - 1.).max(0.);
    let reduction = 0.25_f64.mul_add(overdrive, 1.);
    let current = 0.5 * beta * overdrive.powi(2) / reduction;
    let gm = 0.5 * beta * overdrive * (1. + reduction) / reduction.powi(2);
    (current, gm)
}

fn column(columns: &[String], name: &str) -> usize {
    columns
        .iter()
        .position(|v| v == name)
        .unwrap_or_else(|| panic!("missing {name} in {columns:?}"))
}

#[test]
fn signed_threshold_and_mask_set_bias_transfer_and_inverting_gain() {
    for (family, sign) in POLARITIES {
        let mut state = NetlistEditorState::default();
        let info = draft(&mut state, family, sign, 3);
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
        let output = |gate| sign * saturation(gate, 3).0.mul_add(-1000., 5.);
        // Reverse junction current and the numerical shunt shift the drain by < 20 nV.
        assert!((out.volts - output(2.)).abs() < 2e-8);

        let task = transfer(&mut state, &bias, None);
        let dc = state.finish_run(task).unwrap().unwrap();
        let report = dc.compilation.as_ref().unwrap();
        let Some(Transfer::Results { columns, rows }) = &report.transfer else {
            panic!("{}", report.message)
        };
        let col = column(columns, "V(out)");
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
        let col = column(&voltage.columns, "V(out)");
        let phase = column(&voltage.columns, "P(out)");
        let gain = 1000. * saturation(2., 3).1;
        assert_eq!(voltage.rows.len(), 3);
        for row in &voltage.rows {
            assert!((row[col] - gain).abs() < 2e-8);
            assert!((row[phase].abs() - 180.).abs() < 1e-8);
        }
    }
}

#[test]
fn flicker_uses_total_current_but_drawn_area_of_one_finger() {
    let oxide = 3.9 * 8.854_187_818_8e-12 / 25e-9;
    let drawn_area = 9e-6 * (1.5e-6 - 0.5e-6);
    for (family, sign) in POLARITIES {
        for fingers in [1, 3] {
            let mut state = NetlistEditorState::default();
            let info = draft(&mut state, family, sign, fingers);
            let command = Command::Noise {
                text: info.text,
                generation: info.generation,
            };
            let task = state
                .prepare_analysis_command(&info.session, info.revision, command, None)
                .unwrap()
                .solve();
            let report = state
                .finish_run(task)
                .unwrap()
                .unwrap()
                .compilation
                .unwrap();
            let Some(Transfer::NoiseResults { columns, rows, .. }) = report.transfer else {
                panic!("{}", report.message)
            };
            let channel = column(&columns, "M1 channel [V/√Hz]");
            let flicker = column(&columns, "M1 flicker [V/√Hz]");
            let gain = column(&columns, "Transimpedance [Ω]");
            let (current, gm) = saturation(2., fingers);
            let white = 4. * 1.380_649e-23 * 300.15 * (2. / 3.) * gm;
            let at_one_hz = 1e-27 * current.powf(1.5) / (drawn_area * oxide * oxide);
            assert_eq!(rows.len(), 2);
            for (row, hz) in rows.iter().zip([1., 100.]) {
                let power = |col: usize| (row[col].unwrap() / row[gain].unwrap()).powi(2);
                assert!((power(channel) / white - 1.).abs() < 1e-9);
                assert!((power(flicker) * hz / at_one_hz - 1.).abs() < 1e-9);
            }
        }
    }
}

#[test]
fn invalid_mobility_edit_selects_the_value_and_clears_the_previous_sweep() {
    let mut state = NetlistEditorState::default();
    let info = draft(&mut state, "NMOS", 1., 3);
    let task = transfer(&mut state, &info, None);
    let dc = state.finish_run(task).unwrap().unwrap();
    assert!(dc.compilation.as_ref().unwrap().transfer.is_some());
    let text = dc.text.replace("THETA=.25", "THETA=-.25");
    let start = text.find("-.25").unwrap();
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
    assert_eq!(
        reply.selection.start..reply.selection.end,
        start..start + "-.25".len()
    );
}
