use super::{Asset, Fixture, files, placement};
use std::path::Path;
use tiara_circuit::{library_symbol, netlist, schematic_document::Point};
use tiara_parts::drawing::{Drawing, Geometry};

const ONE_WAY: &str = "
1.5KExxA 1.5SMCxxA 1N5908 1N62xxA 1N630xA 5KPxxA SM15T36A SM15T6V8A SM15T7V5A SM5908 SM6T100A
SM6T10A SM6T12A SM6T150A SM6T15A SM6T18A SM6T200A SM6T220A SM6T22A SM6T24A SM6T27A SM6T30A
SM6T33A SM6T36A SM6T39A SM6T56A SM6T68A SM6T6V8A SM6T75A SM6T7V5A SMAJ100A SMAJ10A SMAJ110A
SMAJ11A SMAJ120A SMAJ12A SMAJ130A SMAJ13A SMAJ14A SMAJ150A SMAJ15A SMAJ160A SMAJ16A SMAJ170A
SMAJ17A SMAJ180A SMAJ188A SMAJ18A SMAJ200A SMAJ20A SMAJ220A SMAJ22A SMAJ24A SMAJ250A SMAJ26A
SMAJ28A SMAJ300A SMAJ30A SMAJ33A SMAJ350A SMAJ36A SMAJ400A SMAJ40A SMAJ43A SMAJ440A SMAJ45A
SMAJ48A SMAJ5.0A SMAJ51A SMAJ54A SMAJ58A SMAJ6.0A SMAJ6.5A SMAJ60A SMAJ64A SMAJ7.0A SMAJ7.5A
SMAJ70A SMAJ75A SMAJ78A SMAJ8.0A SMAJ8.5A SMAJ85A SMAJ9.0A SMAJ90A SMF10A SMF11A SMF12A SMF13A
SMF14A SMF15A SMF16A SMF17A SMF18A SMF20A SMF22A SMF24A SMF26A SMF28A SMF30A SMF33A SMF36A
SMF40A SMF43A SMF45A SMF48A SMF51A SMF54A SMF58A SMF5V0A SMF6V0A SMF6V5A SMF7V0A SMF7V5A
SMF8V0A SMF8V5A SMF9V0A TSM24A";
const TWO_WAY: &str = "
1.5KExxCA 1.5SMCxxCA 1N62xxCA 1N630xCA 5KPxxCA ESD131-B1-W0201 ESD9B3.3ST5G ESD9B5.0ST5G
SD05C-01F SD12C-01F SD15C-01F SD24C-01F SD36C-01F SM15T36CA SM15T6V8CA SM15T7V5CA SM712_SOT23
SMAJ100CA SMAJ10CA SMAJ110CA SMAJ11CA SMAJ120CA SMAJ12CA SMAJ130CA SMAJ13CA SMAJ14CA SMAJ150CA
SMAJ15CA SMAJ160CA SMAJ16CA SMAJ170CA SMAJ17CA SMAJ180CA SMAJ188CA SMAJ18CA SMAJ200CA SMAJ20CA
SMAJ220CA SMAJ22CA SMAJ24CA SMAJ250CA SMAJ26CA SMAJ28CA SMAJ300CA SMAJ30CA SMAJ33CA SMAJ350CA
SMAJ36CA SMAJ400CA SMAJ40CA SMAJ43CA SMAJ440CA SMAJ45CA SMAJ48CA SMAJ5.0CA SMAJ51CA SMAJ54CA
SMAJ58CA SMAJ6.0CA SMAJ6.5CA SMAJ60CA SMAJ64CA SMAJ7.0CA SMAJ7.5CA SMAJ70CA SMAJ75CA SMAJ78CA
SMAJ8.0CA SMAJ8.5CA SMAJ85CA SMAJ9.0CA SMAJ90CA SZESD9B5.0ST5G";

