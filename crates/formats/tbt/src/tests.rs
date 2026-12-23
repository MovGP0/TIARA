use std::io;

use tiara_circuit::title_block::{Field, FieldKind, Font, Frame, Label, Layout};
use tiara_format_ports::Import;

use super::{FORMAT, Tbt, decode_lines, layout};

/// Original synthetic template; no installed asset is copied.
const SAMPLE: &str = "VER=1.2\r\n\
Font0=Arial,10,clBlack\r\n\
Font1=Arial,8,clRed,B,I\r\n\
Font2=Courier New,12,clWhite,U,B\r\n\
\r\n\
Rect1=1,0,20,90,40\r\n\
Rect0=2,0,0,180,40\r\n\
Text0=1,2,22,Title, revision, and date\r\n\
Field0=0,T,2,30,40\r\n\
field1=2,a,100,30,3\r\n";

const BASE: &str = "VER=1.2\nFont0=Arial,10,clBlack\nRect0=1,0,0,100,50\n";

fn lines(text: &str) -> Vec<String> {
    text.lines().map(str::to_owned).collect()
}

fn expected() -> Layout {
    let font = |family: &str, points, color: &str, bold, italic, underline| Font {
        family: family.to_owned(),
        points,
        color: color.to_owned(),
        bold,
        italic,
        underline,
    };
    Layout {
        fonts: vec![
            font("Arial", 10, "#000000", false, false, false),
            font("Arial", 8, "#ff0000", true, true, false),
            font("Courier New", 12, "#ffffff", true, false, true),
        ],
        frames: vec![
            Frame {
                weight: 2,
                left: 0,
                top: 0,
                right: 180,
                bottom: 40,
            },
            Frame {
                weight: 1,
                left: 0,
                top: 20,
                right: 90,
                bottom: 40,
            },
        ],
        labels: vec![Label {
            font: 1,
            x: 2,
            y: 22,
            text: "Title, revision, and date".to_owned(),
        }],
        fields: vec![
            Field {
                font: 0,
                x: 2,
                y: 30,
                limit: 40,
                kind: FieldKind::Text,
            },
            Field {
                font: 2,
                x: 100,
                y: 30,
                limit: 3,
                kind: FieldKind::Pages,
            },
        ],
        width: 180,
        height: 40,
    }
}

#[test]
fn format_identity() {
    assert_eq!(FORMAT.id, "tbt");
    assert_eq!(FORMAT.extensions, ["tbt"]);
}

#[test]
fn imports_synthetic_template() -> io::Result<()> {
    assert_eq!(Tbt.import(SAMPLE.as_bytes())?, expected());
    Ok(())
}

#[test]
fn decodes_every_supported_encoding_alike() -> io::Result<()> {
    let ascii = decode_lines(SAMPLE.as_bytes())?;
    assert_eq!(ascii.len(), 10);
    assert_eq!(ascii.first().map(String::as_str), Some("VER=1.2"));

    let lf = SAMPLE.replace("\r\n", "\n");
    assert_eq!(decode_lines(lf.as_bytes())?, ascii);

    let mut utf8 = b"\xEF\xBB\xBF".to_vec();
    utf8.extend_from_slice(SAMPLE.as_bytes());
    assert_eq!(decode_lines(&utf8)?, ascii);

    let mut utf16 = b"\xFF\xFE".to_vec();
    utf16.extend(SAMPLE.encode_utf16().flat_map(u16::to_le_bytes));
    assert_eq!(decode_lines(&utf16)?, ascii);
    assert_eq!(Tbt.import(&utf16)?, expected());

    let mut umlaut = b"\xEF\xBB\xBF".to_vec();
    umlaut.extend_from_slice(BASE.replace("Arial", "Grüne Schrift").as_bytes());
    assert_eq!(
        Tbt.import(&umlaut)?
            .fonts
            .first()
            .map(|f| f.family.as_str()),
        Some("Grüne Schrift")
    );

    assert!(decode_lines(b"")?.is_empty());
    Ok(())
}

