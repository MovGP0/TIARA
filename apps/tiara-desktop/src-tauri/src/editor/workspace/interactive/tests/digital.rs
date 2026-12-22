use super::*;
use tiara_circuit::component_registry::{Entry, Group, Registry, Source};
use tiara_circuit::ddb_device::Facing;
use tiara_circuit::schematic_document::{Pin, WireKind};

fn digital_workspace() -> (Workspace, ComponentLibrary) {
    let entry = Entry {
        id: "owned_and".into(),
        code: 1000,
        handler: "TAnd2Gate".into(),
        source: Source::Library("Owned.dll".into()),
        icon: 0,
        icon_path: "gates/And".into(),
    };
    let kind = entry.caption();
    let library = ComponentLibrary::holding_registry(Registry::holding(vec![Group {
        id: "owned".into(),
        shown: false,
        icon_path: None,
        entries: vec![entry],
    }]));
    let mut workspace = Workspace::default();
    let sheet = &mut workspace.active_mut().sheet;
    for (x, y) in [(0, 0), (0, 8), (8, 4), (0, 16)] {
        sheet.draw_wire(Point::new(x, y), Point::new(x + 4, y), WireKind::Wire);
    }
    sheet.place_pinned(
        &kind,
        Point::default(),
        vec![
            Pin::new("A", Point::new(0, 0)).facing(Facing::Left),
            Pin::new("B", Point::new(0, 8)).facing(Facing::Left),
            Pin::new("Y", Point::new(8, 4)).facing(Facing::Right),
        ],
    );
    for (y, span) in [(0, 16), (8, 8)] {
        let id = sheet.place_pinned(
            "V",
            Point::new(0, y),
            vec![
                Pin::new("+", Point::default()),
                Pin::new("-", Point::new(0, span)),
            ],
        );
        sheet.set_value(id, "0");
    }
    sheet.place_pinned(
        "GND",
        Point::new(0, 16),
        vec![Pin::new("1", Point::default())],
    );
    workspace.select_interactive_mode(Mode::Digital);
    (workspace, library)
}

#[test]
fn interactive_host_digital_evaluates_live_voltage_inputs_and_repeat_keeps_the_selected_mode() {
    let (mut workspace, library) = digital_workspace();
    let selected = workspace.interactive_status();
    assert_eq!(selected.mode, Mode::Digital);
    assert!(!selected.running);
    assert!(selected.analysis.pages.is_empty());
    let job = workspace.begin_interactive(&library, 0).unwrap().unwrap();
    let status = workspace.finish_interactive(job.execute()).unwrap();
    assert!(status.running, "{:?}", status.notice);
    let session = status.session.unwrap();
    let same = workspace.select_interactive_mode(Mode::Digital);
    assert!(same.running);
    assert_eq!(same.session.as_deref(), Some(session.as_str()));
    let nets = tiara_circuit::netlist::nets(workspace.active_mut().sheet.document());
    let net = nets
        .iter()
        .find(|net| net.holds(Point::new(8, 4)))
        .unwrap()
        .number;
    let column = format!("Logic(N{net})");
    for (a, b) in [(false, false), (false, true), (true, false), (true, true)] {
        change_value(&mut workspace, "V1", if a { "1" } else { "0" });
        change_value(&mut workspace, "V2", if b { "1" } else { "0" });
        let status = tick(&mut workspace, &session, &library);
        assert!(status.running, "{:?}", status.notice);
        assert_eq!(status.analysis.pages.len(), 1);
        assert!((last_value(&status, &column) - f64::from(u8::from(a && b))).abs() < f64::EPSILON);
    }
    let changed = workspace.select_interactive_mode(Mode::Ac);
    assert!(!changed.running);
    assert!(changed.session.is_none());
    assert!(workspace.active_mut().analysis_status().can_repeat);
    let repeat = workspace
        .prepare_interactive_repeat(&library, 3)
        .unwrap()
        .unwrap();
    let status = workspace.finish_interactive(repeat.execute()).unwrap();
    assert_eq!(status.mode, Mode::Ac);
    assert!(!status.running);
    assert_eq!(status.analysis.pages.len(), 2);
    assert!((last_value(&status, &column) - 1.0).abs() < f64::EPSILON);
    assert_eq!(status.analysis.result.unwrap().curve_width, 3);
}

#[test]
fn interactive_host_digital_refuses_analog_levels_without_replacing_the_last_result() {
    let (mut workspace, library) = digital_workspace();
    let job = workspace.begin_interactive(&library, 0).unwrap().unwrap();
    let first = workspace.finish_interactive(job.execute()).unwrap();
    change_value(&mut workspace, "V1", "2");
    let status = tick(&mut workspace, &first.session.unwrap(), &library);
    assert!(!status.running);
    assert!(status.notice.unwrap().contains("logical 0 or 1"));
    assert_eq!(
        serde_json::to_value(status.analysis.result).unwrap(),
        serde_json::to_value(first.analysis.result).unwrap()
    );
}
