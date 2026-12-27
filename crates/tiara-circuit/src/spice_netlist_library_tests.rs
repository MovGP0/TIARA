use super::super::{independent_sources, of, resistive_sweep_targets};
use super::*;
use crate::{
    device_catalogue::{Identity, Kind},
    schematic_document::{Pin, Point, Sheet, WireKind},
};

fn fixture(device: &str, kind: &str, map: &str, params: &str, exclude: bool) -> Sheet {
    let mut sheet = Sheet::default();
    let numbers = vec!["A".into(), "B".into()];
    let identity = Identity {
        catalogue: "models.kicad_sym".into(),
        name: "Example".into(),
        category: String::new(),
        maker: String::new(),
        kind: Kind::Model,
        model_pins: numbers.clone(),
        symbol: Symbol::Library {
            subcircuit: None,
            unit: 1,
            drawing: None,
            fields: [
                ("Reference", "U"),
                ("Value", "1"),
                ("Sim.Device", device),
                ("Sim.Pins", map),
                ("Sim.Type", kind),
                ("Sim.Params", params),
            ]
            .map(|(k, v)| (k.to_owned(), v.to_owned()))
            .to_vec(),
            numbers,
            pin_names: vec!["second".into(), "first".into()],
            exclude_from_sim: exclude,
            include_in_bom: true,
            on_board: true,
        },
    };
    sheet.place_catalogue(
        identity,
        Point::new(0, 0),
        vec![
            Pin::new("A", Point::new(1, 1)),
            Pin::new("B", Point::new(2, 1)),
        ],
    );
    sheet.draw_wire(Point::new(1, 1), Point::new(1, 5), WireKind::Wire);
    sheet
}

fn connected(device: &str, kind: &str, params: &str) -> Sheet {
    let mut sheet = fixture(device, kind, "A=- B=+", params, false);
    sheet.draw_wire(Point::new(2, 1), Point::new(2, 5), WireKind::Wire);
    sheet
}

#[test]
fn explicit_parameters_and_edited_passives_use_si_scaling() {
    for (device, params, value, expected) in [
        ("R", "", "4k7", "4.7e3"),
        ("R", "r=1M", "9m", "1e6"),
        ("C", "c=20pF", "C", "2e-11"),
        ("L", "", "1mH", "1e-3"),
    ] {
        let mut sheet = connected(device, "", params);
        sheet.set_value(sheet.document().parts()[0].id, value);
        let doc = sheet.document();
        let deck = of(doc, "passive");
        assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
        assert_eq!(deck.lines, [format!("{device}_U1 2 1 {expected}")]);
        assert_eq!(
            resistive_sweep_targets(doc).len(),
            usize::from(device == "R")
        );
        assert!(independent_sources(doc).is_empty());
    }
}

#[test]
fn source_polarity_and_names_follow_binding() {
    for device in ["I", "V"] {
        let sheet = connected(device, "DC", "ph=-30 ac=2 dc=-5m");
        let doc = sheet.document();
        let deck = of(doc, "source");
        assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
        assert_eq!(independent_sources(doc), [format!("{device}_U1")]);
        assert!(resistive_sweep_targets(doc).is_empty());
        assert_eq!(
            deck.lines,
            [format!("{device}_U1 2 1 DC -5e-3 AC 2e0 -3e1")]
        );
    }
}

#[test]
fn no_implicit_devices_options_or_raw_deck_text() {
    for (dev, kind, params) in [
        ("", "", ""),
        ("R", "BEHAVIORAL", ""),
        ("L", "", "l=0"),
        ("C", "", "c=-1"),
        ("V", "DC", "dc=5\n.include secret"),
        ("I", "DC", "ph=45"),
        ("I", "DC", "dc=3V"),
        ("R", "", "temp=50"),
        ("I", "DC", "dc=NaN"),
        ("V", "DC", "ac=-2"),
    ] {
        let sheet = connected(dev, kind, params);
        let doc = sheet.document();
        let deck = of(doc, "bad");
        assert!(
            !deck.wanting.is_empty() && deck.lines.is_empty(),
            "{dev} {kind} {params}"
        );
        assert!(independent_sources(doc).is_empty() && resistive_sweep_targets(doc).is_empty());
    }
}

