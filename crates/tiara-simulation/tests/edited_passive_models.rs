//! Passive model checks use independent dimensions, power, charge and flux.
use std::f64::consts::{PI, TAU};
use tiara_simulation::editable_netlist::{Diagnostic, TransientRun, compile};
const DECK: &str = r"Passive model checks
Iprobe 0 out DC 1m AC 1
Rfilm out 0 Sheet L=21u TEMP=67 M=2
Cplate out 0 plate TEMP=67 M=2
Idrive 0 p AC 1
Lp p 0 winding TEMP=67
Ls s 0 1m
K1 Lp Ls 0.25
.model sheet R(RSH=40 DEFW=5u SHORT=1u NARROW=1u
+ TC1=2m TC2=10u TNOM=17)
.model plate C(CJ=2m CJSW=1n DEFL=10u DEFW=10u TC1=2m TNOM=17)
.model winding L(CSECT=4u LENGTH=40m MU=1000 NT=100 TC1=-2m TNOM=17)
.op
.ac DEC 10 1 10G
.noise V(out) Iprobe DEC 10 1 10G
.end";

fn near(actual: f64, expected: f64) {
    assert!(
        (actual / expected - 1.).abs() < 1e-10,
        "{actual:e} expected {expected:e}"
    );
}

#[test]
fn forward_models_bind_once_for_dc_ac_and_filtered_thermal_noise() -> Result<(), Diagnostic> {
    let program = compile(DECK)?;
    let source = program.elements[1].model.as_ref().unwrap();
    assert_eq!(&DECK[source.bytes.clone()], "Sheet");
    assert_eq!(program.models[0].name.text, "sheet");
    // 19 by 3 um, two strips at 45 ohms per square.
    let r = 45. * 19. / 3. / 2.;
    let c = 2. * 1.1 * (1e-9_f64.mul_add(40e-6, 2e-3 * 100e-12));
    let point = compile(DECK)?.dc_nodal_voltages()?;
    near(
        point.iter().find(|p| p.node == "out").unwrap().volts,
        1e-3 * r,
    );
    let ac = compile(DECK)?.ac_nodal_voltages(1000. / TAU)?;
    let voltage = |name: &str| {
        ac.iter()
            .find(|n| n.node == name)
            .map_or(f64::NAN, |n| n.magnitude)
    };
    near(voltage("out"), r / 1_f64.hypot(1000. * r * c));
    let coil = ideal_coil() * end_factor(2. * (4e-6 / PI).sqrt() / 0.04);
    near(voltage("p"), 1000. * coil);
    near(voltage("s"), 250. * (coil * 1e-3).sqrt());
    let noise = program.noise()?;
    assert_eq!(noise.rows.len(), 101);
    for row in noise.rows {
        let gain = r / 1_f64.hypot(TAU * row[0].unwrap() * r * c);
        near(row[4].unwrap(), gain);
        near(
            row[1].unwrap().powi(2),
            4. * 1.380_649e-23 * 340.15 / r * gain.powi(2),
        );
    }
    Ok(())
}

#[test]
fn sheet_counts_instance_overrides_and_unequal_edge_corrections() -> Result<(), Diagnostic> {
    for (geometry, part, want) in [
        ("SHORT=1u", "film", 45. * 19. / 5. / 2.),
        ("NARROW=1u", "film", 45. * 21. / 3. / 2.),
        ("", "film", 45. * 21. / 5. / 2.),
        ("SHORT=1u NARROW=1u", "film NRS=8", 45. * 8. / 2.),
        ("", "500 film", 500. * 1.125 / 2.),
        ("", "film TC1=0", 40. * 1.025 * 21. / 5. / 2.),
        ("", "film TCE=1", 40. * 1.01_f64.powi(50) * 21. / 5. / 2.),
    ] {
        let text = format!(
            "Sheet\nV1 x 0 1\nR1 x 0 {part} L=21u TEMP=67 M=2\n.model Film R(RSH=40 DEFW=5u {geometry} TC1=2m TC2=10u TNOM=17)\n.end"
        );
        let p = compile(&text)?;
        let r = p.netlist.lines[1]
            .split_whitespace()
            .nth(3)
            .unwrap()
            .parse::<f64>()
            .unwrap();
        near(r.recip(), want.recip());
    }
    Ok(())
}

