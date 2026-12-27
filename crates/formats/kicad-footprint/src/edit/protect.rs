//! Immutable identities, forward-compatible clauses and reference checks.
use super::{Node, Result, flag, tag};
use std::collections::{BTreeMap, BTreeSet};

fn mechanical(node: &Node) -> bool {
    node.at(1) == Some("")
        && node.at(2) == Some("np_thru_hole")
        && ["net", "pinfunction", "pintype", "sim_electrical_type"]
            .iter()
            .all(|key| node.child(key).is_none())
}

fn protected_name(n: &Node) -> bool {
    matches!(tag(n), "property" | "fp_text")
        && n.at(1)
            .is_some_and(|s| s.eq_ignore_ascii_case("Reference") || s.eq_ignore_ascii_case("Value"))
}

fn reference(n: &Node) -> bool {
    protected_name(n) && n.at(1).is_some_and(|s| s.eq_ignore_ascii_case("Reference"))
}

// Unsupported nested clauses are opaque. Compare their complete trees,
// including the containing records, before accepting a replacement.
fn writable(parent: &str, key: &str) -> bool {
    // Scope names to their parent. A vendor extension with a familiar
    // keyword in an unexpected position must remain opaque.
    let allowed=match parent {
        "pad"=>"at size layers drill locked property clearance solder_mask_margin solder_paste_margin
                solder_paste_ratio solder_paste_margin_ratio zone_connect thermal_width thermal_bridge_width thermal_gap
                thermal_bridge_angle die_length roundrect_rratio chamfer chamfer_ratio rect_delta
                options primitives remove_unused_layers keep_end_layers zone_layer_connections",
        "drill"=>"offset",
        "options"=>"anchor clearance",
        "primitives"=>"gr_line gr_arc gr_rect gr_circle gr_curve gr_poly",
        "fp_line"|"fp_rect"|"fp_arc"|"fp_circle"|"fp_poly"|"fp_curve"|
        "gr_line"|"gr_rect"|"gr_arc"|"gr_circle"|"gr_poly"|"gr_curve"=>
            "start end center mid pts layer stroke width fill locked solder_mask_margin",
        "pts"=>"xy arc",
        "arc"=>"start mid end",
        "stroke"=>"width type color",
        "property"|"fp_text"|"fp_text_box"=>
            "at layer hide show_name do_not_autoplace locked unlocked effects start end pts
            angle margins border stroke knockout",
        "effects"=>"font justify hide",
        "font"=>"face size thickness bold italic line_spacing color",
        "model"=>"at offset rotate scale opacity hide",
        "at"|"offset"|"rotate"|"scale"=>"xyz",
        "zone"=>"layer layers locked name hatch priority connect_pads min_thickness filled_areas_thickness
                keepout placement polygon fill",
        "connect_pads"=>"clearance",
        "polygon"=>"pts",
        "keepout"=>"tracks vias pads copperpour footprints",
        "placement"=>"enabled sheetname component_class",
        "fill"=>"mode thermal_bridge_width thermal_gap smoothing radius island_removal_mode
                island_area_min hatch_thickness hatch_gap hatch_orientation hatch_smoothing_level
                hatch_smoothing_value hatch_border_algorithm hatch_min_hole_area",
        "group"=>"members locked",
        _=>return false,
    };
    allowed.split_ascii_whitespace().any(|name| name == key)
}

fn opaque<'a>(n: &'a Node, path: &str, items: &mut Vec<(String, &'a Node)>) {
    for child in n.items().iter().skip(1).filter(|n| n.text().is_none()) {
        match child.at(0) {
            Some("uuid" | "tstamp" | "id") if path.is_empty() => (),
            Some("net" | "net_name")
                if n.at(0) == Some("zone")
                    && child.items().len() == 2
                    && matches!(
                        (child.at(0), child.at(1)),
                        (Some("net"), Some("0" | "")) | (Some("net_name"), Some(""))
                    ) => {}
            Some(key) if writable(tag(n), key) => opaque(child, &format!("{path}/{key}"), items),
            _ => items.push((path.to_owned(), child)),
        }
    }
}

fn extensions(node: Option<&Node>) -> Vec<(String, &Node)> {
    let mut items = Vec::new();
    if let Some(n) = node {
        opaque(n, "", &mut items);
    }
    items
}

