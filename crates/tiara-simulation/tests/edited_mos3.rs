//! Level 3 source locations, model sweeps and mixed-level circuits.
use tiara_simulation::editable_netlist::{DcTransfer, Diagnostic, compile};

const Q: f64 = 1.602_176_634e-19;
const EPSILON: f64 = 8.854_187_818_8e-12;

fn column(deck: &str, name: &str) -> Result<Vec<f64>, Diagnostic> {
    let DcTransfer::Results(data) = compile(deck)?.dc_transfer(None)? else {
        panic!("no DC transfer for {deck}");
    };
    let Some(index) = data.columns.iter().position(|c| c == name) else {
        panic!("missing {name} in {:?}", data.columns);
    };
    Ok(data.rows.into_iter().map(|row| row[index]).collect())
}

fn close(got: f64, expected: f64) {
    assert!(
        (got / expected - 1.).abs() < 1e-8,
        "{got:e} expected {expected:e}"
    );
}

#[test]
fn invalid_level_three_fields_select_the_original_physical_token() {
    for (fields, bad) in [
        ("NEFF=1", "NEFF"),
        ("UCRIT=5000", "UCRIT"),
        ("UEXP=.1", "UEXP"),
        ("LAMBDA=.05", "LAMBDA"),
        ("THETA=-.25", "-.25"),
        ("KAPPA=-.1", "-.1"),
        ("U0=0", "0"),
        ("VMAX=-3k", "-3k"),
        ("XJ=-20n", "-20n"),
        ("NFS=-1", "-1"),
        ("NSUB=1.45e10", "1.45e10"),
        ("NSUB=2e10 TNOM=100 NGSPICE=1", "2e10"),
        ("TPG=1", "TPG"),
        ("NSS=1e10", "NSS"),
        ("NGSPICE=2", "2"),
        ("BADMOS=.1", ".1"),
        ("WD=1u", "1u"),
        ("XW=-2u", "-2u"),
        ("XL=-1u", "-1u"),
        ("DELTA=-100", "-100"),
        ("DELVT0=.2 delvto=.3", "delvto"),
        ("LD=1u XL=2u KF=1e-25", "KF"),
    ] {
        let deck = format!(
            "µ model\r\nM1 d g s b chip W=2u L=1u\r\n.model chip pMoS(Level=3\r\n+ {fields})\r\n.end"
        );
        let err = compile(&deck).unwrap_err();
        let start = deck.rfind(bad).unwrap();
        assert_eq!(err.bytes, start..start + bad.len(), "{fields}: {err:?}");
    }
    for level in ["", "LEVEL=1", "LEVEL=2"] {
        let deck = format!("Levels\n.model chip NMOS({level} THETA=.5)\n.end");
        let err = compile(&deck).unwrap_err();
        assert_eq!(&deck[err.bytes], "THETA");
    }
}

#[test]
fn dimensions_are_corrected_once_per_instance_and_per_sweep_point() -> Result<(), Diagnostic> {
    let deck = "Two fingers on separate sources
VD d 0 4
VG g 0 2
VS1 s1 0 0
VS2 s2 0 0
M1 d g s1 0 chip W=4u L=1u
M2 d g s2 0 chip W=9u L=3u
.model chip NMOS(XL=2u WD=1u XW=1u LD=1u KP=50u VT0=.8
+ THETA=.25 DELVTO=.2 LEVEL=3)
.dc NMOS chip(XL) LIST 2u 3u 4u
.end";
    for (source, width, length) in [("I(VS1)", 3., 1.), ("I(VS2)", 8., 3.)] {
        let values = column(deck, source)?;
        assert_eq!(values.len(), 3);
        for (current, xl) in values.iter().zip([2., 3., 4.]) {
            close(*current, 0.5 * 50e-6 * width / (length + xl - 2.) / 1.25);
        }
    }
    let offsets = deck.replace("chip(XL) LIST 2u 3u 4u", "chip(DELVT0) LIST 0 .2 .4");
    let values = column(&offsets, "I(VS1)")?;
    assert_eq!(values.len(), 3);
    for (current, drive) in values.iter().zip([1.2_f64, 1., 0.8]) {
        close(
            *current,
            0.5 * 50e-6 * 3. * drive.powi(2) / 0.25_f64.mul_add(drive, 1.),
        );
    }
    Ok(())
}

