use super::*;

const BOARD: &str = r#"(footprint "Example:Device"
 (layer "F.Cu") (uuid "board-id") (at 4 5 30)
 (property "Reference" "U1" (at 0 -2 0) (layer "F.SilkS") (uuid "ref-id"))
 (fp_text user "µController" (at 2 4 unlocked) (layer "F.SilkS"))
 (fp_text_box "heading" (start -2 -1) (end 2 1) (layer "F.Fab"))
 (pad "1" smd rect (at 0 2 60) (size 1 1)
    (layers "F.Cu") (net "DATA") (pinfunction "D") (pintype "input")
    (unknown_pad (x 1)) (uuid "pad-id"))
 (pad "1" smd oval (at 1 -2) (size 2 1) (layers "F.Cu") (net "DATA"))
 (model "body.step" (offset (xyz 1 2 3)) (scale (xyz 1 1 1)) (rotate (xyz 0 0 12)))
 (embedded_files (file (name "a") (data |cGFk|)))
 (vendor (extension "α (;)" 11))
)"#;
const SIMPLE: &str = "(footprint Test (layer F.Cu))";

fn add(text: &str) -> Change {
    Change {
        index: None,
        text: text.into(),
    }
}

fn edit(item: &Record, text: &str) -> Change {
    Change {
        index: Some(item.index),
        text: text.into(),
    }
}

fn get(source: &str, key: &str) -> Result<Record> {
    records(source, true)?
        .into_iter()
        .find(|r| r.tag == key)
        .ok_or_else(|| format!("Missing {key}"))
}

#[test]
fn legacy_pad_paste_ratio_is_editable_without_renaming_the_clause() -> Result<()> {
    let source = BOARD.replace("(size 1 1)", "(size 1 1) (solder_paste_ratio -0.05)");
    let pad = get(&source, "pad")?;
    let change = edit(&pad, &pad.text.replace("-0.05", "-0.15"));
    assert_eq!(
        apply(&source, true, &[change])?,
        source.replace("-0.05", "-0.15")
    );
    Ok(())
}

#[test]
fn lossless_surgical_replacement_leaves_opaque_bytes_and_outer_comments() -> Result<()> {
    let source = format!(
        "\u{feff}; note µ\r\n{} # end\r\n",
        BOARD.replace('\n', "\r\n")
    );
    let records = records(&source, true)?;
    assert!(
        !records
            .iter()
            .any(|r| matches!(r.tag.as_str(), "vendor" | "uuid" | "embedded_files"))
    );
    assert_eq!(apply(&source, true, &[])?, source);
    let pad = get(&source, "pad")?;
    let changed = pad.text.replace("(size 1 1)", "(size 2 1)");
    assert_eq!(
        apply(&source, true, &[edit(&pad, &changed)])?,
        source.replace("(size 1 1)", "(size 2 1)")
    );
    let model = get(&source, "model")?;
    let updated = model
        .text
        .replace("body.step", "case.wrl")
        .replace("1 2 3", "1 2 4");
    assert_eq!(
        apply(&source, true, &[edit(&model, &updated)])?,
        source.replace(&model.text, &updated)
    );
    assert_eq!(
        apply(&source, true, &[edit(&model, "")])?,
        source.replace(&model.text, "")
    );
    Ok(())
}

#[test]
fn placement_rotation_preserves_local_angles_and_coordinates() -> Result<()> {
    let source = BOARD.replace("(at 0 2 60)", "(at 0 2 ; internal\n 60)");
    let pose = get(&source, "at")?;
    let label = get(&source, "property")?;
    let output = apply(
        &source,
        true,
        &[
            edit(&pose, "(at 4.25 17 120)"),
            edit(&label, &label.text.replace("-2 0", "-3 15")),
        ],
    )?;
    for token in [
        "(at 4.25 17 120)",
        "(at 0 2 ; internal\n 150)",
        "(at 1 -2 90)",
        "(at 0 -3 105)",
        "(at 2 4 90 unlocked)",
        "(angle 90)",
        "(rotate (xyz 0 0 12))",
    ] {
        assert!(output.contains(token), "missing {token} in {output}");
    }
    assert!(records(&source, false)?.iter().all(|r| r.tag != "at"));
    assert!(apply(&source, false, &[edit(&pose, "(at 3 4)")]).is_err());
    Ok(())
}

