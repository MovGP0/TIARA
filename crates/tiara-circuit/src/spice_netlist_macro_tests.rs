use super::*;
use std::fmt::Write as _;

type Checked = Result<(), Box<dyn std::error::Error>>;

fn flatten(source: &str, names: &mut BTreeSet<String>) -> Result<Vec<String>, String> {
    let library = select(source, "top").map_err(|why| why.to_string())?;
    compile(&library, 7, ["1".into(), "2".into()].into_iter(), names)
}

#[test]
fn weighted_tables_bind_both_controls_to_the_macro_scope() -> Checked {
    let lines = flatten(
        ".subckt top p n\nR1 w n 1\nB1 p n I=(1-v(p,n))*v(w,n)*pwl(v(n,p),0,0,1,-1)\n.ends",
        &mut BTreeSet::new(),
    )?;
    let private = lines[0]
        .split_whitespace()
        .nth(1)
        .ok_or("missing private node")?;
    assert!(private.starts_with("XM7_"));
    assert_eq!(
        lines[1],
        format!("BXM7_B1 1 2 I=(1-v(1,2))*v({private},2)*pwl(v(2,1),0e0,0e0,1e0,-1e0)")
    );
    Ok(())
}

#[test]
fn voltage_gain_uses_two_ordered_pairs_and_one_scalar() -> Checked {
    let source = ".subckt top p n params: gain=-5\nE1 n 0 p n {gain}\n.ends";
    assert_eq!(
        flatten(source, &mut BTreeSet::new())?,
        ["EXM7_E1 2 0 1 2 -5e0"]
    );
    for bad in [
        "E1 a b 0 1",
        "E1 a b b a 1 2",
        "E1 a b b a {missing}",
        "E1 a b value={a}",
    ] {
        let invalid = format!(".subckt top a b\n{bad}\n.ends");
        let mut names = BTreeSet::new();
        assert!(flatten(&invalid, &mut names).is_err());
        assert!(names.is_empty());
    }
    Ok(())
}

#[test]
fn transient_mode_requires_a_bound_binary_parameter() -> Checked {
    for (default, value, reason) in [("2", "{tr_mode}", "binary"), ("1", "3m", "scalar binding")] {
        let text = format!(".subckt top a b params: TR_Mode={default}\nI1 a b {value}\n.ends");
        let selected = select(&text, "top").map_err(|why| why.to_string())?;
        assert!(mode_overrides(selected.root(), None)?.is_empty());
        let err = mode_overrides(selected.root(), Some(true)).unwrap_err();
        assert!(err.contains(reason), "{err}");
    }
    let text = ".subckt top a b params: gain=2 TR_Mode = 1\nI1 a b {tr_mode}\n.ends";
    let selected = select(text, "top").map_err(|why| why.to_string())?;
    for enabled in [false, true] {
        let bindings = mode_overrides(selected.root(), Some(enabled))?;
        assert_eq!(bindings.get("TR_MODE"), Some(&f64::from(enabled)));
    }
    Ok(())
}

#[test]
fn private_nodes_and_optional_pins_are_per_instance() -> Checked {
    let source = ".subckt TOP a b params: r=3k
X1 a m HALF params: R={r}
x2 M b a half
RX1_R1 a b 5k
.subckt half p n optional: bias=0 ref=bias params: r=1k
R1 p mid {r}
R2 MID n 2k
R3 mid REF 4k
.ends
.ends";
    let lines = flatten(source, &mut BTreeSet::new())?;
    assert_eq!(
        lines,
        [
            "RXM7_X1_R1 1 XM7_X1_N5 3e3",
            "RXM7_X1_R2 XM7_X1_N5 XM7_N3 2e3",
            "RXM7_X1_R3 XM7_X1_N5 0 4e3",
            "RXM7_X2_R1 XM7_N3 XM7_X2_N5 1e3",
            "RXM7_X2_R2 XM7_X2_N5 2 2e3",
            "RXM7_X2_R3 XM7_X2_N5 1 4e3",
            "RXM7_RX1_R1 1 2 5e3",
        ]
    );
    Ok(())
}

