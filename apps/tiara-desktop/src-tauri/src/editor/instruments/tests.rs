use super::*;
use crate::{ComponentLibrary, Workspace};
use tiara_circuit::schematic_document::{Id, Point};
use tiara_simulation::instrument::{DcElement, Sample};

mod impedance;
#[cfg(feature = "ipc-tests")]
mod ipc;

#[test]
fn worker_batch_is_atomic_when_a_device_is_reconfigured() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    let session = setup(&mut editor, InstrumentMode::Transient)?;
    let wire = output(&editor)?;
    let id = editor.add_instrument(session, &[meter(wire)])?;
    let ticks = [0, 100, 300, 500];
    let pending = editor.prepare_instrument_batch(session, &ticks)?.execute();
    let reversed = InstrumentChannel {
        number: 0,
        port: InstrumentPort::Voltage([Terminal::Ground, Terminal::Wire(wire)]),
    };
    editor.update_instrument(session, id, &[reversed])?;
    assert!(editor.finish_instrument_batch(session, pending).is_err());
    let reply = editor.prepare_instrument_batch(session, &ticks)?.execute();
    let frames = editor.finish_instrument_batch(session, reply)?;
    assert_eq!(frames.len(), ticks.len());
    for (frame, tick) in frames.iter().zip(ticks) {
        assert_eq!(frame.at_ps(), tick);
        assert_eq!(reading(frame, id), Some(Sample::Volts(-5.0)));
    }
    assert!(
        editor
            .prepare_instrument_batch(session, &[400, 600])
            .is_err()
    );
    Ok(())
}

fn setup(editor: &mut Editor, mode: InstrumentMode) -> Result<InstrumentSession, String> {
    let job = editor.prepare_instruments(mode, &ComponentLibrary::at(None))?;
    editor.finish_instruments(job.execute())
}

fn output(editor: &Editor) -> Result<Id, String> {
    editor
        .sheet
        .document()
        .wires()
        .iter()
        .find(|wire| wire.from == Point::new(31, 12))
        .map(|wire| wire.id)
        .ok_or_else(|| "Missing divider wire".into())
}

fn meter(wire: Id) -> InstrumentChannel {
    InstrumentChannel {
        number: 0,
        port: InstrumentPort::Voltage([Terminal::Wire(wire), Terminal::Ground]),
    }
}

fn reading(frame: &Frame, instrument: InstrumentId) -> Option<Sample> {
    frame.sample(ChannelId {
        instrument,
        channel: 0,
    })
}

#[test]
fn identical_meters_on_two_tabs_receive_only_their_own_results() -> Result<(), String> {
    let mut workspace = Workspace::default();
    let first = workspace.new_document(true).document_id;
    let editor = workspace.active_mut();
    let session = setup(editor, InstrumentMode::Dc)?;
    let wire = output(editor)?;
    let a = editor.add_instrument(session, &[meter(wire)])?;
    let b = editor.add_instrument(session, &[meter(wire)])?;
    assert_ne!(a, b);
    let job = editor.prepare_instrument_tick(session, 0)?;

    let second = workspace.new_document(true).document_id;
    let editor = workspace.active_mut();
    let other = setup(editor, InstrumentMode::Transient)?;
    let other_wire = output(editor)?;
    let c = editor.add_instrument(other, &[meter(other_wire)])?;
    assert!(
        editor
            .update_instrument(other, a, &[meter(other_wire)])
            .is_err()
    );
    let other_job = editor.prepare_instrument_tick(other, 50)?;
    let frame = workspace
        .instrument_editor(session)?
        .finish_instrument_tick(session, job.execute())?;
    for meter in [a, b] {
        assert_eq!(reading(frame, meter), Some(Sample::Volts(5.0)));
    }
    assert_eq!(reading(frame, c), None);
    assert_eq!(workspace.snapshot().document_id, second);
    workspace.activate(&first)?;
    let frame = workspace
        .instrument_editor(other)?
        .finish_instrument_tick(other, other_job.execute())?;
    assert_eq!(reading(frame, c), Some(Sample::Volts(5.0)));
    assert_eq!(reading(frame, a), None);
    assert_eq!(workspace.snapshot().document_id, first);
    let close = workspace.prepare_close();
    workspace.finish_close(&close, true)?;
    assert!(workspace.instrument_editor(session).is_err());
    workspace
        .instrument_editor(other)?
        .stop_instruments(other)?;
    Ok(())
}