#[test]
fn suppressor_styles_keep_their_terminals_and_breakdown_direction() -> Result<(), String> {
    let f = Fixture::new()?;
    let saved = f.0.join("suppressor.tsm");
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/Diode.kicad_sym");
    let items = files::load(&path, None)?;
    let single = ONE_WAY.split_whitespace().map(|name| (name, false));
    let double = TWO_WAY.split_whitespace().map(|name| (name, true));
    for (name, bidirectional) in single.chain(double) {
        let item = items
            .iter()
            .find(|it| it.name == name)
            .ok_or_else(|| format!("Missing {name}"))?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        assert_eq!(symbol.body_styles, ["Standard", "IEC 60617"], "{name}");
        let mut original = None;
        for style in [1, 2] {
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&placement(item, 1, style)?, Point::new(50, 50))?;
            editor.save(&saved)?;
            let restored = crate::Editor::default().open(&saved)?;
            assert_eq!(restored.parts, state.parts, "{name} style {style}");
            let part = &restored.parts[0];
            let body = library_symbol::embedded(part).ok_or("lost TVS body")?;
            assert_eq!(body.style, style);
            assert_eq!(body.style_name, symbol.body_styles[usize::from(style - 1)]);
            assert_eq!(body.pins, symbol.pins, "{name}");
            let endpoints: Vec<_> = part
                .pin_places()
                .into_iter()
                .map(|(number, at)| (number.to_owned(), at))
                .collect();
            if let Some(first) = &original {
                assert_eq!(&endpoints, first, "{name}");
                check_drawing(body, bidirectional, name == "SM712_SOT23");
            } else {
                original = Some(endpoints);
            }
            // Verify shared wires against physical pad numbers after another reload.
            let (wire, group) = match name {
                "TSM24A" => ("1", vec!["1", "2"]),
                "SM712_SOT23" => ("3", vec!["3"]),
                _ => continue,
            };
            let from = part
                .pin_places()
                .into_iter()
                .find(|(n, _)| *n == wire)
                .ok_or("missing pad")?
                .1;
            let to = Point::new(from.x, from.y + 1);
            editor.edit(crate::Edit::Wire { from, to })?;
            editor.save(&saved)?;
            let doc = tiara_core::macro_file::read(&saved)
                .map_err(|why| why.to_string())?
                .circuit;
            let net = netlist::net_at(&doc, to).ok_or("missing TVS wire")?;
            let expected: Vec<_> = group
                .into_iter()
                .map(|pad| (part.id, pad.to_owned()))
                .collect();
            assert_eq!(net.pins, expected, "{name}");
        }
    }
    Ok(())
}

fn check_drawing(body: &Drawing, bidirectional: bool, array: bool) {
    let graphics = &body.artwork.graphics;
    let lines: Vec<_> = graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Polyline { points } => Some(points.as_slice()),
            _ => None,
        })
        .collect();
    let x = 1_270_000;
    let y = 1_466_470;
    let hook = 635_000;
    let triangle = |base, tip| {
        assert!(lines.contains(&[[base, y], [base, -y], [tip, 0], [base, y]].as_slice()));
    };
    if !bidirectional {
        assert_eq!(lines.len(), 3);
        assert!(lines.contains(&[[-x, -y], [-x, y], [-x + hook, y]].as_slice()));
        triangle(x, -x);
        return;
    }
    let centers: &[i32] = if array { &[-3 * x, 3 * x] } else { &[0] };
    for &c in centers {
        assert!(lines.contains(&[[c - hook, -y], [c, -y], [c, y], [c + hook, y]].as_slice()));
        triangle(c - 2 * x, c);
        triangle(c + 2 * x, c);
    }
    if array {
        assert!(lines.contains(&[[0, -x], [0, 0]].as_slice()));
        assert!(
            graphics
                .iter()
                .any(|g| matches!(g.geometry, Geometry::Circle { center: [0, 0], .. }))
        );
    }
}

/// ST CD00000725, electrical characteristics, VRM column (not typical VBR).
#[test]
fn suppressor_descriptions_follow_the_standoff_and_package_tables() -> Result<(), String> {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/Diode.kicad_sym");
    let items = files::load(&path, None)?;
    for (name, value) in [
        ("SM6T6V8A", " 5.8Vrwm,"),
        ("SM6T7V5A", " 6.4Vrwm,"),
        ("SM6T10A", " 8.55Vrwm,"),
        ("SM6T12A", " 10.2Vrwm,"),
        ("SM6T15A", " 12.8Vrwm,"),
        ("SM6T18A", " 15.3Vrwm,"),
        ("SM6T22A", " 18.8Vrwm,"),
        ("SM6T24A", " 20.5Vrwm,"),
        ("SM6T27A", " 23.1Vrwm,"),
        ("SM6T30A", " 25.6Vrwm,"),
        ("SM6T33A", " 28.2Vrwm,"),
        ("SM6T36A", " 30.8Vrwm,"),
        ("SM6T39A", " 33.3Vrwm,"),
        ("SM6T56A", " 47.6Vrwm,"),
        ("SM6T68A", " 58.1Vrwm,"),
        ("SM6T75A", " 64.1Vrwm,"),
        ("SM6T100A", " 85.5Vrwm,"),
        ("SM6T150A", " 128Vrwm,"),
        ("SM6T200A", " 171Vrwm,"),
        ("SM6T220A", " 188Vrwm,"),
        ("1.5SMCxxA", "SMC (DO-214AB)"),
        ("1.5SMCxxCA", "SMC (DO-214AB)"),
    ] {
        let item = items.iter().find(|it| it.name == name).ok_or(name)?;
        let Asset::Symbol(symbol) = &item.asset else {
            return Err(name.to_owned());
        };
        let description = symbol.field("Description");
        assert!(description.contains(value), "{name} {description}");
        if name.starts_with("SM6T") {
            assert!(symbol.field("Datasheet").contains("CD00000725"), "{name}");
        } else {
            assert_eq!(symbol.field("Footprint"), "Diode_SMD:D_SMC");
        }
    }
    Ok(())
}
