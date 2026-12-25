use super::{Drawing, Geometry};

// Physical pads in channel order. The first number of each group is the
// output. The IEEE libraries put both rails on every gate.
fn channels(name: &str) -> Option<&'static [&'static str]> {
    Some(match name {
        "4001" | "4011" | "4030" | "4070" | "4071" | "4077" | "4081" => {
            &["3 1 2", "4 5 6", "10 8 9", "11 12 13"]
        }
        "4002" | "4012" | "4072" | "4082" => &["1 2 3 4 5", "13 9 10 11 12"],
        "4023" | "4025" | "4073" | "4075" => &["9 1 2 8", "6 3 4 5", "10 11 12 13"],
        "4068" | "4078" => &["1 2 3 4 5 9 10 11 12"],
        "4069" | "7404" | "7405" | "7406" | "7407" | "7416" | "7417" => {
            &["2 1", "4 3", "6 5", "8 9", "10 11", "12 13"]
        }
        "7400" | "7403" | "7408" | "7409" | "7432" | "7486" => {
            &["3 1 2", "6 4 5", "8 9 10", "11 12 13"]
        }
        "7401" | "7402" | "7433" | "7439" => &["1 2 3", "4 5 6", "10 8 9", "13 11 12"],
        "7410" | "7411" | "7412" | "7427" => &["12 1 2 13", "6 3 4 5", "8 9 10 11"],
        "7420" | "7421" | "7422" => &["6 1 2 4 5", "8 9 10 12 13"],
        "7430" => &["8 1 2 3 4 5 6 11 12"],
        _ => return None,
    })
}

pub(super) fn check(body: &Drawing, lib: &str, name: &str, unit: u16) {
    if lib == "74xx" || (lib == "74xx_IEEE" && matches!(name, "7451" | "7454" | "74LS55")) {
        check_and_or_invert(body, name, unit);
        return;
    }
    if !lib.ends_with("_IEEE") {
        return;
    }
    let Some(groups) = channels(name) else {
        return;
    };
    let pin = |n: &str| {
        body.terminal(n)
            .unwrap_or_else(|| panic!("{lib} {name} gate {unit} pin {n}"))
    };
    let (output, inputs) = groups[usize::from(unit - 1)]
        .split_once(' ')
        .unwrap_or_else(|| panic!("{name} has no inputs"));
    for n in ["7", "14"] {
        assert_eq!(pin(n).electrical, "power_in");
    }
    for n in inputs.split_whitespace() {
        assert_eq!(pin(n).electrical, "input");
    }
    let open = matches!(
        name,
        "7401"
            | "7403"
            | "7405"
            | "7406"
            | "7407"
            | "7409"
            | "7412"
            | "7416"
            | "7417"
            | "7422"
            | "7433"
            | "7439"
    );
    assert_eq!(
        pin(output).electrical,
        if open { "open_collector" } else { "output" }
    );
    if matches!(name, "4068" | "4078") {
        assert_eq!(pin("13").electrical, "output");
        assert_eq!(pin("13").shape, "inverted");
    }
    if body.style_name == "IEC 60617" {
        let invert = matches!(
            name,
            "4001"
                | "4002"
                | "4011"
                | "4012"
                | "4023"
                | "4025"
                | "4069"
                | "4077"
                | "7400"
                | "7401"
                | "7402"
                | "7403"
                | "7404"
                | "7405"
                | "7406"
                | "7410"
                | "7412"
                | "7416"
                | "7420"
                | "7422"
                | "7427"
                | "7430"
                | "7433"
                | "7439"
        );
        assert_eq!(pin(output).shape, if invert { "inverted" } else { "line" });
        let mark = match name {
            "4001" | "4002" | "4025" | "4071" | "4072" | "4075" | "4078" | "7402" | "7427"
            | "7432" | "7433" => "≥1",
            "4030" | "4070" | "4077" | "7486" => "=1",
            "4069" | "7404" | "7405" | "7406" | "7407" | "7416" | "7417" => "1",
            _ => "&",
        };
        assert!(
            body.artwork
                .graphics
                .iter()
                .any(|g| matches!(&g.geometry,Geometry::Text{label} if label.value==mark))
        );
        check_driver(body, name, open);
    }
}

fn check_driver(body: &Drawing, name: &str, open: bool) {
    let mut strokes = body
        .artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Polyline { points } => Some(points),
            _ => None,
        });
    if open {
        let diamond = strokes
            .next()
            .unwrap_or_else(|| panic!("{name} missing diamond"));
        assert_eq!(diamond.len(), 5);
        assert_eq!(diamond[0], diamond[4]);
        let underline = strokes
            .next()
            .unwrap_or_else(|| panic!("{name} missing underline"));
        assert_eq!(underline.len(), 2);
        assert!(underline.iter().all(|p| p[1] == diamond[2][1]));
    }
    let buffer = matches!(name, "7406" | "7407" | "7416" | "7417" | "7433" | "7439");
    assert_eq!(strokes.next().map(Vec::len), buffer.then_some(4));
    assert!(strokes.next().is_none());
}

fn check_and_or_invert(body: &Drawing, name: &str, unit: u16) {
    let (terms, output): (&[&str], _) = match (name, unit) {
        ("7451", 1) => (&["1 13", "9 10"], "8"),
        ("7451" | "74LS51", 2) => (&["2 3", "4 5"], "6"),
        ("7454", 1) => (&["1 13", "2 3", "4 5", "9 10"], "8"),
        ("74LS54N", 1) => (&["1 2", "3 4 5", "9 10 11", "12 13"], "6"),
        ("74LS55", 1) => (&["1 2 3 4", "10 11 12 13"], "8"),
        ("74LS51", 1) => (&["1 12 13", "9 10 11"], "8"),
        _ => return,
    };
    let pin = |n: &str| body.terminal(n).unwrap_or_else(|| panic!("{name} pad {n}"));
    assert_eq!(pin(output).electrical, "output");
    assert_eq!(pin(output).shape, "inverted");
    if body.style_name != "IEC 60617" {
        return;
    }
    let mut cuts: Vec<_> = body
        .artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Polyline { points } if points.len() == 2 && points[0][1] == points[1][1] => {
                Some(points[0][1])
            }
            _ => None,
        })
        .collect();
    cuts.sort_unstable_by(|a, b| b.cmp(a));
    assert_eq!(cuts.len() + 1, terms.len());
    // Each compartment must contain the inputs of exactly one AND term.
    for (index, term) in terms.iter().enumerate() {
        for n in term.split_whitespace() {
            let p = pin(n);
            assert_eq!(p.electrical, "input");
            assert_eq!(
                cuts.iter().filter(|&&y| y > p.position_nm[1]).count(),
                index
            );
        }
    }
    let labels: Vec<_> = body
        .artwork
        .graphics
        .iter()
        .filter_map(|g| match &g.geometry {
            Geometry::Text { label } => Some(label.value.as_str()),
            _ => None,
        })
        .collect();
    assert_eq!(labels.iter().filter(|&&s| s == "&").count(), terms.len());
    assert!(labels.contains(&"≥1"));
}
