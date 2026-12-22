use super::*;
use std::io::Cursor;

#[test]
fn update_routes_document_mode_and_insert_messages() {
    let mut window = Window::default();
    window.update(Message::Insert("x".to_owned()));
    window.update(Message::ViewMode);
    window.update(Message::EditMode);
    window.update(Message::New);
    assert_eq!(window.source, "");
}
struct R;
impl Renderer for R {
    fn render(&self, s: &str, f: Format, _: &Settings) -> Result<Rendered, String> {
        Ok(Rendered {
            format: f,
            bytes: s.as_bytes().to_vec(),
        })
    }
}
#[derive(Default)]
struct C(Vec<(ClipKind, Vec<u8>)>);
impl Clipboard for C {
    fn write(&mut self, k: ClipKind, d: &[u8]) -> Result<(), String> {
        self.0.push((k, d.to_vec()));
        Ok(())
    }
    fn read_text(&mut self) -> Result<Option<String>, String> {
        Ok(Some("x".into()))
    }
}

struct Lifecycle {
    restored: WindowPlacement,
    saved: Option<WindowPlacement>,
    directory: PathBuf,
}

impl LifecycleAdapter for Lifecycle {
    fn restore_placement(&mut self) -> WindowPlacement {
        self.restored
    }

    fn save_placement(&mut self, placement: WindowPlacement) {
        self.saved = Some(placement);
    }

    fn equation_directory(&mut self) -> PathBuf {
        self.directory.clone()
    }
}

struct Localizer;

impl LocalizationAdapter for Localizer {
    fn localize_equation_editor(&mut self, labels: &mut Labels) {
        labels.new = "Neu".to_owned();
        labels.edit = "Bearbeiten".to_owned();
        labels.view = "Ansicht".to_owned();
    }
}

#[derive(Default)]
struct Surface {
    paint: Option<(u32, u32, Vec<u8>)>,
}

impl PreviewSurface for Surface {
    fn paint(&mut self, width: u32, height: u32, bytes: &[u8]) -> Result<(), String> {
        self.paint = Some((width, height, bytes.to_vec()));
        Ok(())
    }
}

#[test]
fn lifecycle_restores_and_saves_editor_window_state() {
    let restored = WindowPlacement {
        left: 10,
        top: 20,
        width: 800,
        height: 600,
    };
    let mut lifecycle = Lifecycle {
        restored,
        saved: None,
        directory: PathBuf::from("equations"),
    };
    let mut window = Window::default();

    window.on_create(&R, &mut lifecycle).expect("create");

    assert_eq!(window.help_context(), HELP_CONTEXT);
    assert_eq!(window.placement(), restored);
    assert_eq!(window.dialog_directory(), Path::new("equations"));
    assert_eq!(window.mode, Mode::View);
    window.on_destroy(&mut lifecycle);
    assert_eq!(lifecycle.saved, Some(restored));
}

#[test]
fn editor_events_preserve_explicit_noops_hide_and_localized_labels() {
    let mut window = Window::default();
    window.set_source("x=1".to_owned());
    let original_source = window.source.clone();
    let original_mode = window.mode;

    window.on_memo_key_down();
    window.on_resize();
    window.on_activate();

    assert_eq!(window.source, original_source);
    assert_eq!(window.mode, original_mode);
    assert_eq!(window.on_close(), CloseAction::Hide);
    window.on_show(&mut Localizer);
    assert_eq!(window.labels.new, "Neu");
    assert_eq!(window.labels.edit, "Bearbeiten");
    assert_eq!(window.labels.view, "Ansicht");
}

#[test]
fn paint_event_resizes_surface_and_draws_complete_bitmap() {
    let window = Window::default();
    let mut surface = Surface::default();

    window
        .paint_preview(
            PreviewBitmap {
                width: 41,
                height: 23,
                bytes: b"bitmap",
            },
            &mut surface,
        )
        .expect("paint");

    assert_eq!(surface.paint, Some((41, 23, b"bitmap".to_vec())));
}

#[test]
fn markup_and_export() {
    let mut w = Window::default();
    w.fraction();
    w.exponent();
    assert_eq!(w.source, "\\f(a,b)\\e(x,2)");
    for f in [Format::Bmp, Format::Jpeg, Format::Svg, Format::Emf] {
        assert_eq!(w.export(&R, f).expect("render").format, f);
    }
}
#[test]
fn typed_clipboard() {
    let mut w = Window::default();
    w.beta();
    let mut c = C::default();
    w.copy_all_formats(&R, &mut c).expect("copy");
    assert_eq!(c.0.len(), 3);
    w.paste(&mut c).expect("paste");
    assert!(w.source.ends_with('x'));
}

#[test]
fn interpreter_translation_stops_at_marker_and_appends_support_in_order() {
    let mut window = Window::default();
    window.set_source(
        "\nplain\n<fbegin>\ninside\n<fend>\n<abegin>\nTime shift: 2\n@ Interpreter configuration\nignored"
            .to_owned(),
    );
    let mut backend = Translation::default();

    let output = window
        .translate_interpreter_source(&mut backend)
        .expect("translation");

    assert!(backend.reset);
    assert_eq!(
        backend.calls,
        [
            "expression:plain",
            "function:<fbegin>|inside|<fend>",
            "array:<abegin>",
            "time:Time shift: 2",
        ]
    );
    assert_eq!(
        output,
        [
            "expression",
            "function",
            "array",
            "time",
            "first",
            "second",
            "third",
        ]
    );
}

