//! Reduced pin equations, independent ordering and recovery of private rows.
use tiara_spice::{
    DcOverride, Definition, Element::*, Error, LocalSolverStats, MatrixExecution, Pivoting,
};

fn close(value: f64, expected: f64) {
    assert!(
        (value - expected).abs() < 1e-11,
        "{value} expected {expected}"
    );
}

#[test]
fn a_voltage_source_across_pins_requires_the_enclosing_solver() -> Result<(), Error> {
    let mut source = Definition::new(["hi", "lo"]);
    source.add("V", "hi", "lo", Voltage(4.));
    let mut board = Definition::new(["out"]);
    board.instance("cell", &source, ["mid", "0"], []);
    board.add("R", "mid", "out", Resistor(1000.));
    let mut root = Definition::new([]);
    root.instance("X", &board, ["node"], []);
    root.add("load", "node", "0", Resistor(1000.));
    let flat = root.expand()?;
    let name = flat.component(&["X", "cell", "V"])?;
    for circuit in [flat.circuit()?, flat.circuit_with_local_solvers(&[&["X"]])?] {
        let p = circuit.op()?;
        close(p.voltage("node")?, 2.);
        close(p.current(name)?, -0.002);
    }
    // With only the child selected its private branch cannot pivot against
    // either boundary. Selecting the parent too must not hide this failure.
    for paths in [
        vec![&["X", "cell"][..]],
        vec![&["X"][..], &["X", "cell"][..]],
    ] {
        let circuit = flat.circuit_with_local_solvers(&paths)?;
        assert!(matches!(circuit.op(), Err(Error::NoEquivalent(path)) if path == "X/cell"));
        assert_eq!(circuit.local_solver_stats(), LocalSolverStats::default());
    }
    Ok(())
}

#[test]
fn repeated_pin_aliases_escape_slashes_and_fold_pin_only_sources() -> Result<(), Error> {
    let mut cell = Definition::new(["a", "b", "ref"]);
    cell.add("I", "ref", "a", Current(0.002));
    cell.add("R", "b", "ref", Resistor(1000.));
    let mut root = Definition::new([]);
    root.instance("A/~", &cell, ["net", "net", "0"], []);
    root.add("A/~/I", "A/~/a", "0", Voltage(5.));
    let flat = root.expand()?;
    assert_eq!(flat.node(&["A/~", "a"])?, flat.node(&["A/~", "b"])?);
    let local = flat.circuit_with_local_solvers(&[&["A/~"]])?;
    let p = local.op()?;
    close(p.voltage("net")?, 2.);
    close(p.current(flat.component(&["A/~", "R"])?)?, 0.002);
    close(p.voltage(flat.node(&["A/~/a"])?)?, 5.);
    assert_eq!(local.local_solver_stats().factorizations, 0);
    for invalid in [&[][..], &["A"][..], &["A/~", "I"][..]] {
        assert!(flat.circuit_with_local_solvers(&[invalid]).is_err());
    }
    assert!(matches!(
        flat.circuit_with_local_solvers(&[&["A/~"], &["A/~"]]),
        Err(Error::Duplicate(_))
    ));
    assert_eq!(
        flat.circuit_with_local_solvers(&[])?.local_solver_stats(),
        LocalSolverStats::default()
    );
    Ok(())
}

#[test]
fn only_the_instance_gaining_a_private_lead_current_reorders() -> Result<(), Error> {
    let mut cell = Definition::new(["pin"]);
    cell.add("feed", "pin", "tap", Resistor(1000.));
    cell.add("sink", "tap", "0", Resistor(1000.));
    let mut root = Definition::new([]);
    root.add("V", "rail", "0", Voltage(4.));
    for name in ["A", "A/2"] {
        root.instance(name, &cell, ["rail"], []);
    }
    let flat = root.expand()?;
    let mode = MatrixExecution::new(true);
    let circuit = flat
        .circuit_with_local_solvers(&[&["A/2"], &["A"]])?
        .with_matrix_execution(mode.clone())
        .with_parallel_group("pair", flat.components(&["A"])?, 2)?;
    let feed = flat.component(&["A/2", "feed"])?;
    for (step, (r, reuses)) in [(1000., 0), (2000., 2), (1e-12, 3), (2e-12, 5), (500., 6)]
        .into_iter()
        .enumerate()
    {
        let p = circuit.op_at([DcOverride::Resistance(feed, r)], None)?;
        let current = 4. / (r + 1000.);
        close(p.current(feed)?, current);
        close(p.voltage(flat.node(&["A/2", "tap"])?)?, 1000. * current);
        close(p.voltage(flat.node(&["A", "tap"])?)?, 2.);
        close(p.current("V")?, -current - 0.002);
        assert_eq!(
            circuit.local_solver_stats(),
            LocalSolverStats {
                factorizations: 2 * (step + 1),
                reuses
            }
        );
    }
    assert_eq!(mode.solves(), 5);
    assert_eq!(mode.sparse_stats().reuses, 2);
    Ok(())
}

#[test]
fn weak_local_columns_cannot_borrow_a_stronger_parent_pivot() -> Result<(), Error> {
    let mut cell = Definition::new(["out"]);
    cell.add("G", "out", "0", Vccs("sense", "0", 1.));
    cell.add("bias", "sense", "0", Resistor(1e9));
    cell.add("I", "0", "sense", Current(1e-9));
    let mut root = Definition::new([]);
    root.instance("X", &cell, ["out"], []);
    root.add("R", "out", "0", Resistor(1.));
    let flat = root.expand()?;
    let circuit = flat.circuit_with_local_solvers(&[&["X"]])?;
    close(circuit.op()?.voltage("out")?, -1.);
    let limit = Pivoting::new(None, Some(1e-8))?;
    let strict = circuit.with_pivoting(limit);
    assert!(matches!(strict.op(), Err(Error::Pivot(column)) if column.contains("X/sense")));
    let restored = strict.with_pivoting(Pivoting::default());
    close(restored.op()?.voltage("out")?, -1.);
    assert_eq!(restored.local_solver_stats().reuses, 1);
    Ok(())
}

#[test]
fn many_independent_sections_share_only_their_rail() -> Result<(), Error> {
    const COUNT: usize = 512;
    let labels: Vec<_> = (0..COUNT).map(|i| [format!("X{i}")]).collect();
    let paths: Vec<_> = labels.iter().map(|[s]| [s.as_str()]).collect();
    let mut cell = Definition::new(["pin"]);
    cell.add("feed", "pin", "tap", Resistor(1024.));
    cell.add("sink", "tap", "0", Resistor(1024.));
    let mut root = Definition::new([]);
    root.add("V", "rail", "0", Voltage(0.));
    for &[name] in &paths {
        root.instance(name, &cell, ["rail"], []);
    }
    let flat = root.expand()?;
    let execution = MatrixExecution::new(false);
    let selected: Vec<_> = paths.iter().map(<[_; 1]>::as_slice).collect();
    let circuit = flat
        .circuit_with_local_solvers(&selected)?
        .with_matrix_execution(execution.clone());
    for v in [2., -4.] {
        let p = circuit.op_with(&[("V", v)])?;
        close(p.current("V")?, -v / 4.);
        for &[name] in &paths {
            close(p.voltage(flat.node(&[name, "tap"])?)?, v / 2.);
        }
    }
    assert_eq!(circuit.local_solver_stats().reuses, COUNT);
    assert_eq!(execution.sparse_stats().fill_ins, 0);
    Ok(())
}
