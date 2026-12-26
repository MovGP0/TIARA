use super::*;
use std::fmt::Write as _;

type Checked = Result<(), Box<dyn std::error::Error>>;

fn flatten(source: &str, names: &mut BTreeSet<String>) -> Result<Vec<String>, String> {
    let library = select(source, "top").map_err(|why| why.to_string())?;
    compile(&library, 7, ["1".into(), "2".into()].into_iter(), names)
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
    let text = ".subckt top a b params: TR_Mode=1\nI1 a b {tr_mode}\n.ends";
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
fn invalid_calls_do_not_reserve_names() {
    for (calls, why) in [
        ("X1 a leaf", "terminals"),
        ("X1 a b c leaf", "terminals"),
        ("X1 a b leaf q=1", "Unknown parameter"),
        ("X1 a b leaf r={r}", "Unknown scalar"),
        ("X1 a b leaf r={1+1}", "Unknown scalar"),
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
    let source =
        ".subckt top a b params: amp=2m\nVseries a b DC 1 AC {amp} -45\nItest b a AC 3\n.ends";
    assert_eq!(
        flatten(source, &mut BTreeSet::new())?,
        [
            "VXM7_Vseries 1 2 DC 1e0 AC 2e-3 -4.5e1",
            "IXM7_Itest 2 1 DC 0e0 AC 3e0 0e0"
        ]
    );
    for fields in ["AC", "DC 1 AC", "AC 1 2 3", "DC 1 AC {missing}", "DC AC 1"] {
        let source = format!(".subckt top a b\nVseries a b {fields}\n.ends");
        assert!(flatten(&source, &mut BTreeSet::new()).is_err(), "{fields}");
    }
    Ok(())
}
