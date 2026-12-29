//! Strict reader for Topola's `write_ses` output. No recursive lists, arbitrary
//! identifiers or unrecognized copper can cross the router boundary.
use crate::pcb_design::{Layer, MAX_SHAPES, Track};
use std::collections::BTreeSet;

const FORMAT: &str = "Unsupported or truncated Topola routing session.";
const NUMBER: &str = "Invalid coordinate or width in the Topola routing session.";
const SIZE: usize = 4 * 1024 * 1024;
// Topola always describes this padstack. An actual via in network_out
// would change the layer connectivity and must be refused.
const HEADER: &str = "(session ID (routes (resolution um 1)
    (library_out (padstack __Via (shape (circle F.Cu 500)) (shape (circle B.Cu 500))))
    (network_out";

struct Tokens<'a>(&'a str);

impl<'a> Tokens<'a> {
    fn token(&mut self) -> Option<&'a str> {
        let text = self.0.trim_ascii_start();
        if text.is_empty() {
            return None;
        }
        let end = if text.starts_with(['(', ')']) {
            1
        } else {
            text.find(['(', ')', ' ', '\t', '\n', '\r'])
                .unwrap_or(text.len())
        };
        let (token, rest) = text.split_at(end);
        self.0 = rest;
        Some(token)
    }

    fn require(&mut self, pattern: &str) -> Result<(), String> {
        let mut expected = Tokens(pattern);
        while let Some(token) = expected.token() {
            if self.token() != Some(token) {
                return Err(FORMAT.into());
            }
        }
        Ok(())
    }

    fn closed(&mut self) -> bool {
        if let Some(rest) = self.0.trim_ascii_start().strip_prefix(')') {
            self.0 = rest;
            return true;
        }
        false
    }

    fn mm(&mut self) -> Result<f64, String> {
        let text = self.token().filter(|s| s.len() <= 64).ok_or(NUMBER)?;
        let um = text.parse::<f64>().map_err(|_| NUMBER)?;
        // The writer uses Rust's shortest round-tripping decimal representation.
        if !um.is_finite() || um.to_string() != text {
            return Err(NUMBER.into());
        }
        Ok(um / 1000.0)
    }

    fn track(&mut self, net: &str, layer: Layer, remaining: &mut usize) -> Result<Track, String> {
        self.require("(wire (path")
            .map_err(|_| "Only Topola wire paths are supported. Vias are unavailable.")?;
        if self.token() != Some(layer.kicad()) {
            return Err("Topola returned a wire on a different copper layer.".into());
        }
        let width = self.mm()?;
        let mut points = Vec::new();
        while !self.closed() {
            if !points.is_empty() {
                *remaining = remaining
                    .checked_sub(1)
                    .ok_or("Too many Topola route segments.")?;
            }
            let point = [self.mm()?, -self.mm()?];
            if point.iter().any(|&v| v < 0.0) {
                return Err(NUMBER.into());
            }
            points.push(point);
        }
        self.require(")")?;
        let track = Track {
            net: net.to_owned(),
            layer,
            width,
            points,
        };
        track.validate()?;
        Ok(track)
    }
}

fn index(id: &str, count: usize) -> Result<usize, String> {
    let value = id.parse::<usize>().map_err(|_| FORMAT)?;
    if value >= count || value.to_string() != id {
        return Err("Unknown net in the Topola routing session.".into());
    }
    Ok(value)
}