#[test]
fn scoped_arithmetic_preserves_spice_units_and_refuses_unsafe_input() -> Checked {
    let source = ".subckt top a b params: GAIN=20k POLE=20
R1 a b {gain/100u}
C1 a b {1/(6.28*(GAIN/100u)*POLE)}
X1 a b leaf r={1+1}
.ends
.subckt leaf p n params: r=1
R1 p n {r}
.ends";
    let lines = flatten(source, &mut BTreeSet::new())?;
    let value = |i: usize| {
        lines[i]
            .split_whitespace()
            .last()
            .ok_or("value")?
            .parse::<f64>()
            .map_err(|_| "number")
    };
    let r = 20e3 / 100e-6;
    assert_eq!(value(0)?.to_bits(), f64::to_bits(r));
    let coefficient = 628.0 / 100.0;
    let c = 1. / (coefficient * r * 20.);
    assert!((value(1)? / c - 1.).abs() < 1e-12);
    assert_eq!(value(2)?.to_bits(), 2.0_f64.to_bits());
    for expr in [
        "1/0",
        "1/(1/0)",
        "1/(1e308*1e308)",
        "x(1)",
        "1k2",
        "1.2e",
        "2^3",
        "2*-",
        "-0",
        "1;quit",
        &"-".repeat(512),
    ] {
        let text = format!(".subckt top a b\nR1 a b {{{expr}}}\n.ends");
        assert!(flatten(&text, &mut BTreeSet::new()).is_err(), "{expr}");
    }
    Ok(())
}

#[test]
fn diode_models_are_local_to_each_call_and_support_forward_references() -> Checked {
    let source = ".subckt top p n
X1 p n clamp
X2 n p clamp
.ends
.subckt clamp a b
D1 a b protector
.model PROTECTOR D (N=0.01 IS=2p)
.ends";
    let lines = flatten(source, &mut BTreeSet::new())?;
    assert_eq!(lines.len(), 4);
    let mut keys = BTreeSet::new();
    for pair in lines.as_chunks::<2>().0 {
        let key = pair[0].split_whitespace().nth(1).ok_or("model name")?;
        assert!(keys.insert(key));
        assert_eq!(pair[0], format!(".MODEL {key} D (IS=2e-12 N=1e-2)"));
        assert!(pair[1].ends_with(key));
    }
    for bad in [
        "D1 p n missing",
        "D1 p n lim 2",
        "D1 p n lim\n.model lim D N=1 N=2",
        ".model lim D\n.model LIM D",
        ".model lim D temp=1",
        ".model lim D n={x}",
        ".model lim D\n.include other",
        ".model lim NPN",
    ] {
        let text = format!(".subckt top p n\n{bad}\n.ends");
        let mut names = BTreeSet::new();
        assert!(flatten(&text, &mut names).is_err(), "{bad}");
        assert!(names.is_empty());
    }
    Ok(())
}

#[test]
fn invalid_calls_do_not_reserve_names() {
    for (calls, why) in [
        ("X1 a leaf", "terminals"),
        ("X1 a b c leaf", "terminals"),
        ("X1 a b leaf q=1", "Unknown parameter"),
        ("X1 a b leaf r={r}", "Unknown scalar"),
        ("X1 a b leaf r={1+missing}", "Unknown scalar"),
        ("X1 a b leaf r=1 R=2", "repeated"),
        ("X1 a b leaf\nx1 a b leaf", "duplicate instance"),
        ("X1 a b top", "Recursive"),
        ("X1 a b hidden", "Unknown subcircuit"),
        ("X1 a b empty", "Empty"),
        ("X1 a b bad", "bad line"),
    ] {
        let text = format!(
            ".subckt top a b\nR1 a b 5\n{calls}\n.ends
.subckt leaf p n params: r=1k\nR1 p n {{r}}\n.subckt hidden x y\nR1 x y 1\n.ends\n.ends
.subckt empty x y\n.ends\n.subckt bad x y\n.include test\n.ends"
        );
        let mut names = BTreeSet::from(["V1".into()]);
        let Err(error) = flatten(&text, &mut names) else {
            panic!("Accepted {calls}")
        };
        assert!(error.contains("top line") && error.contains(why), "{error}");
        assert_eq!(names, BTreeSet::from(["V1".into()]));
    }
}

#[test]
fn global_helpers_cannot_see_callers_private_declarations() -> Checked {
    let text = ".subckt top a b
Xouter a b bridge
.subckt hidden a b
R1 a b 2k
.ends
.ends
.subckt bridge a b
Xinner a b hidden
.ends";
    let Err(error) = flatten(text, &mut BTreeSet::new()) else {
        panic!("private name leaked")
    };
    assert!(
        error.contains("top line 2 Xouter: bridge line 8 Xinner: Unknown subcircuit hidden"),
        "{error}"
    );
    let global = format!("{text}\n.subckt HIDDEN p n\nR1 p n 1k\n.ends");
    assert_eq!(
        flatten(&global, &mut BTreeSet::new())?,
        ["RXM7_X2_R1 1 2 1e3"]
    );
    let cycle = text.replace("b hidden", "b TOP");
    let Err(error) = flatten(&cycle, &mut BTreeSet::new()) else {
        panic!("indirect cycle")
    };
    assert!(
        error.contains("Xouter") && error.contains("Xinner") && error.contains("Recursive"),
        "{error}"
    );
    Ok(())
}

