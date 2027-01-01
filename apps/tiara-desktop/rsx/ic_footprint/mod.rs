//! Draft IC land patterns. The native encoder owns geometry and fabrication checks.
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

crate::instrument_view!(IcFootprintWizard, PreviewResponse, PreviewQuery, render);

#[derive(Deserialize)]
struct PreviewResponse {
    pads: Option<usize>,
    error: Option<String>,
}

#[derive(Serialize)]
struct PreviewQuery {
    spec: Option<Spec>,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "UPPERCASE")]
enum Family {
    Dip,
    Sip,
    Zip,
    Pga,
    Spga,
    Sop,
    Lcc,
    Qfp,
    Bga,
    Sbga,
}

impl Family {
    const ALL: [Self; 10] = [
        Self::Dip,
        Self::Sip,
        Self::Zip,
        Self::Pga,
        Self::Spga,
        Self::Sop,
        Self::Lcc,
        Self::Qfp,
        Self::Bga,
        Self::Sbga,
    ];

    const fn code(self) -> &'static str {
        match self {
            Self::Dip => "DIP",
            Self::Sip => "SIP",
            Self::Zip => "ZIP",
            Self::Pga => "PGA",
            Self::Spga => "SPGA",
            Self::Sop => "SOP",
            Self::Lcc => "LCC",
            Self::Qfp => "QFP",
            Self::Bga => "BGA",
            Self::Sbga => "SBGA",
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Spga => "Staggered PGA",
            Self::Sbga => "Staggered BGA",
            _ => self.code(),
        }
    }

    const fn through(self) -> bool {
        matches!(
            self,
            Self::Dip | Self::Sip | Self::Zip | Self::Pga | Self::Spga
        )
    }

    const fn staggered(self) -> bool {
        matches!(self, Self::Spga | Self::Sbga)
    }

    const fn grid(self) -> bool {
        self.staggered() || matches!(self, Self::Pga | Self::Bga)
    }

    const fn linear(self) -> bool {
        matches!(self, Self::Sip | Self::Zip)
    }

    const fn dual(self) -> bool {
        matches!(self, Self::Dip | Self::Sop)
    }

    const fn quad(self) -> bool {
        matches!(self, Self::Lcc | Self::Qfp)
    }

    const fn shapes(self) -> [Shape; 3] {
        if self.through() {
            [Shape::Round, Shape::Square, Shape::Octagon]
        } else {
            [Shape::Round, Shape::Rect, Shape::RoundRect]
        }
    }
}

#[derive(Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
enum Shape {
    Round,
    Square,
    Octagon,
    Rect,
    RoundRect,
}

impl Shape {
    const fn paired(self) -> bool {
        !matches!(self, Self::Rect | Self::RoundRect)
    }

    const fn code(self) -> &'static str {
        match self {
            Self::Round => "round",
            Self::Square => "square",
            Self::Octagon => "octagon",
            Self::Rect => "rect",
            Self::RoundRect => "roundRect",
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Round => "Round",
            Self::Square => "Square",
            Self::Octagon => "Octagon",
            Self::Rect => "Rectangle",
            Self::RoundRect => "Rounded rectangle",
        }
    }
}

#[derive(Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Unit {
    Mm,
    Mil,
}

impl Unit {
    const fn code(self) -> &'static str {
        match self {
            Self::Mm => "mm",
            Self::Mil => "mil",
        }
    }
}

#[derive(Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Numbering {
    Grid,
    Numeric,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Spec {
    family: Family,
    unit: Unit,
    name: String,
    body_width: f64,
    body_length: f64,
    height: f64,
    mark: f64,
    columns: f64,
    rows: f64,
    pitch_x: f64,
    pitch_y: f64,
    span_x: f64,
    span_y: f64,
    pad_width: f64,
    pad_length: f64,
    shape: Shape,
    drill_width: f64,
    drill_length: f64,
    numbering: Numbering,
    clockwise: bool,
}

