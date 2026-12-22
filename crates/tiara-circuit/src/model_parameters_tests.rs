use super::{ModelParameters, apply_parameter_values};
use crate::spice_netlist::Netlist;

fn deck(lines: &[&str]) -> Netlist {
    Netlist {
        lines: lines.iter().map(|line| (*line).to_owned()).collect(),
        ..Netlist::default()
    }
}

#[test]
fn two_fields_of_one_model_render_once_and_keep_other_values() {
    let mut deck = deck(&[
        ".MODEL Example d ( IS  =  1p, N={1 + max(a, 2)}",
        "+ CJ=2p RS=3 ) ; explanation",
        ".MODEL Other D (IS=8p N=2)",
    ]);
    let original = deck.clone();
    let models = ModelParameters::from_netlist(&deck).unwrap();
    let saturation = models.bind("D", "EXAMPLE", "is").unwrap();
    let junction = models.bind("d", "example", "CJO").unwrap();
    assert_eq!(junction, models.bind("d", "example", "CJ").unwrap());
    apply_parameter_values(&mut deck, [(&saturation, 2.0), (&junction, 4.0)]).unwrap();
    assert_eq!(
        deck.lines[0],
        ".MODEL Example D (IS  =  2, N={1 + max(a, 2)}  CJ=4 RS=3)"
    );
    assert_eq!(deck.lines[1..], original.lines);
    let mut invalid = original.clone();
    assert!(
        apply_parameter_values(&mut invalid, [(&saturation, 2.0), (&saturation, 3.0)]).is_err()
    );
    assert_eq!(invalid, original);
}

#[test]
fn defaults_and_aliases_do_not_create_unknown_parameters() {
    let mut deck = deck(&[".MODEL D1 D N=1", ".MODEL RTEST R (R=1k)"]);
    let models = ModelParameters::from_netlist(&deck).unwrap();
    let saturation = models.bind("D", "D1", "IS").unwrap();
    let resistance = models.bind("RES", "RTEST", "R").unwrap();
    apply_parameter_values(&mut deck, [(&saturation, 0.001), (&resistance, 2000.0)]).unwrap();
    assert_eq!(
        deck.lines[..2],
        [".MODEL D1 D (N=1 IS=0.001)", ".MODEL RTEST R (R=2000)"]
    );
    for (kind, name, key, expected) in [
        ("D", "D1", "NONEXISTENT", "no recognized parameter"),
        ("NPN", "D1", "IS", "has type D"),
        ("D", "Missing", "IS", "no SPICE declaration"),
    ] {
        assert!(models.bind(kind, name, key).unwrap_err().contains(expected));
    }
}

#[test]
fn ambiguous_definitions_and_invalid_parameter_lists_are_refused() {
    for (lines, parameter, diagnostic) in [
        (
            &[".MODEL Demo D(IS=1p)", ".MODEL DEMO D(IS=2p)"][..],
            "IS",
            "ambiguous SPICE declarations",
        ),
        (&[".MODEL Demo D(IS=1p is=2p)"][..], "IS", "more than once"),
        (&[".MODEL Demo D(IS=1p N={bad)"][..], "IS", "unclosed"),
        (
            &[".MODEL Demo D(IS=1p N=1"][..],
            "IS",
            "unclosed parameter list",
        ),
        (
            &[".SUBCKT Demo IN OUT", ".MODEL Demo D(IS=1p)", ".ENDS"][..],
            "IS",
            "names a .SUBCKT",
        ),
    ] {
        let models = ModelParameters::from_netlist(&deck(lines)).unwrap();
        assert!(
            models
                .bind("D", "Demo", parameter)
                .unwrap_err()
                .contains(diagnostic)
        );
    }
}
