//! Old intervals no longer intersect the direct front. Keep integrals of
//! each port signal against the interpolating basis of the smooth tails.
use super::{Kernels, Sample};
use crate::rlgc::projection::{Moments, ORDER, add, nodes, segment};
use std::sync::Arc;

#[cfg(test)]
mod tests;

const PANELS: usize = 8;

#[derive(Clone, Debug, Default)]
pub(super) struct Archive {
    blocks: Vec<Arc<Block>>,
    leaves: usize,
}

#[derive(Debug)]
struct Block {
    first: usize,
    count: usize,
    start: f64,
    end: f64,
    moments: Moments,
}

// Use the lag *behind* the delayed front for both kernels. The closest
// possible front then lies at least four block widths outside the block.
fn distant(start: f64, end: f64, front: f64) -> bool {
    end > start && front - end >= 4. * (end - start)
}

impl Block {
    fn leaf(first: usize, samples: &[Sample], delay: f64) -> Option<Self> {
        let start = samples[0].at;
        let end = samples[PANELS].at;
        let span = end - start;
        let mut moments = [[0.; 4]; ORDER];
        for pair in samples.windows(2) {
            let (a, b) = (&pair[0], &pair[1]);
            let elapsed = b.at - a.at;
            let width = elapsed / delay;
            if !width.is_normal() || width <= 0. {
                return None;
            }
            segment(
                &mut moments,
                (a.at - start) / span,
                elapsed / span,
                width,
                std::array::from_fn(|i| a.right[i / 2][i % 2]),
                std::array::from_fn(|i| b.left[i / 2][i % 2]),
            );
        }
        moments
            .iter()
            .flatten()
            .all(|v| v.is_finite())
            .then_some(Self {
                first,
                count: 1,
                start,
                end,
                moments,
            })
    }

    fn merge(&self, next: &Self, front: f64) -> Option<Self> {
        if self.count != next.count
            || !self.first.is_multiple_of(2 * self.count)
            || !distant(self.start, next.end, front)
        {
            return None;
        }
        let span = next.end - self.start;
        let mut moments = [[0.; 4]; ORDER];
        // Restrict each parent basis polynomial to each child. Its degree
        // is unchanged, so reprojecting needs no original sample values.
        for child in [self, next] {
            let offset = (child.start - self.start) / span;
            let width = (child.end - child.start) / span;
            for (&(x, _), &signal) in nodes().pairs.iter().zip(&child.moments) {
                add(&mut moments, x.mul_add(width, offset), 1., signal);
            }
        }
        moments
            .iter()
            .flatten()
            .all(|v| v.is_finite())
            .then_some(Self {
                first: self.first,
                count: 2 * self.count,
                start: self.start,
                end: next.end,
                moments,
            })
    }

    fn evaluate(&self, kernels: Kernels, sign: f64, time: f64, delay: f64) -> [f64; 2] {
        let span = self.end - self.start;
        let mut result = [0.; 2];
        for (&(x, _), w) in nodes().pairs.iter().zip(&self.moments) {
            let offset = (1. - x) * span;
            let near = kernels.local((time - self.end + offset) / delay);
            let [h, k] = kernels.remote(1. + (time - delay - self.end + offset) / delay);
            for (i, v) in result.iter_mut().enumerate() {
                let j = 2 * (1 - i);
                let tail = h.mul_add(w[j], k * w[j + 1]);
                *v = near.mul_add(w[2 * i + 1], sign.mul_add(tail, *v));
            }
        }
        result
    }
}

impl Archive {
    pub(super) fn retire(&mut self, samples: &mut Vec<Sample>, time: f64, delay: f64) {
        let front = time - delay;
        let mut retired = 0;
        while let Some(end) = samples.get(retired + PANELS) {
            // Check both clocks: many launches can round to one arrival.
            if time <= end.arrival || !distant(samples[retired].at, end.at, front) {
                break;
            }
            let Some(block) = Block::leaf(self.leaves, &samples[retired..=retired + PANELS], delay)
            else {
                break;
            };
            self.blocks.push(Arc::new(block));
            self.leaves += 1;
            retired += PANELS;
        }
        if retired == 0 {
            return;
        }
        // Keep the shared endpoint and its right limit in the exact window.
        samples.drain(..retired);
        let mut stack: Vec<Arc<Block>> = Vec::with_capacity(self.blocks.len());
        for mut block in self.blocks.drain(..) {
            while let Some(parent) = stack.last().and_then(|left| left.merge(&block, front)) {
                stack.pop();
                block = Arc::new(parent);
            }
            stack.push(block);
        }
        self.blocks = stack;
    }

    pub(super) fn apply(
        &self,
        kernels: Kernels,
        sign: f64,
        time: f64,
        delay: f64,
        rhs: &mut [f64; 2],
    ) {
        for block in &self.blocks {
            let sums = block.evaluate(kernels, sign, time, delay);
            for i in 0..2 {
                rhs[i] += sums[i];
            }
        }
    }
}