#[test]
fn accepts_white_and_black_templates() -> io::Result<()> {
    for colour in ["clBlack", "clWhite", "CLWHITE"] {
        let text = BASE.replace("clBlack", colour) + "Text0=0,5,5,Sheet\nField0=0,P,50,5,4\n";
        let model = layout(&lines(&text))?;
        assert_eq!(model.width, 100);
        assert_eq!(model.height, 50);
        assert_eq!(model.fields.first().map(|f| f.kind), Some(FieldKind::Page));
    }
    Ok(())
}

#[test]
fn maps_every_field_kind_and_keeps_empty_caption() -> io::Result<()> {
    let text = format!(
        "{BASE}Text0=0,1,1,\nField0=0,T,1,1,9\nField1=0,S,1,1,9\nField2=0,R,1,1,9\n\
         Field3=0,D,1,1,9\nField4=0,P,1,1,9\nField5=0,A,1,1,9\n"
    );
    let model = layout(&lines(&text))?;
    let kinds: Vec<FieldKind> = model.fields.iter().map(|f| f.kind).collect();
    assert_eq!(
        kinds,
        [
            FieldKind::Text,
            FieldKind::Size,
            FieldKind::Revision,
            FieldKind::Date,
            FieldKind::Page,
            FieldKind::Pages
        ]
    );
    assert_eq!(model.labels.first().map(|l| l.text.as_str()), Some(""));
    Ok(())
}

#[test]
fn refuses_malformed_templates() {
    let cases: &[(&str, String)] = &[
        ("no version", BASE.replace("VER=1.2\n", "")),
        ("unsupported version", BASE.replace("1.2", "1.3")),
        ("repeated version", format!("{BASE}VER=1.2\n")),
        ("not a record", format!("{BASE}Font1\n")),
        ("unknown key", format!("{BASE}Line0=1,2,3\n")),
        ("missing index", format!("{BASE}Font=Arial,10,clBlack\n")),
        ("leading zero", format!("{BASE}Font01=Arial,10,clBlack\n")),
        ("signed index", format!("{BASE}Font-1=Arial,10,clBlack\n")),
        ("duplicate font", format!("{BASE}FONT0=Arial,10,clBlack\n")),
        ("font gap", format!("{BASE}Font2=Arial,10,clBlack\n")),
        ("font limit", format!("{BASE}Font64=Arial,10,clBlack\n")),
        ("short font", format!("{BASE}Font1=Arial,10\n")),
        ("empty family", format!("{BASE}Font1=,10,clBlack\n")),
        ("zero points", format!("{BASE}Font1=Arial,0,clBlack\n")),
        ("bad colour", format!("{BASE}Font1=Arial,10,clBlue\n")),
        ("bad flag", format!("{BASE}Font1=Arial,10,clBlack,S\n")),
        (
            "repeated flag",
            format!("{BASE}Font1=Arial,10,clBlack,B,b\n"),
        ),
        ("short rect", format!("{BASE}Rect1=1,0,0,10\n")),
        ("long rect", format!("{BASE}Rect1=1,0,0,10,10,10\n")),
        ("flat rect", format!("{BASE}Rect1=1,0,5,10,5\n")),
        ("inverted rect", format!("{BASE}Rect1=1,20,0,10,5\n")),
        ("huge coordinate", format!("{BASE}Rect1=1,0,0,2001,5\n")),
        ("overflow", format!("{BASE}Rect1=1,0,0,99999,5\n")),
        ("negative", format!("{BASE}Rect1=1,-1,0,10,5\n")),
        ("heavy pen", format!("{BASE}Rect1=101,0,0,10,5\n")),
        ("no frame", BASE.replace("Rect0=1,0,0,100,50\n", "")),
        ("short text", format!("{BASE}Text0=0,1,1\n")),
        ("undefined text font", format!("{BASE}Text0=1,1,1,A\n")),
        ("text outside", format!("{BASE}Text0=0,101,1,A\n")),
        ("text gap", format!("{BASE}Text1=0,1,1,A\n")),
        ("bad field kind", format!("{BASE}Field0=0,X,1,1,5\n")),
        ("long field kind", format!("{BASE}Field0=0,TT,1,1,5\n")),
        ("empty field", format!("{BASE}Field0=0,T,1,1,0\n")),
        ("undefined field font", format!("{BASE}Field0=5,T,1,1,5\n")),
        ("field outside", format!("{BASE}Field0=0,T,1,51,5\n")),
        ("short field", format!("{BASE}Field0=0,T,1,1\n")),
        (
            "duplicate field",
            format!("{BASE}Field0=0,T,1,1,5\nField0=0,D,1,1,5\n"),
        ),
        (
            "long caption",
            format!("{BASE}Text0=0,1,1,{}\n", "x".repeat(1025)),
        ),
    ];
    for (name, text) in cases {
        assert!(layout(&lines(text)).is_err(), "{name} was accepted");
        assert!(Tbt.import(text.as_bytes()).is_err(), "{name} was imported");
    }
}

