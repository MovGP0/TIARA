//! Cauer extraction for odd-order, equally terminated low-pass prototypes.
//! Store real polynomials in ascending powers of x = s². The reciprocal
//! two-port has chain matrix [a, s b; s c, d] / N(x).

type Section = (f64, Option<f64>);

pub(super) fn ladder(poles: &[(f64, f64)], zeros: &[f64]) -> Result<Vec<Section>, String> {
    if zeros.len() > 4
        || poles.len() != 2 * zeros.len() + 1
        || zeros.iter().any(|&z| !positive(z))
        || poles
            .iter()
            .any(|&(decay, offset)| !positive(decay) || !offset.is_finite())
    {
        return Err(
            "Expected an odd-order prototype with distinct positive transmission zeros.".into(),
        );
    }
    let mut frequencies = zeros.to_vec();
    frequencies.sort_by(f64::total_cmp);
    if frequencies.windows(2).any(|p| p[0] >= p[1]) {
        return Err("Transmission zeros must be distinct.".into());
    }
    let chain = Chain::new(poles, &frequencies)?;
    let mut result = Vec::with_capacity(poles.len());
    if !chain.extract(&mut frequencies, &mut result) {
        return Err("Cannot synthesize a positive LC ladder with these limits. Widen the transition or change the attenuation.".into());
    }
    Ok(result)
}

fn positive(g: f64) -> bool {
    g > 0. && g.is_finite()
}

fn product(p: &[f64], q: &[f64]) -> Vec<f64> {
    let mut result = vec![0.; p.len() + q.len() - 1];
    for (i, &a) in p.iter().enumerate() {
        for (j, &b) in q.iter().enumerate() {
            result[i + j] = a.mul_add(b, result[i + j]);
        }
    }
    result
}

fn evaluate(p: &[f64], x: f64) -> f64 {
    p.iter()
        .rev()
        .fold(0., |value, &coefficient| value.mul_add(x, coefficient))
}

// Remove an element and divide by (1 - x / root). The remainder is
// zero by construction. Work from the constant term at unit DC gain.
fn remove(mut p: Vec<f64>, q: &[f64], g: f64, offset: usize, root: f64) -> Vec<f64> {
    p.pop();
    let mut prev = 0.;
    for (i, v) in p.iter_mut().enumerate() {
        if i >= offset {
            *v = (-g).mul_add(q[i - offset], *v);
        }
        *v += prev / root;
        prev = *v;
    }
    p
}

#[derive(Clone)]
struct Chain {
    a: Vec<f64>,
    b: Vec<f64>,
    c: Vec<f64>,
    d: Vec<f64>,
}

impl Chain {
    fn new(poles: &[(f64, f64)], zeros: &[f64]) -> Result<Self, String> {
        // H(s) = N(x) / (A(x) + s G(x)). A is also the diagonal
        // entry in the symmetric chain matrix, so a = d = A.
        let mut den = vec![1.];
        for &(decay, freq) in poles {
            if freq == 0. {
                den = product(&den, &[decay, 1.]);
            } else if freq > 0. {
                den = product(&den, &[decay.mul_add(decay, freq * freq), 2. * decay, 1.]);
            }
        }
        if den.len() != poles.len() + 1 {
            return Err("Expected conjugate pairs and a real pole.".into());
        }
        let mut num = vec![den[0]];
        for &z in zeros {
            num = product(&num, &[1., (z * z).recip()]);
        }
        let even: Vec<_> = den.iter().step_by(2).copied().collect();
        let odd: Vec<_> = den.iter().skip(1).step_by(2).copied().collect();
        // The reflection numerator s F(x) is odd. Unit determinant
        // gives F² = G² + (N² - A²) / x. Take the monic square root
        // from the leading term down, selecting a series-first ladder.
        let degree = zeros.len();
        let mut reflection = vec![0.; degree + 1];
        reflection[degree] = 1.;
        let gg = product(&odd, &odd);
        let aa = product(&even, &even);
        let nn = product(&num, &num);
        for i in (0..degree).rev() {
            let k = i + degree;
            let known = product(&reflection, &reflection)[k];
            reflection[i] = (gg[k] - known).midpoint(nn[k + 1] - aa[k + 1]);
        }
        Ok(Self {
            d: even.clone(),
            a: even,
            b: odd.iter().zip(&reflection).map(|(g, f)| g + f).collect(),
            c: odd.iter().zip(&reflection).map(|(g, f)| g - f).collect(),
        })
    }

    // At a transmission zero the matrix has rank one. Removing a
    // series inductor L = b/d annihilates its top row there. Divide
    // that row by the zero factor. A shunt trap with admittance
    // s C / (1 + x/z²) can now cancel the same factor from the bottom.
    fn stage(self, zero: f64) -> Option<(Self, f64, f64)> {
        let root = -zero * zero;
        let coil = evaluate(&self.b, root) / evaluate(&self.d, root);
        if !positive(coil) {
            return None;
        }
        let a = remove(self.a, &self.c, coil, 1, root);
        let b = remove(self.b, &self.d, coil, 0, root);
        let cap = evaluate(&self.c, root) / evaluate(&a, root);
        if !positive(cap) {
            return None;
        }
        let c = remove(self.c, &a, cap, 0, root);
        let d = remove(self.d, &b, cap, 1, root);
        Some((Self { a, b, c, d }, coil, cap))
    }

    // Exhaustively try up to four traps. A sorted sequence alone can
    // require negative reactances even when another ordering is passive.
    fn extract(&self, zeros: &mut [f64], out: &mut Vec<Section>) -> bool {
        if zeros.is_empty() {
            let last = self.b[0] / self.d[0];
            if !positive(last) {
                return false;
            }
            out.push((last, None));
            return true;
        }
        for i in 0..zeros.len() {
            let z = zeros[i];
            if let Some((next, l, c)) = self.clone().stage(z) {
                zeros.swap(i, 0);
                let n = out.len();
                out.extend([(l, None), (c, Some(z))]);
                if next.extract(&mut zeros[1..], out) {
                    return true;
                }
                out.truncate(n);
                zeros.swap(i, 0);
            }
        }
        false
    }
}
