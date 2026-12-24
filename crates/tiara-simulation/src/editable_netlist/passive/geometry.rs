//! Evaluate a passive model at its nominal temperature. The result is a
//! single component before instance scaling and parallel reduction.
use super::{Diagnostic, Token, passive, scalar};
use crate::editable_netlist::Model;
use std::f64::consts::{FRAC_PI_2, PI};

// CODATA 2022, Rev. Mod. Phys. 97, 025002, table of recommended values.
const MU_0: f64 = 1.256_637_061_27e-6;
const EPSILON_0: f64 = 8.854_187_818_8e-12;

#[derive(Default)]
pub(in crate::editable_netlist) struct Parameters {
    pub(super) tnom: Option<f64>,
    pub(super) tc1: Option<f64>,
    pub(super) tc2: Option<f64>,
    pub(super) tce: Option<f64>,
    nominal: Option<f64>,
    length: Option<f64>,
    width: Option<f64>,
    short: Option<f64>,
    narrow: Option<f64>,
    del: Option<f64>,
    sheet: Option<f64>,
    area_density: Option<f64>,
    sidewall: Option<f64>,
    dielectric: Option<f64>,
    thickness: Option<f64>,
    turns: Option<f64>,
    mu: Option<f64>,
    cross_section: Option<f64>,
    diameter: Option<f64>,
}

impl Parameters {
    pub(in crate::editable_netlist) fn read(model: &Model) -> Result<Self, Diagnostic> {
        let kind = model.device_kind();
        let mut p = Self::default();
        for field in &model.parameters {
            let v = field.value;
            let name = &field.name;
            let fail = |message: &str| Diagnostic {
                bytes: name.bytes.clone(),
                message: message.into(),
            };
            let (slot, valid) = match (kind, name.text.to_ascii_uppercase().as_str()) {
                (_, "TC1") => (&mut p.tc1, true),
                (_, "TC2") => (&mut p.tc2, true),
                (_, "TNOM") => (&mut p.tnom, v > -273.15),
                (b'R', "TCE") => (&mut p.tce, true),
                (b'R', "R" | "RES") | (b'C', "CAP") | (b'L', "IND") => (&mut p.nominal, v > 0.),
                (b'R' | b'C', "DEFW" | "W") => (&mut p.width, v > 0.),
                (b'R' | b'C', "DEFL" | "L") | (b'L', "LENGTH") => (&mut p.length, v > 0.),
                (b'R' | b'C', "SHORT") => (&mut p.short, true),
                (b'R' | b'C', "NARROW") => (&mut p.narrow, true),
                (b'R', "RSH") => (&mut p.sheet, v > 0.),
                (b'C', "CJ" | "COX") => (&mut p.area_density, v >= 0.),
                (b'C', "CJSW" | "CAPSW") => (&mut p.sidewall, v >= 0.),
                (b'C', "DEL") => (&mut p.del, true),
                (b'C', "DI") => (&mut p.dielectric, v > 0.),
                (b'C', "THICK") => (&mut p.thickness, v > 0.),
                (b'L', "MU") => (&mut p.mu, v > 0.),
                (b'L', "CSECT") => (&mut p.cross_section, v > 0.),
                (b'L', "DIA") => (&mut p.diameter, v > 0.),
                (b'L', "NT") => (&mut p.turns, v > 0.),
                _ => return Err(fail("Unsupported passive model parameter.")),
            };
            if !valid {
                return Err(Diagnostic {
                    bytes: field.bytes.clone(),
                    message: format!("Invalid passive model {} value.", name.text),
                });
            }
            if slot.replace(v).is_some() {
                return Err(fail("Duplicate passive model parameter or alias."));
            }
            if p.cross_section.is_some() && p.diameter.is_some() {
                return Err(fail("Specify either CSECT or DIA for one coil."));
            }
        }
        Ok(p)
    }

    fn dimension(
        input: Option<&passive::Assignment<'_>>,
        default: f64,
        correction: f64,
        at: &Token<'_>,
    ) -> Result<f64, Diagnostic> {
        let drawn = scalar(input, default)?;
        let effective = drawn - correction;
        if drawn <= 0. || effective <= 0. || !effective.is_finite() {
            return Err(Diagnostic::at(
                input.map_or(at, |a| &a.value),
                "A positive drawn and effective dimension is required.",
            ));
        }
        Ok(effective)
    }

    fn planar(
        &self,
        kind: u8,
        o: &passive::Options<'_>,
        at: &Token<'_>,
    ) -> Result<f64, Diagnostic> {
        let resistor = kind == b'R';
        // SHORT/NARROW are per edge on a resistor, total corrections
        // on a capacitor. DEL is per edge in both plate dimensions.
        let edges = if resistor { 2. } else { 1. };
        let reduction = 2. * self.del.unwrap_or_default();
        let length = Self::dimension(
            o.length.as_ref(),
            self.length.unwrap_or(if resistor { 10e-6 } else { 0. }),
            edges * self.short.unwrap_or(reduction),
            at,
        )?;
        let width = Self::dimension(
            o.width.as_ref(),
            self.width.unwrap_or(10e-6),
            edges * self.narrow.unwrap_or(reduction),
            at,
        )?;
        if resistor {
            let sheet = self
                .sheet
                .ok_or_else(|| Diagnostic::at(at, "Sheet geometry requires RSH."))?;
            return Ok(sheet * (length / width));
        }
        let density = self
            .area_density
            .or_else(|| {
                self.thickness
                    .map(|d| EPSILON_0 * self.dielectric.unwrap_or(3.9) / d)
            })
            .unwrap_or_default();
        let perimeter = 2. * (length + width);
        Ok((length * width).mul_add(density, perimeter * self.sidewall.unwrap_or_default()))
    }

