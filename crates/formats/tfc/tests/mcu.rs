use std::io;

use tiara_flowchart::{Target, generate_at};
use tiara_format_ports::{Export, ImportMapper};
use tiara_format_tfc::{BlockSpec, Change, Flowchart, GraphMapper, McuBody, Tfc, edit, new_chart};

#[path = "fixtures/mcu.rs"]
mod fixture;

const DEVICE: &str = "PIC16F73";

fn bytes(chart: &Flowchart) -> io::Result<Vec<u8>> {
    let mut data = vec![];
    Tfc.export(chart, &mut data)?;
    Ok(data)
}

fn offset(data: &[u8], key: &[u8]) -> io::Result<usize> {
    data.windows(key.len())
        .position(|s| s == key)
        .ok_or_else(|| io::Error::other("Missing test field."))
}

fn delay(micros: u32) -> io::Result<Flowchart> {
    edit(
        &new_chart(),
        &Change::Update {
            id: 1,
            block: BlockSpec::Delay {
                duration: micros,
                micros: true,
            },
        },
    )
}

#[test]
fn accepts_layout_changes_without_replacing_native_source_or_watch_data() -> io::Result<()> {
    let original = new_chart();
    let chart = bytes(&original)?;
    let mut body = fixture::payload(&chart);
    let watch = offset(&body, b"PORTC\0")? + 6;
    body[watch..watch + 4].copy_from_slice(&0x0102_0304_u32.to_le_bytes());
    let filename = offset(&body, b"timing")?;
    body[filename] = 0xc4;
    let mcu = McuBody::parse(&body, DEVICE)?;
    assert_eq!(mcu.chart(), chart);
    assert_eq!(mcu.name(), "Äiming.tfc");
    assert_eq!(mcu.target(), Target::Pic16F73);
    assert_eq!(mcu.frequency_hz(), 4_000_000);
    assert_eq!(mcu.replace(&chart)?, body);

    let moved = edit(
        &original,
        &Change::Move {
            id: 1,
            x: 320,
            y: 120,
        },
    )?;
    let named = edit(
        &moved,
        &Change::Label {
            id: 1,
            text: "settle".into(),
        },
    )?;
    let changed = bytes(&named)?;
    let saved = mcu.replace(&changed)?;
    let old_count = body.len() - chart.len() - 16;
    assert_eq!(&body[..old_count], &saved[..old_count]);
    assert_eq!(&saved[saved.len() - 12..], &body[body.len() - 12..]);
    assert_eq!(McuBody::parse(&saved, DEVICE)?.chart(), changed);
    Ok(())
}

#[test]
fn replacing_a_delay_updates_the_counted_program_and_preserves_every_other_field() -> io::Result<()>
{
    let chart = bytes(&new_chart())?;
    for hz in [1_000_000, 4_000_000, 16_000_000] {
        let mut body = fixture::payload(&chart);
        let clk = offset(&body, &4_000_000_f64.to_le_bytes())?;
        body[clk..clk + 8].copy_from_slice(&f64::from(hz).to_le_bytes());
        let mcu = McuBody::parse(&body, DEVICE)?;
        let changed = delay(20)?;
        let updated = bytes(&changed)?;
        let saved = mcu.replace(&updated)?;
        let mut expected = body[..offset(&body, b"#include")? - 8].to_vec();
        let code = generate_at(&GraphMapper.to_model(&changed)?, Target::Pic16F73, hz)
            .map_err(io::Error::other)?;
        let length = |n: usize| {
            u32::try_from(n)
                .map(u32::to_le_bytes)
                .map_err(io::Error::other)
        };
        expected.extend(length(code.asm.lines().count())?);
        for row in code.asm.lines() {
            expected.extend(length(row.len())?);
            expected.extend(row.as_bytes());
            expected.extend([0; 4]);
        }
        expected.extend(&body[offset(&body, b"timing.tfc")? - 1..body.len() - 16 - chart.len()]);
        expected.extend(length(updated.len())?);
        expected.extend(&updated);
        expected.extend(&body[body.len() - 12..]);
        assert_eq!(saved, expected);
        let reopened = McuBody::parse(&saved, "pic16f73")?;
        assert_eq!(reopened.chart(), updated);
        assert_eq!(reopened.frequency_hz(), hz);
        assert_eq!(reopened.replace(&updated)?, saved);
        let changed_again = bytes(&delay(40)?)?;
        let again = reopened.replace(&changed_again)?;
        assert_eq!(McuBody::parse(&again, DEVICE)?.chart(), changed_again);
    }
    Ok(())
}

