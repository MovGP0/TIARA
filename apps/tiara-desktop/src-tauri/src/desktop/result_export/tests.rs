use super::{Export, Target};
use crate::{AnalysisRequest, ResultPageAction, Workspace};
use std::fs;
use tauri::async_runtime::block_on;
use tiara_format_ports::Import;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn csd_import_select_export_reopen_and_reject_stale_files() -> TestResult {
    use tiara_formats::csd::{Data, Sweep, Trace, Unit, decode, encode};
    let data = Data {
        title: "Supply".into(),
        sweep: Sweep::Time,
        x: vec![0., 0.125, 0.25],
        traces: vec![
            Trace {
                name: "V(out)".into(),
                unit: Unit::Volt,
                values: vec![0., 2.5, 5.],
            },
            Trace {
                name: "I(V1)".into(),
                unit: Unit::Ampere,
                values: vec![0., -0.0025, -0.005],
            },
        ],
    };
    let directory = tempfile::tempdir()?;
    let source = directory.path().join("source.CSD");
    let target = directory.path().join("branch.csd");
    fs::write(&source, encode(&data)?)?;
    let mut workspace = Workspace::default();
    let editor = workspace.active_mut();
    let (owner, pages) = editor.prepare_result_archive().read(source.clone())?;
    let status = editor.finish_result_archive(&owner, pages)?;
    let run = status.result.ok_or("Missing imported result")?;
    let export = Export {
        id: run.id,
        name: status.pages.last().ok_or("Missing page")?.name.clone(),
        sample_revision: run.sample_revision,
        plot: 0,
        target: Target::Diagram,
    };
    let capture = editor.capture_csd(&export.id)?;
    let bytes = crate::editor::export_csd(&capture, &export.name, 0, &[1])?;
    assert!(
        super::save_csd(
            &export,
            &mut workspace,
            source.with_extension("tsc"),
            bytes.clone()
        )
        .is_err()
    );
    super::save_csd(&export, &mut workspace, target.clone(), bytes.clone())?;
    let reopened = decode(&fs::read(&target)?)?;
    assert_eq!(reopened.x, data.x);
    assert_eq!(reopened.traces, &data.traces[1..]);
    workspace
        .active_mut()
        .change_result_page(ResultPageAction::Rename {
            name: "Changed".into(),
        })?;
    fs::write(&target, "keep")?;
    assert!(super::save_csd(&export, &mut workspace, target.clone(), bytes).is_err());
    assert_eq!(fs::read(target)?, b"keep");
    assert_eq!(fs::read(source)?, encode(&data)?);
    Ok(())
}

fn page(target: Target) -> Result<(Workspace, Export), String> {
    let mut workspace = Workspace::default();
    workspace.new_document(true);
    let editor = workspace.active_mut();
    let request = editor.prepare_analysis(AnalysisRequest::OperatingPoint)?;
    let run = editor.finish_analysis(&request, request.execute()?)?;
    let name = editor
        .analysis_status()
        .pages
        .pop()
        .ok_or("Missing page")?
        .name;
    Ok((
        workspace,
        Export {
            id: run.id,
            name,
            sample_revision: run.sample_revision,
            plot: 0,
            target,
        },
    ))
}

#[test]
fn result_export_cancellation_and_changed_owner_preserve_existing_files() -> TestResult {
    let (mut workspace, export) = page(Target::Diagram)?;
    let dir = tempfile::tempdir()?;
    let path = dir.path().join("tcurve.TXT");
    let bytes = "Time [s]\tµA\r\n0.25\t2\r\n".as_bytes();
    fs::write(&path, "original")?;
    export.validate(workspace.active_mut())?;
    assert!(block_on(export.prepare(None, bytes))?.is_none());
    assert!(block_on(export.prepare(Some(path.with_extension("tsc")), bytes)).is_err());
    assert_eq!(fs::read(&path)?, b"original");
    let output = block_on(export.prepare(Some(path.clone()), bytes))?.ok_or("No output")?;
    export.save(&mut workspace, &output)?;
    assert_eq!(fs::read(&path)?, bytes);
    workspace
        .active_mut()
        .change_result_page(ResultPageAction::Rename {
            name: "Changed".into(),
        })?;
    fs::write(&path, "replaced")?;
    assert!(export.save(&mut workspace, &output).is_err());
    assert_eq!(fs::read(&path)?, b"replaced");
    Ok(())
}

#[test]
fn result_export_decodes_only_complete_frames_and_preserves_sample_bytes() -> TestResult {
    let header = br#"{"id":"test","name":"C","plot":0,"target":"curve"}"#;
    let frame = [
        &u32::try_from(header.len())?.to_le_bytes()[..],
        header,
        b"x\ty\r\n0\t1\r\n",
    ]
    .concat();
    for end in 0..=4 + header.len() {
        assert!(Export::decode(&frame[..end]).is_err());
    }
    let (export, data) = Export::decode(&frame)?;
    assert!(matches!(export.target, Target::Curve));
    assert_eq!(data, b"x\ty\r\n0\t1\r\n");
    Ok(())
}

#[test]
fn result_export_picture_uses_one_pixel_per_unit_and_never_resizes_the_stack() -> TestResult {
    let (mut workspace, export) = page(Target::Picture)?;
    let dir = tempfile::tempdir()?;
    let pixels = [21, 107, 86, 255].repeat(32 * 2100);
    let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="2100"><rect width="32" height="2100" fill="#156b56"/></svg>"##;
    let data = [
        &32u32.to_le_bytes()[..],
        &2100u32.to_le_bytes(),
        &pixels,
        svg,
    ]
    .concat();
    assert!(block_on(export.prepare(None, &data))?.is_none());
    for ext in ["png", "bmp", "gif", "jpg", "emf"] {
        let path = dir.path().join(format!("tinadiag.{ext}"));
        let output = block_on(export.prepare(Some(path.clone()), &data))?.ok_or("No picture")?;
        export.save(&mut workspace, &output)?;
        let bytes = fs::read(&path)?;
        let raster = match ext {
            "png" => tiara_format_png::Png.import(&bytes)?,
            "bmp" => tiara_format_bmp::Bmp.import(&bytes)?,
            "gif" => tiara_format_gif::Gif.import(&bytes)?,
            "jpg" => tiara_format_jpeg::Jpeg.import(&bytes)?,
            _ => {
                let picture = tiara_format_emf::Metafile::parse(&bytes)?;
                assert_eq!(picture.records().any(|r| r.kind == 81), !cfg!(windows));
                continue;
            }
        };
        assert_eq!((raster.width(), raster.height()), (32, 2100));
        assert!(
            raster
                .rgba()
                .iter()
                .zip(&pixels)
                .all(|(a, b)| a.abs_diff(*b) <= 3)
        );
    }
    Ok(())
}
