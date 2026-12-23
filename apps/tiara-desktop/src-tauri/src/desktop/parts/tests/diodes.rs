use super::{Asset, Fixture, files, placement};
use std::path::Path;
use tiara_circuit::{library_symbol, schematic_document::Point};
use tiara_parts::drawing::{Drawing, Geometry};

// Include indirect descendants of 1N4933 and SM5059 even if a future
// library change accidentally removes their alternative.
const FAMILY: &str = "
1N4001 1N4002 1N4003 1N4004 1N4005 1N4006 1N4007 1N4148 1N4148W 1N4148WS 1N4148WT 1N4149
1N4151 1N4448 1N4448W 1N4448WS 1N4448WT 1N4933 1N4934 1N4935 1N4936 1N4937 1N5400 1N5401
1N5402 1N5403 1N5404 1N5405 1N5406 1N5407 1N5408 1N914 1N914WT 1SS355VM BA157 BA158 BA159
BA243 BA244 BA282 BA283 BAS316 BAS516 BAV16W BAV17 BAV18 BAV19 BAV20 BAV21 BAV300 BAV301
BAV302 BAV303 BAW75 BAW76 BAY93 BYV79-100 BYV79-150 BYV79-200 CD4148W ESH2PB ESH2PC ESH2PD
LL4148 LL4448 MCL4148 MCL4448 MMSD4148 MMSD914 MRA4003T3G MRA4004T3G MRA4005T3G MRA4006T3G
MRA4007T3G NRVA4003T3G NRVA4004T3G NRVA4005T3G NRVA4006T3G NRVA4007T3G RF01VM2S S2JTR SM2000
SM4001 SM4002 SM4003 SM4004 SM4005 SM4006 SM4007 SM5059 SM5060 SM5061 SM5062 SM5063 SM513
SM516 SM518 STBR3008WY STBR3012WY STBR6008WY STBR6012WY STTH212U UF5400 UF5401 UF5402 UF5403
UF5404 UF5405 UF5406 UF5407 UF5408 US1A US1B US1D US1G US1J US1K US1M US2AA US2BA US2DA US2FA
US2GA US2JA US2KA US2MA";

#[test]
fn diode_styles_preserve_polarity_and_endpoints_after_reload() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("diode.tsm");
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/Diode.kicad_sym");
    let items = files::load(&path, None)?;
    for name in FAMILY.split_whitespace() {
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
            let entry = placement(item, 1, style)?;
            let mut editor = crate::Editor::default();
            let state = editor.place_model(&entry, Point::new(50, 50))?;
            editor.save(&saved)?;
            let restored = crate::Editor::default().open(&saved)?;
            assert_eq!(restored.parts, state.parts, "{name} style {style}");
            let part = &restored.parts[0];
            let body = library_symbol::embedded(part).ok_or("lost diode body")?;
            assert_eq!(body.style, style);
            assert_eq!(body.style_name, symbol.body_styles[usize::from(style - 1)]);
            assert_eq!(body.pins.len(), 2);
            for (number, pin_name, x, angle) in
                [("1", "K", -3_810_000, 0), ("2", "A", 3_810_000, 180)]
            {
                let pin = body
                    .terminal(number)
                    .ok_or_else(|| format!("{name} lost {number}"))?;
                assert_eq!(pin.name, pin_name);
                assert_eq!(pin.position_nm, [x, 0]);
                assert_eq!(pin.angle, angle);
                assert_eq!(pin.length_nm, 2_540_000);
                assert_eq!(pin.electrical, "passive");
                assert!(!pin.hidden);
            }
            let endpoints: Vec<_> = part
                .pin_places()
                .into_iter()
                .map(|(number, at)| (number.to_owned(), at))
                .collect();
            if let Some(first) = &original {
                assert_eq!(&endpoints, first, "{name}");
            } else {
                original = Some(endpoints);
            }
            check_body(body);
        }
    }
    Ok(())
}

fn check_body(body: &Drawing) {
    let x = 1_270_000;
    let graphics = &body.artwork.graphics;
    assert_eq!(graphics.len(), 3);
    let line = |index: usize| match &graphics[index].geometry {
        Geometry::Polyline { points } => points.as_slice(),
        _ => panic!("expected a diode polyline"),
    };
    let y = line(0)[0][1];
    assert!(y > 0);
    assert_eq!(line(0), [[-x, y], [-x, -y]]);
    assert_eq!(line(1), [[x, y], [x, -y], [-x, 0], [x, y]]);
    assert_eq!(line(2), [[x, 0], [-x, 0]]);
    if body.style == 1 {
        assert_eq!(y, x);
    } else {
        // Equal sides to within the 10 nm precision of the drawing.
        let side = f64::from(2 * x).hypot(f64::from(y));
        assert!((side - f64::from(2 * y)).abs() <= 10.0);
    }
}
