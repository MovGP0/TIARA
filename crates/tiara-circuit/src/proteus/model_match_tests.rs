use super::{ModelCandidate, inspect, match_model, requirement_tests::pair};
use tiara_format_spice_library::index::index;

fn accepts(source: &str) -> bool {
    let s = pair();
    let report = inspect(&s).unwrap();
    index(source.as_bytes()).is_ok_and(|entries| match_model(&report, 0, &entries).is_ok())
}

#[test]
fn lm358_ns_library_acceptance_matrix() {
    let cases: &[(bool, &str)] = &[
        // Accepted: one public LM358/NS with five unique terminals that can be mapped.
        (
            true,
            ".SUBCKT LM358/NS 1 2 99 50 28\n* no-op\n.ENDS LM358/NS\n",
        ),
        (true, ".subckt lm358/ns 3 2 7 4 6\n.ends\n"),
        (true, ".SUBCKT LM358/NS +IP -IP V+ V- OP\n.ENDS LM358/NS\n"),
        (
            true,
            "* header\n.SUBCKT LM358/NS 1 2\n+ 99 50 28\n.ENDS LM358/NS\n",
        ),
        (
            true,
            ".SUBCKT X A B\n* no-op\n.ENDS X\n.SUBCKT LM358/NS 1 2 99 50 28\n.ENDS\n",
        ),
        (
            true,
            ".SUBCKT LM358/NS 1 2 99 50 28\n.ENDS LM358/NS\n.END\n",
        ),
        // Rejected: wrong terminal count, or terminals that cannot be mapped.
        (false, ".SUBCKT LM358/NS 1 2 99 50\n.ENDS LM358/NS\n"),
        (false, ".SUBCKT LM358/NS 1 2 99 50 28 7\n.ENDS LM358/NS\n"),
        (
            false,
            ".SUBCKT LM358/NS 1 2\n+ 99 50 28\n+ 7\n.ENDS LM358/NS\n",
        ),
        (false, ".SUBCKT LM358/NS 1 2 99 50 2\n.ENDS LM358/NS\n"),
        (
            false,
            ".SUBCKT LM358/NS +IP -IP V+ V- -IP\n.ENDS LM358/NS\n",
        ),
        (false, ".SUBCKT LM358/NS 1 2 V+ V- OP\n.ENDS LM358/NS\n"),
        (false, ".SUBCKT LM358/NS -IP +IP V+ V- OP\n.ENDS LM358/NS\n"),
        (false, ".SUBCKT LM358/NS +IP -IP V- V+ OP\n.ENDS LM358/NS\n"),
        // Rejected: wrong name, or more than one match.
        (false, ".SUBCKT LM358 1 2 99 50 28\n.ENDS LM358\n"),
        (false, ".SUBCKT LM358/NSX 1 2 99 50 28\n.ENDS LM358/NSX\n"),
        (
            false,
            ".SUBCKT LM358/NS 1 2 99 50 28\n.ENDS\n.subckt lm358/ns 1 2 99 50 28\n.ends\n",
        ),
        (
            false,
            ".MODEL LM358/NS D\n.SUBCKT LM358/NS 1 2 99 50 28\n.ENDS LM358/NS\n",
        ),
        (false, ".MODEL LM358/NS D\n"),
        // Rejected: no public, readable definition.
        (
            false,
            ".SUBCKT W 1 2\n.SUBCKT LM358/NS 1 2 99 50 28\n.ENDS LM358/NS\n.ENDS W\n",
        ),
        (false, "* .SUBCKT LM358/NS 1 2 99 50 28\n* .ENDS LM358/NS\n"),
        (
            false,
            "<Encrypted Library>\n.SUBCKT LM358/NS 1 2 99 50 28\n.ENDS LM358/NS\n",
        ),
        (
            false,
            ".END\n.SUBCKT LM358/NS 1 2 99 50 28\n.ENDS LM358/NS\n",
        ),
        (false, ""),
        // Rejected: the definition's scope is broken.
        (false, ".SUBCKT LM358/NS 1 2 99 50 28\n.ENDS OTHER\n"),
        (false, ".SUBCKT LM358/NS 1 2 99 50 28\n* no-op\n"),
        (
            false,
            ".ENDS\n.SUBCKT LM358/NS 1 2 99 50 28\n.ENDS LM358/NS\n",
        ),
        (
            false,
            ".SUBCKT LM358/NS 1 2 99 50 28\n.END\n.ENDS LM358/NS\n",
        ),
        (false, "+ 1 2 99 50 28\n.SUBCKT LM358/NS\n.ENDS LM358/NS\n"),
    ];
    for (expected, source) in cases {
        assert_eq!(accepts(source), *expected, "source:\n{source}");
    }
}

