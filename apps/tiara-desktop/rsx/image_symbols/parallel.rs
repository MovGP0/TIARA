use super::{Bounds, Detection, Frame, Kind, mid};

impl Frame<'_> {
    fn bar(&self, mut left: i32, mut right: i32, top: i32) -> Option<Bounds> {
        let inset = (right - left + 1) / 4;
        let matches = |v| self.ink(left + inset, v) && self.ink(right - inset, v);
        if matches(top - 1) {
            return None;
        }
        let mut bottom = top;
        while matches(bottom + 1) {
            if bottom - top >= 2 * self.raster.stroke {
                return None;
            }
            bottom += 1;
        }
        // Round caps may first appear as a short run. Measure the central row.
        let center = mid(top, bottom);
        while self.ink(left - 1, center) {
            left -= 1;
        }
        while self.ink(right + 1, center) {
            right += 1;
        }
        Some(Bounds {
            left,
            top,
            right,
            bottom,
        })
    }

    fn following(&self, previous: Bounds, u: i32) -> Option<Bounds> {
        let first = previous.bottom + 1;
        if self.ink(u, first) {
            return None;
        }
        let width = previous.width();
        let limit = previous.bottom + width * 4 / 5;
        let y = (first..=limit.min(self.depth - 1)).find(|y| self.ink(u, *y))?;
        let mut left = u;
        let mut right = u;
        while left > u - width && self.ink(left - 1, y) {
            left -= 1;
        }
        while right < u + width && self.ink(right + 1, y) {
            right += 1;
        }
        if right == left {
            return None;
        }
        self.bar(left, right, y).filter(|next| {
            f64::from((next.center_x() - u).abs()) <= (f64::from(width) * 0.08).max(1.0)
        })
    }

    pub(super) fn parallel(&self, start: i32, finish: i32, top: i32) -> Option<Detection> {
        let first = self.bar(start, finish, top)?;
        let u = first.center_x();
        let v = first.center_y();
        if !self.lead(u, v, -1, first.width()) {
            return None;
        }
        let second = self.following(first, u)?;
        let a = self.point(u, v);
        let end = second.center_y();
        let width = f64::from(first.width());
        let next_width = f64::from(second.width());
        let difference = (next_width - width).abs();
        if difference <= width * 0.16 && self.lead(u, end, 1, second.width()) {
            let left = first.left.min(second.left);
            let right = first.right.max(second.right);
            // Reject closed rectangles sharing a pair of opposed bars.
            let gap = mid(first.bottom, second.top);
            if (left..=right).any(|x| self.ink(x, gap)) {
                return None;
            }
            return Some(Detection {
                kind: Kind::Capacitor,
                a,
                b: self.point(u, end),
                bounds: Bounds::new(
                    self.point(left, first.top),
                    self.point(right, second.bottom),
                ),
                score: 0.93 - difference / width,
            });
        }
        if !self.vertical || next_width > width * 0.86 || next_width < width * 0.4 {
            return None;
        }
        let last = self.following(second, u)?;
        let last_width = f64::from(last.width());
        if last_width >= next_width * 0.9 || last_width < width * 0.13 {
            return None;
        }
        let spacing = f64::from(last.center_y() - end) / f64::from(end - v);
        (0.55..=1.65).contains(&spacing).then_some(Detection {
            kind: Kind::Ground,
            a,
            b: a,
            bounds: Bounds {
                bottom: last.bottom,
                ..first
            },
            score: (-0.2_f64).mul_add((1.0 - spacing).abs(), 0.96),
        })
    }
}