pub fn check(previous: Option<&Node>, next: Option<&Node>, board: bool) -> Result<()> {
    if let (Some(a), Some(b)) = (previous, next) {
        if tag(a) != tag(b) {
            return Err("Changing the record type is not allowed".into());
        }
        for key in [
            "uuid",
            "tstamp",
            "id",
            "net",
            "net_name",
            "pinfunction",
            "pintype",
        ] {
            if !a.children(key).eq(b.children(key)) {
                return Err(format!("Cannot change footprint {key}"));
            }
        }
        match tag(a) {
            _ if board && reference(a) && a.at(2) != b.at(2) => {
                return Err("Cannot rename a linked board reference".into());
            }
            "layer" if board && a != b => {
                return Err("Changing board side requires a full footprint flip".into());
            }
            "pad"
                if a.at(1) != b.at(1)
                    || (a.at(2) == Some("np_thru_hole")) != (b.at(2) == Some("np_thru_hole")) =>
            {
                return Err("Cannot renumber pads or change mechanical pad identity".into());
            }
            "property" | "fp_text"
                if a.at(1) != b.at(1) && (protected_name(a) || protected_name(b)) =>
            {
                return Err("Cannot change the reference or value field role".into());
            }
            _ => (),
        }
    } else if let Some(node) = previous.or(next) {
        match tag(node) {
            _ if board && reference(node) => {
                return Err("Cannot add or remove a linked board reference".into());
            }
            "layer" | "at" => {
                return Err("Cannot remove or append footprint placement records".into());
            }
            "pad" if !mechanical(node) => return Err("Cannot add or remove electrical pads".into()),
            _ if previous.is_some() && protected_name(node) => {
                return Err("Cannot remove reference or value fields".into());
            }
            _ => (),
        }
    }
    if extensions(previous) != extensions(next) {
        return Err(
            "Preserve all unsupported footprint clauses, embedded data and net assignments".into(),
        );
    }
    Ok(())
}

fn identifier(n: &Node) -> Result<Option<&str>> {
    let mut id = None;
    for field in n
        .items()
        .iter()
        .skip(1)
        .filter(|c| matches!(c.at(0), Some("uuid" | "tstamp" | "id")))
    {
        let Some(value) = field.at(1).filter(|s| !s.is_empty() && s.len() <= 128) else {
            return Err("Invalid footprint identifier".into());
        };
        if field.items().len() != 2 || id.replace(value).is_some() {
            return Err("Ambiguous footprint identifier".into());
        }
    }
    Ok(id)
}

fn groups(root: &Node, ids: &BTreeSet<String>) -> Result<()> {
    let mut owner = BTreeMap::new();
    for group in root.children("group") {
        let id = identifier(group)?
            .ok_or("Missing group UUID")?
            .to_ascii_lowercase();
        let members = group.child("members").ok_or("Missing group members")?;
        if members.items().len() < 2 || group.children("members").count() != 1 {
            return Err("Expected one nonempty group member list".into());
        }
        for item in &members.items()[1..] {
            let member = item
                .text()
                .ok_or("Invalid group member")?
                .to_ascii_lowercase();
            if !ids.contains(&member) {
                return Err(format!("Unknown group member {member}"));
            }
            if owner.insert(member, id.clone()).is_some() {
                return Err("Group member assigned more than once".into());
            }
        }
    }
    // One incoming parent per member. Walk iteratively to avoid deep recursion.
    let mut finished = BTreeSet::new();
    for start in owner.keys() {
        let mut path = BTreeSet::new();
        let mut cursor = start;
        while let Some(parent) = owner.get(cursor) {
            if finished.contains(cursor) {
                break;
            }
            if !path.insert(cursor) {
                return Err("Cyclic footprint group membership".into());
            }
            cursor = parent;
        }
        finished.extend(path);
    }
    Ok(())
}

pub fn verify(root: &Node) -> Result<()> {
    let root_id = identifier(root)?;
    for name in ["locked", "placed"] {
        flag(root, name)?;
    }
    let mut ids = BTreeSet::new();
    let mut properties = BTreeSet::new();
    let mut singleton = BTreeSet::new();
    for n in &root.items()[2..] {
        let key = tag(n);
        if matches!(
            key,
            "at" | "layer"
                | "attr"
                | "descr"
                | "tags"
                | "height"
                | "private_layers"
                | "zone_connect"
                | "solder_mask_margin"
                | "solder_paste_margin"
                | "solder_paste_margin_ratio"
                | "solder_paste_ratio"
                | "thermal_width"
                | "thermal_gap"
                | "clearance"
                | "autoplace_cost90"
                | "autoplace_cost180"
        ) {
            let name = if key == "solder_paste_ratio" {
                "solder_paste_margin_ratio"
            } else {
                key
            };
            if !singleton.insert(name) {
                return Err(format!("Duplicate footprint {name}"));
            }
        }
        if (key == "property" || protected_name(n))
            && !properties.insert(n.require(1).map_err(|e| e.to_string())?.to_lowercase())
        {
            return Err("Duplicate footprint property".into());
        }
        if let Some(id) = identifier(n)?
            && (root_id.is_some_and(|parent| parent.eq_ignore_ascii_case(id))
                || !ids.insert(id.to_ascii_lowercase()))
        {
            return Err(format!("Duplicate footprint UUID {id}"));
        }
    }
    groups(root, &ids)
}
