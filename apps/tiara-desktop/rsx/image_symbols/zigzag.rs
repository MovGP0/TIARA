use super::{Bounds, Detection, Frame, Kind, mid, pixels};

struct Peak {
    v: i32,
    height: i32,
}

impl Frame<'_> {
    // Follow the centre of one stroke. Bounding the search rejects
    // junctions and limits work on noisy scans.
    fn follow(&self, u: i32, v: i32) -> Option<i32> {
        let limit = 3 * self.raster.stroke + 2;
        for distance in 0..=limit {
            let mut left = if self.ink(u - distance, v) {
                u - distance
            } else {
                u + distance
            };
            if !self.ink(left, v) {
                continue;
            }
            let mut right = left;
            while left > u - limit && self.ink(left - 1, v) {
                left -= 1;
            }
            while right < u + limit && self.ink(right + 1, v) {
                right += 1;
            }
            return (right - left < limit).then(|| mid(left, right));
        }
        None
    }

    pub(super) fn zigzag(&self, u: i32, end: i32) -> Option<Detection> {
        let stroke = self.raster.stroke;
        let start = end - 2 * stroke;
        if self.follow(u, start)? != u || !self.ink(u, start - stroke) {
            return None;
        }
        let mut peaks: Vec<Peak> = Vec::new();
        let mut center = u;
        let mut flat = 0;
        let mut body = Bounds {
            left: u,
            right: u,
            top: start,
            bottom: start,
        };
        for v in start + 1..self.depth.min(start + 160 * stroke) {
            center = self.follow(center, v)?;
            let height = center - u;
            if height.abs() > 24 * stroke {
                return None;
            }
            body.left = body.left.min(center);
            body.right = body.right.max(center);
            if height == 0 {
                if peaks.is_empty() {
                    body.top = v;
                    if v > end + stroke {
                        return None;
                    }
                } else {
                    flat += 1;
                    if flat >= 3 * stroke {
                        body.bottom = v - flat + 1;
                        return self.resistor(u, body, &peaks);
                    }
                }
                continue;
            }
            flat = 0;
            if let Some(previous) = peaks
                .last_mut()
                .filter(|p| p.height.signum() == height.signum())
            {
                if height.abs() > previous.height.abs() {
                    *previous = Peak { v, height };
                }
            } else {
                if peaks.len() >= 10 {
                    return None;
                }
                peaks.push(Peak { v, height });
            }
        }
        None
    }

    // A straight exit lead must follow regularly spaced alternating peaks
    // with similar amplitudes on both sides of the axis.
    fn resistor(&self, u: i32, body: Bounds, peaks: &[Peak]) -> Option<Detection> {
        let count = u32::try_from(peaks.len()).ok()?;
        if !matches!(count, 4 | 6 | 8 | 10) {
            return None;
        }
        let stroke = self.raster.stroke;
        let amplitude = f64::from(body.right - body.left) / 2.0;
        let period = f64::from(body.bottom - body.top) / f64::from(count);
        if amplitude < (1.6 * f64::from(stroke)).max(3.0)
            || period < 0.5 * amplitude
            || period > 2.5 * amplitude
        {
            return None;
        }
        for (index, peak) in (0..count).zip(peaks) {
            let expected = (f64::from(index) + 0.5) * period;
            if (f64::from(peak.v - body.top) - expected).abs() > 0.35 * period
                || (f64::from(peak.height.abs()) - amplitude).abs() > 0.28 * amplitude
            {
                return None;
            }
        }
        // Ink spreads before the actual bend. Infer its position from the
        // first and last peaks, correcting by at most half a stroke.
        let margin = stroke / 2;
        let first = peaks.first()?.v;
        let last = peaks.last()?.v;
        let bend = pixels(f64::from(last - first) / f64::from(2 * (count - 1)));
        let start = (first - bend).clamp(body.top, body.top + margin);
        let end = (last + bend).clamp(body.bottom - margin, body.bottom);
        Some(Detection {
            kind: Kind::Resistor,
            a: self.point(u, start),
            b: self.point(u, end),
            bounds: Bounds::new(
                self.point((body.left - margin).max(0), body.top),
                self.point((body.right + margin).min(self.size - 1), body.bottom),
            ),
            score: 0.88,
        })
    }
}
