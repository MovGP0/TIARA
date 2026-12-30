use std::sync::atomic::{AtomicUsize, Ordering};
use tiara_spice::{
    Argument, Behavior, Complex64 as C, Definition, Element::*, Error, Integration, Parameters,
    Switch as Contact, SwitchControl, SwitchModel,
};

#[derive(Debug)]
struct Load(f64);

impl Behavior for Load {
    fn bias(&self, volts: f64) -> Result<(f64, f64), Error> {
        Ok((volts / self.0, self.0.recip()))
    }
}

#[test]
fn nested_models_bind_once_with_forwarded_and_private_parameters() -> Result<(), Error> {
    let calls = AtomicUsize::new(0);
    let mut defaults = Parameters::default();
    defaults.declare("resistance", 2000.)?;
    defaults.alias("resistance", "r")?;
    let mut cell = Definition::new(["in", "return"]);
    cell.parameters.declare("load", 1000.)?;
    cell.parameters.declare("series", 500.)?;
    cell.parametric("feed", "in", "tap", |p| {
        Ok(Resistor(2. * p.real("series")?))
    });
    cell.device(
        "sink",
        "tap",
        "return",
        "part",
        [("r", Argument::Parent("load"))],
    );
    cell.model("part", defaults.clone(), |ctx| {
        calls.fetch_add(1, Ordering::Relaxed);
        assert!(ctx.name.ends_with("/sink"));
        assert!(ctx.terminals[0].ends_with("/tap"));
        assert_eq!(ctx.terminals[1], "0");
        assert_eq!(ctx.instance.get("load")?, ctx.parameters.get("r")?);
        Ok(Load(ctx.parameters.real("resistance")?))
    })?;

    let mut board = Definition::new(["pin"]);
    board.parameters.declare("value", 2000.)?;
    board.instance(
        "item",
        &cell,
        ["pin", "0"],
        [("load", Argument::Parent("value"))],
    );
    let mut root = Definition::new([]);
    root.parameters.declare("setting", 3000.)?;
    root.instance(
        "A",
        &board,
        ["supply"],
        [("value", Argument::Parent("setting"))],
    );
    root.instance("B", &board, ["supply"], []);
    root.add("V", "supply", "0", Voltage(6.));
    root.native_model("part", defaults, |ctx| {
        Ok(Resistor(ctx.parameters.real("r")?))
    })?;
    root.device("shunt", "supply", "0", "part", []);
    let first = root.expand()?;
    let second = root.expand_with([("SETTING", 5000.0.into())])?;
    assert_eq!(calls.load(Ordering::Relaxed), 4);
    for (flat, r) in [(&first, 3000.), (&second, 5000.)] {
        assert_eq!(flat.node(&["A", "item", "return"])?, "0");
        assert_eq!(flat.node(&["A", "item", "in"])?, "supply");
        assert!(flat.parameters(&["A"])?.given("value")?);
        assert!(!flat.parameters(&["B"])?.given("value")?);
        let load = ["A", "item", "sink"];
        assert!(flat.model_parameters(&load)?.given("resistance")?);
        assert!(!flat.model_parameters(&["shunt"])?.given("r")?);
        assert!((flat.model_parameters(&load)?.real("r")? - r).abs() < 1e-12);
        let circuit = flat.circuit()?;
        let current = 6. / (1000. + r);
        let dc = circuit.op()?;
        assert!((dc.current(flat.component(&load)?)? - current).abs() < 1e-12);
        assert!((dc.voltage(flat.node(&["B", "item", "tap"])?)? - 4.).abs() < 1e-12);
        assert!((dc.current("V")? + current + 6. / 3000. + 6. / 2000.).abs() < 1e-12);
        let ac = flat.circuit()?.ac(10., &[("V", C::ONE)])?;
        assert!((ac.current(flat.component(&load)?)? - current / 6.).norm() < 1e-12);
    }
    assert_eq!(calls.load(Ordering::Relaxed), 4);
    Ok(())
}