impl Spec {
    const fn base(family: Family) -> Self {
        let drill = if family.through() { 0.8 } else { 0.0 };
        Self {
            family,
            unit: Unit::Mm,
            name: String::new(),
            body_width: 6.35,
            body_length: 10.16,
            height: 4.0,
            mark: 0.5,
            columns: 2.0,
            rows: 4.0,
            pitch_x: 7.62,
            pitch_y: 2.54,
            span_x: 0.0,
            span_y: 0.0,
            pad_width: 1.6,
            pad_length: 1.6,
            shape: Shape::Round,
            drill_width: drill,
            drill_length: drill,
            numbering: if family.grid() {
                Numbering::Grid
            } else {
                Numbering::Numeric
            },
            clockwise: false,
        }
    }

    fn preset(family: Family, unit: Unit) -> Self {
        let base = Self::base(family);
        let mut spec = match family {
            Family::Dip => Self { mark: 1.0, ..base },
            Family::Sip => Self {
                body_width: 20.32,
                body_length: 2.54,
                columns: 8.0,
                rows: 1.0,
                pitch_x: 2.54,
                pitch_y: 0.0,
                ..base
            },
            Family::Zip => Self {
                body_width: 10.16,
                body_length: 5.08,
                columns: 8.0,
                rows: 2.0,
                pitch_x: 1.27,
                ..base
            },
            Family::Sop => Self {
                body_width: 3.9,
                body_length: 4.9,
                height: 1.75,
                pitch_x: 5.4,
                pitch_y: 1.27,
                shape: Shape::RoundRect,
                pad_width: 1.5,
                pad_length: 0.6,
                ..base
            },
            Family::Lcc | Family::Qfp => Self {
                body_width: 7.0,
                body_length: 7.0,
                height: 1.5,
                columns: 8.0,
                rows: 8.0,
                pitch_x: 0.8,
                pitch_y: 0.8,
                span_x: 8.5,
                span_y: 8.5,
                pad_width: 1.5,
                pad_length: 0.45,
                shape: if family == Family::Lcc {
                    Shape::Rect
                } else {
                    Shape::RoundRect
                },
                ..base
            },
            Family::Pga | Family::Spga | Family::Bga | Family::Sbga => {
                let (body, pitch) = match family {
                    Family::Pga => (12.7, 2.54),
                    Family::Spga => (12.6, 1.8),
                    Family::Bga => (6.0, 1.0),
                    _ => (6.0, 0.8),
                };
                let side = if family.staggered() { 7.0 } else { 5.0 };
                let pad = if family.through() { 1.6 } else { 0.5 };
                Self {
                    body_width: body,
                    body_length: body,
                    height: if family.through() { 3.0 } else { 1.2 },
                    columns: side,
                    rows: side,
                    pitch_x: pitch,
                    pitch_y: pitch,
                    pad_width: pad,
                    pad_length: pad,
                    ..base
                }
            }
        };
        spec.name = spec.default_name();
        spec.convert(unit);
        spec
    }

    fn count(&self) -> f64 {
        match self.family {
            Family::Spga | Family::Sbga => (self.columns * self.rows / 2.0).ceil(),
            Family::Pga | Family::Bga => self.columns * self.rows,
            Family::Dip | Family::Sop => 2.0 * self.rows,
            Family::Lcc | Family::Qfp => 2.0 * (self.columns + self.rows),
            Family::Sip | Family::Zip => self.columns,
        }
    }

    fn default_name(&self) -> String {
        let count = self.count();
        let family = self.family.code();
        if count > 0.0 && count.fract() == 0.0 {
            format!("IC_{family}{count}")
        } else {
            format!("IC_{family}")
        }
    }

    fn convert(&mut self, unit: Unit) {
        if self.unit == unit {
            return;
        }
        // Match the native nanometre grid, including linked pad dimensions.
        for value in [
            &mut self.body_width,
            &mut self.body_length,
            &mut self.height,
            &mut self.mark,
            &mut self.pitch_x,
            &mut self.pitch_y,
            &mut self.span_x,
            &mut self.span_y,
            &mut self.pad_width,
            &mut self.pad_length,
            &mut self.drill_width,
            &mut self.drill_length,
        ] {
            *value = match unit {
                Unit::Mm => (*value * 25_400.0).round() / 1e6,
                Unit::Mil => (((*value * 1e6).round() / 25_400.0) * 1e8).round() / 1e8,
            };
        }
        self.unit = unit;
    }

