//! Curved primitives in local coordinates. Increasing longitude travels from
//! +X toward -Z, so a longitude edge crossed with an upward edge faces out.
use super::{
    DVec3, Material, Node, Surface,
    faces::{boolean, charge},
    invalid, io, scalar,
};
use std::f64::consts::{PI, TAU};

const SECTORS: u32 = 32;
const BANDS: u32 = SECTORS / 2;

fn radial(i: f64) -> DVec3 {
    let (s, c) = (TAU * i / f64::from(SECTORS)).sin_cos();
    DVec3::new(c, 0., -s)
}

fn vertex(out: &mut Surface, p: DVec3, normal: DVec3) {
    out.positions.push(p.to_array());
    out.normals.push(normal.to_array());
}

fn cap(out: &mut Surface, radius: f64, y: f64) -> io::Result<()> {
    let center = u32::try_from(out.positions.len()).map_err(io::Error::other)?;
    let normal = DVec3::Y * y.signum();
    let origin = DVec3::Y * y;
    vertex(out, origin, normal);
    for i in 0..SECTORS {
        vertex(out, origin + radius * radial(f64::from(i)), normal);
        let a = center + 1 + i;
        let b = center + 1 + (i + 1) % SECTORS;
        out.triangles.push(if y > 0. {
            [center, a, b]
        } else {
            [center, b, a]
        });
    }
    Ok(())
}

fn sides(out: &mut Surface, radius: f64, height: f64, cone: bool) {
    let half = DVec3::Y * (height / 2.);
    for i in 0..SECTORS {
        let n = radial(f64::from(i));
        let a = 2 * i;
        let b = 2 * ((i + 1) % SECTORS);
        if cone {
            // Give each sector its own apex normal. Reusing the rim normal
            // there would make the whole cone lean toward the seam.
            let slope = |dir: DVec3| (height * dir + radius * DVec3::Y).normalize();
            vertex(out, radius * n - half, slope(n));
            vertex(out, half, slope(radial(f64::from(i) + 0.5)));
        } else {
            vertex(out, radius * n - half, n);
            vertex(out, radius * n + half, n);
            out.triangles.push([b, b + 1, a + 1]);
        }
        out.triangles.push([a, b, a + 1]);
    }
}

fn sphere(out: &mut Surface, radius: f64) {
    // Share each pole so there are no zero-area triangles at the ends.
    let north = 1 + SECTORS * (BANDS - 1);
    vertex(out, -radius * DVec3::Y, -DVec3::Y);
    for band in 1..BANDS {
        let (y, r) = (PI * (f64::from(band) / f64::from(BANDS) - 0.5)).sin_cos();
        let base = 1 + (band - 1) * SECTORS;
        for i in 0..SECTORS {
            let normal = radial(f64::from(i)) * r + DVec3::Y * y;
            vertex(out, radius * normal, normal);
            let a = base + i;
            let b = base + (i + 1) % SECTORS;
            if band == 1 {
                out.triangles.push([0, b, a]);
            }
            if band == BANDS - 1 {
                out.triangles.push([a, b, north]);
            } else {
                out.triangles
                    .extend([[a, b, a + SECTORS], [b, b + SECTORS, a + SECTORS]]);
            }
        }
    }
    vertex(out, radius * DVec3::Y, DVec3::Y);
}

pub(super) fn curved(
    kind: &str,
    geo: &Node,
    material: Material,
    budget: &mut usize,
) -> io::Result<Option<Surface>> {
    let cone = kind == "Cone";
    let radius = scalar(geo, if cone { "bottomRadius" } else { "radius" })?;
    if radius <= 0. {
        return Err(invalid("Expected a positive primitive radius."));
    }
    let mut surface = Surface {
        positions: vec![],
        normals: vec![],
        colors: vec![],
        triangles: vec![],
        solid: boolean(geo, "solid")?,
        material,
    };
    if kind == "Sphere" {
        charge(budget, (2 + SECTORS * (BANDS - 1)) as usize)?;
        sphere(&mut surface, radius);
    } else {
        let height = scalar(geo, "height")?;
        if height <= 0. {
            return Err(invalid("Expected a positive primitive height."));
        }
        if boolean(geo, "side")? {
            charge(budget, 2 * SECTORS as usize)?;
            sides(&mut surface, radius, height, cone);
        }
        for (enabled, y) in [
            (boolean(geo, "bottom")?, -height / 2.),
            (!cone && boolean(geo, "top")?, height / 2.),
        ] {
            if enabled {
                charge(budget, 1 + SECTORS as usize)?;
                cap(&mut surface, radius, y)?;
            }
        }
        if surface.positions.is_empty() {
            return Ok(None);
        }
    }
    Ok(Some(surface))
}