#[test]
fn qualified_segments_cannot_alias_private_nodes_or_control_branches() -> Result<(), Error> {
    let mut cell = Definition::new(["a"]);
    cell.add("F", "0", "copy", Cccs("sense", 2.));
    cell.add("R", "copy", "0", Resistor(500.));
    cell.add("E", "out", "0", Vcvs("copy", "0", 3.));
    cell.add("sense", "a", "tap", Voltage(0.));
    cell.add("load", "tap", "0", Resistor(1000.));
    cell.add(
        "S",
        "out",
        "0",
        Switch(Contact {
            control: SwitchControl::Current("sense"),
            model: SwitchModel {
                threshold: 1e-3,
                ..SwitchModel::default()
            },
            initially_on: false,
        }),
    );
    let mut root = Definition::new([]);
    root.instance("X", &cell, ["a"], []);
    root.instance("X/~", &cell, ["b"], []);
    root.add("X/sense", "X/tap", "0", Voltage(7.));
    root.add("Va", "a", "0", Voltage(2.));
    root.add("Vb", "b", "0", Voltage(-1.));
    let flat = root.expand()?;
    assert_ne!(
        flat.component(&["X", "sense"])?,
        flat.component(&["X/sense"])?
    );
    let point = flat.circuit()?.op()?;
    assert!((point.voltage(flat.node(&["X/tap"])?)? - 7.).abs() < 1e-12);
    for (cell, voltage, on) in [("X", 2., true), ("X/~", -1., false)] {
        assert!((point.voltage(flat.node(&[cell, "tap"])?)? - voltage).abs() < 1e-12);
        let out = point.voltage(flat.node(&[cell, "out"])?)?;
        assert!(3_f64.mul_add(-voltage, out).abs() < 1e-12);
        assert_eq!(point.switches().is_on(flat.component(&[cell, "S"])?)?, on);
    }
    Ok(())
}

#[test]
fn snapshot_edits_and_transient_history_are_local_to_each_instance() -> Result<(), Error> {
    let mut cell = Definition::new(["pin"]);
    cell.add("R", "pin", "store", Resistor(1.));
    cell.add("C", "store", "0", Capacitor(1.));
    let mut root = Definition::new([]);
    root.add("V", "drive", "0", Voltage(0.));
    root.instance("one", &cell, ["drive"], []);
    cell.add("extra", "store", "0", Capacitor(1.));
    root.instance("two", &cell, ["drive"], []);
    let flat = root.expand()?;
    assert!(flat.component(&["one", "extra"]).is_err());
    let circuit = flat.circuit()?;
    let mut run = circuit.transient(Integration::BackwardEuler)?;
    let first = run.step(1., &[("V", 6.)])?;
    let second = run.step(2., &[("V", 0.)])?;
    for (cell, capacitance) in [("one", 1.), ("two", 2.)] {
        let node = flat.node(&[cell, "store"])?;
        let a = 6. / (1. + capacitance);
        let b = a * capacitance / (1. + capacitance);
        assert!((first.voltage(node)? - a).abs() < 1e-12);
        assert!((second.voltage(node)? - b).abs() < 1e-12);
    }
    Ok(())
}

#[test]
fn malformed_connections_parameters_and_scope_escapes_are_refused() -> Result<(), Error> {
    for pins in [["in", "in"], ["0", "gnd"], ["in", " "]] {
        assert!(Definition::new(pins).expand().is_err());
    }
    let mut cell = Definition::new(["pin"]);
    cell.parameters.declare("resistance", 1000.)?;
    cell.parameters.alias("resistance", "r")?;
    cell.add("F", "pin", "0", Cccs("V", 1.));
    let mut bad = Definition::new([]);
    bad.instance("X", &cell, [], []);
    assert!(bad.expand().is_err());
    for args in [
        vec![("r", 1.0.into()), ("RESISTANCE", 2.0.into())],
        vec![("r", Argument::Parent("missing"))],
        vec![("r", false.into())],
        vec![("unknown", 1.0.into())],
    ] {
        let mut bad = Definition::new([]);
        bad.instance("X", &cell, ["a"], args);
        assert!(matches!(bad.expand(), Err(Error::InvalidValue(name)) if name.contains('X')));
    }
    let mut root = Definition::new([]);
    root.add("V", "a", "0", Voltage(1.));
    root.instance("X", &cell, ["a"], []);
    let flat = root.expand()?;
    assert!(flat.component(&["X", "V"]).is_err());
    assert!(matches!(flat.circuit(), Err(Error::InvalidControl(_))));
    root.add("X", "a", "0", Resistor(1.));
    assert!(matches!(root.expand(), Err(Error::Duplicate(name)) if name == "X"));
    let mut missing = Definition::new([]);
    missing.device("load", "a", "0", "absent", []);
    assert!(matches!(missing.expand(), Err(Error::InvalidValue(name)) if name.contains("absent")));
    Ok(())
}

#[test]
fn repeated_cells_are_counted_before_running_any_factory() {
    let mut previous = Definition::new([]);
    previous.parametric("R", "in", "0", |_| panic!("unexpected expansion"));
    for _ in 0..20 {
        let mut parent = Definition::new([]);
        parent.instance("L", &previous, [], []);
        parent.instance("R", &previous, [], []);
        previous = parent;
    }
    assert!(
        matches!(previous.expand(), Err(Error::InvalidValue(reason)) if reason.contains("entities"))
    );
}

#[test]
fn depth_limit_rejects_excessive_nesting() {
    let mut previous = Definition::new([]);
    for _ in 0..65 {
        let mut parent = Definition::new([]);
        parent.instance("child", &previous, [], []);
        previous = parent;
    }
    assert!(
        matches!(previous.expand(), Err(Error::InvalidValue(reason)) if reason.contains("depth"))
    );
}
