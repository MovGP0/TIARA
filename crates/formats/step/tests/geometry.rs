use std::{collections::BTreeMap, io, path::Path};
use tiara_format_ports::{Import, ImportMapper};
use tiara_format_step::{MeshMapper, Step};
use tiara_parts::mesh::Surface;

const TWO: &str = include_str!("fixtures/two-instances.step");

#[test]
fn shared_child_uses_its_own_units_and_each_parent_frame() -> io::Result<()> {
    let source = Step.import(TWO.as_bytes())?;
    let mesh = MeshMapper.to_model(&source)?;
    assert_eq!(mesh.surfaces.len(), 2);
    // Child vertices (2,3,5) + axis offsets (4,3,2) mm. Parent placement
    // one is 90 degrees about Z then 0.02 m along X. Two is translation only.
    for expected in [
        [[17., 2., 5.], [17., 6., 5.], [14., 2., 5.], [17., 2., 7.]],
        [
            [102., 203., 305.],
            [106., 203., 305.],
            [102., 206., 305.],
            [102., 203., 307.],
        ],
    ] {
        assert!(
            mesh.surfaces.iter().any(|s| expected.iter().all(|v| s
                .positions
                .iter()
                .any(|point| point.iter().zip(v).all(|(a, b)| (a - b).abs() < 1e-8)))),
            "{:?}",
            mesh.surfaces
        );
    }
    Ok(())
}

#[test]
fn failures_preserve_structural_inspection() -> io::Result<()> {
    for (before, after, reason) in [
        ("#161,#152", "#161,#151,#152", "length unit"),
        (".MILLI.", ".UNKNOWN.", "length unit"),
        ("#161,#152", "#152", "length unit"),
        ("#35,#36,#37", "#35,#37,#36", "Disconnected"),
        ("#35,#36,#37", "#35,#36,#35", "Repeated"),
        ("#38,.T.", "#38,.F.", "orientation"),
        ("#44,#54", "#44,#44,#54", "repeated"),
        ("#44,#54", "#54", "Open STEP shell"),
        ("#112,#122", "#112,#112", "Cyclic"),
        (
            "#184=CONTEXT_DEPENDENT_SHAPE_REPRESENTATION",
            "#184=UNKNOWN",
            "placement",
        ),
        ("#1=MANIFOLD_SOLID_BREP", "#1=FACETED_BREP", "FACETED_BREP"),
    ] {
        let file = Step.import(TWO.replace(before, after).as_bytes())?;
        let err = MeshMapper
            .to_model(&file)
            .err()
            .ok_or_else(|| io::Error::other(before))?;
        assert!(err.to_string().contains(reason), "{before}: {err}");
    }
    Ok(())
}

fn closed(s: &Surface) {
    assert!(s.solid && !s.triangles.is_empty());
    assert_eq!(s.normals.len(), s.positions.len());
    assert!(s.colors.is_empty() || s.colors.len() == s.positions.len());
    let mut edges = BTreeMap::new();
    for triangle in &s.triangles {
        let [a, b, c] = triangle.map(|i| s.positions[i as usize].map(f64::to_bits));
        for (u, v) in [(a, b), (b, c), (c, a)] {
            assert_ne!(u, v);
            let counts = edges.entry((u.min(v), u.max(v))).or_insert([0, 0]);
            counts[usize::from(u > v)] += 1;
        }
    }
    assert!(edges.values().all(|&pair| pair == [1, 1]));
}