    fn error(&self) -> Option<&'static str> {
        if self.name.is_empty()
            || self.name.ends_with('.')
            || !self
                .name
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"+_.-".contains(&b))
        {
            return Some("Use letters A–Z, digits, +, _, - or a period inside the footprint name.");
        }
        if ![self.columns, self.rows]
            .into_iter()
            .all(|n| n > 0.0 && n.fract() == 0.0)
            || self.count() > 4096.0
        {
            return Some("Use positive whole numbers for pad counts, with at most 4,096 pads.");
        }
        let invalid = |n: f64| !n.is_finite() || n <= 0.0;
        if [
            self.body_width,
            self.body_length,
            self.height,
            self.pitch_x,
            self.pad_width,
            self.pad_length,
        ]
        .into_iter()
        .any(invalid)
            || (self.family != Family::Sip && invalid(self.pitch_y))
            || (self.family.through() && (invalid(self.drill_width) || invalid(self.drill_length)))
            || (self.family.quad() && (invalid(self.span_x) || invalid(self.span_y)))
        {
            return Some(
                "Enter a positive value for every dimension except the optional orientation mark.",
            );
        }
        if !self.mark.is_finite()
            || self.mark < 0.0
            || 2.0 * self.mark >= self.body_width.min(self.body_length)
        {
            return Some(
                "The orientation mark must be zero or less than half the shorter body side.",
            );
        }
        None
    }
}

#[derive(Clone, Copy)]
struct Editor {
    spec: Signal<Spec>,
    send: Callback<PreviewQuery>,
}

impl Editor {
    fn preview(self) {
        let spec = self.spec.peek();
        self.send.call(PreviewQuery {
            spec: spec.error().is_none().then(|| Spec::clone(&spec)),
        });
    }

    fn edit(mut self, change: impl FnOnce(&mut Spec)) {
        change(&mut self.spec.write());
        self.preview();
    }

    fn dimension(
        self,
        label: &'static str,
        value: f64,
        count: bool,
        change: fn(&mut Spec, f64),
    ) -> Element {
        let text = if value.is_finite() {
            value.to_string()
        } else {
            String::new()
        };
        rsx! {
            label {
                "{label}"
                input {
                    r#type: "number",
                    step: if count { "1" } else { "any" },
                    inputmode: if count { "numeric" } else { "decimal" },
                    value: text,
                    oninput: move |event| {
                        let number = event.value().parse().unwrap_or(f64::NAN);
                        self.edit(|spec| {
                            let auto = count && spec.name == spec.default_name();
                            change(spec, number);
                            if auto {
                                spec.name = spec.default_name();
                            }
                        });
                    },
                }
            }
        }
    }
}

fn render(response: &PreviewResponse, send: Callback<PreviewQuery>) -> Element {
    let spec = use_signal(|| Spec::preset(Family::Dip, Unit::Mm));
    let editor = Editor { spec, send };
    use_effect(move || editor.preview());
    let current = spec.read();
    rsx! {
        {header(&current, editor)}
        div {
            class: "ic-grid",
            div {
                class: "ic-inputs",
                {body_fields(&current, editor)}
                {layout(&current, editor)}
                {pads(&current, editor)}
            }
            {preview(&current, response)}
        }
    }
}

fn focus(event: MountedEvent) {
    spawn(async move {
        let _ = event.set_focus(true).await;
    });
}