#[test]
fn interpreter_wrapper_splits_from_preferred_character_position() {
    let line = format!("{} tail", "x".repeat(500));
    assert_eq!(
        wrap_interpreter_lines(vec![line], 500),
        ["x".repeat(500), "tail".to_owned()]
    );
}

#[test]
fn mathcad_numeric_formatter_normalizes_decimal_and_exponent_syntax() {
    assert_eq!(format_mathcad_symbol_value(1.25), "1.25");
    assert_eq!(
        normalize_mathcad_numeric_literal("1,5E-3"),
        "1.5*\\e(10,-3)"
    );
    assert_eq!(normalize_mathcad_numeric_literal("2e+4"), "2*\\e(10,+4)");
}

#[test]
fn mathcad_plan_honors_cancel_and_prepares_symbols_and_joined_lines() {
    let mut window = Window::default();
    window.set_source("a\\\nb\n\nDegToRad(x)|\n\\s(f)".to_owned());
    let symbols = [
        MathcadSymbol {
            name: "A".to_owned(),
            value: 1.5,
        },
        MathcadSymbol {
            name: "Vin".to_owned(),
            value: 2.0,
        },
    ];

    assert!(window.prepare_mathcad_export(None, &symbols).is_none());
    assert!(
        window
            .prepare_mathcad_export(Some(PathBuf::new()), &symbols)
            .is_none()
    );
    let plan = window
        .prepare_mathcad_export(Some(PathBuf::from("target.mcd")), &symbols)
        .expect("accepted export");

    assert_eq!(plan.target_path, PathBuf::from("target.mcd"));
    assert_eq!(plan.lines, ["A=1.5", "\\i(V,in)=2", "ab", "deg*(x)\\s(P)"]);
    assert_eq!(
        MathcadDialogConfiguration::default(),
        MathcadDialogConfiguration {
            title: "Export to MathCad",
            filter: "MathCad file (*.mcd)|*.mcd",
            default_extension: "mcd",
            options: 0x116,
        }
    );
}

#[test]
fn mathcad_writer_copies_template_before_framed_equation_records() {
    let folder = temporary_folder("writer");
    let installation = folder.join("installation");
    std::fs::create_dir_all(&installation).expect("installation folder");
    std::fs::write(installation.join("base.mcd"), b"BASE").expect("template");
    let plan = MathcadExportPlan {
        target_path: folder.join("result.mcd"),
        lines: vec!["a=1".to_owned(), "b=2".to_owned()],
    };
    let mut encoder = Encoder;

    write_mathcad_export(&installation, &plan, &mut encoder).expect("write export");

    let bytes = std::fs::read(&plan.target_path).expect("result bytes");
    let mut expected = b"BASE.EQN 6 0 A=1".to_vec();
    expected.push(MATHCAD_RECORD_TERMINATOR);
    expected.extend_from_slice(b".EQN 6 0 B=2");
    expected.push(MATHCAD_RECORD_TERMINATOR);
    assert_eq!(bytes, expected);
    std::fs::remove_dir_all(folder).expect("temporary cleanup");
}

#[test]
fn missing_mathcad_template_does_not_create_the_target() {
    let folder = temporary_folder("missing_template");
    let plan = MathcadExportPlan {
        target_path: folder.join("result.mcd"),
        lines: vec!["a=1".to_owned()],
    };

    assert!(write_mathcad_export(&folder, &plan, &mut Encoder).is_err());
    assert!(!plan.target_path.exists());
    std::fs::remove_dir_all(folder).expect("temporary cleanup");
}

#[test]
fn template_copy_preserves_every_byte() {
    let mut input = Cursor::new([0, 1, 2, 0xff]);
    let mut output = Vec::new();
    assert_eq!(
        copy_mathcad_template(&mut input, &mut output).expect("copy"),
        4
    );
    assert_eq!(output, [0, 1, 2, 0xff]);
}

#[derive(Default)]
struct Translation {
    reset: bool,
    calls: Vec<String>,
}

impl InterpreterTranslationBackend for Translation {
    fn reset(&mut self) {
        self.reset = true;
        self.calls.clear();
    }

    fn translate_expression(&mut self, line: &str) -> Result<Vec<String>, String> {
        self.calls.push(format!("expression:{line}"));
        Ok(vec!["expression".to_owned()])
    }

    fn translate_function(&mut self, lines: &[String]) -> Result<Vec<String>, String> {
        self.calls.push(format!("function:{}", lines.join("|")));
        Ok(vec!["function".to_owned()])
    }

    fn translate_array(&mut self, line: &str) -> Result<Vec<String>, String> {
        self.calls.push(format!("array:{line}"));
        Ok(vec!["array".to_owned()])
    }

    fn translate_time_shift(&mut self, line: &str) -> Result<Vec<String>, String> {
        self.calls.push(format!("time:{line}"));
        Ok(vec!["time".to_owned()])
    }

    fn support_sections(&mut self) -> InterpreterSupportSections {
        InterpreterSupportSections {
            first: vec!["first".to_owned()],
            second: vec!["second".to_owned()],
            third: vec!["third".to_owned()],
        }
    }
}

struct Encoder;

impl MathcadRecordEncoder for Encoder {
    fn encode(&mut self, equation: &str) -> Result<Vec<u8>, String> {
        Ok(equation.to_ascii_uppercase().into_bytes())
    }
}

fn temporary_folder(name: &str) -> PathBuf {
    let folder = std::env::current_dir()
        .expect("current directory")
        .join(".temp")
        .join(format!("equation_export_{name}_{}", std::process::id()));
    if folder.exists() {
        std::fs::remove_dir_all(&folder).expect("previous temporary cleanup");
    }
    std::fs::create_dir_all(&folder).expect("temporary folder");
    folder
}
