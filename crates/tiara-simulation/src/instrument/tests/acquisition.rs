use super::*;
use crate::spice_netlist::Netlist;
use timing::{TimingResult, Transition};

fn trace() -> TimingResult {
    TimingResult {
        end_ps: 40,
        nets: [(
            7,
            (0..)
                .zip(PulseLevel::ALL)
                .map(|(i, level)| Transition {
                    at_ps: i * 10,
                    level,
                })
                .collect(),
        )]
        .into(),
        lanes: Vec::new(),
        inputs: BTreeMap::new(),
        buses: Vec::new(),
        next_ps: None,
    }
}

fn session() -> Result<Acquisition, String> {
    Acquisition::new(
        CIRCUIT,
        Netlist {
            lines: vec!["R1 in 0 1k".into()],
            ..Netlist::default()
        },
        Some(trace()),
    )
}

fn terminals(instance: u64) -> Result<Connection, String> {
    CIRCUIT.connect(id(CIRCUIT, instance, 0), pair())
}

fn logic() -> Result<Connection, String> {
    CIRCUIT.connect(id(CIRCUIT, 4, 0), Port::Digital(7))
}

#[test]
fn one_frame_combines_source_load_meter_and_four_state_edges() -> Result<(), String> {
    let mut session = session()?;
    let source = DcDrive {
        connection: terminals(1)?,
        element: DcElement::Volts(6.0),
    };
    let load = DcDrive {
        connection: terminals(2)?,
        element: DcElement::Ohms(2000.0),
    };
    for (i, level) in (0..).zip(PulseLevel::ALL) {
        let mut drives = vec![source.clone()];
        if i < 2 {
            drives.push(load.clone());
        }
        let at_ps = if i == 1 { 19 } else { i * 10 };
        let reply = session
            .prepare(at_ps, drives, vec![terminals(3)?, logic()?])
            .execute();
        let frame = session.finish(reply)?;
        assert_eq!(frame.at_ps(), at_ps);
        assert_eq!(frame.sample(id(CIRCUIT, 3, 0)), Some(Sample::Volts(6.0)));
        assert_eq!(
            frame.sample(id(CIRCUIT, 4, 0)),
            Some(Sample::Digital(level))
        );
        let Some(Sample::Terminal(supply)) = frame.sample(id(CIRCUIT, 1, 0)) else {
            return Err("Lost supply".into());
        };
        let load_amps = if i < 2 { 6.0 / 2000.0 } else { 0.0 };
        assert!((supply.amperes + 6.0 / 1000.0 + load_amps).abs() < 1e-12);
        assert_eq!(frame.sample(id(CIRCUIT, 2, 0)).is_some(), i < 2);
    }
    let reply = session.prepare(40, vec![], vec![terminals(3)?]).execute();
    let frame = session.finish(reply)?;
    assert_eq!(frame.sample(id(CIRCUIT, 3, 0)), Some(Sample::Volts(0.0)));
    assert_eq!(frame.sample(id(CIRCUIT, 4, 0)), None);
    Ok(())
}

#[test]
fn late_jobs_cannot_replace_the_last_frame_or_consume_a_new_request() -> Result<(), String> {
    let mut host = session()?;
    let job = |host: &mut Acquisition, tick| -> Result<AcquisitionJob, String> {
        Ok(host.prepare(tick, vec![], vec![logic()?]))
    };
    let reply = job(&mut host, 5)?.execute();
    host.finish(reply)?;
    let cancelled = job(&mut host, 10)?;
    host.cancel();
    assert!(host.finish(cancelled.execute()).is_err());
    let old = job(&mut host, 10)?.execute();
    let replacement = job(&mut host, 11)?;
    assert!(host.finish(old).is_err());
    assert_eq!(host.last().map(Frame::at_ps), Some(5));
    assert_eq!(host.finish(replacement.execute())?.at_ps(), 11);
    for tick in [10, 11, 41] {
        let reply = job(&mut host, tick)?.execute();
        assert!(host.finish(reply).is_err());
        assert_eq!(host.last().map(Frame::at_ps), Some(11));
    }
    let stale = job(&mut host, 20)?.execute();
    host.reset();
    assert!(host.last().is_none());
    assert!(host.finish(stale).is_err());
    let at_zero = job(&mut host, 0)?.execute();
    assert_eq!(host.finish(at_zero)?.at_ps(), 0);
    let stale = job(&mut host, 21)?.execute();
    host = session()?;
    let new_job = job(&mut host, 21)?;
    assert!(host.finish(stale).is_err());
    assert_eq!(host.finish(new_job.execute())?.at_ps(), 21);
    Ok(())
}