#[test]
fn trimmed_pcb_solids_have_paired_edges_even_across_face_seams() -> io::Result<()> {
    let root = Path::new(env!("TIARA_TEST_FIXTURES")).join("PCB");
    for (name, unit) in [
        ("washer.step", ".MILLI."),
        ("washer.step", ".CENTI."),
        ("key.step", ".MILLI."),
        ("key.step", ".CENTI."),
    ] {
        let text = std::fs::read_to_string(root.join(name))?;
        let source = Step.import(text.replace(".MILLI.", unit).as_bytes())?;
        let mesh = MeshMapper
            .to_model(&source)
            .map_err(|why| io::Error::other(format!("{name}: {why}")))?;
        assert_eq!(mesh.surfaces.len(), 1);
        let surface = &mesh.surfaces[0];
        closed(surface);
        assert!(surface.colors.contains(&[0.25, 0.75, 0.5, 1.]));
        let height = surface.positions.iter().map(|p| p[2]).fold(0., f64::max);
        let scale = if unit == ".CENTI." { 10. } else { 1. };
        let depth = if name == "washer.step" { 2. } else { 3. };
        assert!(f64::mul_add(depth, -scale, height).abs() < 1e-8);
        // Compare Euler characteristics. Each additional trim loop subtracts
        // one from the contribution of the source face. Each mesh edge is
        // used twice, so V - E + F reduces to V - F/2.
        let count = |kind: &str| {
            source
                .sections
                .iter()
                .flat_map(|s| &s.entities)
                .filter(|e| e.is(kind))
                .count()
        };
        let unique = surface
            .positions
            .iter()
            .map(|p| p.map(f64::to_bits))
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(
            unique.len() + count("EDGE_CURVE") + count("FACE_BOUND") + count("FACE_OUTER_BOUND"),
            surface.triangles.len() / 2 + count("VERTEX_POINT") + 2 * count("ADVANCED_FACE"),
            "{name}"
        );
    }
    Ok(())
}

// Replace the lower plane by a quadratic tensor-product patch, inserting a
// knot at u=1/2. With x=2+4v and y=3+3u all three trim edges remain at z=5.
// Inside the triangle the exact surface is z=5-6uv(1-u-v).
#[test]
fn spline_tracks_both_knot_spans_between_straight_edges() -> io::Result<()> {
    let source=TWO.replace("#43=PLANE('',#42);",r"
#43=B_SPLINE_SURFACE_WITH_KNOTS('',2,2,((#3,#75,#4),(#76,#77,#78),(#79,#80,#81),(#5,#82,#83)),.UNSPECIFIED.,.F.,.F.,.F.,(3,1,3),(3,3),(0.,0.5,1.),(0.,1.),.UNSPECIFIED.);
#75=CARTESIAN_POINT('',(4.,3.,5.));
#76=CARTESIAN_POINT('',(2.,3.75,5.));
#77=CARTESIAN_POINT('',(4.,3.75,4.25));
#78=CARTESIAN_POINT('',(6.,3.75,5.));
#79=CARTESIAN_POINT('',(2.,5.25,5.));
#80=CARTESIAN_POINT('',(4.,5.25,4.25));
#81=CARTESIAN_POINT('',(6.,5.25,8.));
#82=CARTESIAN_POINT('',(4.,6.,5.));
#83=CARTESIAN_POINT('',(6.,6.,11.));");
    let mesh = MeshMapper.to_model(&Step.import(source.as_bytes())?)?;
    let solid = mesh
        .surfaces
        .iter()
        .find(|s| s.positions[0][2] < 100.)
        .ok_or_else(|| io::Error::other("missing rotated instance"))?;
    closed(solid);
    let mut spans = [false; 2];
    for t in &solid.triangles {
        let points = t.map(|i| solid.positions[i as usize]);
        if points.iter().any(|p| p[2] > 5.000_001) {
            continue;
        }
        let [cx, cy, cz] =
            std::array::from_fn(|i| (points[0][i] + points[1][i] + points[2][i]) / 3.);
        let u = (17. - cx) / 3.;
        let v = (cy - 2.) / 4.;
        let exact = (6. * u * v).mul_add(u + v - 1., 5.);
        assert!((cz - exact).abs() < 0.03, "{u} {v} {cz} {exact}");
        spans[usize::from(u > 0.5)] = true;
    }
    assert!(spans.into_iter().all(|v| v));
    Ok(())
}