#[test]
fn bounded_depth_and_fanout() -> Checked {
    for (depth, width, why) in [
        (33, 1, "32 levels"),
        (8, 4, "8192 instances"),
        (4, 1, "Unknown subcircuit"),
    ] {
        let mut text = format!(".subckt top a b\nXmain a b L{depth}\n.ends\n");
        for i in 1..=depth {
            writeln!(text, ".subckt L{i} p n")?;
            for j in 0..width {
                writeln!(text, "X{j} p n L{}", i - 1)?;
            }
            writeln!(text, ".ends")?;
        }
        if width > 1 {
            text.push_str(".subckt L0 p n\nR1 p n 65536\n.ends");
        }
        let Err(error) = flatten(&text, &mut BTreeSet::new()) else {
            panic!("unbounded expansion")
        };
        assert!(error.contains(why), "{error}");
    }
    Ok(())
}

#[test]
fn injection_sources_keep_ac_bias_and_phase() -> Checked {
    let source = ".subckt top a b params: amp=2m\nVseries a b DC 1 AC {amp} -45\nItest b a AC 3\nVoff a b DC 10m\nIbias b a 4u\n.ends";
    assert_eq!(
        flatten(source, &mut BTreeSet::new())?,
        [
            "VXM7_Vseries 1 2 DC 1e0 AC 2e-3 -4.5e1",
            "IXM7_Itest 2 1 DC 0e0 AC 3e0 0e0",
            "VXM7_Voff 1 2 DC 1e-2 AC 0",
            "IXM7_Ibias 2 1 DC 4e-6 AC 0"
        ]
    );
    for fields in ["AC", "DC 1 AC", "AC 1 2 3", "DC 1 AC {missing}", "DC AC 1"] {
        let source = format!(".subckt top a b\nVseries a b {fields}\n.ends");
        assert!(flatten(&source, &mut BTreeSet::new()).is_err(), "{fields}");
    }
    Ok(())
}

#[test]
fn parameter_cards_resolve_forward_names_and_use_caller_overrides() -> Checked {
    let source = ".subckt top a b params: TR_Mode=1 scale=3
.param load={factor * 1k} factor = {Scale + 1}
X1 a b leaf r={ load / 2 }
I1 a b {tr_mode}
.ends
.subckt leaf p n params: r=1
R1 p n {value}
.PARAM value={r + 10}
.ends";
    let library = select(source, "top")?;
    assert_eq!(
        mode_overrides(library.root(), Some(false))?["TR_MODE"].to_bits(),
        0_f64.to_bits()
    );
    let lines = flatten(source, &mut BTreeSet::new())?;
    assert_eq!(lines.len(), 2);
    assert!(lines[0].ends_with(" 1 2 2.01e3"), "{lines:?}");
    Ok(())
}

#[test]
fn invalid_local_parameters_leave_no_partial_deck() {
    for bad in [
        ".param",
        ".param =2",
        ".param bad=1 BAD=2",
        ".param scale=2",
        ".param a={b} b={a}",
        ".param a={1 / 0}",
        ".param a={1e308 * 1e308}",
        ".param a={missing}",
        ".param a={}",
        ".param a={3}x",
        ".param a={3",
        ".param a=1k garbage",
        "X1 a b leaf hidden=1",
    ] {
        let source = format!(
            ".subckt top a b params: scale=1\nR1 a b 1\n{bad}\n.ends\n.subckt leaf p n\n.param hidden=2\nR2 p n {{hidden}}\n.ends"
        );
        let mut names = BTreeSet::from(["V1".into()]);
        assert!(flatten(&source, &mut names).is_err(), "{bad}");
        assert_eq!(names, BTreeSet::from(["V1".into()]));
    }
    assert!(flatten(".subckt top a b\n.param r=1\n.ends", &mut BTreeSet::new()).is_err());
}

#[test]
fn deeply_nested_parameter_dependencies_are_bounded() -> Checked {
    let mut source = String::from(".subckt top a b\nR1 a b {p0}\n");
    for i in 0..31 {
        writeln!(
            source,
            ".param p{i}={{{}p{}{}}}",
            "(".repeat(40),
            i + 1,
            ")".repeat(40)
        )?;
    }
    let complete = format!("{source}.param p31=2k\n.ends");
    assert_eq!(
        flatten(&complete, &mut BTreeSet::new())?,
        ["RXM7_R1 1 2 2e3"]
    );
    let too_deep = format!("{source}.param p31={{p32}} p32=2k\n.ends");
    assert!(flatten(&too_deep, &mut BTreeSet::new()).is_err());
    Ok(())
}
