//! The workbench receives catalogue names and an opaque wizard token.
//! Only the native editor resolves the selected model and builds the deck.
use super::{
    Capture, Document, Editor, Interface, ModelPreview, NEXT, Ordering, Origin, PinBinding, STALE,
    Session, Source, Stage,
};
use serde::{Deserialize, Serialize};
use std::fmt;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::Path;
use tiara_format_ports::Import;
use tiara_format_spice_library::Subcircuits;
use tiara_formats::ibis::{Corner, DeviceLibrary, Driver, Receiver, SelectedPin, Terminator};
use tiara_simulation::ibis::{driver_deck, receiver_deck, terminator_deck};

pub struct Loaded {
    source: Capture,
    devices: DeviceLibrary,
}

impl fmt::Debug for Loaded {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("IBIS")
            .field("path", &self.source.path)
            .finish_non_exhaustive()
    }
}

#[derive(Serialize)]
pub struct Draft {
    token: String,
    file: String,
    components: Vec<Component>,
    selectors: Vec<Selector>,
    models: Vec<(String, String)>,
}

#[derive(Serialize)]
struct Component {
    name: String,
    pins: Vec<Pin>,
}

#[derive(Serialize)]
struct Pin {
    number: String,
    signal: String,
    model: String,
}

#[derive(Serialize)]
struct Selector {
    name: String,
    choices: Vec<(String, String)>,
}

