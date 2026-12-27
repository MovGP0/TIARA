use std::path::PathBuf;

use super::super::{CompileOptions, Netlist, compile, node_at};
use crate::device_catalogue::{CATALOGUE_FOLDER, Identity, read_file};
use crate::schematic_document::{Pin, Point, Sheet, WireKind};

struct Fixture(PathBuf);

impl Fixture {
    fn new(name: &str, catalogue: &str, library: Option<&str>) -> Self {
        let root =
            std::env::temp_dir().join(format!("TIARA catalogue {} {name}", std::process::id()));
        let folder = root.join(CATALOGUE_FOLDER);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("fixture.tld"), catalogue).unwrap();
        if let Some(library) = library {
            std::fs::write(folder.join("fixture.lib"), library).unwrap();
        }
        Self(root)
    }

    fn identity(&self, name: &str) -> Identity {
        read_file(&self.0.join(CATALOGUE_FOLDER).join("fixture.tld"))
            .into_iter()
            .find(|entry| entry.name == name)
            .unwrap()
            .identity()
    }

    fn compile(&self, sheet: &Sheet) -> Netlist {
        compile(
            sheet.document(),
            "Catalogue fixture",
            None,
            None,
            None,
            CompileOptions {
                installation: Some(&self.0),
                ..CompileOptions::default()
            },
        )
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let folder = self.0.join(CATALOGUE_FOLDER);
        let _ = std::fs::remove_file(folder.join("fixture.tld"));
        let _ = std::fs::remove_file(folder.join("fixture.lib"));
        let _ = std::fs::remove_dir(folder);
        let _ = std::fs::remove_dir(&self.0);
    }
}

fn place(sheet: &mut Sheet, identity: Identity, pins: &[&str], x: i32) -> Vec<String> {
    let mut placed = Vec::new();
    for (index, name) in (0_i32..).zip(pins.iter().copied()) {
        let y = index * 6;
        placed.push(Pin::new(name, Point::new(0, y)));
        sheet.draw_wire(Point::new(x, y), Point::new(x + 4, y), WireKind::Wire);
    }
    sheet.place_catalogue(identity, Point::new(x, 0), placed);
    (0_i32..)
        .zip(pins)
        .map(|(index, _)| node_at(sheet.document(), Point::new(x, index * 6)).unwrap())
        .collect()
}

#[test]
fn migrated_models_use_their_own_library_even_with_an_installed_catalogue_of_the_same_name() {
    let installed = Fixture::new(
        "overlay-installed",
        "TIARA fixture\nSUBCKT INSTALLED IN OUT <AutoShape> [Misc]\n",
        Some(".SUBCKT INSTALLED OUT IN\nR1 OUT IN 1k\n.ENDS\n"),
    );
    let migrated = Fixture::new(
        "overlay-migrated",
        "TIARA fixture\nSUBCKT USERAMP IN OUT <AutoShape> [Misc]\n",
        Some(".SUBCKT USERAMP OUT IN\nR1 OUT IN 2k\n.ENDS\n"),
    );
    let mut sheet = Sheet::default();
    let nodes = place(&mut sheet, migrated.identity("USERAMP"), &["IN", "OUT"], 10);
    let user_catalogue = migrated.0.join(CATALOGUE_FOLDER);
    let deck = compile(
        sheet.document(),
        "Migrated catalogue fixture",
        None,
        None,
        None,
        CompileOptions {
            installation: Some(&installed.0),
            user_catalogue: Some(&user_catalogue),
            ..CompileOptions::default()
        },
    );
    assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
    assert!(deck.lines[0].contains("overlay-migrated"));
    assert!(deck.lines[0].ends_with("fixture.lib\""));
    assert_eq!(
        deck.lines[1],
        format!("X_USERAMP1 {} {} USERAMP", nodes[1], nodes[0])
    );
}

#[test]
fn subcircuit_formals_override_symbol_order_and_keep_catalogue_aliases() {
    let fixture = Fixture::new(
        "formals",
        "TIARA fixture\nSUBCKT AMP IN REF OUT <AutoShape> [Misc]\nSUBCKT ALIAS OUT IN REF <AutoShape> [Misc]\n",
        Some(
            ".SUBCKT AMP OUT IN\n+ REF PARAMS: GAIN=3\nE1 OUT REF IN REF 3\n.ENDS\n\
             .SUBCKT ALIAS 10 20 30\nE1 10 30 20 30 2\n.ENDS\n",
        ),
    );
    let mut sheet = Sheet::default();
    let amp = place(
        &mut sheet,
        fixture.identity("AMP"),
        &["REF", "OUT", "IN"],
        10,
    );
    let alias = place(
        &mut sheet,
        fixture.identity("ALIAS"),
        &["IN", "OUT", "REF"],
        30,
    );
    let deck = fixture.compile(&sheet);
    assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
    assert_eq!(deck.lines.len(), 3);
    assert!(deck.lines[0].starts_with(".INCLUDE \""));
    assert_eq!(
        deck.lines[1],
        format!("X_AMP1 {} {} {} AMP", amp[1], amp[2], amp[0])
    );
    assert_eq!(
        deck.lines[2],
        format!("X_ALIAS1 {} {} {} ALIAS", alias[1], alias[0], alias[2])
    );
}

