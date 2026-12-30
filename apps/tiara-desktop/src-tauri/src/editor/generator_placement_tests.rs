use super::{AnalysisRequest, Edit, Editor, editor_tests::test_file};
use tiara_circuit::{
    component_registry::{Entry, Source},
    schematic_document::Point,
    schematic_file::{GeneratorSignal, GeneratorSignalKind},
    spice_netlist::node_at,
    symbol_library::SymbolLibrary,
};
use tiara_simulation::analysis_request::{StartingPoint, TransientSettings};

fn generator_button(kind: &str) -> Entry {
    let (id, code) = if kind == "VG" {
        ("id_component_voltage_generator", 16)
    } else {
        ("id_component_current_generator", 15)
    };
    Entry {
        id: id.into(),
        code,
        handler: "TestSource".into(),
        source: Source::Library("Fixture.dll".into()),
        icon: 0,
        icon_path: String::new(),
    }
}

fn solve_load(editor: &mut Editor, goal: f64) -> Result<(), String> {
    let node = node_at(editor.sheet.document(), Point::new(10, 25)).ok_or("Missing load node")?;
    let request = AnalysisRequest::Transient {
        settings: TransientSettings {
            start_display: "0".into(),
            end_display: "2m".into(),
            starting_point: StartingPoint::ZeroInitialValues,
            ..TransientSettings::default()
        },
    };
    let prepared = editor.prepare_analysis(request)?;
    let result = editor.finish_analysis(&prepared, prepared.execute()?)?;
    assert_eq!(result.engine, "Built-in solver");
    let col = result
        .table
        .columns
        .iter()
        .position(|name| name == &format!("V({node})"))
        .ok_or_else(|| format!("No load voltage in {:?}", result.table.columns))?;
    for (time, volts) in [(0.0005_f64, 0.0), (0.0015, goal)] {
        let row = result
            .table
            .rows
            .iter()
            .min_by(|a, b| (a[0] - time).abs().total_cmp(&(b[0] - time).abs()))
            .ok_or("No transient samples")?;
        assert!((row[0] - time).abs() < 0.0004);
        assert!(
            (row[col] - volts).abs() < 1e-6,
            "t={}, expected {volts} V, got {}",
            row[0],
            row[col]
        );
    }
    Ok(())
}

#[test]
fn native_generator_placement_runs_edited_steps_before_and_after_first_save() -> Result<(), String>
{
    for (kind, tag, amplitude, goal) in [
        ("VG", 0x211, "2.5", 2.5),
        ("IG", 0x210, "2m", -0.002 * 1000.0),
    ] {
        for registry in [false, true] {
            let path = test_file(&format!("generator-{kind}-{registry}.tsc"))
                .map_err(|why| why.to_string())?;
            let mut workspace = crate::Workspace::default();
            workspace.new_native_document(None)?;
            let editor = workspace.active_mut();
            editor.symbols = SymbolLibrary::at(None);
            let at = Point::new(10, 10);
            let placed = if registry {
                editor.place_component(&generator_button(kind), at)?
            } else {
                editor.edit(Edit::Place {
                    kind: kind.into(),
                    at,
                })?
            };
            let generator = &placed.parts[0];
            assert_eq!(generator.kind, kind);
            assert_eq!(
                generator.pin_places(),
                [("+", at), ("-", Point::new(15, 10))]
            );
            assert_eq!(
                editor.sheet.document().native_component_class(generator.id),
                Some(tag)
            );
            let id = generator.id.number();
            editor.edit(Edit::Select { id: Some(id) })?;
            let rotated = editor.edit(Edit::Rotate {})?;
            assert_ne!(rotated.parts[0].rotation, generator.rotation);
            let restored = editor.edit(Edit::Undo {})?;
            assert_eq!(restored.parts[0].pin_places(), generator.pin_places());
            let dialog = editor.component_properties(id)?;
            assert_eq!(
                dialog.generator_signal,
                Some(GeneratorSignal {
                    kind: GeneratorSignalKind::UnitStep,
                    values: vec!["1".into(), "0".into()]
                })
            );
            let signal = GeneratorSignal {
                kind: GeneratorSignalKind::UnitStep,
                values: vec![amplitude.into(), "1m".into()],
            };
            editor.apply_component_properties_with_signal(
                &dialog.session,
                generator.label.clone(),
                "0".into(),
                Some(&signal),
            )?;
            editor.edit(Edit::Place {
                kind: "R".into(),
                at: Point::new(10, 25),
            })?;
            editor.edit(Edit::Place {
                kind: "GND".into(),
                at: Point::new(30, 25),
            })?;
            editor.edit(Edit::Wire {
                from: Point::new(15, 25),
                to: Point::new(30, 25),
            })?;
            for x in [10, 15] {
                editor.edit(Edit::Wire {
                    from: Point::new(x, 10),
                    to: Point::new(x, 25),
                })?;
            }
            solve_load(editor, goal)?;
            editor.save(&path)?;
            let mut reopened = Editor {
                symbols: SymbolLibrary::at(None),
                ..Editor::default()
            };
            let snapshot = reopened.open(&path)?;
            std::fs::remove_file(path).map_err(|why| why.to_string())?;
            let saved = &snapshot.parts[0];
            assert_eq!(saved.pin_places(), generator.pin_places());
            assert_eq!(
                reopened.sheet.document().native_component_class(saved.id),
                Some(tag)
            );
            assert_eq!(
                reopened.sheet.document().parts()[0].native_generator_signal(),
                Some(signal)
            );
            solve_load(&mut reopened, goal)?;
        }
    }
    Ok(())
}

#[test]
fn native_generator_placement_rejects_mismatched_registry_code_or_non_dll() -> Result<(), String> {
    let mut workspace = crate::Workspace::default();
    workspace.new_native_document(None)?;
    let editor = workspace.active_mut();
    let mut wrong = generator_button("VG");
    wrong.code = 15;
    assert!(editor.place_component(&wrong, Point::new(1, 1)).is_err());
    wrong.code = 16;
    wrong.source = Source::Library("Test.tsm".into());
    assert!(editor.place_component(&wrong, Point::new(1, 1)).is_err());
    assert!(editor.sheet.document().parts().is_empty());
    assert!(!editor.is_modified());
    Ok(())
}
