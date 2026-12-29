//! Instance arguments on two placements of one immutable SPICE declaration.
use std::collections::BTreeMap;
use tiara_circuit::global_parameters::{GlobalParameterRow, GlobalParameters};
use tiara_circuit::macro_interface::{Interface, PinBinding, Source};
use tiara_circuit::schematic_document::{Document, Pin, Point, Sheet, WireKind};
use tiara_circuit::spice_netlist::{self, Netlist, node_at, validate_macro_parameters};
use tiara_simulation::dc_solver::operating_point;
use tiara_simulation::spice_export::{
    MacroMode, NetlistBackend, SpiceTarget, StockCircuitExporter, StockExportAnalyses,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const DEFAULTS: &str = "high=3k low=1k TR_Mode=0";

fn divider(header: &str) -> Result<Document> {
    let text = format!(
        ".subckt Divider top tap ret PARAMS: {header}
.param upper={{high}}
R1 top tap {{upper}}
R2 tap ret {{low}}
Iselect top ret {{TR_Mode}}
.ends Divider"
    );
    let ports = ["top", "tap", "ret"];
    Ok(Document::default().with_macro_interface(Interface {
        name: "Divider".into(),
        source: Source::Spice {
            library: "never-open.lib".into(),
            model: "Divider".into(),
            defaults: DEFAULTS.into(),
            link: None,
            embedded: Some(text.into()),
        },
        terminals: ports.map(str::to_owned).to_vec(),
        pins: ports
            .into_iter()
            .enumerate()
            .map(|(terminal, name)| PinBinding {
                name: name.into(),
                terminal,
            })
            .collect(),
        library: None,
        device: None,
        layout: None,
    })?)
}

fn parent() -> Sheet {
    let mut sheet = Sheet::default();
    assert!(sheet.set_global_parameters(GlobalParameters {
        rows: vec![GlobalParameterRow::new("High", "2k", true)],
        ..GlobalParameters::default()
    }));
    sheet
}

#[test]
fn unwired_validation_checks_formals_scope_and_resulting_cards() -> Result<()> {
    let sheet = parent();
    let body = divider(DEFAULTS)?;
    for (input, message) in [
        ("bad=5", "Unknown parameter"),
        ("upper=2k", "Unknown parameter"),
        ("high=3k HIGH=1", "repeated"),
        ("high={low}", "low"),
        ("low={1/0}", "LOW"),
        ("high=0", "R1"),
        ("low=-2", "R2"),
        ("TR_mode=2", "binary"),
        ("high=1k .include bad.lib", "assignment"),
    ] {
        let staged = body.clone().with_macro_defaults("U".into(), input.into())?;
        let why = validate_macro_parameters(sheet.document(), &staged).unwrap_err();
        assert!(why.contains(message), "{input}: {why}");
    }
    let changed =
        divider("high=2k low=1k TR_Mode=0")?.with_macro_defaults("U".into(), "high=4k".into())?;
    assert!(
        validate_macro_parameters(sheet.document(), &changed)
            .is_err_and(|why| why.contains("saved declaration"))
    );
    Ok(())
}

fn circuit(input: &str) -> Result<Sheet> {
    let mut sheet = parent();
    let body = divider(DEFAULTS)?;
    let staged = body.clone().with_macro_defaults("U".into(), input.into())?;
    validate_macro_parameters(sheet.document(), &staged)?;
    assert_eq!(staged.macro_interface(), body.macro_interface());
    sheet.place_pinned_with_value(
        "V",
        Point::new(0, 3),
        vec![
            Pin::new("+", Point::new(0, -3)),
            Pin::new("-", Point::new(0, 3)),
        ],
        "12",
    );
    sheet.place_pinned(
        "GND",
        Point::new(0, 6),
        vec![Pin::new("0", Point::new(0, 0))],
    );
    for (x, placement) in [(10, staged), (20, body)] {
        for y in [0, 6] {
            sheet.draw_wire(Point::new(x - 10, y), Point::new(x, y), WireKind::Wire);
        }
        sheet.draw_wire(Point::new(x, 3), Point::new(x + 2, 3), WireKind::Wire);
        sheet.place_macro(
            placement,
            vec![
                Pin::new("top", Point::new(0, 0)),
                Pin::new("tap", Point::new(0, 3)),
                Pin::new("ret", Point::new(0, 6)),
            ],
            Point::new(x, 0),
        )?;
    }
    Ok(sheet)
}

fn check_taps(document: &Document, deck: &Netlist, first_high: f64) -> Result<()> {
    assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
    let result = operating_point(deck)?;
    for (x, high) in [(10, first_high), (20, 3000.0)] {
        let tap = node_at(document, Point::new(x, 3)).ok_or("missing tap")?;
        let actual = result
            .column(&format!("V({tap})"))
            .ok_or("missing voltage")?[0];
        let expected = 12.0 * 1000.0 / (high + 1000.0);
        assert!((actual - expected).abs() < 1e-10, "x={x}: {actual}");
    }
    Ok(())
}

#[test]
fn solver_and_export_resolve_the_callers_global_for_one_instance_only() -> Result<()> {
    let sheet = circuit("HiGh = {High / 2} low=1k")?;
    let document = sheet.document();
    let original = document.clone();
    check_taps(document, &spice_netlist::of(document, "Normal"), 1000.0)?;
    let sweep = spice_netlist::for_spice_command_case(
        document,
        "Sweep",
        BTreeMap::from([("high".into(), 4000.0)]),
    );
    check_taps(document, &sweep, 2000.0)?;
    let export = StockCircuitExporter.generate(
        SpiceTarget::LtSpice,
        MacroMode::Content,
        document,
        &StockExportAnalyses::default(),
        &"Dividers".into(),
    )?;
    for (x, resistance) in [(10, "1e3"), (20, "3e3")] {
        let tap = node_at(document, Point::new(x, 3)).ok_or("missing tap")?;
        let top = node_at(document, Point::new(x, 0)).ok_or("missing supply")?;
        let suffix = format!("_R1 {top} {tap} {resistance}");
        assert!(export.statements.iter().any(|card| card.ends_with(&suffix)));
    }
    assert_eq!(document, &original);
    Ok(())
}

#[test]
fn transient_choice_takes_precedence_for_one_run_only() -> Result<()> {
    let sheet = circuit("tr_mode=1")?;
    let document = sheet.document();
    for (switch, active) in [(Some(false), 0), (Some(true), 2), (None, 1)] {
        let deck = match switch {
            Some(enabled) => spice_netlist::transient_model_deck(document, "Transient", enabled)?,
            None => spice_netlist::of(document, "Saved"),
        };
        assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
        let enabled = deck
            .lines
            .iter()
            .filter(|card| card.ends_with(" DC 1e0 AC 0"))
            .count();
        assert_eq!(enabled, active);
    }
    Ok(())
}
