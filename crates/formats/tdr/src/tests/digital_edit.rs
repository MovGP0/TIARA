use super::digital_writer::waveform_page;
use super::*;

// Two curves share a provider channel. Editing either must leave the
// other's settings and all original event data completely untouched.
fn bus_charts(names: [&str; 3], selector: &'static [u8]) -> io::Result<Vec<u8>> {
    let members = names.map(String::from);
    let transitions = [
        DigitalBusTransition {
            time: 0.125,
            states: vec![
                DigitalState::Low,
                DigitalState::Indeterminate,
                DigitalState::Other(0xfe),
            ],
        },
        DigitalBusTransition {
            time: 0.125,
            states: vec![
                DigitalState::High,
                DigitalState::HighImpedance,
                DigitalState::Unavailable,
            ],
        },
        DigitalBusTransition {
            time: 2.0 / 7.0,
            states: vec![
                DigitalState::Other(5),
                DigitalState::High,
                DigitalState::Low,
            ],
        },
    ];
    let provider = new_digital_provider(
        10,
        &[
            NewDigitalChannel {
                name: "Bus",
                signal_id: u16::MAX,
                samples: NewDigitalSamples::Bus {
                    members: &members,
                    selector: b"D1,",
                    transitions: &transitions,
                },
            },
            NewDigitalChannel {
                name: "CLK",
                signal_id: 2,
                samples: NewDigitalSamples::Scalar(&[]),
            },
        ],
    )?;
    let mut page = waveform_page();
    page.coordinates[0].curves[1].member_selector = Some(selector);
    encode_charts(&[provider.as_object()], &[page, waveform_page()])
}

fn bus_id(archive: &Archive<'_>) -> io::Result<u32> {
    Ok(archive.chart_pages()?[0].coordinates[0].curves[1].id)
}

fn target<'a, 'b>(archive: &'a mut Archive<'b>, id: u32) -> io::Result<&'a mut Record<'b>> {
    archive
        .objects
        .iter_mut()
        .find(|o| o.kind.id() == Some(id))
        .and_then(|o| o.records.first_mut())
        .ok_or_else(|| invalid("Missing test bus."))
}

#[test]
fn selected_curve_settings_round_trip_without_changing_providers_or_peers() -> TestResult {
    let input = bus_charts(["Ré0", "D1", "D2"], b"D1,")?;
    let archive = decode(&input)?;
    let id = bus_id(&archive)?;
    let bus = archive.objects[0].digital_bus(0)?;
    for numbers in 0..=3 {
        let edited = encode_bus(&archive, id, numbers, &[true, false, true])?;
        let mut saved = decode(&edited)?;
        let record = target(&mut saved, id)?;
        assert_eq!(record.payload[40], numbers);
        assert_eq!(&record.payload[41..], b"\x08R\xe90,D2,\0");
        let pages = saved.chart_pages()?;
        let curve = &pages[0].coordinates[0].curves[1];
        assert_eq!(curve.bus_numbers, Some(numbers));
        assert_eq!(curve.checked_members(&bus)?, [true, false, true]);
        let peer = &pages[1].coordinates[0].curves[1];
        assert_eq!(peer.bus_numbers, Some(0));
        assert_eq!(peer.checked_members(&bus)?, [false, true, false]);
        assert_eq!(saved.objects[0], archive.objects[0]);
        assert_eq!(saved.objects[0].digital_bus(0)?, bus);
        assert_eq!(encode_bus(&saved, id, 0, &[false, true, false])?, input);
    }
    Ok(())
}

