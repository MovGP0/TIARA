//! Edited MOS2 diagnostics, mixed circuits and process-dependent sweeps.
use tiara_simulation::editable_netlist::{DcTransfer, Diagnostic, compile};

#[test]
fn diagnostics_select_the_bad_field_on_the_physical_line() {
    for (fields, bad) in [
        ("NEFF=0", "0"),
        ("UCRIT=-1k", "-1k"),
        ("U0=0", "0"),
        ("UEXP=-.1", "-.1"),
        ("NFS=-1", "-1"),
        ("VMAX=-3k", "-3k"),
        ("XJ=-20n", "-20n"),
        ("TOX=0", "0"),
        ("NSUB=1.45e10", "1.45e10"),
        ("NSUB=1e16 TPG=.5", ".5"),
        ("NSUB=1e16 NSS=-7", "-7"),
        ("TPG=1", "TPG"),
        ("NSS=5e9", "NSS"),
        ("DELTA=-100", "-100"),
        ("U0=200 uo=300", "uo"),
        ("VT0=.5 VTO=.3", "VTO"),
        ("NLEV=4", "4"),
        ("ETA=.03", "ETA"),
    ] {
        let deck = format!(
            "µ model\r\nM1 d g s b chip W=1u\r\n.model chip pMoS(Level=2\r\n+ {fields})\r\n.end"
        );
        let err = compile(&deck).unwrap_err();
        let start = deck.rfind(bad).unwrap();
        assert_eq!(err.bytes, start..start + bad.len(), "{fields}: {err:?}");
    }
    for (fields, bad) in [
        ("XJ=.3u", "XJ"),
        ("LEVEL=1 NFS=1e10", "NFS"),
        ("ETA=1 LEVEL=2.5", "2.5"),
        ("LEVEL=2 NSUB=1e16 LD=.5u", "1u"),
    ] {
        let deck = format!("Invalid\nM1 d g 0 0 m L=1u\n.model m NMOS({fields})\n.end");
        let err = compile(&deck).unwrap_err();
        assert_eq!(&deck[err.bytes], bad);
    }
}

fn sweep(deck: &str, name: &str) -> Result<Vec<f64>, Diagnostic> {
    let DcTransfer::Results(table) = compile(deck)?.dc_transfer(None)? else {
        panic!("no DC sweep")
    };
    let Some(column) = table.columns.iter().position(|c| c == name) else {
        panic!("missing {name} in {:?}", table.columns);
    };
    Ok(table.rows.into_iter().map(|row| row[column]).collect())
}

#[test]
fn default_level_and_level_two_use_distinct_channel_lengths() -> Result<(), Diagnostic> {
    let deck = "Two channels
VD d 0 3
VG g 0 2
VS1 s1 0 0
VS2 s2 0 0
M1 d g s1 0 first
M2 d g s2 0 second
.model first NMOS(VTO=1 KP=100u LAMBDA=.1)
.model second NMOS(VT0=1 KP=100u LAMBDA=.1 LEVEL=2)
.dc VD 2 4 1
.end";
    let first = sweep(deck, "I(VS1)")?;
    let second = sweep(deck, "I(VS2)")?;
    assert_eq!((first.len(), second.len()), (3, 3));
    for (i, drain) in [2., 3., 4.].into_iter().enumerate() {
        let modulation = 0.1 * drain;
        let level_one = 50e-6 * (1. + modulation);
        assert!((first[i] - level_one).abs() < 1e-14);
        assert!((second[i] - 50e-6 / (1. - modulation)).abs() < 1e-14);
    }
    Ok(())
}

#[test]
fn surface_states_and_transverse_field_set_opposite_ends_of_the_sweep() -> Result<(), Diagnostic> {
    let deck = "Surface charge
VD d 0 5
VG g 0 3
VS s 0 0
M d g s 0 m W=4u L=2u
.model m NMOS(LEVEL=2 VTO=1 KP=50u NFS=1e11 UCRIT=10k UEXP=.5 TOX=100n)
.dc VG .9 2.9 1
.end";
    let oxide = 3.9 * 8.854_187_818_8e-12 / 100e-9;
    let swing =
        1.380_649e-23 * 300.15 / 1.602_176_634e-19 * (1. + 1.602_176_634e-19 * 1e15 / oxide);
    let critical = 1e6 * 3. * 100e-9;
    let values = sweep(deck, "I(VS)")?;
    assert_eq!(values.len(), 3);
    for (i, gate) in [0.9_f64, 1.9, 2.9].into_iter().enumerate() {
        let overdrive = gate - 1. - swing;
        let expected = if overdrive < 0. {
            50e-6 * swing.powi(2) * (overdrive / swing).exp()
        } else {
            50e-6 * (gate - 1.).powi(2) * (critical / overdrive).sqrt()
        };
        assert!((values[i] / expected - 1.).abs() < 1e-8);
    }
    Ok(())
}

#[test]
fn drain_junction_uses_nominal_pb_and_respects_zero_capacitance() -> Result<(), Diagnostic> {
    // At zero bias in cutoff the drain sees the depletion and sidewall
    // capacitances. The small junction conductance is negligible beside 1 mS.
    let cj = (11.7_f64 * 8.854_187_818_8e-12 * 1.602_176_634e-19 * 2e22 / (2. * 0.6)).sqrt();
    for (fields, bottom) in [
        ("", cj * 100e-12),
        ("CJ=0", 0.),
        ("CJ=1m", 1e-13),
        ("CBD=1p", 1e-12),
    ] {
        let deck = format!(
            "Bulk capacitance
Vin in 0 DC 0 AC 1
Rload in d 1k
M1 d 0 0 0 chip AD=100p PD=40u M=2
.model chip NMOS(LEVEL=2 NSUB=2e16 VTO=2 PB=.6 CJSW=1n {fields})
.end"
        );
        let nodes = compile(&deck)?.ac_nodal_voltages(1e9)?;
        let drain = nodes.iter().find(|r| r.node == "d").unwrap();
        let cap = 2. * 40e-6_f64.mul_add(1e-9, bottom);
        let expected = 1. / 1_f64.hypot(std::f64::consts::TAU * 1e9 * 1000. * cap);
        assert!((drain.magnitude / expected - 1.).abs() < 1e-8, "{fields}");
    }
    Ok(())
}

#[test]
fn model_sweep_recomputes_charge_sharing_for_each_junction_depth() -> Result<(), Diagnostic> {
    let deck = "Short channel
VD d 0 3
VG g 0 2
VS s 0 0
M d g s 0 chip W=8u L=2u
.model chip NMOS(LEVEL=2 PHI=.64 VTO=.8 GAMMA=.4 KP=50u
+ NSUB=2e16 TOX=30n XJ=0 VMAX=100k NEFF=2)
.dc NMOS chip(XJ) LIST 0 100n 300n
.end";
    let values = sweep(deck, "I(VS)")?;
    assert_eq!(values.len(), 3);
    // Deeper drain and source junctions share more of the depletion
    // charge, lowering threshold and increasing channel current.
    assert!(values[0] > 0. && values[0] < values[1] && values[1] < values[2]);
    let stronger_shortening = sweep(&deck.replace("NEFF=2", "NEFF=1"), "I(VS)")?;
    assert!(values.iter().zip(stronger_shortening).all(|(a, b)| b > *a));
    Ok(())
}