#[test]
fn matching_keeps_line_number_role_order_and_case() {
    let s = pair();
    let report = inspect(&s).unwrap();
    let declarations = index(b"* test\n.SUBCKT lm358/ns 1 2 99 50 28\n.ends").unwrap();
    let matched = match_model(&report, 0, &declarations).unwrap();
    assert_eq!(matched.line, 2);
    assert_eq!(matched.name, "lm358/ns");
    assert!(matched.positional);
    assert_eq!(matched.terminals[2], ("V+".into(), "99".into()));
    assert_eq!(matched.terminals[4], ("OP".into(), "28".into()));
    assert!(match_model(&report, 1, &declarations).is_err());
    assert!(!accepts(
        ".subckt LM358/NS 1 2 99 50 28 OPTIONAL: ref=0\n.ends"
    ));
    assert!(!accepts(".subckt LM358/NS 1 2 99 50 0\n.ends"));
    assert!(!accepts(".subckt LM358/NS 1 01 99 50 28\n.ends"));
}

#[test]
fn every_unit_must_accept_the_same_interface() {
    for case in 0..3 {
        let mut s = pair();
        let other = &mut s.components[2];
        match case {
            0 => other.pins[3].wire = 20,
            1 => other.pins[2].name = None,
            _ => {
                other.property_block = Some(
                    other
                        .property_block
                        .as_ref()
                        .unwrap()
                        .replace("+IP,-IP", "-IP,+IP"),
                );
            }
        }
        let report = inspect(&s).unwrap();
        let entries = index(b".subckt LM358/NS 1 2 99 50 28\n.ends").unwrap();
        assert!(match_model(&report, 0, &entries).is_err());
    }
}

fn primitive(diode: bool, source: &str) -> Result<ModelCandidate, String> {
    let mut s = pair();
    s.components.truncate(2);
    let p = &mut s.components[1];
    let (device, block, roles) = if diode {
        (
            "1N4001",
            "{PRIMITIVE=ANALOG,DIODE}\n{SPICELIB=DIODESINC}\n{PACKAGE=DO41}\n{SPICEMODEL=1N4001}\n",
            &["K", "A"][..],
        )
    } else {
        (
            "2N2222",
            "{PRIMITIVE=ANALOGUE,NPN}\n{MODEL=LX_NPN_SSHF,BIPOLAR}\n{PACKAGE=TO18}\n",
            &["B", "C", "E"][..],
        )
    };
    p.reference.text = "X1".into();
    p.device = device.into();
    p.value.text = device.into();
    p.subcircuit.text = device.into();
    p.property_block = Some(block.into());
    p.pins.truncate(roles.len());
    for (pin, name) in p.pins.iter_mut().zip(roles) {
        pin.name = Some((*name).into());
    }
    p.pins[1].wire = 20;
    match_model(&inspect(&s).unwrap(), 0, &index(source.as_bytes()).unwrap())
}

#[test]
fn primitive_polarity_follows_spice_order_and_near_names_are_refused() {
    assert_eq!(
        primitive(true, ".model 1N4001 D(Is=1p)").unwrap().terminals,
        [("A".into(), "A".into()), ("K".into(), "K".into())]
    );
    assert!(primitive(true, ".model 1N4001 NPN").is_err());
    assert!(primitive(true, ".model 1N4001A D").is_err());
    assert_eq!(
        primitive(false, ".model 2n2222 NPN").unwrap().terminals[0].0,
        "C"
    );
    for bad in [
        ".model 2N2222 PNP",
        ".model Q2N2222A NPN",
        ".model LX_NPN_SSHF NPN",
    ] {
        assert!(primitive(false, bad).is_err());
    }
}
