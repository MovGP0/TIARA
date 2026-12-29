use super::{Interface, PinBinding, Source};
use crate::schematic_document::Document;

fn definition() -> Interface {
    Interface {
        name: "Buffer".into(),
        source: Source::Spice {
            link: None,
            library: "original.lib".into(),
            model: "Buf".into(),
            defaults: "gain=2".into(),
            embedded: Some(".SUBCKT Buf a b params: gain=2\nR1 a b 1k\n.ENDS".into()),
        },
        terminals: vec!["a".into(), "b".into()],
        pins: vec![
            PinBinding {
                name: "Output".into(),
                terminal: 1,
            },
            PinBinding {
                name: "Input".into(),
                terminal: 0,
            },
        ],
        library: None,
        device: None,
        layout: None,
    }
}

#[test]
fn named_macro_libraries_require_plain_stems_and_an_exclusive_device() {
    let mut interface = definition();
    let body = Document::default();
    interface.library = Some("Acme".into());
    assert!(interface.validate(&body).is_err());
    interface.device = Some("Buffer".into());
    assert!(interface.validate(&body).is_ok());
    interface.layout = Some([0, 1, 0, 1]);
    assert!(interface.validate(&body).is_err());
    interface.layout = None;
    for name in [
        "",
        " ",
        " Acme",
        "Acme.",
        ".",
        "..",
        "Devices",
        "vendor.DDB",
        "../vendor",
        r"converters\vendor",
        r"C:\vendor",
        "automatic:[]",
        "macro:vendor",
        "block:{}",
        "a\nb",
    ] {
        interface.library = Some(name.into());
        assert!(interface.validate(&body).is_err(), "{name:?}");
    }
}

#[test]
fn label_edits_and_reordering_preserve_nodes_until_an_explicit_swap() -> Result<(), &'static str> {
    let mut interface = definition();
    interface.validate(&Document::default())?;
    interface.pins[1].name = "IN+".into();
    assert_eq!(interface.in_terminal_order(&[22, 11])?, [&11, &22]);
    interface.pins.swap(0, 1);
    assert_eq!(interface.in_terminal_order(&[11, 22])?, [&11, &22]);
    interface.pins[0].terminal = 1;
    interface.pins[1].terminal = 0;
    assert_eq!(interface.in_terminal_order(&[11, 22])?, [&22, &11]);
    Ok(())
}

#[test]
fn rejects_partial_duplicate_and_out_of_bounds_bindings() {
    for index in [1, 2, usize::MAX] {
        let mut bad = definition();
        bad.pins[1].terminal = index;
        assert!(bad.in_terminal_order(&[1, 2]).is_err());
        assert!(Document::default().with_macro_interface(bad).is_err());
    }
    let mut bad = definition();
    bad.pins.pop();
    assert!(Document::default().with_macro_interface(bad).is_err());
}

#[test]
fn linked_snapshot_requires_the_same_ordered_optional_bindings() -> Result<(), &'static str> {
    let source = ".subckt Buf a b OPTIONAL: VSS=0 REF=VSS params: gain=2\nR1 a REF 1k\n.ends";
    let mut interface = definition();
    let Source::Spice { link, embedded, .. } = &mut interface.source else {
        unreachable!()
    };
    *embedded = None;
    *link = Some(super::SpiceLink {
        optional_terminals: vec![("VSS".into(), "0".into()), ("REF".into(), "VSS".into())],
        snapshot: Some(source.into()),
    });
    interface.validate(&Document::default())?;
    for changed in ["", "OPTIONAL: REF=VSS VSS=0", "OPTIONAL: VSS=b REF=VSS"] {
        let Source::Spice {
            link: Some(saved), ..
        } = &mut interface.source
        else {
            unreachable!()
        };
        saved.snapshot = Some(source.replace("OPTIONAL: VSS=0 REF=VSS", changed).into());
        assert!(interface.validate(&Document::default()).is_err());
    }
    Ok(())
}

#[test]
fn preflight_refuses_invalid_replacements_before_a_macro_is_wired() {
    use crate::spice_netlist::validate_linked_model;
    let check = |card: &str| {
        let text = format!(".subckt x a b params: gain=2\n{card}\n.ends");
        validate_linked_model(&tiara_format_spice_library::body::select(&text, "x").unwrap())
    };
    assert!(check("R1 a b {gain}").is_ok());
    assert!(check("R1 a b {absent}").is_err());
    assert!(check("X1 a b Missing").is_err());
    assert!(check("R1 a b 2\nr1 b a 4").is_err());
}