#[test]
fn adjacent_bare_flags_cannot_change_a_name_or_bypass_a_lock() -> Result<()> {
    let source = "(footprint Name(locked yes)placed(layer F.Cu)(at 0 0))";
    let locked = get(source, "locked")?;
    let output = apply(source, true, &[edit(&locked, "locked")])?;
    let (item, _) = document(&output)?;
    assert_eq!(item.at(1), Some("Name"));
    assert!(flag(&item, "locked")? && flag(&item, "placed")?);
    let pose = get(source, "at")?;
    assert!(
        apply(
            source,
            true,
            &[
                edit(&pose, "(at 10 5 90)"),
                edit(&locked, ""),
                add("(locked yes)")
            ]
        )
        .is_err()
    );
    let named = "(footprint locked (layer F.Cu) (at 0 0))";
    assert!(apply(named, true, &[edit(&get(named, "at")?, "(at 0 1)")]).is_ok());
    Ok(())
}

#[test]
fn board_locks_flip_and_linked_reference_guard() -> Result<()> {
    for lock in ["locked", "(locked yes)"] {
        let source = BOARD.replace("(layer \"F.Cu\")", &format!("{lock} (layer \"F.Cu\")"));
        let pose = get(&source, "at")?;
        let change = || edit(&pose, "(at 0 1 30)");
        assert!(apply(&source, true, &[change()]).is_err());
        let unlock = edit(&get(&source, "locked")?, "(locked no)");
        let result = apply(&source, true, &[unlock, change()])?;
        assert!(result.contains("(locked no)") && result.contains("(at 0 1 30)"));
    }
    let layer = get(BOARD, "layer")?;
    assert!(apply(BOARD, true, &[edit(&layer, "(layer B.Cu)")]).is_err());
    for (source, key) in [
        (BOARD.into(), "property"),
        (
            BOARD.replace("property \"Reference\"", "fp_text reference"),
            "fp_text",
        ),
    ] {
        let field = get(&source, key)?;
        assert!(
            apply(
                &source,
                true,
                &[edit(&field, &field.text.replace("U1", "U2"))]
            )
            .is_err()
        );
        assert!(apply(&source, true, &[edit(&field, "")]).is_err());
        assert!(apply(&source, true, &[add("(property Reference U2)")]).is_err());
    }
    Ok(())
}

#[test]
fn reject_ambiguous_edits_injection_and_pad_rewiring() -> Result<()> {
    let pad = get(BOARD, "pad")?;
    for (before, after) in [
        ("\"1\"", "\"8\""),
        ("smd", "np_thru_hole"),
        ("DATA", "other"),
        ("pad-id", "alias"),
        ("(pinfunction \"D\")", ""),
        ("(unknown_pad (x 1))", ""),
        ("input", "passive"),
        ("(size 1 1)", "(size 0 1)"),
        ("(at 0 2 60)", "(at 0 2 nan)"),
        ("F.Cu", "F.Paste"),
    ] {
        assert!(
            apply(BOARD, true, &[edit(&pad, &pad.text.replace(before, after))]).is_err(),
            "{before} => {after}"
        );
    }
    assert!(apply(BOARD, true, &[edit(&pad, "")]).is_err());
    assert!(apply(BOARD, true, &[add(&pad.text)]).is_err());
    assert!(apply(BOARD, true, &[edit(&pad, &pad.text), edit(&pad, &pad.text)]).is_err());
    assert!(
        apply(
            BOARD,
            true,
            &[Change {
                index: Some(1),
                text: "X".into()
            }]
        )
        .is_err()
    );
    for text in [
        "(descr OK)(tags bad)",
        "(layer B.Cu)",
        "(at 0 0)",
        "(embedded_files)",
        "(hidden_extra file)",
        "(model x (scale (xyz 1 0 1)))",
        "(property P V (uuid pad-id))",
        "(attr smd through_hole)",
        "(zone_connect 9)",
        "(clearance -1)",
    ] {
        assert!(apply(BOARD, true, &[add(text)]).is_err(), "{text}");
    }
    Ok(())
}