#[test]
fn model_defaults_share_a_circuit_with_a_diode() -> Result<(), Diagnostic> {
    let text = "Mixed\nV1 x 0 1\nR1 x y film\nD1 y 0 diode\nC1 y 0 plate\n.model diode D(Is=1p)\n.model film R(RES=1k)\n.model plate C(CAP=1u)\n.tran 1u 10u\n.end";
    let p = compile(text)?.dc_nodal_voltages()?;
    let out = p.iter().find(|n| n.node == "y").unwrap().volts;
    let vt = 1.380_649e-23 * 300.15 / 1.602_176_634e-19;
    assert!((1e-12_f64.mul_add(-(out / vt).exp_m1(), (1. - out) / 1000.)).abs() < 1e-9);
    let TransientRun::Results(t) = compile(text)?.transient(None)? else {
        panic!("missing transient")
    };
    for v in t.column("V(y)").unwrap() {
        assert!((v - out).abs() < 1e-7);
    }
    Ok(())
}

#[test]
fn same_area_different_edges_store_different_charge() -> Result<(), Diagnostic> {
    for (dims, perimeter) in [("", 40e-6), ("w=5u l=20u", 50e-6)] {
        let text = format!(
            "Charged plate\nC1 out 0 plate {dims} IC=1 M=2 TEMP=67\nR1 out 0 1Meg\n.model plate C(CJ=2m CJSW=1n DEFL=10u DEFW=10u TNOM=17 TC1=2m)\n.tran 2n 8u 0 100p UIC\n.end"
        );
        let cap = 2. * 1.1 * 1e-9_f64.mul_add(perimeter, 2e-3 * 100e-12);
        let TransientRun::Results(t) = compile(&text)?.transient(None)? else {
            panic!("missing transient")
        };
        let samples = t.column("V(out)").unwrap();
        let mut charge = 0.;
        let mut heat = 0.;
        for (pair, times) in samples.windows(2).zip(t.rows.windows(2)) {
            let dt = times[1][0] - times[0][0];
            assert!((pair[0] - (-times[0][0] / (1e6 * cap)).exp()).abs() < 1e-4);
            charge += pair[0].midpoint(pair[1]) * dt / 1e6;
            heat += pair[0].powi(2).midpoint(pair[1].powi(2)) * dt / 1e6;
        }
        assert!((charge / cap - 1.).abs() < 2e-4);
        assert!((2. * heat / cap - 1.).abs() < 2e-4);
    }
    Ok(())
}

#[test]
fn plate_dielectric_and_trim_use_total_dimension_reductions() -> Result<(), Diagnostic> {
    for (model, density) in [
        ("DI=4 THICK=10n", 4. * 8.854_187_818_8e-12 / 1e-8),
        ("COX=1m", 1e-3),
    ] {
        let text = format!(
            "Plate\nI1 0 x AC 1\nC1 x 0 sheet L=12u W=11u\n.model sheet C({model} DEL=1u NARROW=1u)\n.end"
        );
        let ac = compile(&text)?.ac_nodal_voltages(1e6 / TAU)?;
        near(ac[0].magnitude, 1. / (1e6 * density * 100e-12));
    }
    Ok(())
}

fn ideal_coil() -> f64 {
    let reluctance = 0.04 / (1.256_637_061_27e-6 * 1000. * 4e-6);
    0.9 * 100_f64.powi(2) / reluctance
}

// Independent Lorenz/Nagaoka elliptic expression. K and the normalized
// difference (K-E)/K are evaluated by arithmetic-geometric means.
fn end_factor(ratio: f64) -> f64 {
    let h = 1_f64.hypot(ratio);
    let (mut arithmetic, mut geometric) = (1., 1. / h);
    let mut fraction = (ratio / h).powi(2) / 2.;
    let mut weight = 1.;
    for _ in 0..10 {
        let diff = (arithmetic - geometric) / 2.;
        fraction = diff.mul_add(weight * diff, fraction);
        (arithmetic, geometric) = (
            arithmetic.midpoint(geometric),
            (arithmetic * geometric).sqrt(),
        );
        weight *= 2.;
    }
    let elliptic = PI / (2. * arithmetic);
    let term = elliptic * (fraction / ratio.powi(2) + (1. - fraction));
    4. / (3. * PI) * h.mul_add(term, -ratio)
}