#[test]
fn invalid_waveforms_never_emit_partial_cards() {
    for (kind, params) in [
        ("PULSE", "y1=0 y2=1 tr=1n tf=2n tw=5n per=6n"),
        ("PULSE", "y1=0 y2=1 tr=1n tf=2n tw=5n per=16n np=2"),
        ("SIN", "f=0 ampl=4"),
        ("SIN", "f=4k ampl=1 theta=-3"),
        ("PWL", r#"pwl="0 1 2n""#),
        ("PWL", r#"pwl="2n 1 1n 2""#),
        ("EXP", "y1=2 y2=3 td1=5n tau1=4n td2=4n tau2=1n"),
    ] {
        let sheet = connected("I", kind, params);
        let doc = sheet.document();
        let deck = of(doc, "bad");
        assert!(
            !deck.wanting.is_empty() && deck.lines.is_empty(),
            "{kind} {params}"
        );
        assert!(independent_sources(doc).is_empty());
    }
}

#[test]
fn controlled_source_maps_explicit_positions_and_kicad_gain() -> Result<(), String> {
    let numbers = ["A", "B", "C", "D"].map(str::to_owned);
    let fields = [
        ("Sim.Device".into(), "SPICE".into()),
        ("Sim.Pins".into(), "D=1 C=2 B=3 A=4".into()),
    ];
    let binding = Binding::from_fields(&fields, &numbers)?;
    let read = |s: &str| {
        controlled(
            &binding,
            Params(tiara_format_kicad_symbol::simulation::parameters(s)?),
        )
    };
    for (gain, expected) in [
        ("2M", "2e6"),
        ("2Meg", "2e6"),
        ("2m", "2e-3"),
        ("-2e-6", "-2e-6"),
    ] {
        let v = read(&format!("type=E model={gain}"))?;
        assert_eq!(v.pads, ["D", "C", "B", "A"]);
        assert_eq!(v.value, expected);
    }
    for bad in [
        "type=G model={x}",
        "type=E model=2 extra=1",
        "type=F model=2",
        "type=E model=NaN",
        "type=E model=1e999",
        "type=E model=2k2",
        "type=G model=2badmeg",
    ] {
        assert!(read(bad).is_err(), "{bad}");
    }
    Ok(())
}

#[test]
fn terminal_order_and_model_scope() -> Result<(), String> {
    for (device, kind, mapping, raw, pads, prefix, instance, declaration) in [
        (
            "D",
            "",
            "1=K 2=A",
            "rs=50m cjo=10p temp=35",
            "21",
            'D',
            " TEMP=3.5e1",
            "D (CJO=1e-11 RS=5e-2)",
        ),
        (
            "NPN",
            "",
            "1=B 2=E 3=C",
            "bf=200 area=2",
            "312",
            'Q',
            " AREA=2e0",
            "NPN (BF=2e2)",
        ),
        (
            "PNP",
            "GUMMELPOON",
            "1=<S> 2=B 3=C 4=E",
            "",
            "3241",
            'Q',
            "",
            "PNP",
        ),
        (
            "NJFET",
            "SHICHMANHODGES",
            "2=D 3=G 1=S",
            "beta=2m vto=-2",
            "231",
            'J',
            "",
            "NJF (BETA=2e-3 VTO=-2e0)",
        ),
        (
            "PJFET",
            "SHICHMANHODGES",
            "1=G 2=D 3=S",
            "",
            "213",
            'J',
            "",
            "PJF",
        ),
        (
            "NMOS",
            "MOS1",
            "2=D 1=G 4=S 3=B",
            "kp=10u w=6u l=2u",
            "2143",
            'M',
            " L=2e-6 W=6e-6",
            "NMOS (LEVEL=1 KP=1e-5)",
        ),
        (
            "PMOS",
            "MOS1",
            "3=D 2=G 1=S 4=B",
            "vto=-2",
            "3214",
            'M',
            "",
            "PMOS (LEVEL=1 VTO=-2e0)",
        ),
    ] {
        let physical = BTreeSet::from(["1", "2", "3", "4"]);
        let binding = Binding {
            legacy: None,
            name: "",
            device,
            kind,
            pads: assignments(mapping, &physical)?,
            params: raw,
        };
        let element = semiconductor::element(
            &binding,
            Params(tiara_format_kicad_symbol::simulation::parameters(raw)?),
            7,
        )?;
        assert_eq!(element.pads.concat(), pads);
        assert_eq!(element.prefix, prefix);
        assert_eq!(element.value, format!("TIARA_K7{instance}"));
        assert_eq!(
            element.model,
            Some(("TIARA_K7".into(), format!(".MODEL TIARA_K7 {declaration}")))
        );
    }
    Ok(())
}

#[test]
fn failed_bindings_cannot_leave_declarations_or_substitute_a_model() {
    for (device, kind, params) in [
        ("D", "", "cjo=5p garbage=2"),
        ("D", "", "rs=0.1\\n.include file"),
        ("D", "", "rs=nan"),
        ("D", "", "m=4"),
        ("D", "", "is=1p IS=10p"),
        ("D", "ZENER", ""),
        ("NMOS", "VDMOS", ""),
        ("PNP", "VBIC", ""),
    ] {
        let mut sheet = fixture(device, kind, "A=K B=A", params, false);
        sheet.draw_wire(Point::new(2, 1), Point::new(2, 5), WireKind::Wire);
        let deck = of(sheet.document(), "bad model");
        assert!(
            !deck.wanting.is_empty() && deck.lines.is_empty(),
            "{device} {kind} {params}"
        );
    }
}

#[test]
fn a_bus_is_not_a_scalar_connection() {
    let mut sheet = fixture("R", "", "A=+ B=-", "", false);
    sheet.draw_wire(Point::new(2, 1), Point::new(2, 5), WireKind::Bus);
    let deck = of(sheet.document(), "bus");
    assert!(!deck.wanting.is_empty() && deck.lines.is_empty());
}

#[test]
fn explicit_map_is_independent_of_drawing_order() -> Result<(), String> {
    let sheet = fixture("V", "DC", "A=- B=+", "dc=5", false);
    let doc = sheet.document();
    let part = &doc.parts()[0];
    let binding = Binding::read(part)?;
    assert_eq!(binding.ordered(&["+", "-"])?, ["B", "A"]);
    assert_eq!(
        (binding.device, binding.kind, binding.params),
        ("V", "DC", "dc=5")
    );
    let nets = crate::netlist::nets(doc);
    let numbers = super::super::number_the_nodes(doc, &nets);
    assert_eq!(node(part, "A", &nets, &numbers)?, "1");
    assert!(node(part, "B", &nets, &numbers).is_err());
    Ok(())
}

#[test]
fn reject_ambiguous_incomplete_or_unknown_pads() {
    for map in [
        "",
        "A=+",
        "A=+ A=-",
        "B=+ A=+",
        "A=+ X=-",
        "A=+ B=s",
        "A=+ B=- X=3",
    ] {
        let sheet = fixture("I", "DC", map, "", false);
        assert!(
            Binding::read(&sheet.document().parts()[0])
                .and_then(|b| b.ordered(&["+", "-"]))
                .is_err(),
            "{map}"
        );
    }
}

#[test]
fn excluded_parts_require_neither_wiring_nor_models() {
    for device in ["R", "I", "SUBCKT"] {
        let sheet = fixture(device, "", "", "", true);
        let doc = sheet.document();
        let deck = of(doc, "omitted");
        assert!(deck.wanting.is_empty() && deck.lines.is_empty());
        assert!(independent_sources(doc).is_empty());
        assert!(resistive_sweep_targets(doc).is_empty());
    }
}