    fn coil(&self, o: &passive::Options<'_>, at: &Token<'_>) -> Result<f64, Diagnostic> {
        let missing = || {
            Diagnostic::at(
                at,
                "Coil geometry requires NT, LENGTH and either CSECT or DIA.",
            )
        };
        let length = self.length.ok_or_else(missing)?;
        let area = self
            .cross_section
            .or_else(|| self.diameter.map(|d| PI * (d / 2.).powi(2)))
            .ok_or_else(missing)?;
        let turns = scalar(o.turns.as_ref(), self.turns.unwrap_or_default())?;
        if turns <= 0. {
            return Err(missing());
        }
        let diameter = 2. * (area / PI).sqrt();
        let ratio = diameter / length;
        if !ratio.is_finite() {
            return Err(Diagnostic::at(
                at,
                "Coil aspect ratio exceeds the numeric range.",
            ));
        }
        Ok(MU_0 * self.mu.unwrap_or(1.) * turns.powi(2) * area / length * nagaoka(ratio))
    }

    pub(super) fn value(
        &self,
        kind: u8,
        card: &passive::Card<'_>,
        at: &Token<'_>,
    ) -> Result<f64, Diagnostic> {
        let o = &card.options;
        if let Some(tce) = &o.tce
            && kind != b'R'
        {
            return Err(Diagnostic::at(&tce.key, "TCE applies only to resistors."));
        }
        for (field, allowed) in [
            (&o.length, kind != b'L'),
            (&o.width, kind != b'L'),
            (&o.turns, kind == b'L'),
            (&o.squares, kind == b'R'),
        ] {
            if let Some(a) = field {
                if !allowed {
                    return Err(Diagnostic::at(
                        &a.key,
                        "Option does not apply to this component.",
                    ));
                }

                if card.model.is_none() {
                    return Err(Diagnostic::at(&a.key, "Geometry requires a passive model."));
                }
                if super::number(&a.value)? <= 0. {
                    return Err(Diagnostic::at(
                        &a.value,
                        "Expected a positive dimension or count.",
                    ));
                }
            }
        }
        if let Some(value) = &card.value {
            return super::number(value);
        }
        if let Some(squares) = &o.squares {
            return Ok(self
                .sheet
                .ok_or_else(|| Diagnostic::at(&squares.key, "NRS requires RSH."))?
                * super::number(&squares.value)?);
        }
        if let Some(value) = self.nominal
            && !(kind == b'R' && self.sheet.is_some())
            && o.turns.is_none()
        {
            return Ok(value);
        }
        if kind == b'L' {
            self.coil(o, at)
        } else {
            self.planar(kind, o, at)
        }
    }
}

// Finite circular current sheet. Integrating the overlap of the two
// circular end faces by parts gives 4/pi times the integral of
// cos²(t) * (sqrt(1+z²)-z), z = diameter/length * sin(t), over [0,pi/2].
// Rationalize the difference for short, wide coils. Geometric panels
// resolve the narrow region around zero for large aspect ratios.
fn nagaoka(aspect: f64) -> f64 {
    // Positive nodes and weights of the 12-point Gauss-Legendre rule.
    const RULE: [(f64, f64); 6] = [
        (0.125_233_408_511_468_9, 0.249_147_045_813_402_8),
        (0.367_831_498_998_180_2, 0.233_492_536_538_354_8),
        (0.587_317_954_286_617_5, 0.203_167_426_723_065_9),
        (0.769_902_674_194_304_7, 0.160_078_328_543_346_2),
        (0.904_117_256_370_474_9, 0.106_939_325_995_318_4),
        (0.981_560_634_246_719_2, 0.047_175_336_386_511_83),
    ];
    let integrand = |theta: f64| {
        let (s, c) = theta.sin_cos();
        let z = aspect * s;
        c.powi(2) / (z.hypot(1.) + z)
    };
    let mut total = 0.;
    let mut end = FRAC_PI_2;
    loop {
        let start = if end * aspect > 1. { end * 0.5 } else { 0. };
        let center = start.midpoint(end);
        let half = (end - start) / 2.;
        for (node, weight) in RULE {
            let pair =
                integrand(node.mul_add(half, center)) + integrand((-node).mul_add(half, center));
            total = (half * weight).mul_add(pair, total);
        }
        if start == 0. {
            break;
        }
        end = start;
    }
    4. * total / PI
}