fn header(spec: &Spec, editor: Editor) -> Element {
    let family = spec.family;
    let unit = spec.unit;
    rsx! {
        div {
            class: "ic-top",
            label {
                "Package family"
                select {
                    value: family.code(),
                    onmounted: focus,
                    onchange: move |event| {
                        let code = event.value();
                        if let Some(next) = Family::ALL.into_iter().find(|f| f.code() == code) {
                            editor.edit(|draft| {
                                let mut preset = Spec::preset(next, unit);
                                if draft.name != draft.default_name() {
                                    preset.name = std::mem::take(&mut draft.name);
                                }
                                *draft = preset;
                            });
                        }
                    },
                    for through in [true, false] {
                        optgroup {
                            label: if through { "Through-hole" } else { "Surface-mount" },
                            for item in Family::ALL.into_iter().filter(|item| item.through() == through) {
                                option {
                                    value: item.code(),
                                    selected: family == item,
                                    "{item.label()}"
                                }
                            }
                        }
                    }
                }
            }
            label {
                "Footprint name"
                input {
                    value: "{spec.name}",
                    autocomplete: "off",
                    spellcheck: "false",
                    oninput: move |event| editor.edit(|draft| draft.name = event.value()),
                }
            }
            label {
                "Units"
                select {
                    value: unit.code(),
                    onchange: move |event| {
                        let next = if event.value() == "mm" { Unit::Mm } else { Unit::Mil };
                        editor.edit(|draft| draft.convert(next));
                    },
                    option { value: "mm", "mm" }
                    option { value: "mil", "mil" }
                }
            }
            button {
                r#type: "button",
                onclick: move |_| editor.edit(|draft| *draft = Spec::preset(family, unit)),
                "Reset preset"
            }
        }
    }
}

fn body_fields(spec: &Spec, editor: Editor) -> Element {
    let dual = spec.family.dual();
    let mark = if dual { "Notch radius" } else { "Corner clip" };
    rsx! {
        fieldset {
            legend { "Body · {spec.unit.code()}" }
            div {
                class: "ic-fields",
                {editor.dimension("Body width", spec.body_width, false, |s, n| s.body_width = n)}
                {editor.dimension("Body length", spec.body_length, false, |s, n| s.body_length = n)}
                {editor.dimension("Height", spec.height, false, |s, n| s.height = n)}
                {editor.dimension(mark, spec.mark, false, |s, n| s.mark = n)}
            }
            p { "Set the {mark.to_ascii_lowercase()} to zero to omit the orientation mark." }
        }
    }
}

fn layout(spec: &Spec, editor: Editor) -> Element {
    let family = spec.family;
    let columns = if family.linear() {
        "Total pins"
    } else if family.quad() {
        "Pins top / bottom"
    } else {
        "Columns"
    };
    let rows = if family.dual() {
        "Pins per side"
    } else if family.quad() {
        "Pins left / right"
    } else {
        "Rows"
    };
    let (pitch_x, pitch_y) = match family {
        Family::Dip | Family::Sop => ("Row spacing", "Pin pitch"),
        Family::Zip => ("Sequential pitch", "Row spacing"),
        _ => ("Pitch X", "Pitch Y"),
    };
    rsx! {
        fieldset {
            legend { "Pad layout · {spec.unit.code()}" }
            div {
                class: "ic-fields",
                if !family.dual() {
                    {editor.dimension(columns, spec.columns, true, |s, n| s.columns = n)}
                }
                if !family.linear() {
                    {editor.dimension(rows, spec.rows, true, |s, n| s.rows = n)}
                }
                {editor.dimension(pitch_x, spec.pitch_x, false, |s, n| s.pitch_x = n)}
                if family != Family::Sip {
                    {editor.dimension(pitch_y, spec.pitch_y, false, |s, n| s.pitch_y = n)}
                }
                if family.quad() {
                    {editor.dimension("Span X", spec.span_x, false, |s, n| s.span_x = n)}
                    {editor.dimension("Span Y", spec.span_y, false, |s, n| s.span_y = n)}
                }
                {numbering(spec, editor)}
            }
            if family.quad() {
                p { "Spans are measured between opposite pad centres." }
            }
            if family.staggered() {
                p { "Every other grid position is populated, starting at the upper left." }
            }
            if spec.numbering == Numbering::Grid {
                p { "Rows skip I, O, Q, S, X and Z. A1 is at the upper left." }
            }
        }
    }
}