#[test]
fn custom_pad_geometry_margins_and_drills() -> Result<()> {
    let source = "(footprint Test (layer F.Cu) (pad 7 smd rect (at 0 0)(size 2 2)(layers F.Cu)))";
    let pad = get(source, "pad")?;
    let custom = "(pad 7 smd custom (at 1 0) (size 2 2)(layers F.Cu F.Mask F.Paste)
       (solder_mask_margin 0.1)(solder_paste_margin -0.02)(solder_paste_margin_ratio -0.1)
       (options (anchor rect)(clearance outline))
       (primitives (gr_poly(pts(xy 0 0)(xy 2 0)(xy 1 1))(width 0)(fill yes))
                   (gr_line(start 0 0)(end 2 0)(width 0.1))
                   (gr_arc(start 1 0)(mid 0 1)(end -1 0)(width 0.2))))";
    let trap = "(pad 7 smd trapezoid (at 0 0)(size 2 2)(rect_delta 0.5 0)(layers F.Cu))";
    let chamfer =
        "(pad 7 thru_hole roundrect(at 0 0)(size 2 2)(drill oval 1 1.2(offset 0.1 0))(layers *.Cu)
        (chamfer top_left bottom_right)(chamfer_ratio 0.2)(roundrect_rratio 0.1)(zone_connect 2))";
    for record in [custom, trap, chamfer] {
        assert!(apply(source, false, &[edit(&pad, record)])?.contains(record));
    }
    for text in [
        custom.replace("(xy 1 1)", ""),
        custom.replace("0.1)", "NaN)"),
        custom.replace("anchor rect", "anchor x"),
        trap.replace("0.5", "3"),
        chamfer.replace("0.2", "0.8"),
        chamfer.replace("1.2", "3.2"),
    ] {
        assert!(
            apply(source, false, &[edit(&pad, &text)]).is_err(),
            "{text}"
        );
    }
    let mechanical =
        "(pad \"\" np_thru_hole circle (at 0 0)(size 2 2)(drill 2)(layers *.Cu *.Mask))";
    let result = apply(source, false, &[add(mechanical)])?;
    let hole = records(&result, false)?.pop().ok_or("Missing drill")?;
    assert!(apply(&result, false, &[edit(&hole, "")])?.contains("(pad 7"));
    Ok(())
}

#[test]
fn validate_groups_zones_and_graphics_together() -> Result<()> {
    let zone =
        "(zone (net 0) (net_name \"\") (layer F.Cu)(uuid z)(hatch edge 0.5)(keepout(tracks not_allowed)(vias allowed))
        (polygon (pts (xy 0 0)(xy 2 0)(xy 2 2)(xy 0 2))))";
    let line =
        "(fp_line(start 0 0)(end 2 0)(stroke(width 0.1)(type solid))(layer F.SilkS)(uuid l))";
    let group = "(group \"Example\"(uuid g)(members l z))";
    let source = apply(
        SIMPLE,
        false,
        &[
            add(zone),
            add(line),
            add(group),
            add("(attr smd dnp)"),
            add("(clearance 0.2)"),
            add("placed"),
        ],
    )?;
    let item = get(&source, "fp_line")?;
    let group_item = get(&source, "group")?;
    assert!(apply(&source, false, &[edit(&item, "")]).is_err());
    assert!(
        apply(
            &source,
            false,
            &[
                edit(&item, ""),
                edit(&group_item, &group.replace("l z", "z"))
            ]
        )
        .is_ok()
    );
    assert!(
        apply(
            &source,
            false,
            &[
                add("(group X (id h)(members g))"),
                edit(&group_item, &group.replace("l z", "h"))
            ]
        )
        .is_err()
    );
    assert!(apply(&source, false, &[add("(group X (id h)(members z))")]).is_err());
    assert!(apply(SIMPLE, false, &[add(&zone.replace("not_allowed", "maybe"))]).is_err());
    assert!(apply(SIMPLE, false, &[add(&line.replace("0.1", "-1"))]).is_err());
    Ok(())
}