#[test]
fn temporary_deck_isolates_the_selected_diode_and_preserves_export_includes() {
    let fixture = Fixture::new(
        "mixed-diode",
        "TIARA fixture\nMODEL SAMPLE <D> [D]\n",
        Some(".SUBCKT OTHER a b\nXbad a b UNAVAILABLE\n.ENDS\n.model Sample D(IS=1p)\n"),
    );
    let mut sheet = Sheet::default();
    let nodes = place(&mut sheet, fixture.identity("SAMPLE"), &["A", "C"], 10);
    let mut deck = fixture.compile(&sheet);
    assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
    deck.lines.push(format!("Vbias {} 0 0.6", nodes[0]));
    deck.lines.push(format!("Vref {} 0 0", nodes[1]));
    deck.asking = Some(super::super::Analysis::OperatingPoint);
    let export = deck.to_text();
    assert!(export.contains(".INCLUDE"));
    assert!(!export.contains("IS=1p"));
    let run = deck.simulator_text().unwrap();
    assert!(run.contains(".OP"));
    assert!(run.contains(".model Sample D(IS=1p)"));
    assert!(run.contains(&deck.lines[1]));
    assert!(!run.contains(".INCLUDE"));
    assert!(!run.contains("OTHER"));
    assert_eq!(deck.to_text(), export);
    deck.lines[0] = ".INCLUDE \"custom.lib\"".into();
    assert_eq!(deck.simulator_text().unwrap(), deck.to_text());
}

#[test]
fn temporary_deck_follows_subcircuit_calls_and_preserves_local_models() {
    let fixture = Fixture::new(
        "mixed-amp",
        "TIARA fixture\nSUBCKT AMP IN OUT <AutoShape> [Misc]\n",
        Some(
            ".SUBCKT AMP IN OUT\nX1 IN OUT buffer\n.ENDS AMP\n\
              .SUBCKT BUFFER a b\nD1 a b local\n.model local D(IS=1p)\n.ENDS\n\
              .model LOCAL D(IS=9p)\n.SUBCKT OTHER p n\nXbad p n UNKNOWN\n.ENDS\n",
        ),
    );
    let mut sheet = Sheet::default();
    let nodes = place(&mut sheet, fixture.identity("AMP"), &["IN", "OUT"], 10);
    let mut deck = fixture.compile(&sheet);
    assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
    deck.lines.push(format!("Vbias {} 0 0.6", nodes[0]));
    deck.lines.push(format!("Vref {} 0 0", nodes[1]));
    deck.asking = Some(super::super::Analysis::OperatingPoint);
    let run = deck.simulator_text().unwrap();
    assert!(run.contains("X1 IN OUT buffer"));
    assert!(run.contains(".SUBCKT BUFFER"));
    assert!(run.contains(".model local D(IS=1p)"));
    assert!(!run.contains("9p"));
    assert!(!run.contains("OTHER"));
}

#[test]
fn temporary_deck_reports_a_required_missing_declaration() {
    let fixture = Fixture::new(
        "missing-child",
        "TIARA fixture\nSUBCKT AMP IN OUT <AutoShape> [Misc]\n",
        Some(".SUBCKT AMP IN OUT\nX1 IN OUT absent\n.ENDS\n"),
    );
    let mut sheet = Sheet::default();
    place(&mut sheet, fixture.identity("AMP"), &["IN", "OUT"], 10);
    let deck = fixture.compile(&sheet);
    assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
    assert!(deck.simulator_text().unwrap_err().contains("ABSENT"));
    assert!(deck.to_text().contains(".INCLUDE"));
}

#[test]
fn primitive_models_use_electrical_terminal_roles() {
    let fixture = Fixture::new(
        "roles",
        "TIARA fixture\nMODEL SAMPLE <NPN> [NPN]\nMODEL TESTFET <NJF> [NJF]\n",
        Some(".MODEL SAMPLE NPN (IS=1p)\n.MODEL TESTFET NJF(VTO=-2)\n"),
    );
    let mut sheet = Sheet::default();
    let bjt = place(&mut sheet, fixture.identity("SAMPLE"), &["C", "E", "B"], 10);
    let fet = place(
        &mut sheet,
        fixture.identity("TESTFET"),
        &["G", "D", "S"],
        30,
    );
    let deck = fixture.compile(&sheet);
    assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
    assert_eq!(
        deck.lines[1],
        format!("Q_SAMPLE1 {} {} {} SAMPLE", bjt[0], bjt[2], bjt[1])
    );
    assert_eq!(
        deck.lines[2],
        format!("J_TESTFET1 {} {} {} TESTFET", fet[1], fet[0], fet[2])
    );
}