#[test]
fn refuses_malformed_text() {
    let cases: &[(&str, Vec<u8>)] = &[
        (
            "latin-1 without mark",
            b"VER=1.2\nFont0=Gr\xFCn,10,clBlack\n".to_vec(),
        ),
        ("bad utf-8", b"\xEF\xBB\xBFVER=1.2\n\xC3\n".to_vec()),
        ("odd utf-16", b"\xFF\xFEV\0E".to_vec()),
        ("lone surrogate", b"\xFF\xFE\x00\xD8V\0".to_vec()),
        ("bare return", b"VER=1.2\rFont0=Arial,10,clBlack\n".to_vec()),
        ("nul", b"VER=1.2\n\0\n".to_vec()),
        ("too large", vec![b'\n'; super::text::MAX_BYTES + 1]),
        ("too many lines", vec![b'\n'; super::text::MAX_LINES + 1]),
    ];
    for (name, bytes) in cases {
        assert!(decode_lines(bytes).is_err(), "{name} was decoded");
    }
}

#[test]
fn installed_templates_import_when_configured() -> io::Result<()> {
    let Some(home) = std::env::var_os("TIARA_TINA_HOME") else {
        return Ok(());
    };
    let home = std::path::PathBuf::from(home);
    for name in ["TITLEBLK_WB.TBT", "TITLEBLK_BB.TBT"] {
        let path = std::fs::read_dir(&home)?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|path| {
                path.file_name()
                    .is_some_and(|file| file.eq_ignore_ascii_case(name))
            })
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("{name} is not in TIARA_TINA_HOME."),
                )
            })?;
        let model = Tbt.import(&std::fs::read(&path)?)?;
        assert!(!model.fonts.is_empty(), "{name} has no fonts");
        assert!(!model.frames.is_empty(), "{name} has no frames");
        assert!(model.width > 0 && model.height > 0, "{name} has no size");
    }
    Ok(())
}

#[test]
fn legacy_fonts_preserve_the_stored_height_and_map_to_display_points() -> io::Result<()> {
    use super::codec::Template;
    for (version, points) in [("1.0", 8), ("1.1", 12)] {
        let source = format!("Font0=Arial,12,B\nVER={version}\nRect0=1,0,0,32,12\n");
        let records = Template::parse(&lines(&source))?;
        assert_eq!(records.fonts[0].point_size, 12);
        assert!(records.fonts[0].colour.is_none());
        let mapped = Tbt.import(source.as_bytes())?;
        assert_eq!(mapped.fonts[0].points, points);
        assert!(mapped.fonts[0].bold);
        assert_eq!(mapped.fonts[0].color, "#000000");
    }
    assert!(layout(&lines("VER=1.1\nRect0=1,0,0,4\0,5")).is_err());
    Ok(())
}
