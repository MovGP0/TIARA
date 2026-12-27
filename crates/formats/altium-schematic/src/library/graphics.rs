//! Native coordinates and strokes for the `SchLib` drawing records.
use super::{Properties, Symbol, Warnings, distance, unit};
use tiara_parts::drawing::{Color, Fill, Geometry, Graphic, Label, Point, Stroke};

impl Properties {
    fn coord(&self, key: &str) -> Result<i32, String> {
        distance(self.number(key)?, self.number(&format!("{key}_FRAC"))?)
    }

    fn point(&self, key: &str) -> Result<Point, String> {
        Ok([
            self.coord(&format!("{key}.X"))?,
            self.coord(&format!("{key}.Y"))?,
        ])
    }

    fn color(&self, key: &str) -> Result<Color, String> {
        let [r, g, b, _] = self.number(key)?.to_le_bytes();
        Ok([r, g, b, 255])
    }

    fn text_label(&self) -> Result<Geometry, String> {
        let pos = self.number("JUSTIFICATION")?;
        let orientation = self.number("ORIENTATION")?;
        if !(0..=8).contains(&pos) || !(0..=3).contains(&orientation) {
            return Err("Invalid SchLib text alignment.".into());
        }
        let mut justify = Vec::new();
        match pos / 3 {
            0 => justify.push("left".into()),
            2 => justify.push("right".into()),
            _ => (),
        }
        match pos % 3 {
            0 => justify.push("bottom".into()),
            2 => justify.push("top".into()),
            _ => (),
        }
        if self.flag("ISMIRRORED") {
            justify.push("mirror".into());
        }
        Ok(Geometry::Text {
            label: Box::new(Label {
                value: self.get("TEXT").into(),
                at: self.point("LOCATION")?,
                angle: orientation * 900,
                size_nm: [1_270_000; 2],
                thickness_nm: None,
                face: None,
                bold: false,
                italic: false,
                justify,
                color: Some(self.color("COLOR")?),
                box_size: None,
                margins: [0; 4],
            }),
        })
    }

    fn path(
        &self,
        id: i32,
        warnings: &mut Warnings,
        vertices_left: &mut usize,
    ) -> Result<Option<Geometry>, String> {
        let count = self.count("LOCATIONCOUNT", 8192)?;
        // Zero components may be absent from the source record. Charge even
        // implicit vertices to prevent expansion of a small malformed stream.
        *vertices_left = vertices_left
            .checked_sub(count)
            .ok_or("Too many SchLib path vertices.")?;
        if count < 2 || count > self.0.len().saturating_mul(2) {
            return Err("Invalid SchLib path.".into());
        }
        let mut points = Vec::with_capacity(count);
        for i in 1..=count {
            points.push([self.coord(&format!("X{i}"))?, self.coord(&format!("Y{i}"))?]);
        }
        if id == 5 {
            if let Ok(points) = points.try_into() {
                return Ok(Some(Geometry::Bezier { points }));
            }
            warnings.insert("A compound Bezier curve was omitted.");
            return Ok(None);
        }
        if id == 7 && points.first() != points.last() {
            points.push(points[0]);
        }
        Ok(Some(Geometry::Polyline { points }))
    }

    fn arc(&self, id: i32, warnings: &mut Warnings) -> Result<Option<Geometry>, String> {
        let radius_nm = self.coord("RADIUS")?;
        let center = self.point("LOCATION")?;
        let secondary = self.coord("SECONDARYRADIUS")?;
        if matches!(id, 8 | 11) && secondary != 0 && secondary != radius_nm {
            warnings.insert("Elliptical artwork was omitted.");
            return Ok(None);
        }
        if radius_nm <= 0
            || center
                .iter()
                .any(|c| c.unsigned_abs() + radius_nm.unsigned_abs() > i32::MAX as u32)
        {
            return Err("Invalid SchLib arc radius.".into());
        }
        let angle = |key| match self.get(key) {
            "" => Ok(0.0),
            s => s
                .parse::<f64>()
                .ok()
                .filter(|v| v.is_finite() && v.abs() <= 3600.0)
                .ok_or("Invalid SchLib angle."),
        };
        let start = angle("STARTANGLE")?;
        let sweep = (angle("ENDANGLE")? - start).rem_euclid(360.0);
        if id == 8 || sweep == 0.0 {
            return Ok(Some(Geometry::Circle { center, radius_nm }));
        }
        // Radius and center have already been checked for signed overflow.
        #[allow(clippy::cast_possible_truncation)]
        let at = |degrees: f64| {
            let (sin, cos) = degrees.to_radians().sin_cos();
            [
                center[0] + (cos * f64::from(radius_nm)).round() as i32,
                center[1] + (sin * f64::from(radius_nm)).round() as i32,
            ]
        };
        Ok(Some(Geometry::Arc {
            start: at(start),
            mid: at(start + sweep / 2.0),
            end: at(start + sweep),
        }))
    }
}

impl Symbol {
    pub(super) fn graphic(&mut self, id: i32, props: &Properties) -> Result<(), String> {
        if self.part.artwork.graphics.len() >= 16_384 {
            return Err("Too many SchLib drawing records.".into());
        }
        if props.number("OWNERPARTDISPLAYMODE")? != 0 || props.flag("DISABLED") {
            self.warnings
                .insert("Alternate or disabled artwork was omitted.");
            return Ok(());
        }
        let unit = unit(props.number("OWNERPARTID")?, self.units)?;
        let geometry = match id {
            4 => {
                self.warnings
                    .insert("Altium text fonts and sizes were approximated.");
                Some(props.text_label()?)
            }
            5..=7 => props.path(id, &mut self.warnings, &mut self.vertices_left)?,
            8 | 11 | 12 => props.arc(id, &mut self.warnings)?,
            10 | 14 => {
                if id == 10 {
                    self.warnings
                        .insert("Rounded rectangle corners were squared.");
                }
                Some(Geometry::Rectangle {
                    start: props.point("LOCATION")?,
                    end: props.point("CORNER")?,
                })
            }
            13 => Some(Geometry::Polyline {
                points: vec![props.point("LOCATION")?, props.point("CORNER")?],
            }),
            _ => return Err(format!("Unsupported SchLib graphic {id}.")),
        };
        let Some(geometry) = geometry else {
            return Ok(());
        };
        let width_nm = match props.number("LINEWIDTH")? {
            0 => 25_400,
            1 => 254_000,
            2 => 762_000,
            3 => 1_270_000,
            _ => {
                self.warnings
                    .insert("Unknown line widths were approximated.");
                254_000
            }
        };
        let pattern = match props.number("LINESTYLE")? {
            0 => "solid",
            1 => "dash",
            2 => "dot",
            3 => "dash_dot",
            _ => {
                self.warnings.insert("Unknown line styles were simplified.");
                "solid"
            }
        };
        if props.flag("TRANSPARENT") {
            self.warnings.insert("Transparency was omitted.");
        }
        let fill = if props.flag("ISSOLID") {
            Fill::Color {
                rgba: props.color("AREACOLOR")?,
            }
        } else {
            Fill::None
        };
        let stroke = Stroke {
            width_nm,
            pattern: pattern.into(),
            color: Some(props.color("COLOR")?),
        };
        self.part.artwork.graphics.push(Graphic {
            unit,
            style: 1,
            stroke,
            fill,
            geometry,
        });
        Ok(())
    }
}