#[test]
fn catalogue_diagnostics_name_unusable_parts_and_omit_their_cards() {
    let fixtures = [
        (
            "missing",
            None,
            "SPICE library beside fixture.tld was not found",
        ),
        (
            "encrypted",
            Some("<Encrypted Library>\n"),
            "installed SPICE library is encrypted",
        ),
        (
            "duplicate",
            Some(".MODEL SAMPLE D\n.model sample D\n"),
            "multiple declarations",
        ),
        (
            "polarity",
            Some(".MODEL SAMPLE PNP\n"),
            "D symbol disagrees with the PNP model",
        ),
        (
            "scope",
            Some(".SUBCKT WRAPPER A C\n.MODEL SAMPLE D\n.ENDS\n"),
            "no declaration",
        ),
        (
            "unmapped",
            Some(".MODEL SAMPLE D\n"),
            "model terminal C is missing",
        ),
    ];
    for (name, library, diagnostic) in fixtures {
        let fixture = Fixture::new(name, "TIARA fixture\nMODEL SAMPLE <D> [D]\n", library);
        let mut sheet = Sheet::default();
        place(
            &mut sheet,
            fixture.identity("SAMPLE"),
            &["A", "UNVERIFIED"],
            10,
        );
        let deck = fixture.compile(&sheet);
        assert!(deck.lines.is_empty());
        assert_eq!(deck.wanting.len(), 1);
        assert!(deck.wanting[0].contains("SAMPLE1 (catalogue model SAMPLE)"));
        assert!(deck.wanting[0].contains(diagnostic), "{:?}", deck.wanting);
    }
}

#[test]
fn enhancement_drawings_repeat_source_but_keep_explicit_bulk_and_subcircuit_formals() {
    let fixture = Fixture::new(
        "source-bulk",
        "TIARA fixture\nMODEL SAMPLE G D S <NMOSE> [NMOS|sample]\nMODEL FETP <PMOSE> [PMOS]\nMODEL FOUR <NMOS_Enh_4> [NMOS]\nSUBCKT THREE D G S <NMOSE> [NMOS]\n",
        Some(
            ".model Sample nmos\n.model FETP pmos\n.model FOUR NMOS\n.subckt THREE D G S\nR1 D S 1k\n.ends THREE\n",
        ),
    );
    let mut sheet = Sheet::default();
    let n = place(&mut sheet, fixture.identity("SAMPLE"), &["g", "d", "s"], 10);
    let p = place(&mut sheet, fixture.identity("FETP"), &["S", "G", "D"], 30);
    let four = place(
        &mut sheet,
        fixture.identity("FOUR"),
        &["G", "B", "S", "D"],
        50,
    );
    let sub = place(&mut sheet, fixture.identity("THREE"), &["G", "S", "D"], 70);
    let deck = fixture.compile(&sheet);
    assert!(deck.wanting.is_empty(), "{:?}", deck.wanting);
    assert_eq!(deck.lines.len(), 5);
    assert_eq!(
        deck.lines[1],
        format!("M_SAMPLE1 {} {} {} {} SAMPLE", n[1], n[0], n[2], n[2])
    );
    assert_eq!(
        deck.lines[2],
        format!("M_FETP1 {} {} {} {} FETP", p[2], p[1], p[0], p[0])
    );
    assert_eq!(
        deck.lines[3],
        format!(
            "M_FOUR1 {} {} {} {} FOUR",
            four[3], four[0], four[2], four[1]
        )
    );
    assert_eq!(
        deck.lines[4],
        format!("X_THREE1 {} {} {} THREE", sub[2], sub[0], sub[1])
    );
}

#[test]
fn no_guessed_bulk_or_model_card_for_conflicting_mosfet_identities() {
    for (index, (entry, model, expected)) in [
        ("<NMOSE> [NMOS]", "PMOS", "NMOS symbol disagrees"),
        ("<PMOSE> [PMOS]", "NMOS", "PMOS symbol disagrees"),
        (
            "<NMOSE> [pmos|mismatch]",
            "NMOS",
            "PMOS catalogue category disagrees",
        ),
        ("<NMOSE> [NMOS]", "NJF", "NMOS symbol disagrees"),
        (
            "D G S B <NMOSE> [NMOS]",
            "NMOS",
            "catalogue terminals disagree",
        ),
        (
            "D S S <PMOSE> [PMOS]",
            "PMOS",
            "catalogue terminals disagree",
        ),
        ("<OTHER> [NMOS]", "NMOS", "no verified bulk connection"),
        (
            "Devices:custom [NMOS]",
            "NMOS",
            "no verified bulk connection",
        ),
        ("<NMOS_Enh_4> [NMOS]", "NMOS", "no verified bulk connection"),
    ]
    .into_iter()
    .enumerate()
    {
        let fixture = Fixture::new(
            &format!("bulk-error-{index}"),
            &format!("TIARA fixture\nMODEL SAMPLE {entry}\n"),
            Some(&format!(".model SAMPLE {model}\n")),
        );
        let mut sheet = Sheet::default();
        place(&mut sheet, fixture.identity("SAMPLE"), &["G", "S", "D"], 10);
        let deck = fixture.compile(&sheet);
        assert!(deck.lines.is_empty());
        assert_eq!(deck.wanting.len(), 1);
        assert!(
            deck.wanting[0].contains(expected),
            "{entry}: {:?}",
            deck.wanting
        );
    }
}
