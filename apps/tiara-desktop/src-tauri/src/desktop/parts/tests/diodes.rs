use super::{Asset, Fixture, files, placement};
use std::path::Path;
use tiara_circuit::{library_symbol, schematic_document::Point};
use tiara_parts::drawing::{Drawing, Geometry};

// Include indirect descendants of 1N4933 and SM5059 even if a future
// library change accidentally removes their alternative.
const GENERAL: &str = "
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

// The same breakdown symbol covers Zener, unidirectional TVS and ESD parts.
const BREAKDOWN: &str = "
1N47xxA 1N53xxB BZD27Cxx BZM55Bxx BZM55Cxx BZT52Bxx BZV55B10 BZV55B11 BZV55B12 BZV55B13
BZV55B15 BZV55B16 BZV55B18 BZV55B20 BZV55B22 BZV55B24 BZV55B27 BZV55B2V4 BZV55B2V7 BZV55B30
BZV55B33 BZV55B36 BZV55B39 BZV55B3V0 BZV55B3V3 BZV55B3V6 BZV55B3V9 BZV55B43 BZV55B47 BZV55B4V3
BZV55B4V7 BZV55B51 BZV55B56 BZV55B5V1 BZV55B5V6 BZV55B62 BZV55B68 BZV55B6V2 BZV55B6V8 BZV55B75
BZV55B7V5 BZV55B8V2 BZV55B9V1 BZV55C10 BZV55C11 BZV55C12 BZV55C13 BZV55C15 BZV55C16 BZV55C18
BZV55C20 BZV55C22 BZV55C24 BZV55C27 BZV55C2V4 BZV55C2V7 BZV55C30 BZV55C33 BZV55C36 BZV55C39
BZV55C3V0 BZV55C3V3 BZV55C3V6 BZV55C3V9 BZV55C43 BZV55C47 BZV55C4V3 BZV55C4V7 BZV55C51
BZV55C56 BZV55C5V1 BZV55C5V6 BZV55C62 BZV55C68 BZV55C6V2 BZV55C6V8 BZV55C75 BZV55C7V5
BZV55C8V2 BZV55C9V1 BZX384xxxx DZ2S030X0L DZ2S033X0L DZ2S036X0L DZ2S039X0L DZ2S047X0L
DZ2S051X0L DZ2S056X0L DZ2S068X0L DZ2S082X0L DZ2S100X0L DZ2S110X0L DZ2S120X0L DZ2S130X0L
DZ2S150X0L DZ2S160X0L DZ2S180X0L DZ2S200X0L DZ2S360X0L ESD5Zxx MM3Zxx MM5Zxx PESD3V3S1UL
PESD3V3U1UL PESD5V0L1UL PESD5V0L1ULD PESD5V0S1UL PTVS10VZ1USK PTVS12VZ1USK PTVS15VZ1USK
PTVS18VZ1USK PTVS20VZ1USK PTVS22VZ1USK PTVS26VZ1USK PTVS5V0Z1USK PTVS5V0Z1USKP PTVS7V5Z1USK
SMZxxx Z1SMAxxx Z2SMBxxx Z3SMCxxx ZMDxx ZMMxx ZMYxx ZPDxx ZPYxx ZYxxx";

#[test]
fn diode_styles_preserve_polarity_and_endpoints_after_reload() -> Result<(), String> {
    let fixture = Fixture::new()?;
    let saved = fixture.0.join("diode.tsm");
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../libraries/kicad/Diode.kicad_sym");
    let items = files::load(&path, None)?;
    let general = GENERAL.split_whitespace().map(|name| (name, false));
    let breakdown = BREAKDOWN.split_whitespace().map(|name| (name, true));
    for (name, breakdown) in general.chain(breakdown) {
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
            check_body(body, breakdown);
        }
    }
    Ok(())
}

fn check_body(body: &Drawing, breakdown: bool) {
    let x = 1_270_000;
    let graphics = &body.artwork.graphics;
    assert_eq!(graphics.len(), 3);
    let line = |index: usize| match &graphics[index].geometry {
        Geometry::Polyline { points } => points.as_slice(),
        _ => panic!("expected a diode polyline"),
    };

    let y = line(0)[0][1].abs();
    assert!(y > 0);
    if breakdown {
        let hook = if body.style == 1 { 508_000 } else { 635_000 };
        assert_eq!(line(0), [[-x, -y], [-x, y], [-x + hook, y]]);
    } else {
        assert_eq!(line(0), [[-x, y], [-x, -y]]);
    }
    // The original Zener traces its triangle in the opposite direction
    // and draws the center line first.
    if breakdown && body.style == 1 {
        assert_eq!(line(1), [[x, 0], [-x, 0]]);
        assert_eq!(line(2), [[x, -y], [x, y], [-x, 0], [x, -y]]);
    } else {
        assert_eq!(line(1), [[x, y], [x, -y], [-x, 0], [x, y]]);
        assert_eq!(line(2), [[x, 0], [-x, 0]]);
    }
    if body.style == 1 {
        assert_eq!(y, x);
    } else {
        // Equal sides to within the 10 nm precision of the drawing.
        let side = f64::from(2 * x).hypot(f64::from(y));
        assert!((side - f64::from(2 * y)).abs() <= 10.0);
    }
}
