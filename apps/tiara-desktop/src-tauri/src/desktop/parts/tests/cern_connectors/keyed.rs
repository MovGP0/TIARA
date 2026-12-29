use super::{Fixture, LENGTH, PITCH, find, library, verify_wired_styles};
use tiara_parts::drawing::{Drawing, Fill, Geometry};

fn terminal(body: &Drawing, number: &str, position: [i32; 2], angle: u16) -> Result<(), String> {
    let pin = body
        .terminal(number)
        .ok_or_else(|| format!("lost pad {number}"))?;
    assert_eq!(pin.position_nm, position);
    assert_eq!(pin.length_nm, LENGTH);
    assert_eq!(pin.angle, angle);
    assert_eq!(pin.electrical, "passive");
    assert_eq!(pin.shape, "line");
    Ok(())
}

fn socket(body: &Drawing, x: i32, y: i32, inward: i32) {
    let apex = x + inward * super::LEAD;
    let centre = apex + inward * super::RADIUS;
    assert!(body.artwork.graphics.iter().any(|g| matches!(&g.geometry,
        Geometry::Arc{start,mid,end} if *mid==[apex,y] && *start==[centre,y+super::RADIUS] && *end==[centre,y-super::RADIUS])));
}

fn plug(body: &Drawing, y: i32) {
    assert!(body.artwork.graphics.iter().any(|g| g.fill==Fill::Outline && matches!(&g.geometry,
        Geometry::Rectangle{start,end} if *start==[super::LEAD,y+super::HALF_HEIGHT] && *end==[super::LEAD+super::DEPTH,y-super::HALF_HEIGHT])));
}

fn label(body: &Drawing, value: &str, at: [i32; 2]) {
    assert!(
        body.artwork.graphics.iter().any(
            |g| matches!(&g.geometry,Geometry::Text{label} if label.value==value && label.at==at)
        ),
        "{value}"
    );
}

#[test]
fn neutrik_mating_faces_keep_xlr_gender_and_speaker_polarity() -> Result<(), String> {
    let items = library("Connectors")?;
    let f = Fixture::new()?;
    let file = f.0.join("neutrik.tsm");
    for (name, female) in [("NEUTRIK_NC3FD", true), ("NEUTRIK_NC3MD", false)] {
        let body = verify_wired_styles(find(&items, name)?, 1, &file)?;
        assert_eq!(body.pins.len(), 4);
        terminal(&body, "G", [-LENGTH, -5 * PITCH], 0)?;
        for (number, x, y) in [
            (1, if female { 11_900_000 } else { 7_100_000 }, -7_400_000),
            (2, if female { 7_100_000 } else { 11_900_000 }, -7_400_000),
            (3, 9_500_000, -10_400_000),
        ] {
            let row = -number * PITCH;
            terminal(&body, &number.to_string(), [-LENGTH, row], 0)?;
            if female {
                socket(&body, 0, row, 1);
            } else {
                plug(&body, row);
            }
            label(&body, &number.to_string(), [x, y + 1_300_000]);
            assert!(body.artwork.graphics.iter().any(|g| matches!(&g.geometry,Geometry::Circle{center,radius_nm:620_000} if *center==[x,y]) && g.fill==if female{Fill::None}else{Fill::Outline}));
        }
    }
    let body = verify_wired_styles(find(&items, "NEUTRIK_NL4MD")?, 1, &file)?;
    assert_eq!(body.pins.len(), 4);
    for (number, row, x, y) in [
        ("1+", 1, 9_500_000, -6_004_000),
        ("1-", 2, 8_195_750, -7_620_000),
        ("2+", 4, 9_500_000, -9_236_000),
        ("2-", 5, 10_804_250, -7_620_000),
    ] {
        terminal(&body, number, [-LENGTH, -row * PITCH], 0)?;
        plug(&body, -row * PITCH);
        label(&body, number, [x, y]);
    }
    Ok(())
}

#[test]
fn lemo_usb_pads_nine_and_ten_stay_distinct_on_both_layouts() -> Result<(), String> {
    let items = library("Connectors")?;
    let f = Fixture::new()?;
    let file = f.0.join("lemo.tsm");
    for (name, alt) in [
        ("LEMO_ECG.2B.542.CLN", false),
        ("LEMO_ECG.2B.542.CLN [alt]", true),
    ] {
        let body = verify_wired_styles(find(&items, name)?, 1, &file)?;
        assert_eq!(body.pins.len(), 10);
        let (x, angle, tip, inward) = if alt {
            (0, 180, -LENGTH, -1)
        } else {
            (-LENGTH, 0, 0, 1)
        };
        for slot in 0..8 {
            let y = -slot * PITCH;
            terminal(&body, &(slot + 1).to_string(), [x, y], angle)?;
            socket(&body, tip, y, inward);
        }
        let left = if alt { -7 * PITCH } else { -LENGTH };
        terminal(
            &body,
            "9",
            [left, if alt { -9 * PITCH } else { -8 * PITCH }],
            0,
        )?;
        terminal(&body, "10", [left, -10 * PITCH], 0)?;
        let radius = if alt { 170_000 } else { 470_000 };
        let count = body
            .artwork
            .graphics
            .iter()
            .filter(|g| matches!(g.geometry,Geometry::Circle{radius_nm,..} if radius_nm==radius))
            .count();
        assert_eq!(count, 11);
        if !alt {
            label(&body, "9", [24_160_000, -10_062_400]);
            label(&body, "9", [29_169_600, -6_608_000]);
        }
    }
    Ok(())
}
