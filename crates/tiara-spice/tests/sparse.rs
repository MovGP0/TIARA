use tiara_spice::{Circuit, Element::*, Error, MatrixExecution};

#[test]
fn hub_first_star_bounds_fill_and_reuses_order_across_drives() -> Result<(), Error> {
    // Eliminating the hub first would connect every leaf to every other leaf.
    // 4096 identical arms each have 2 kΩ in series with 2 kΩ to ground.
    const ARMS: u32 = 4096;
    let labels: Vec<_> = (0..ARMS)
        .map(|k| [format!("n{k}"), format!("R{k}"), format!("load{k}")])
        .collect();
    let mut parts = vec![("I", "0", "hub", Current(0.))];
    for [node, feed, load] in &labels {
        parts.push((feed, "hub", node, Resistor(2000.)));
        parts.push((load, node, "0", Resistor(2000.)));
    }
    let execution = MatrixExecution::new(false);
    let star = Circuit::new(parts)?.with_matrix_execution(execution.clone());
    for amps in [0.25, -0.5, 1.] {
        let p = star.op_with(&[("I", amps)])?;
        let hub = p.voltage("hub")?;
        assert!((hub - amps * 4000. / f64::from(ARMS)).abs() < 1e-11);
        let mut residual = amps;
        for [node, feed, load] in &labels {
            assert!((p.voltage(node)? - hub / 2.).abs() < 1e-12);
            assert!((p.current(feed)? - p.current(load)?).abs() < 1e-15);
            residual -= p.current(feed)?;
        }
        assert!(residual.abs() < 1e-11);
    }
    let stats = execution.sparse_stats();
    assert_eq!(stats.solves, 3);
    assert_eq!(stats.reuses, 2);
    // The current source gives each feed an internal branch variable.
    // Eliminating each arm can introduce a coupling in each direction
    // and a diagonal at the hub, but never a dense block between leaves.
    assert!(stats.fill_ins <= stats.solves * (2 * labels.len() + 1));
    Ok(())
}

#[test]
fn parallel_drives_share_order_but_keep_their_own_branch_currents() -> Result<(), Error> {
    let names: Vec<_> = (0..256)
        .map(|k| [format!("n{k}"), format!("R{k}"), format!("I{k}")])
        .collect();
    let resistance = |k: usize| if k.is_multiple_of(2) { 1e-12_f64 } else { 1e12 };
    let mut parts = Vec::new();
    for (k, [node, load, source]) in names.iter().enumerate() {
        let r = resistance(k);
        parts.push((load.as_str(), node.as_str(), "0", Resistor(r)));
        parts.push((source, "0", node, Current(r.recip())));
    }
    let mode = MatrixExecution::new(true);
    let circuit = Circuit::new(parts)?.with_matrix_execution(mode.clone());
    circuit.op()?;
    let solve = |volts: f64| -> Result<(), Error> {
        let p = circuit.op_with(&[("I0", volts / resistance(0)), ("I1", volts / resistance(1))])?;
        for (k, [node, load, _]) in names.iter().enumerate() {
            let expected = if k < 2 { volts } else { 1. };
            assert!((p.voltage(node)? - expected).abs() < 1e-12);
            assert!(p.current(load)?.mul_add(resistance(k), -expected).abs() < 1e-12);
        }
        Ok(())
    };
    std::thread::scope(|scope| {
        let workers = [-2., 0., 0.5, 3.].map(|v| scope.spawn(move || solve(v)));
        for worker in workers {
            assert!(matches!(worker.join(), Ok(Ok(()))));
        }
    });
    assert_eq!(mode.sparse_stats().reuses, 4);
    assert_eq!(mode.sparse_stats().fill_ins, 0);
    Ok(())
}
