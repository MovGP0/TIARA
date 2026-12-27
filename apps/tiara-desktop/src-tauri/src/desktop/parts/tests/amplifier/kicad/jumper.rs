use tiara_parts::drawing::Geometry;

#[test]
fn kicad_jumper_links_match_the_named_bridge() -> Result<(), String> {
    super::check_libraries([("Jumper", 11)], |part, name, style| {
        let three = name.contains("_3_");
        let labels = if three {
            &["A", "C", "B"][..]
        } else {
            &["A", "B"][..]
        };
        let pins: Vec<_> = part.pins.iter().filter(|p| p.style == style).collect();
        assert_eq!(pins.len(), labels.len());
        for (i, label) in labels.iter().enumerate() {
            let number = (i + 1).to_string();
            assert!(pins.iter().any(|p| p.number == number
                && p.name == *label
                && p.electrical == "passive"
                && !p.hidden));
        }
        if style != 2 {
            return;
        }
        let open = name.ends_with("Open");
        let both = name.ends_with("123");
        let mut contacts = Vec::new();
        let mut arms = 0;
        let mut left = 0;
        let mut right = 0;
        let mut raised = 0;
        let mut solder = false;
        for g in part.artwork.graphics.iter().filter(|g| g.style == style) {
            match &g.geometry {
                Geometry::Circle { center: [x, 0], .. } => contacts.push(*x),
                Geometry::Circle { .. } => raised += 1,
                Geometry::Polyline { points } => {
                    let [[x, y], [u, v]] = points[..] else {
                        unreachable!("expected a straight rail")
                    };
                    if y == v {
                        if x.min(u) < 0 {
                            left += 1;
                        }
                        if x.max(u) > 0 {
                            right += 1;
                        }
                    } else {
                        arms += 1;
                    }
                }
                Geometry::Text { label } => solder = label.value == "SJ",
                _ => unreachable!("unexpected link geometry"),
            }
        }
        contacts.sort_unstable();
        let pitch = if name.contains("Small") {
            1_270_000
        } else {
            2_540_000
        };
        assert_eq!(
            contacts,
            if three {
                vec![-pitch, 0, pitch]
            } else {
                vec![-pitch, pitch]
            }
        );
        assert_eq!(solder, name.starts_with("Solder"));
        let free = if !open {
            0
        } else if three {
            2
        } else {
            1
        };
        assert_eq!((raised, arms), (free, free * 2));
        assert_eq!(left, if open { 0 } else { 2 });
        assert_eq!(right, if open || (three && !both) { 0 } else { 2 });
    })
}