#[derive(Deserialize, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum Process {
    Typical,
    Minimum,
    Maximum,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Selection {
    token: String,
    component: String,
    pin: String,
    model: String,
    corner: Process,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Details {
    ground: f64,
    power: Option<f64>,
    #[serde(flatten)]
    device: DeviceDetails,
    resistance: f64,
    inductance: f64,
    capacitance: f64,
    die_capacitance: f64,
}

#[derive(Serialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
enum DeviceDetails {
    Receiver {
        input_low: Option<f64>,
        input_high: Option<f64>,
    },
    Driver {
        bidirectional: bool,
        input_low: Option<f64>,
        input_high: Option<f64>,
        inverting: bool,
        enable_active_high: Option<bool>,
        rise_seconds: f64,
        fall_seconds: f64,
        load_ohms: f64,
        ground_clamp: Option<f64>,
        power_clamp: Option<f64>,
    },
    Terminator {
        ground_reference: Option<f64>,
        rgnd: Option<f64>,
        rpower: Option<f64>,
        rac: Option<f64>,
        cac: Option<f64>,
        package_only: bool,
    },
}

enum Device<'a> {
    Input(Receiver<'a>),
    Driver(Driver<'a>),
    Terminator(Terminator<'a>),
}

impl Device<'_> {
    const fn pin(&self) -> &SelectedPin<'_> {
        match self {
            Self::Input(input) => &input.selected,
            Self::Driver(output) => &output.selected,
            Self::Terminator(term) => &term.selected,
        }
    }

    fn deck_error(&self, why: &std::io::Error) -> String {
        let model = self.pin().model;
        format!("IBIS {} model {}: {why}", model.model_type, model.name)
    }

    fn details(&self) -> Details {
        let pkg = self.pin().parasitics;
        let (ground, power, die_capacitance, device) = match self {
            Self::Input(rx) => (
                rx.ground_reference,
                (!rx.power().is_empty()).then_some(rx.power_reference),
                rx.die_capacitance,
                DeviceDetails::Receiver {
                    input_low: rx.input_low,
                    input_high: rx.input_high,
                },
            ),
            Self::Driver(tx) => (
                tx.pulldown_reference,
                Some(tx.pullup_reference),
                tx.die_capacitance,
                DeviceDetails::Driver {
                    bidirectional: tx.selected.model.model_type.eq_ignore_ascii_case("I/O"),
                    input_low: tx.input_low,
                    input_high: tx.input_high,
                    inverting: tx.inverting,
                    enable_active_high: tx.enable_active_high,
                    rise_seconds: tx.rise_seconds,
                    fall_seconds: tx.fall_seconds,
                    load_ohms: tx.load_ohms,
                    ground_clamp: tx.separate_ground_clamp(),
                    power_clamp: tx.separate_power_clamp(),
                },
            ),
            Self::Terminator(term) => (
                0.,
                term.power_reference.filter(|_| term.uses_power()),
                term.die_capacitance,
                DeviceDetails::Terminator {
                    ground_reference: term
                        .uses_ground_reference()
                        .then_some(term.ground_reference),
                    rgnd: term.rgnd,
                    rpower: term.rpower,
                    rac: term.rac,
                    cac: term.cac,
                    package_only: term.package_only(),
                },
            ),
        };
        Details {
            ground,
            power,
            die_capacitance,
            device,
            resistance: pkg.resistance,
            inductance: pkg.inductance,
            capacitance: pkg.capacitance,
        }
    }
}

impl Loaded {
    pub(crate) fn read(path: &Path) -> Result<Self, String> {
        if !super::super::has_extension(path, "ibs") {
            return Err("Choose an IBIS library (.ibs).".into());
        }
        let source = Capture::read(path, 8 * 1024 * 1024)?;
        if source
            .bytes
            .split_inclusive(|&b| b == b'\n')
            .nth(200_000)
            .is_some()
        {
            return Err("This IBIS library exceeds 200,000 lines.".into());
        }
        let devices = DeviceLibrary::read(&source.bytes).map_err(|why| why.to_string())?;
        let lib = devices.library();
        let pins: usize = lib.components.iter().map(|c| c.pins.len()).sum();
        let choices: usize = lib.selectors.iter().map(|s| s.choices.len()).sum();
        if pins == 0 || lib.models.is_empty() {
            return Err("The IBIS file needs at least one component pin and model.".into());
        }
        if lib.components.len() > 1024
            || pins > 32_768
            || lib.models.len() > 8192
            || lib.selectors.len() > 8192
            || choices > 32_768
        {
            return Err("Too many components, pins or model choices for the IBIS dialog.".into());
        }
        Ok(Self { source, devices })
    }

    fn draft(&self, token: String) -> Draft {
        let lib = self.devices.library();
        Draft {
            token,
            file: self
                .source
                .path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            components: lib
                .components
                .iter()
                .filter(|c| !c.pins.is_empty())
                .map(|c| Component {
                    name: c.name.clone(),
                    pins: c
                        .pins
                        .iter()
                        .map(|p| Pin {
                            number: p.name.clone(),
                            signal: p.signal.clone(),
                            model: p.model.clone(),
                        })
                        .collect(),
                })
                .collect(),
            selectors: lib
                .selectors
                .iter()
                .map(|s| Selector {
                    name: s.name.clone(),
                    choices: s.choices.clone(),
                })
                .collect(),
            models: lib
                .models
                .iter()
                .map(|m| (m.name.clone(), m.model_type.clone()))
                .collect(),
        }
    }

    fn device(&self, spec: &Selection) -> Result<Device<'_>, String> {
        let corner = match spec.corner {
            Process::Typical => Corner::Typical,
            Process::Minimum => Corner::Minimum,
            Process::Maximum => Corner::Maximum,
        };
        // The kind comes from the resolved pin, never a webview claim.
        let component = spec.component.as_str();
        let pin = spec.pin.as_str();
        let choice = Some(spec.model.as_str());
        let selected = self
            .devices
            .library()
            .select_pin(component, pin, choice, corner)
            .map_err(|why| why.to_string())?;
        let kind = selected.model.model_type.as_str();
        match kind.to_ascii_lowercase().as_str() {
            "input" => self
                .devices
                .receiver(component, pin, choice, corner)
                .map(Device::Input),
            "output" | "3-state" | "i/o" => self
                .devices
                .driver(component, pin, choice, corner)
                .map(Device::Driver),
            "terminator" => self
                .devices
                .terminator(component, pin, choice, corner)
                .map(Device::Terminator),
            _ => return Err(format!("Unsupported IBIS Model_type '{kind}'.")),
        }
        .map_err(|why| format!("IBIS {kind} model {}: {why}", spec.model))
    }

    fn body(&self, spec: &Selection) -> Result<Document, String> {
        self.source.verify()?;
        let device = self.device(spec)?;
        let name = display_name(device.pin());
        // Keep different pin loads and corners distinct even for equal model names.
        let mut hash = DefaultHasher::new();
        name.hash(&mut hash);
        self.source.bytes.hash(&mut hash);
        spec.component.hash(&mut hash);
        spec.pin.hash(&mut hash);
        spec.model.hash(&mut hash);
        let model = format!("IBIS_{:016X}", hash.finish());
        let deck = match &device {
            Device::Input(rx) => receiver_deck(rx, &model),
            Device::Driver(tx) => driver_deck(tx, &model),
            Device::Terminator(term) => terminator_deck(term, &model),
        }
        .map_err(|why| device.deck_error(&why))?
        .render();
        let mut signatures = Subcircuits
            .import(deck.as_bytes())
            .map_err(|e| e.to_string())?;
        let sig = signatures
            .pop()
            .filter(|s| s.name == model && signatures.is_empty())
            .ok_or("Invalid IBIS model interface.")?;
        let pins = sig
            .terminals
            .iter()
            .enumerate()
            .map(|(terminal, pin)| PinBinding {
                name: pin.clone(),
                terminal,
            })
            .collect();
        let interface = Interface {
            name,
            source: Source::Spice {
                link: None,
                library: self.source.path.clone(),
                model,
                defaults: String::new(),
                embedded: Some(deck.into()),
            },
            terminals: sig.terminals,
            pins,
            library: None,
            device: None,
            layout: None,
        };
        Document::default()
            .with_macro_interface(interface)
            .map_err(str::to_owned)
    }
}

