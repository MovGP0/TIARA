//! Interpolate smooth kernels on the accepted history of a distributed line.
use std::{f64::consts::PI, sync::OnceLock};
pub(super) const ORDER: usize = 15;
pub(super) type Moments = [[f64; 4]; ORDER];

pub(super) const GAUSS: [[f64; 2]; 4] = [
    [0.183_434_642_495_649_8, 0.362_683_783_378_362],
    [0.525_532_409_916_329, 0.313_706_645_877_887_3],
    [0.796_666_477_413_626_7, 0.222_381_034_453_374_5],
    [0.960_289_856_497_536_3, 0.101_228_536_290_376_3],
];

pub(super) struct Nodes {
    // Chebyshev roots mapped to [0,1] and their barycentric weights.
    pub(super) pairs: [(f64, f64); ORDER],
}

pub(super) fn nodes() -> &'static Nodes {
    static TABLE: OnceLock<Nodes> = OnceLock::new();
    TABLE.get_or_init(|| Nodes {
        pairs: std::array::from_fn(|i| {
            #[allow(clippy::cast_precision_loss)] // i < ORDER = 15
            let angle = (i as f64 + 0.5) * PI / ORDER as f64;
            let (sine, cosine) = angle.sin_cos();
            (cosine.midpoint(1.), if i % 2 == 0 { sine } else { -sine })
        }),
    })
}

pub(super) fn segment(
    weights: &mut Moments,
    left: f64,
    fraction: f64,
    width: f64,
    start_signal: [f64; 4],
    end_signal: [f64; 4],
) {
    // The input is linear on this segment. An eight-point Gauss
    // rule integrates its product with a degree 14 basis exactly.
    for &[node, weight] in &GAUSS {
        for sign in [-1., 1.] {
            let x = (sign * node).midpoint(1.);
            let signal =
                std::array::from_fn(|i| (1. - x).mul_add(start_signal[i], x * end_signal[i]));
            add(
                weights,
                x.mul_add(fraction, left),
                width * weight * 0.5,
                signal,
            );
        }
    }
}

pub(super) fn add(weights: &mut Moments, x: f64, scale: f64, signal: [f64; 4]) {
    let mut basis = [0.; ORDER];
    let mut total = 0.;
    for (i, &(node, w)) in nodes().pairs.iter().enumerate() {
        let dx = x - node;
        if dx.abs() <= f64::EPSILON {
            for j in 0..4 {
                weights[i][j] = scale.mul_add(signal[j], weights[i][j]);
            }
            return;
        }
        basis[i] = w / dx;
        total += basis[i];
    }
    for (row, b) in weights.iter_mut().zip(basis) {
        let factor = scale * (b / total);
        for j in 0..4 {
            row[j] = factor.mul_add(signal[j], row[j]);
        }
    }
}
