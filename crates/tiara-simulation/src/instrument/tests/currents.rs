use super::*;
use crate::{ac_solver, dc_solver, simulator::Table, spice_netlist::Netlist};

fn deck(lines: &[&str]) -> Netlist {
    Netlist {
        lines: lines.iter().map(ToString::to_string).collect(),
        ..Netlist::default()
    }
}

fn check(readings: &NodalCurrents, branch: &str, re: f64, im: f64) {
    let (a, b) = readings[branch];
    let scale = re.hypot(im).max(1e-10);
    assert!(
        (a - re).hypot(b - im) < scale * 1e-9,
        "{branch}: {a} + j{b}, expected {re} + j{im}"
    );
}

fn dc(netlist: &Netlist) -> Result<NodalCurrents, String> {
    let solved =
        dc_solver::operating_point_with_currents(netlist).map_err(|why| why.to_string())?;
    let samples = dc_nodal_currents(netlist, &solved, false)?;
    let point = NodalPoint::new(CIRCUIT, &solved.columns, &solved.rows, &samples)?;
    Ok(result_currents(netlist, &point, None))
}

#[test]
fn dc_winding_ordinals_are_independent_of_card_names_and_voltage_roundoff() -> Result<(), String> {
    let netlist = deck(&[
        "V2 input 0 5",
        "l2 mid input 2m",
        "L1 mid load 3m",
        "Rload load 0 500Meg TEMP=45",
        "Isink load 0 DC 10n AC 2m 90",
        "Copen mid 0 1u",
        "V1 floating 0 2",
    ]);
    let plain = dc_solver::operating_point(&netlist).map_err(|why| why.to_string())?;
    assert!(plain.column("I(L1)").is_none());
    let samples = dc_nodal_currents(&netlist, &plain, false)?;
    let point = NodalPoint::new(CIRCUIT, &plain.columns, &plain.rows, &samples)?;
    assert!(!result_currents(&netlist, &point, None).contains_key("L2"));
    let readings = dc(&netlist)?;
    let load = 5.0 / 500e6;
    let total = load + 10e-9;
    check(&readings, "V2", -total, 0.0);
    check(&readings, "V1", 0.0, 0.0);
    check(&readings, "L2", -total, 0.0);
    check(&readings, "L1", total, 0.0);
    check(&readings, "RLOAD", load, 0.0);
    check(&readings, "ISINK", 10e-9, 0.0);
    check(&readings, "COPEN", 0.0, 0.0);
    Ok(())
}

#[test]
fn dc_winding_currents_survive_model_and_pwl_bias_paths() -> Result<(), String> {
    for extra in [
        vec!["D1 in 0 local", ".MODEL local D(IS=1p)"],
        vec!["B1 in 0 I=pwl(v(in,0),-2,-0.01,0,0,2,0)"],
    ] {
        let mut netlist = deck(&["Vdrive in 0 -1", "Lcoil in out 1m", "R1 out 0 2k"]);
        netlist.lines.extend(extra.into_iter().map(str::to_owned));
        check(&dc(&netlist)?, "LCOIL", -1.0 / 2000.0, 0.0);
    }
    Ok(())
}

#[test]
fn ac_series_rlc_uses_complex_voltage_drops_and_signed_source_currents() -> Result<(), String> {
    let netlist = deck(&[
        "Vdrive in 0 AC 2",
        "R1 in a 10",
        "C1 b a 50u",
        "L1 b 0 10m",
        "Iload in 0 DC 50m AC 2m -90",
    ]);
    let hz = 1000.0 / std::f64::consts::TAU;
    let solved = ac_solver::ac_nodal(&netlist, hz).map_err(|why| why.to_string())?;
    let (table, samples) = split_ac_nodal_samples(solved)?;
    let point = NodalPoint::new(CIRCUIT, &table.columns, &table.rows, &samples)?;
    let readings = result_currents(&netlist, &point, Some(hz));
    // Z = 10 + j(10 - 20). Thus 2 / Z = 0.1 + j0.1 in the loop direction.
    check(&readings, "R1", 0.1, 0.1);
    check(&readings, "C1", -0.1, -0.1);
    check(&readings, "L1", 0.1, 0.1);
    check(&readings, "ILOAD", 0.0, -0.002);
    check(&readings, "VDRIVE", -0.1, -0.1 + 0.002);
    assert!(result_currents(&netlist, &point, None).is_empty());
    assert!(result_currents(&netlist, &point, Some(hz * 2.0)).is_empty());
    Ok(())
}

#[test]
fn external_branch_measurement_takes_precedence_over_device_law() -> Result<(), String> {
    let netlist = deck(&["Vtest in 0 3", "Rtest in 0 2k", "Lload 0 in 2m"]);
    let solved = Table {
        columns: ["V(in)", "I(lLoad)", "I(RTEST)", "I(Vtest)"]
            .map(str::to_owned)
            .to_vec(),
        rows: vec![vec![3.0, -0.001, 0.004, -0.005]],
    };
    let samples = dc_nodal_currents(&netlist, &solved, true)?;
    let point = NodalPoint::new(CIRCUIT, &solved.columns, &solved.rows, &samples)?;
    let readings = result_currents_external(&netlist, &point, None);
    check(&readings, "LLOAD", -0.001, 0.0);
    check(&readings, "RTEST", 0.004, 0.0);
    check(&readings, "VTEST", -0.005, 0.0);
    Ok(())
}

#[test]
fn unsupported_or_ambiguous_ac_cards_do_not_produce_estimates() -> Result<(), String> {
    let netlist = deck(&[
        "Ibare 0 in 1m",
        "Iexplicit 0 in AC 3m 90",
        "Rbad in 0 100 TC=4m",
        "Rmissing in nowhere 1k",
        "Rshort in 0 0",
        "Rdup in 0 1k",
        "rDup in 0 2k",
        "L1 in 0 1m",
        "L2 in 0 2m",
        "K12 L1 l2 0.5",
        "D1 in 0 junction",
    ]);
    let columns = ["frequency", "V(in)", "P(in)"].map(str::to_owned);
    let rows = [vec![1e3, 5.0, 0.0]];
    let samples = NodalCurrents::new();
    let point = NodalPoint::new(CIRCUIT, &columns, &rows, &samples)?;
    let external = result_currents_external(&netlist, &point, Some(1e3));
    assert_eq!(external.len(), 1);
    check(&external, "IEXPLICIT", 0.0, 0.003);
    let internal = result_currents(&netlist, &point, Some(1e3));
    assert_eq!(internal.len(), 2);
    check(&internal, "IBARE", 0.001, 0.0);
    Ok(())
}