#[test]
fn logic_only_acquisition_honors_the_settled_window_and_requires_ordered_edges()
-> Result<(), String> {
    let mut bad = trace();
    if let Some(edges) = bad.nets.get_mut(&7) {
        edges.reverse();
    }
    assert!(Acquisition::new(CIRCUIT, Netlist::default(), Some(bad)).is_err());
    let mut limited = trace();
    limited.next_ps = Some(10);
    let mut host = Acquisition::new(CIRCUIT, Netlist::default(), Some(limited))?;
    let first = host.prepare(9, vec![], vec![logic()?]).execute();
    host.finish(first)?;
    let pending = host.prepare(10, vec![], vec![logic()?]).execute();
    assert!(host.finish(pending).is_err());
    assert_eq!(host.last().map(Frame::at_ps), Some(9));
    Ok(())
}

#[test]
fn batches_capture_exact_edges_and_a_late_missing_reading_rolls_back() -> Result<(), String> {
    let mut host = session()?;
    let probe = logic()?;
    let ticks = [0, 9, 10, 19, 20, 29, 30, 40];
    let pending = host.prepare_batch(&ticks, vec![], vec![probe.clone()])?;
    for bad in [&[][..], &[1, 1], &[2, 1], &[0, timing::LAST_TICK + 1]] {
        assert!(
            host.prepare_batch(bad, vec![], vec![probe.clone()])
                .is_err()
        );
    }
    let frames = host.finish_batch(pending.execute())?;
    assert_eq!(frames.len(), ticks.len());
    for (index, frame) in frames.iter().enumerate() {
        assert_eq!(frame.at_ps(), ticks[index]);
        assert_eq!(
            frame.sample(probe.channel()),
            Some(Sample::Digital(PulseLevel::ALL[index / 2]))
        );
    }
    assert!(
        host.prepare_batch(&[40, 41], vec![], vec![probe.clone()])
            .is_err()
    );
    host.reset();
    let failed = host
        .prepare_batch(&[0, 10, 41], vec![], vec![probe.clone()])?
        .execute();
    assert!(
        host.finish_batch(failed)
            .is_err_and(|why| why.contains("41 ps"))
    );
    assert!(host.last().is_none());
    let retry = host
        .prepare_batch(&[0, 10, 20], vec![], vec![probe])?
        .execute();
    assert_eq!(host.finish_batch(retry)?.len(), 3);
    assert_eq!(host.last().map(Frame::at_ps), Some(20));
    assert_eq!(frames.last().map(Frame::at_ps), Some(40));
    Ok(())
}

#[test]
fn both_tick_count_and_total_readings_are_bounded_before_work_starts() -> Result<(), String> {
    let mut host = session()?;
    let ticks: Vec<_> =
        (0..=u64::try_from(MAX_BATCH_FRAMES).map_err(|why| why.to_string())?).collect();
    let limit = MAX_BATCH_READINGS / MAX_BATCH_FRAMES;
    let probe = terminals(1)?;
    assert!(
        host.prepare_batch(&ticks, vec![], vec![probe.clone()])
            .is_err()
    );
    let exact = &ticks[..MAX_BATCH_FRAMES];
    assert!(
        host.prepare_batch(exact, vec![], vec![probe; limit + 1])
            .is_err()
    );
    assert!(host.prepare_batch(exact, vec![], vec![]).is_err());
    let probes = (1..=limit)
        .map(|instance| terminals(u64::try_from(instance).map_err(|why| why.to_string())?))
        .collect::<Result<Vec<_>, _>>()?;
    let reply = host.prepare_batch(exact, vec![], probes)?.execute();
    assert_eq!(host.finish_batch(reply)?.len(), MAX_BATCH_FRAMES);
    Ok(())
}