#[test]
fn three_levels_keep_independent_current_laws_in_one_deck() -> Result<(), Diagnostic> {
    let deck = "Same supplies, three models
VD d 0 3
VG g 0 2
VS s 0 0
M1 d g s 0 first
M2 d g s 0 second
M3 d g s 0 third
.model first NMOS(VTO=1 KP=100u LAMBDA=.1)
.model second NMOS(LEVEL=2 VTO=1 KP=100u LAMBDA=.1)
.model third NMOS(LEVEL=3 VTO=1 KP=100u THETA=.25)
.dc VD 2 4 1
.end";
    let values = column(deck, "I(VS)")?;
    assert_eq!(values.len(), 3);
    for (current, drain) in values.iter().zip([2., 3., 4.]) {
        let fraction = 0.1 * drain;
        let gain = 1. + fraction + 1. / (1. - fraction) + 1. / 1.25;
        close(*current, 50e-6 * gain);
    }
    Ok(())
}

#[test]
fn feedback_and_edge_charge_control_the_threshold() -> Result<(), Diagnostic> {
    let deck = "Threshold shift
VD d 0 3
VG g 0 2
VS s 0 0
M1 d g s 0 chip W=8u L=2u
.model chip NMOS(LEVEL=3 DELTA=.6 PHI=.64 VTO=1 KP=50u TOX=25n ETA=0)
.dc NMOS chip(ETA) LIST 0 .05 .1
.end";
    let narrow = 0.6 * std::f64::consts::FRAC_PI_2 * 3. * 25e-9 / 8e-6;
    let oxide = 3.9 * EPSILON / 25e-9;
    let values = column(deck, "I(VS)")?;
    assert_eq!(values.len(), 3);
    for (current, eta) in values.iter().zip([0., 0.05, 0.1]) {
        let feedback = eta * 8.15e-22 / (oxide * 2e-6_f64.powi(3));
        let drive = feedback.mul_add(3., narrow.mul_add(-0.64, 1.));
        close(*current, 0.5 * 200e-6 * drive.powi(2) / (1. + narrow));
    }
    Ok(())
}

#[test]
fn subthreshold_swing_and_depletion_sharing_follow_the_model() -> Result<(), Diagnostic> {
    let deck = "Weak inversion
VD d 0 2
VG g 0 1
VS s 0 0
M1 d g s 0 chip W=8u L=2u
.model chip NMOS(LEVEL=3 PHI=.64 GAMMA=.4 VTO=1 KP=50u KAPPA=0
+ NSUB=1e16 NFS=1e11 XJ=0 TOX=25n)
.dc VG .88 .98 .05
.end";
    let oxide = 3.9 * EPSILON / 25e-9;
    let swing = 1.380_649e-23 * 300.15 / Q * (1. + Q * 1e15 / oxide + 0.4 / 1.6);
    let values = column(deck, "I(VS)")?;
    assert_eq!(values.len(), 3);
    for pair in values.windows(2) {
        close(pair[1] / pair[0], (0.05 / swing).exp());
    }
    let shared = column(&deck.replace("XJ=0", "XJ=200n"), "I(VS)")?;
    assert_eq!(shared.len(), 3);
    // Sharing depletion charge with the junctions lowers the turn-on voltage.
    assert!(shared.iter().zip(values).all(|(a, b)| *a > b));
    Ok(())
}

#[test]
fn kappa_sweep_respects_the_selected_shortening_law() -> Result<(), Diagnostic> {
    for (version, excess) in [("", 2.), ("NGSPICE=1", 2.125), ("NGSPICE=1 BADMOS=1", 2.)] {
        let deck = format!(
            "Short channel
VD d 0 3
VG g 0 2
VS s 0 0
M1 d g s 0 chip W=8u L=2u
.model chip NMOS(LEVEL=3 NSUB=1e16 PHI=.64 GAMMA=0 VTO=1 KP=50u KAPPA=.2 {version})
.dc NMOS chip(KAPPA) LIST 0 .2 .4
.end"
        );
        let values = column(&deck, "I(VS)")?;
        assert_eq!(values.len(), 3);
        for (current, kappa) in values.iter().zip([0., 0.2, 0.4]) {
            let loss = (kappa * 2. * 11.7 * EPSILON * excess / (Q * 1e22)).sqrt();
            close(*current, 100e-6 / (1. - loss / 2e-6));
        }
    }
    Ok(())
}