fn numbering(spec: &Spec, editor: Editor) -> Element {
    let family = spec.family;
    let (normal, reverse) = if family.linear() {
        ("Left to right", "Right to left")
    } else if family.grid() {
        ("Down columns", "Across rows")
    } else {
        ("Counterclockwise", "Clockwise")
    };
    rsx! {
        if family.grid() {
            label {
                "Numbering"
                select {
                    value: if spec.numbering == Numbering::Grid { "grid" } else { "numeric" },
                    onchange: move |event| editor.edit(|draft| {
                        draft.numbering = if event.value() == "grid" { Numbering::Grid } else { Numbering::Numeric };
                        draft.clockwise = false;
                    }),
                    option { value: "grid", "Grid (A1)" }
                    option { value: "numeric", "Numeric" }
                }
            }
        }
        if spec.numbering == Numbering::Numeric {
            label {
                "Direction"
                select {
                    value: if spec.clockwise { "reverse" } else { "normal" },
                    onchange: move |event| editor.edit(|draft| draft.clockwise = event.value() == "reverse"),
                    option { value: "normal", "{normal}" }
                    option { value: "reverse", "{reverse}" }
                }
            }
        }
    }
}

fn pads(spec: &Spec, editor: Editor) -> Element {
    let family = spec.family;
    let title = if family.through() {
        "Pads and holes"
    } else {
        "Pads"
    };
    let width = match spec.shape {
        Shape::Round => "Pad diameter",
        Shape::Square | Shape::Octagon => "Pad size",
        Shape::Rect | Shape::RoundRect => "Pad width",
    };
    rsx! {
        fieldset {
            legend { "{title} · {spec.unit.code()}" }
            div {
                class: "ic-fields",
                label {
                    "Pad shape"
                    select {
                        value: spec.shape.code(),
                        onchange: move |event| {
                            let code = event.value();
                            if let Some(shape) = family.shapes().into_iter().find(|s| s.code() == code) {
                                editor.edit(|draft| {
                                    draft.shape = shape;
                                    if shape.paired() {
                                        draft.pad_length = draft.pad_width;
                                    }
                                });
                            }
                        },
                        for shape in family.shapes() {
                            option {
                                value: shape.code(),
                                selected: shape == spec.shape,
                                "{shape.label()}"
                            }
                        }
                    }
                }
                {editor.dimension(width, spec.pad_width, false, |s, n| {
                    s.pad_width = n;
                    if s.shape.paired() {
                        s.pad_length = n;
                    }
                })}
                if !spec.shape.paired() {
                    {editor.dimension("Pad length", spec.pad_length, false, |s, n| s.pad_length = n)}
                }
                if family.through() {
                    {editor.dimension("Drill width", spec.drill_width, false, |s, n| s.drill_width = n)}
                    {editor.dimension("Drill length", spec.drill_length, false, |s, n| s.drill_length = n)}
                }
            }
            if family.through() {
                p { "Use equal drill dimensions for a round hole, unequal for a slot." }
            }
            if family.quad() && !spec.shape.paired() {
                p { "Top and bottom pads rotate 90° from the side pads." }
            }
        }
    }
}

fn preview(spec: &Spec, response: &PreviewResponse) -> Element {
    let error = spec.error().or(response.error.as_deref());
    rsx! {
        section {
            class: "ic-preview",
            aria_label: "Footprint preview",
            div {
                class: "ic-summary",
                strong { if spec.family.through() { "Through-hole" } else { "Surface-mount" } }
                span {
                    role: "status",
                    if error.is_some() {
                        "Check dimensions"
                    } else if let Some(count) = response.pads {
                        "{count} pads"
                    } else {
                        "Updating…"
                    }
                }
            }
            if response.pads.is_some() && error.is_none() {
                div { "data-rsx-slot": "preview" }
            } else {
                div {
                    class: "ic-placeholder",
                    if let Some(message) = error {
                        p { role: "alert", "{message}" }
                    }
                }
            }
            p { "Preview coordinates are in mm. Check all dimensions against the component drawing before fabrication." }
            p { "Save creates a new KiCad .kicad_mod file and opens it in the Library manager for editing." }
        }
    }
}