fn display_name(identity: &SelectedPin<'_>) -> String {
    let clean = |name: &str| {
        name.chars()
            .take(32)
            .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
            .collect::<String>()
    };
    format!(
        "{}_P{}_{}_{:?}",
        clean(&identity.component.name),
        clean(&identity.pin.name),
        clean(&identity.model.name),
        identity.corner
    )
}

impl Editor {
    pub(crate) fn start_ibis(
        &mut self,
        Origin(context): Origin,
        file: Loaded,
    ) -> Result<Draft, String> {
        if !context.is_current(self) {
            return Err(STALE.into());
        }
        let token = format!("ibis-{}", NEXT.fetch_add(1, Ordering::Relaxed));
        let draft = file.draft(token.clone());
        self.wizard = Some(Session {
            token,
            context,
            stage: Stage::Ibis(Box::new(file)),
        });
        Ok(draft)
    }

    fn ibis_source(&self, spec: &Selection) -> Result<&Loaded, String> {
        let Stage::Ibis(file) = &self.wizard_for(&spec.token)?.stage else {
            return Err(STALE.into());
        };
        Ok(file)
    }

    pub(crate) fn inspect_ibis(&self, spec: &Selection) -> Result<Details, String> {
        let device = self.ibis_source(spec)?.device(spec)?;
        // The measured load may be incompatible with the selected I/V curves.
        // Validate calibration before offering placement.
        if let Device::Driver(tx) = &device {
            driver_deck(tx, "Preview").map_err(|why| device.deck_error(&why))?;
        }
        Ok(device.details())
    }

    pub(crate) fn stage_ibis(&mut self, spec: &Selection) -> Result<ModelPreview, String> {
        let body = self.ibis_source(spec)?.body(spec)?;
        let preview = self.preview_macro_body(body.clone())?;
        self.wizard.as_mut().ok_or(STALE)?.stage = Stage::Placement {
            body: Box::new(body),
            check: None,
        };
        Ok(preview)
    }
}