#[test]
fn removing_a_load_cancels_the_pending_frame_and_keeps_the_meter() -> Result<(), String> {
    let mut editor = Editor::default();
    editor.example();
    let session = setup(&mut editor, InstrumentMode::Dc)?;
    let wire = output(&editor)?;
    let device = editor.add_instrument(session, &[meter(wire)])?;
    let load = editor.add_instrument(
        session,
        &[InstrumentChannel {
            number: 0,
            port: InstrumentPort::Drive(
                [Terminal::Wire(wire), Terminal::Ground],
                DcElement::Ohms(1000.0),
            ),
        }],
    )?;
    let reply = editor.prepare_instrument_tick(session, 0)?.execute();
    let frame = editor.finish_instrument_tick(session, reply)?;
    let Some(Sample::Volts(v)) = reading(frame, device) else {
        return Err("Missing meter".into());
    };
    assert!((v - 10.0 / 3.0).abs() < 1e-10);
    let pending = editor.prepare_instrument_tick(session, 1)?.execute();
    let short = InstrumentChannel {
        number: 0,
        port: InstrumentPort::Drive(
            [Terminal::Wire(wire), Terminal::Wire(wire)],
            DcElement::Volts(1.0),
        ),
    };
    assert!(editor.update_instrument(session, device, &[short]).is_err());
    editor.remove_instrument(session, load)?;
    assert!(editor.finish_instrument_tick(session, pending).is_err());
    assert!(
        editor
            .update_instrument(session, device, &[meter(Id::none())])
            .is_err()
    );
    assert!(
        editor
            .update_instrument(session, device, &[meter(wire), meter(wire)])
            .is_err()
    );
    let reply = editor.prepare_instrument_tick(session, 1)?.execute();
    let frame = editor.finish_instrument_tick(session, reply)?;
    assert_eq!(reading(frame, device), Some(Sample::Volts(5.0)));
    assert_eq!(reading(frame, load), None);
    editor.update_instrument(session, device, &[])?;
    assert!(editor.prepare_instrument_tick(session, 2).is_err());
    Ok(())
}

#[test]
fn edits_scope_changes_replacement_and_stale_stop_cannot_retarget_a_session() -> Result<(), String>
{
    let mut editor = Editor::default();
    editor.example();
    let old = editor.prepare_instruments(InstrumentMode::Dc, &ComponentLibrary::at(None))?;
    let session = setup(&mut editor, InstrumentMode::Dc)?;
    assert!(editor.stop_instruments(old.session()).is_err());
    assert!(editor.finish_instruments(old.execute()).is_err());
    let wire = output(&editor)?;
    editor.add_instrument(session, &[meter(wire)])?;
    let job = editor.prepare_instrument_tick(session, 0)?;
    let source = editor.sheet.part_called("V1").ok_or("Missing source")?;
    editor.sheet.set_value(source, "3");
    assert!(
        editor
            .finish_instrument_tick(session, job.execute())
            .is_err()
    );
    let session = setup(&mut editor, InstrumentMode::Dc)?;
    let changed = editor.add_instrument(session, &[meter(wire)])?;
    let reply = editor.prepare_instrument_tick(session, 0)?.execute();
    let frame = editor.finish_instrument_tick(session, reply)?;
    assert_eq!(reading(frame, changed), Some(Sample::Volts(1.5)));
    editor.sheet.select_all();
    editor.enter_macro_scope()?;
    editor.leave_macro_scope()?;
    assert!(editor.prepare_instrument_tick(session, 1).is_err());
    let session = setup(&mut editor, InstrumentMode::Dc)?;
    editor.add_instrument(session, &[meter(wire)])?;
    let pending = editor.prepare_instrument_tick(session, 0)?.execute();
    editor.sheet.select(wire, false);
    editor.sheet.delete_selection();
    assert!(editor.finish_instrument_tick(session, pending).is_err());
    editor.example();
    let session = setup(&mut editor, InstrumentMode::Dc)?;
    editor.add_instrument(session, &[meter(output(&editor)?)])?;
    let pending = editor.prepare_instrument_tick(session, 0)?.execute();
    editor.example();
    assert!(editor.finish_instrument_tick(session, pending).is_err());
    Ok(())
}
