use super::{Interface, PinBinding, Source};
use crate::schematic_document::Document;

fn definition() -> Interface {
    Interface {
        name: "Buffer".into(),
        source: Source::Spice {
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
        device: None,
        layout: None,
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