#[test]
fn solenoids_match_elliptic_integrals_and_turns_squared() -> Result<(), Diagnostic> {
    for aspect in [0.01, 0.1, 1., 2., 10., 100.] {
        let diameter = 0.01;
        let length = diameter / aspect;
        let area = PI * (diameter / 2_f64).powi(2);
        let ideal = 1.256_637_061_27e-6 * area / length;
        for shape in [format!("CSECT={area}"), format!("DIA={diameter}")] {
            let text = format!(
                "Coil\nIp 0 a AC 1\nIs 0 b AC 1\nLp a 0 wire\nLs b 0 wire NT=20\n.model wire L(NT=10 {shape} LENGTH={length})\n.end"
            );
            let ac = compile(&text)?.ac_nodal_voltages(1e3 / TAU)?;
            let primary = 1e3 * ideal * 100. * end_factor(aspect);
            near(
                ac.iter().find(|v| v.node == "a").unwrap().magnitude,
                primary,
            );
            near(
                ac.iter().find(|v| v.node == "b").unwrap().magnitude,
                4. * primary,
            );
        }
    }
    Ok(())
}

#[test]
fn inductance_at_temperature_sets_both_linkages_and_stored_energy() -> Result<(), Diagnostic> {
    let text = format!(
        "Linked\nIp 0 p PWL(0 0 1m 1)\nIs 0 s PWL(0 0 1m 2)\nLp p 0 iron TEMP=67\nLs s 0 1m\nK1 Lp Ls .25\n.model iron L(IND={} TNOM=17 TC1=-2m)\n.tran 10u 1m 0 1u\n.end",
        ideal_coil() / 0.9
    );
    let TransientRun::Results(t) = compile(&text)?.transient(None)? else {
        panic!("missing transient")
    };
    let mutual = 0.25 * (ideal_coil() * 1e-3).sqrt();
    let primary = t.column("V(p)").unwrap();
    let secondary = t.column("V(s)").unwrap();
    let mut work = 0.;
    let mut flux = [0.; 2];
    for i in 1..t.rows.len() {
        let dt = t.rows[i][0] - t.rows[i - 1][0];
        let current = 1000. * t.rows[i][0].midpoint(t.rows[i - 1][0]);
        flux[0] = primary[i].mul_add(dt, flux[0]);
        flux[1] = secondary[i].mul_add(dt, flux[1]);
        work = (2_f64.mul_add(secondary[i], primary[i]) * current).mul_add(dt, work);
    }
    near(flux[0], 2_f64.mul_add(mutual, ideal_coil()));
    near(flux[1], mutual + 2e-3);
    near(
        work,
        0.5_f64.mul_add(ideal_coil(), 2_f64.mul_add(mutual, 2e-3)),
    );
    Ok(())
}

#[test]
fn invalid_model_geometry_selects_the_offending_field() {
    for (card, model, bad) in [
        ("R1 x 0 sheet W=2u", "R(RSH=20 NARROW=1u)", "2u"),
        ("R1 x 0 sheet", "R(TNOM=-273.15 R=1)", "-273.15"),
        ("R1 x 0 sheet", "R(RSH=-30)", "-30"),
        ("R1 x 0 sheet", "R(RES=1 R=2)", "R"),
        ("R1 x 0 1k W=3u", "R(R=1)", "W"),
        ("R1 x 0 sheet", "C(CAP=1n)", "sheet"),
        ("C1 x 0 sheet L=10u", "C(CJ=1m SHORT=11u)", "10u"),
        ("C1 x 0 sheet NT=5", "C(CAP=1n)", "NT"),
        ("C1 x 0 sheet", "C(CJ=-1)", "-1"),
        ("L1 x 0 sheet", "L(DIA=4m NT=5)", "sheet"),
        ("L1 x 0 sheet", "L(NT=10 CSECT=1u DIA=1m)", "DIA"),
        ("L1 x 0 missing", "L(IND=1m)", "missing"),
        ("L1 x 0 sheet", "L(IND=1m KF=1)", "KF"),
        ("L1 x 0 sheet NT=0", "L(IND=1m)", "0"),
    ] {
        let s = format!("Δ test\r\n{card}\r\n.model sheet {model}\r\n.end");
        let error = compile(&s).unwrap_err();
        assert_eq!(&s[error.bytes], bad, "{card} {model} {}", error.message);
    }
}