pub(super) fn read(
    bytes: &[u8],
    nets: &[String],
    layer: Layer,
    obstacles: usize,
) -> Result<Vec<Track>, String> {
    if bytes.len() > SIZE || nets.len().saturating_add(obstacles) > MAX_SHAPES {
        return Err("Topola routing session exceeds the board limits.".into());
    }
    let mut input = Tokens(str::from_utf8(bytes).map_err(|_| FORMAT)?);
    input.require(HEADER)?;
    let mut seen = BTreeSet::new();
    let mut remaining = MAX_SHAPES;
    let mut tracks = Vec::new();
    while !input.closed() {
        input.require("(net")?;
        let name = input.token().ok_or(FORMAT)?;
        if !seen.insert(name) {
            return Err("Duplicate net in the Topola routing session.".into());
        }
        if let Some(id) = name.strip_prefix('O') {
            index(id, obstacles)?;
            if !input.closed() {
                return Err("Topola routed copper to an isolated obstacle.".into());
            }
            continue;
        }
        let net = index(name.strip_prefix('N').ok_or(FORMAT)?, nets.len())?;
        // A pad alone creates a net with no wires. Connectivity is checked
        // on the complete candidate board, including any pre-existing copper.
        while !input.closed() {
            tracks.push(input.track(&nets[net], layer, &mut remaining)?);
        }
    }
    input.require("))")?;
    if input.token().is_some() {
        return Err(FORMAT.into());
    }
    Ok(tracks)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(network: &str, layer: Layer) -> Result<Vec<Track>, String> {
        let session = format!(
            "(session ID (routes (resolution um 1)
             (library_out (padstack __Via (shape (circle F.Cu 500)) (shape (circle B.Cu 500))))
             (network_out {network})))"
        );
        read(
            session.as_bytes(),
            &["VCC".into(), "α (sense)".into()],
            layer,
            1,
        )
    }

    #[test]
    fn keeps_each_wire_and_converts_fractional_micrometres() -> Result<(), String> {
        let tracks = parse(
            "(net N1 (wire (path B.Cu 317.5 1000 -2000 1250 -2000 3000 -4000))
            (wire (path B.Cu 317.5 3000 -4000 3000 -5500))) (net N0) (net O0)",
            Layer::Back,
        )?;
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].net, "α (sense)");
        assert_eq!(tracks[0].layer, Layer::Back);
        assert!((tracks[0].width - 0.3175).abs() < 1e-12);
        assert_eq!(tracks[0].points, [[1., 2.], [1.25, 2.], [3., 4.]]);
        assert_eq!(tracks[1].points, [[3., 4.], [3., 5.5]]);
        Ok(())
    }

    #[test]
    fn refuses_unsupported_metadata_or_lost_routes() {
        let valid = format!("{HEADER} (net N0 (wire (path F.Cu 250 1 -2 3 -4))))))");
        let check = |s: &str| read(s.as_bytes(), &["VCC".into()], Layer::Front, 1);
        assert!(check(&valid).is_ok());
        for (field, replacement) in [
            ("um 1", "mm 1"),
            ("um 1", "um 10"),
            ("__Via", "custom"),
            ("ID", "other"),
            ("N0", "N1"),
            ("N0", "N00"),
            ("N0", "N0) (net N0"),
            ("N0", "O0"),
            ("N0", "O1) (net N0"),
            ("N0", "O0) (net O0) (net N0"),
            ("wire", "via"),
            ("wire", "via __Via 1 -2 (net N0)) (wire"),
            ("path", "polyline_path"),
            ("F.Cu 250", "B.Cu 250"),
            ("250", "0"),
            ("3 -4", ""),
            ("3 -4", "1 -2"),
            ("3 -4", "3"),
            ("3 -4", "NaN -4"),
            ("3 -4", "3 -inf"),
            ("3 -4", "3000000 -4"),
            ("3 -4", "3 4"),
            ("3 -4", "3.000000000000000001 -4"),
            ("3 -4", "3 -4) (extra"),
        ] {
            assert!(
                check(&valid.replace(field, replacement)).is_err(),
                "{replacement}"
            );
        }
        assert!(check(&valid[..valid.len() - 1]).is_err());
        assert!(check(&format!("{valid}()")).is_err());
    }

    #[test]
    fn bounds_bytes_nesting_and_total_segments_across_wires() {
        assert!(read(&vec![b' '; SIZE + 1], &[], Layer::Front, 0).is_err());
        assert!(parse(&"(".repeat(100_000), Layer::Front).is_err());
        let path = " 1 -1 2 -2".repeat(MAX_SHAPES / 4 + 1);
        let wires = format!("(net N0 (wire (path F.Cu 250{path})) (wire (path F.Cu 250{path})))");
        assert!(parse(&wires, Layer::Front).is_err_and(|e| e.contains("segments")));
    }
}