#[test]
fn rejects_unknown_modes_wrong_owners_and_ambiguous_charts() -> io::Result<()> {
    let chart = bytes(&new_chart())?;
    let body = fixture::payload(&chart);
    for device in ["ATMEGA64", "PIC16F84A", "PIC16F73-1"] {
        assert!(McuBody::parse(&body, device).is_err());
    }
    for i in [
        0,
        4,
        8,
        offset(&body, b"entity")? + 9,
        offset(&body, b"#include")? - 12,
        offset(&body, b"P16F73.inc")? + 2,
        offset(&body, b"timing")? - 1,
        offset(&body, b"timing")? + 10,
        offset(&body, b"PORTC")? - 1,
        offset(&body, &4_000_000_f64.to_le_bytes())?,
        body.len() - chart.len() - 16,
        body.len() - 1,
    ] {
        let mut broken = body.clone();
        broken[i] ^= 0x40;
        assert!(
            McuBody::parse(&broken, DEVICE).is_err(),
            "unexpected success corrupting {i}"
        );
    }
    for end in 0..body.len() {
        assert!(McuBody::parse(&body[..end], DEVICE).is_err());
    }
    assert!(McuBody::parse(&fixture::payload(&chart.repeat(2)), DEVICE).is_err());
    assert!(McuBody::parse(&body.repeat(2), DEVICE).is_err());
    let mut foreign = new_chart();
    foreign.nodes[0].family = Some(2);
    assert!(McuBody::parse(&fixture::payload(&bytes(&foreign)?), DEVICE).is_err());
    Ok(())
}

#[test]
fn failed_program_changes_cannot_pair_new_chart_data_with_stale_assembly() -> io::Result<()> {
    let original = new_chart();
    let chart = bytes(&original)?;
    let mut body = fixture::payload(&chart);
    let clk = offset(&body, &4_000_000_f64.to_le_bytes())?;
    body[clk..clk + 8].copy_from_slice(&1_000_000_f64.to_le_bytes());
    let mcu = McuBody::parse(&body, DEVICE)?;
    let incomplete = edit(
        &original,
        &Change::Disconnect {
            source: 1,
            branch: 0,
        },
    )?;
    assert!(mcu.replace(&bytes(&incomplete)?).is_err());
    assert!(mcu.replace(&bytes(&delay(1)?)?).is_err());
    assert!(mcu.replace(&chart.repeat(2)).is_err());
    assert_eq!(mcu.replace(&chart)?, body);
    Ok(())
}

#[path = "fixtures/timing.rs"]
mod timing;

#[test]
fn modern_project_name_and_tail_are_bound_to_the_source_revision() -> io::Result<()> {
    let source = timing::chart();
    let chart = bytes(&source)?;
    let body = fixture::modern_payload(&chart);
    let read = |b| McuBody::parse_revision(b, DEVICE, 0x3b);
    let timing = read(&body)?;
    assert_eq!(timing.replace(&chart)?, body);
    assert!(McuBody::parse(&body, DEVICE).is_err());
    assert!(McuBody::parse_revision(&body, DEVICE, 0x3c).is_err());
    let mut bad = body.clone();
    let index = bad.len() - 45;
    bad[index] = b'Z';
    assert!(read(&bad).is_err());
    assert!(read(&body[..body.len() - 1]).is_err());
    let updated = edit(
        &source,
        &Change::Update {
            id: 1,
            block: BlockSpec::Delay {
                duration: 70,
                micros: false,
            },
        },
    )?;
    let data = bytes(&updated)?;
    let saved = timing.replace(&data)?;
    assert_eq!(&body[body.len() - 50..], &saved[saved.len() - 50..]);
    assert_eq!(read(&saved)?.chart(), data);
    Ok(())
}