#[cfg(test)]
mod placement_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tiara_circuit::schematic_document::Point;

    fn start(editor: &mut Editor, path: &Path) -> Result<Selection, String> {
        let ctx = editor.wizard_context(&editor.interactive_owner())?;
        let draft = editor.start_ibis(ctx, Loaded::read(path)?)?;
        Ok(Selection {
            token: draft.token,
            component: "Monitor".into(),
            pin: "3".into(),
            model: "LowRange".into(),
            corner: Process::Minimum,
        })
    }

    #[test]
    fn embedded_input_survives_reload_without_the_library() -> Result<(), Box<dyn std::error::Error>>
    {
        let dir = std::env::temp_dir();
        let file = dir.join(format!("tiara-load-{}.ibs", std::process::id()));
        let dest = file.with_extension("tsm");
        let source = Path::new(env!("TIARA_TEST_FIXTURES")).join("IBIS/monitor.ibs");
        fs::copy(source, &file)?;
        let mut editor = Editor::default();
        let spec = start(&mut editor, &file)?;
        let detail = editor.inspect_ibis(&spec)?;
        assert_eq!(detail.power, Some(2.25));
        assert!((detail.die_capacitance - 3.25e-12).abs() < 1e-24);
        let preview = editor.stage_ibis(&spec)?;
        assert_eq!(preview.part.pins.len(), 3);
        assert!(editor.sheet.document().parts().is_empty());
        fs::remove_file(&file)?;
        let at = Point::new(-8, 7);
        let placed = editor.place_wizard(&spec.token, at)?;
        let id = placed.parts[0].id;
        assert_eq!(placed.parts[0].at, at);
        let body = editor
            .sheet
            .document()
            .macro_body(id)
            .ok_or("missing receiver")?
            .clone();
        let interface = body.macro_interface().ok_or("missing interface")?;
        assert_eq!(interface.terminals, ["SIG", "LO", "HI"]);
        assert!(interface.name.contains("LowRange_Minimum"));
        assert!(
            matches!(&interface.source,Source::Spice{embedded:Some(text),..} if text.contains("Bpwr") && text.contains("Bgnd"))
        );
        editor.save(&dest)?;
        editor.sheet.undo();
        assert!(editor.sheet.document().parts().is_empty());
        let mut fresh = Editor::default();
        fresh.open(&dest)?;
        assert_eq!(fresh.sheet.document().macro_body(id), Some(&body));
        fs::remove_file(dest)?;
        Ok(())
    }

    #[test]
    fn two_placed_receivers_solve_after_reload_without_the_library()
    -> Result<(), Box<dyn std::error::Error>> {
        use tiara_circuit::schematic_document::{Pin, WireKind};
        let file = std::env::temp_dir().join(format!("tiara-pair-{}.ibs", std::process::id()));
        let dest = file.with_extension("tsm");
        let fixture = Path::new(env!("TIARA_TEST_FIXTURES")).join("IBIS/clamps.ibs");
        fs::copy(fixture, &file)?;
        let mut editor = Editor::default();
        let ground = Point::new(-40, 0);
        editor
            .sheet
            .draw_wire(ground, ground.moved(2, 0), WireKind::Wire);
        editor
            .sheet
            .place_pinned("GND", ground, vec![Pin::new("0", Point::default())]);
        for (number, x, drive) in [("1", 0, "DC -0.61 AC 1"), ("2", 40, "DC 4.0104 AC 1")] {
            let ctx = editor.wizard_context(&editor.interactive_owner())?;
            let draft = editor.start_ibis(ctx, Loaded::read(&file)?)?;
            let spec = Selection {
                token: draft.token,
                component: "Pair".into(),
                pin: number.into(),
                model: "Load".into(),
                corner: Process::Typical,
            };
            editor.stage_ibis(&spec)?;
            editor.place_wizard(&spec.token, Point::new(x, 0))?;
            let part = editor
                .sheet
                .document()
                .parts()
                .last()
                .ok_or("missing receiver")?;
            let positions: Vec<_> = part
                .pin_places()
                .into_iter()
                .map(|(name, at)| (name.to_owned(), at))
                .collect();
            for (name, at) in positions {
                let value = match name.as_str() {
                    "SIG" => drive,
                    "LO" => "DC 0.2 AC 0",
                    "HI" => "DC 3.3 AC 0",
                    _ => return Err("unexpected pin".into()),
                };
                editor.sheet.draw_wire(at, at.moved(1, 0), WireKind::Wire);
                editor.sheet.place_pinned_with_value(
                    "V",
                    Point::default(),
                    vec![Pin::new("+", at), Pin::new("-", ground)],
                    value,
                );
            }
        }
        let deck = editor.netlist();
        assert_eq!(deck.matches("I=pwl(").count(), 4);
        editor.save(&dest)?;
        fs::remove_file(file)?;
        let mut fresh = Editor::default();
        fresh.open(&dest)?;
        fs::remove_file(dest)?;
        assert_eq!(fresh.netlist(), deck);
        let point = fresh.operating_point()?;
        // Rpin 2 Ω gives (-0.61 + 0.55)/2 through the low clamp.
        // Rpin 0.5 Ω gives (4.0104 - 4)/0.5 through the high clamp.
        for (name, current) in [
            ("I(V1)", 0.03),
            ("I(V2)", -0.03),
            ("I(V4)", -0.0208),
            ("I(V6)", 0.0208),
        ] {
            let row = point
                .lines()
                .find(|line| line.starts_with(name))
                .ok_or("no current")?;
            let actual = row
                .split_whitespace()
                .nth(1)
                .ok_or("missing value")?
                .parse::<f64>()?;
            assert!((actual - current).abs() < 1e-8, "{point}");
        }
        check_ac_pair(&mut fresh)?;
        check_transient_pair(&mut fresh)
    }

    fn check_transient_pair(editor: &mut Editor) -> Result<(), Box<dyn std::error::Error>> {
        use crate::editor::analysis::AnalysisRequest;
        use tiara_simulation::analysis_request::TransientSettings;

        for (name, peak) in [("V1", "-0.61"), ("V4", "4.0104")] {
            let id = editor.sheet.part_called(name).ok_or("missing source")?;
            editor.sheet.set_value(
                id,
                format!("PWL(0 1.65 5n 1.65 15n {peak} 30n {peak} 40n 1.65 50n 1.65)"),
            );
        }
        let request = AnalysisRequest::Transient {
            settings: TransientSettings {
                end_display: "50n".into(),
                ..Default::default()
            },
        };
        let run = editor
            .prepare_analysis(request.clone())?
            .execute_with_fallback(|_, why| Err(why.to_owned()))?;
        assert_eq!(run.engine, "Built-in solver");
        assert_eq!(run.domain, "time");
        assert_eq!(run.table.rows.len(), 1001);
        let current = |name: &str| {
            run.table
                .columns
                .iter()
                .position(|key| key == name)
                .ok_or("missing branch")
        };
        let lo = current("I(V1)")?;
        let hi = current("I(V4)")?;
        let mid = &run.table.rows[500];
        assert!((mid[0] - 25e-9).abs() < 1e-18);
        // Both package inductors have settled. The local die currents are
        // 80 mS * (-0.75 V) + 30 mA and 64 mS * 0.7 V - 24 mA.
        for (i, expected) in [(lo, 0.030), (hi, -0.0208)] {
            assert!(run.table.rows[0][i].abs() < 1e-10);
            assert!((mid[i] - expected).abs() < 1e-9);
        }
        assert!(run.table.rows[200][lo] > 0. && run.table.rows[200][hi] < 0.);
        assert!(run.table.rows[700][lo] < 0. && run.table.rows[700][hi] > 0.);
        check_capped_pair(editor)?;
        let invalid = editor.sheet.part_called("V1").ok_or("no signal")?;
        editor.sheet.set_value(invalid, "PWL(0 1.65 20n -50)");
        let failure = editor
            .prepare_analysis(request)?
            .execute_with_fallback(|_, _| panic!("outside clamp data must not fall through"))
            .unwrap_err();
        assert!(
            failure.contains("outside measured") && failure.contains("t="),
            "{failure}"
        );
        Ok(())
    }

    fn check_capped_pair(editor: &mut Editor) -> Result<(), Box<dyn std::error::Error>> {
        use crate::editor::analysis::AnalysisRequest;
        use tiara_circuit::schematic_file::{TransientIntegration, TransientIntegrationMethod};
        use tiara_circuit::spice_netlist::{self, TransientInitialState};
        use tiara_simulation::analysis_request::TransientSettings;

        let integration = Some(TransientIntegration {
            method: TransientIntegrationMethod::Trapezoidal,
            order: 2,
        });
        let request = AnalysisRequest::Transient {
            settings: TransientSettings {
                end_display: "50n".into(),
                max_step: Some("5p".into()),
                integration,
                ..Default::default()
            },
        };
        let run = editor
            .prepare_analysis(request)?
            .execute_with_fallback(|_, why| Err(why.to_owned()))?;
        assert_eq!(run.table.rows.len(), 1001);

        // A 50 ps display grid should sample every tenth point of a full
        // 5 ps solve, including the ramps and clamp transitions.
        let deck = spice_netlist::of(editor.sheet.document(), "Fine receiver grid");
        let fine = tiara_simulation::dc_solver::transient_with_integration(
            &deck,
            5e-12,
            50e-9,
            TransientInitialState::OperatingPoint,
            integration,
        )?;
        assert_eq!(fine.rows.len(), 10_001);
        for name in ["I(V1)", "I(V4)"] {
            let displayed = run
                .table
                .columns
                .iter()
                .position(|key| key == name)
                .ok_or("missing displayed branch")?;
            let reference = fine
                .columns
                .iter()
                .position(|key| key == name)
                .ok_or("missing reference branch")?;
            for (row, expected) in run.table.rows.iter().zip(fine.rows.iter().step_by(10)) {
                assert!((row[0] - expected[0]).abs() < 1e-18);
                assert!(
                    (row[displayed] - expected[reference]).abs() < 1e-9,
                    "{name} at {} s",
                    row[0]
                );
            }
        }
        Ok(())
    }

    fn check_ac_pair(editor: &mut Editor) -> Result<(), Box<dyn std::error::Error>> {
        use crate::editor::analysis::AnalysisRequest;
        use tiara_core::editor_settings::AcBaseFunction;
        use tiara_simulation::analysis_request::{AcTransferSettings, Spacing};

        let request = AnalysisRequest::AcNodal {
            frequency: "10meg".into(),
        };
        let prepared = editor
            .prepare_analysis(request.clone())?
            .with_ac_base_function(AcBaseFunction::Cosine);
        let point = prepared.execute_with_fallback(|_, why| Err(why.to_owned()))?;
        assert_eq!(point.engine, "Built-in solver");
        // I(Vsignal) = -[s*Cpin + 1/(R+s*L + 1/(g+s*Cdie))].
        let omega = std::f64::consts::TAU * 1e7;
        for (name, r, g) in [("V1", 2., 0.08_f64), ("V4", 0.5, 0.064)] {
            let b = omega * 4e-12;
            let d = g.mul_add(g, b * b);
            let re = r + g / d;
            let im = omega.mul_add(4e-9, -b / d);
            let norm = re.mul_add(re, im * im);
            let &(real, imag) = point.nodal.currents.get(name).ok_or("missing current")?;
            assert!((real + re / norm).abs() < 1e-11, "{name}: {real}");
            assert!(
                omega.mul_add(2e-12, imag - im / norm).abs() < 1e-11,
                "{name}: {imag}"
            );
        }
        let sweep = AnalysisRequest::AcTransfer {
            settings: AcTransferSettings {
                start_frequency: "1meg".into(),
                end_frequency: "10meg".into(),
                points: "10".into(),
                sweep_type: Spacing::Linear,
                ..Default::default()
            },
        };
        let plot = editor
            .prepare_analysis(sweep.clone())?
            .execute_with_fallback(|_, why| Err(why.to_owned()))?;
        assert_eq!(plot.table.rows.len(), 10);
        assert!(plot.plots.is_some_and(|p| !p.is_empty()));
        let sig = editor.sheet.part_called("V1").ok_or("no signal")?;
        // At -0.3 V die bias the two ground clamp slopes differ.
        editor.sheet.set_value(sig, "DC -0.32 AC 1");
        for analysis in [request, sweep] {
            let error = editor
                .prepare_analysis(analysis)?
                .execute_with_fallback(|_, _| panic!("ambiguous AC must not fall through"))
                .unwrap_err();
            assert!(error.contains("breakpoint"), "{error}");
        }
        editor.sheet.set_value(sig, "DC -50 AC 1");
        let failure = editor
            .prepare_analysis(AnalysisRequest::OperatingPoint)?
            .execute_with_fallback(|_, _| panic!("outside the measured domain"))
            .unwrap_err();
        assert!(failure.contains("outside measured"), "{failure}");
        Ok(())
    }

    #[test]
    fn stale_selections_and_unsupported_devices_cannot_stage()
    -> Result<(), Box<dyn std::error::Error>> {
        let file =
            std::env::temp_dir().join(format!("tiara-ibis-stale-{}.ibs", std::process::id()));
        let source = Path::new(env!("TIARA_TEST_FIXTURES")).join("IBIS/monitor.ibs");
        fs::copy(source, &file)?;
        let mut editor = Editor::default();
        let first = start(&mut editor, &file)?;
        let mut spec = start(&mut editor, &file)?;
        assert!(editor.stage_ibis(&first).is_err());
        editor.discard_wizard(&first.token);
        assert!(Editor::default().inspect_ibis(&spec).is_err());
        spec.model = "ResetIn".into();
        assert!(editor.stage_ibis(&spec).is_err());
        spec.model = "HighRange".into();
        assert_eq!(editor.inspect_ibis(&spec)?.power, Some(3.75));
        editor.discard_wizard(&spec.token);
        assert!(editor.stage_ibis(&spec).is_err());
        let spec = start(&mut editor, &file)?;
        editor.sheet.place("R", Point::default());
        assert!(editor.stage_ibis(&spec).is_err());
        let spec = start(&mut editor, &file)?;
        fs::write(&file, b"changed")?;
        assert!(
            editor
                .stage_ibis(&spec)
                .is_err_and(|e| e.contains("changed"))
        );
        assert_eq!(editor.sheet.document().parts().len(), 1);
        fs::remove_file(file)?;
        Ok(())
    }
}