#[test]
fn legacy_provider_fallback_differs_from_an_explicit_empty_filter() -> TestResult {
    let input = bus_charts(["D0", "D1", "D2"], b"")?;
    let mut archive = decode(&input)?;
    let id = bus_id(&archive)?;
    let old = target(&mut archive, id)?;
    old.revision = 0x10;
    old.payload = &old.payload[..40];
    let bus = archive.objects[0].digital_bus(0)?;
    let pages = archive.chart_pages()?;
    let legacy = &pages[0].coordinates[0].curves[1];
    assert_eq!(legacy.bus_numbers, None);
    assert_eq!(legacy.checked_members(&bus)?, [false, true, false]);
    let edited = encode_bus(&archive, id, 0, &[false; 3])?;
    assert_eq!(edited, input);
    let saved = decode(&edited)?;
    let pages = saved.chart_pages()?;
    let clear = &pages[0].coordinates[0].curves[1];
    assert_eq!(clear.checked_members(&bus)?, [false; 3]);
    assert_eq!(clear.member_selector, Some(b"".as_slice()));
    Ok(())
}

#[test]
fn original_code_page_and_newer_curve_tail_survive() -> TestResult {
    let input = bus_charts(["€", "D1", "D2"], b"")?;
    let mut archive = decode(&input)?;
    let id = bus_id(&archive)?;
    let old = target(&mut archive, id)?;
    let mut payload = old.payload.to_vec();
    payload.extend([17, 0, 9, 2, 43]);
    old.revision = 0x30;
    old.payload = &payload;
    assert!(encode_bus(&archive, id, 2, &[true, false, false]).is_err());
    let edit = encode_bus_with(&archive, id, 2, &[true, false, false], |name| {
        assert_eq!(name, "€");
        Ok(vec![0x80])
    })?;
    let mut saved = decode(&edit)?;
    let record = target(&mut saved, id)?;
    assert_eq!(record.revision, 0x30);
    assert_eq!(
        &record.payload[40..],
        &[2, 3, 0x80, b',', 0, 17, 0, 9, 2, 43]
    );
    let bus = saved.objects[0].digital_bus(0)?;
    let pages = saved.chart_pages()?;
    let curve = &pages[0].coordinates[0].curves[1];
    let checked = curve.checked_members_with(&bus, |raw| {
        assert_eq!(raw, b"\x80,");
        "€,".into()
    })?;
    assert_eq!(checked, [true, false, false]);
    Ok(())
}

#[test]
fn preserves_unsupported_settings_on_read_but_refuses_edits() -> TestResult {
    let long = "D".repeat(254);
    for (names, selector) in [
        (["D0", "d0", "D2"], b"".as_slice()),
        (["D,0", "D1", "D2"], b""),
        (["D0", "D1", "D2"], b"Missing,"),
        (["D0", "D1", "D2"], b"D0,D0,"),
    ] {
        let input = bus_charts(names, selector)?;
        let archive = decode(&input)?;
        let bus = archive.objects[0].digital_bus(0)?;
        let pages = archive.chart_pages()?;
        let curve = &pages[0].coordinates[0].curves[1];
        assert!(curve.checked_members(&bus).is_err());
        assert!(encode_bus(&archive, curve.id, 1, &[true; 3]).is_err());
        assert_eq!(encode(&archive)?, input);
    }
    let input = bus_charts([&long, "D1", "D2"], b"")?;
    let mut archive = decode(&input)?;
    let id = bus_id(&archive)?;
    let scalar = archive.chart_pages()?[0].coordinates[0].curves[0].id;
    assert!(encode_bus(&archive, id, 1, &[true; 3]).is_err());
    assert!(encode_bus(&archive, id, 4, &[false; 3]).is_err());
    assert!(encode_bus(&archive, id, 0, &[false; 2]).is_err());
    assert!(encode_bus(&archive, scalar, 0, &[false; 3]).is_err());
    assert!(encode_bus(&archive, 999, 0, &[false; 3]).is_err());
    let old = target(&mut archive, id)?;
    let mut payload = old.payload.to_vec();
    payload[40] = 0xff;
    old.payload = &payload;
    let bus = archive.objects[0].digital_bus(0)?;
    let pages = archive.chart_pages()?;
    let curve = &pages[0].coordinates[0].curves[1];
    assert_eq!(curve.bus_numbers, Some(0xff));
    assert!(curve.checked_members(&bus).is_err());
    assert!(encode_bus(&archive, id, 1, &[false; 3]).is_err());
    Ok(())
}
