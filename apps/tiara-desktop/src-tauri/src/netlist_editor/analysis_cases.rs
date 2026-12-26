use super::super::{
    NetlistEditorCommand as Command, NetlistEditorInfo,
    tests::{change, open},
};
use super::*;
use serde_json::{Value, json};

const FILTER: &str =
    "RC filter\nV1 In 0 DC 6 AC 3 90\nR1 In Out 1k\nI2 0 Out DC 0 AC 1m\nC1 Out 0 1u\n.END";
const AC: &str = "RC low-pass filter\nVdrive in 0 DC 0 AC 1\nR1 in out 1k\nC1 out 0 100n\n.end";
const TONE: &str = "Tone\nV1 in 0 SIN(0 4 1k)\nR1 in out 1k\nR2 out 0 1k\n.tran 1u 1m\n.end";
const RC: &str = "Charge\nV1 in 0 5\nR1 in out 1k\nC1 out 0 1u\n.end";
const ADDER: &str = "Half adder\nUab STIM(2,11) $G_DPWR $G_DGND a b IO_STM TIMESTEP=1ns\n+ 0c 00 +5c 01 +5c 10 +5c 11\nUs XOR $G_DPWR $G_DGND a b sum delays IO_STD\nUc AND(2) $G_DPWR $G_DGND a b carry delays IO_STD\n.model delays UGATE (TPLHTY=2ns TPHLTY=1ns)\n.tran 1n 20n\n.end";

fn cases() -> Vec<(&'static str, &'static str, Value)> {
    let mut cases = vec![
        (ADDER, "digital", json!({"kind":"digitalTransient"})),
        (
            AC,
            "harmonic",
            json!({"kind":"acVectorDiagram","frequency":"1k"}),
        ),
        (
            AC,
            "harmonic",
            json!({"kind":"acTimeFunction","frequency":"1k","cycles":2}),
        ),
        (
            AC,
            "harmonic",
            json!({"kind":"acMultisine","source":"Vdrive","output":"out","startFrequency":"1k","endFrequency":"8k","points":"8","cycles":4,"amplitude":"10m","settling":"1m","sweepType":"linear","startingPoint":"calculateOperatingPoint","impulseWidth":null}),
        ),
        (
            TONE,
            "periodic",
            json!({"kind":"fourierSeries","series":{"output":"V(out)","samples":128,"harmonics":5,"baseFrequency":"1k","format":"sineCosine"}}),
        ),
        (
            TONE,
            "periodic",
            json!({"kind":"fourierSpectrum","spectrum":{"output":"V(out)","samples":128,"mode":"spectrum","window":"uniform","phaseCorrection":false}}),
        ),
        (
            RC,
            "periodic",
            json!({"kind":"steadyState","steady":{"values":["0","10m","20m","1"],"transientControl":"zeroInitialValues","drawExcitation":false,"integrationMethod":"trapezoidal","integrationOrder":2,"method":"transient"}}),
        ),
    ];
    cases.extend(
        [
            "dcSymbolicResult",
            "dcSemiSymbolicResult",
            "acSymbolicResult",
            "acSemiSymbolicResult",
            "acTransfer",
            "acSemiSymbolicTransfer",
            "polesAndZeros",
            "semiSymbolicTransient",
        ]
        .map(|kind| (FILTER, "symbolic", json!({"kind":kind}))),
    );
    cases
}

fn edited(
    state: &mut NetlistEditorState,
    info: &NetlistEditorInfo,
    source: &str,
) -> NetlistEditorInfo {
    change(
        state,
        info,
        Command::Text {
            text: source.into(),
            selection: None,
        },
    )
    .unwrap()
    .unwrap()
}

fn ticket(
    state: &mut NetlistEditorState,
    info: &NetlistEditorInfo,
    family: &str,
    settings: &Value,
    source: &str,
) -> Result<RunTicket, String> {
    let command = serde_json::from_value(
        json!({"type":"analyze","text":source,"generation":info.generation,
        "request":{"family":family,"settings":settings}}),
    )
    .map_err(|why| why.to_string())?;
    state.prepare_analysis_command(&info.session, info.revision, command, None)
}

#[test]
fn every_analysis_runs_the_unsaved_source_and_invalidates_previous_output() {
    for (source, family, settings) in cases() {
        let kind = settings["kind"].as_str().unwrap();
        let mut state = NetlistEditorState::default();
        let original = open(&mut state, "Before edit\n.end");
        let draft = edited(&mut state, &original, source);
        assert!(
            ticket(&mut state, &draft, family, &settings, &original.text).is_err(),
            "{kind}"
        );
        let ready = ticket(&mut state, &draft, family, &settings, source)
            .unwrap()
            .solve();
        let reply = state.finish_run(ready).unwrap().unwrap();
        assert_eq!(reply.text, source);
        assert!(reply.modified);
        let compilation = reply.compilation.as_ref().unwrap();
        assert!(
            compilation.success,
            "{kind} failed: {}",
            compilation.message
        );
        let wire = serde_json::to_value(&compilation.transfer).unwrap();
        assert_eq!(wire["type"], family);
        let data = &wire["data"];
        assert_eq!(data["kind"], kind);
        if matches!(family, "periodic" | "harmonic") {
            assert!(data["result"].is_object(), "{kind}");
        }
        if family == "digital" {
            assert_eq!(
                data["lanes"][3],
                json!(["carry",[{"atPs":0,"level":"low"},{"atPs":17000,"level":"high"}]])
            );
        }
        let bad = edited(&mut state, &reply, "Invalid\n?bad a b\n.end");
        let ready = ticket(&mut state, &bad, family, &settings, &bad.text)
            .unwrap()
            .solve();
        let rejected = state.finish_run(ready).unwrap().unwrap();
        let error = rejected.compilation.unwrap();
        assert!(
            !error.success && error.transfer.is_none() && !error.message.is_empty(),
            "{kind}"
        );
    }
}

#[test]
fn every_analysis_rejects_an_identical_draft_after_session_replacement() {
    for (source, family, settings) in cases() {
        let mut state = NetlistEditorState::default();
        let initial = open(&mut state, "Original\n.end");
        let draft = edited(&mut state, &initial, source);
        let ready = ticket(&mut state, &draft, family, &settings, source)
            .unwrap()
            .solve();
        let other = open(&mut state, "Next\n.end");
        assert_ne!(other.session, draft.session);
        assert_eq!(other.text, source);
        assert!(state.finish_run(ready).is_err(), "{settings}");
        let latest = state.info().unwrap();
        assert_eq!(latest.revision, other.revision);
        assert!(latest.compilation.is_none());
    }
}
