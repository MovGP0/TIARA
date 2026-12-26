use super::{Analyzer, Point, Trace};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    Left,
    Right,
    All,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Slope {
    Rising,
    Falling,
    Either,
}

#[derive(Debug, Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Search {
    pub direction: Direction,
    pub target_db: Option<f64>,
    pub slope: Slope,
    pub start_hz: f64,
    pub stop_hz: f64,
    pub tracking: bool,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Marker {
    #[default]
    Normal,
    Fixed(Point),
    Tracking(Search),
}

impl Search {
    fn contains(self, point: &Point) -> bool {
        (self.start_hz..=self.stop_hz).contains(&point.frequency_hz)
    }

    fn find(self, points: &[Point], anchor: f64, follow: bool) -> Option<Point> {
        let mut candidates = Vec::new();
        if let Some(target) = self.target_db {
            for pair in points.windows(2) {
                let (a, b) = (pair[0], pair[1]);
                if a.band != b.band || !self.contains(&a) || !self.contains(&b) {
                    continue;
                }
                let (Some(x), Some(y)) = (a.db, b.db) else {
                    continue;
                };
                if (self.slope != Slope::Falling && x < y && (x..=y).contains(&target))
                    || (self.slope != Slope::Rising && y < x && (y..=x).contains(&target))
                {
                    // Discrete markers always report a measured point, never a synthetic sample.
                    candidates.push(if (x - target).abs() <= (y - target).abs() {
                        a
                    } else {
                        b
                    });
                }
            }
        } else {
            for triple in points.windows(3) {
                let (a, p, b) = (triple[0], triple[1], triple[2]);
                if a.band == p.band
                    && p.band == b.band
                    && self.contains(&p)
                    && p.magnitude > a.magnitude
                    && p.magnitude > b.magnitude
                {
                    candidates.push(p);
                }
            }
        }
        let nearest = |p: &Point| (p.frequency_hz - anchor).abs();
        if follow && self.direction != Direction::All {
            return candidates
                .into_iter()
                .min_by(|a, b| nearest(a).total_cmp(&nearest(b)));
        }
        let mut hits = candidates.into_iter();
        match self.direction {
            Direction::Left => hits.rfind(|p| p.frequency_hz < anchor),
            Direction::Right => hits.find(|p| p.frequency_hz > anchor),
            Direction::All if self.target_db.is_some() => hits.next(),
            Direction::All => hits.max_by(|a, b| a.magnitude.total_cmp(&b.magnitude)),
        }
    }
}

fn nearest(points: &[Point], hz: f64) -> Option<Point> {
    let i = points.partition_point(|p| p.frequency_hz < hz);
    match (i.checked_sub(1).and_then(|j| points.get(j)), points.get(i)) {
        (Some(a), Some(b)) if a.band != b.band && hz < b.frequency_hz => None,
        (Some(a), Some(b)) if hz - a.frequency_hz <= b.frequency_hz - hz => Some(*a),
        (_, Some(p)) | (Some(p), _) => Some(*p),
        (None, None) => None,
    }
}

impl Trace {
    pub(super) fn place(&mut self, markers: &[Marker; 2], hz: &mut [f64; 2]) {
        for (i, marker) in markers.iter().enumerate() {
            self.markers[i] = match marker {
                Marker::Normal => nearest(&self.points, hz[i]),
                Marker::Fixed(p) => Some(*p),
                Marker::Tracking(search) => {
                    let hit = search.find(&self.points, hz[i], true);
                    if let Some(p) = hit {
                        hz[i] = p.frequency_hz;
                    }
                    hit
                }
            };
        }
    }
}

impl Analyzer {
    #[must_use]
    pub const fn markers(&self) -> &[Marker; 2] {
        &self.markers
    }

    /// # Errors
    /// Fixing requires a measured marker. Unfixing also stops tracking.
    pub fn fix_marker(&mut self, marker: usize, fixed: bool) -> Result<(), String> {
        let slot = self
            .markers
            .get_mut(marker)
            .ok_or("Select marker 1 or 2.")?;
        *slot = if fixed {
            Marker::Fixed(
                self.trace
                    .as_ref()
                    .and_then(|t| t.markers[marker])
                    .ok_or("Place a marker on a measured frequency.")?,
            )
        } else {
            Marker::Normal
        };
        if let Some(t) = &mut self.trace {
            t.place(&self.markers, &mut self.settings.markers_hz);
        }
        Ok(())
    }

    /// Search magnitude on a stopped sweep without changing its samples.
    /// # Errors
    /// Missing peaks or crossings leave the previous marker untouched.
    pub fn search(&mut self, marker: usize, search: Search) -> Result<(), String> {
        if marker >= 2
            || !(0.0..search.stop_hz).contains(&search.start_hz)
            || search.stop_hz > 4.5e9
            || search.target_db.is_some_and(|db| !db.is_finite())
        {
            return Err("Check the search domain, target and marker.".into());
        }
        let trace = self.trace.as_mut().ok_or("Sweep before searching.")?;
        let hit = search
            .find(&trace.points, self.settings.markers_hz[marker], false)
            .ok_or_else(|| {
                if search.target_db.is_some() {
                    "No target crossing in this domain."
                } else {
                    "No local peak in this domain."
                }
            })?;
        self.markers[marker] = if search.tracking {
            Marker::Tracking(search)
        } else {
            Marker::Normal
        };
        trace.markers[marker] = Some(hit);
        self.settings.markers_hz[marker] = hit.frequency_hz;
        Ok(())
    }
}
