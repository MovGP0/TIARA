//! Voltage constraints at a zero-time edge. If a junction closes an
//! existing path, differentiate that path's KVL equation to determine
//! the displacement current instead of stamping a dependent voltage row.
use super::{BTreeMap, C, Device, Drive, Element, Error, StampTarget, jfet, mos1};

pub(super) struct Edge<'a> {
    pub mos: &'a BTreeMap<&'a str, mos1::State>,
    pub jfets: &'a BTreeMap<&'a str, jfet::State>,
    pub waves: &'a [(&'a str, &'a crate::Waveform)],
    pub time: f64,
}

#[derive(Clone, Copy)]
enum Slope<'a> {
    Source(&'a str),
    Capacitor { row: usize, cap: f64 },
}

#[derive(Clone, Copy)]
struct Link<'a> {
    next: usize,
    sign: f64,
    voltage: f64,
    slope: Slope<'a>,
}

pub(super) struct Rails<'a> {
    links: Vec<Vec<Link<'a>>>,
}

pub(super) struct CurrentRule {
    terms: Vec<(usize, f64)>,
    rhs: f64,
}

impl CurrentRule {
    pub fn load(&self, matrix: &mut dyn StampTarget, p: usize, n: usize, row: usize) {
        matrix.add(p, row, C::ONE);
        matrix.add(n, row, -C::ONE);
        for &(col, value) in &self.terms {
            matrix.add(row, col, value.into());
        }
        matrix.source(row, self.rhs.into());
    }
}

impl<'a> Rails<'a> {
    // At a diffusive launch, parallel storage gives redundant voltage
    // constraints. Close each loop with differentiated KVL. A diode's
    // branch variable includes conduction, so only I - Id charges Cj.
    pub fn diffusion_holds(
        size: usize,
        devices: &[Device<'a>],
        drive: &Drive<'_>,
    ) -> Result<BTreeMap<&'a str, CurrentRule>, Error> {
        let mut rules = BTreeMap::new();
        let Some(edge) = &drive.fet_edge else {
            return Ok(rules);
        };
        if drive.diffusion.is_empty() || !drive.hold_storage {
            return Ok(rules);
        }
        let mut rails = Self::sources(size, devices, drive);
        let mut conduction = BTreeMap::new();
        for d in devices {
            let Some(&row) = drive.extra_branches.get(d.name) else {
                continue;
            };
            let held = drive.history(d.name).re;
            let (voltage, cap) = match d.element {
                Element::Capacitor(c) => (held, c),
                Element::Diode(m) if m.resistance == 0. => {
                    let state = m.junction(held)?;
                    if state.capacitance == 0. {
                        continue;
                    }
                    conduction.insert(row, state.current);
                    (held, state.capacitance)
                }
                _ => continue,
            };
            if let Some(mut rule) = rails.hold(edge, d.name, [d.p, d.n], voltage, row, cap)? {
                for (col, weight) in &rule.terms {
                    if let Some(&dc) = conduction.get(col) {
                        rule.rhs = weight.mul_add(dc, rule.rhs);
                    }
                }
                rules.insert(d.name, rule);
            }
        }
        Ok(rules)
    }

    pub fn new(size: usize, devices: &[Device<'a>], drive: &Drive<'_>) -> Self {
        Self::build(size, devices, drive, true)
    }

    pub fn sources(size: usize, devices: &[Device<'a>], drive: &Drive<'_>) -> Self {
        Self::build(size, devices, drive, false)
    }

    fn build(size: usize, devices: &[Device<'a>], drive: &Drive<'_>, storage: bool) -> Self {
        let mut rails = Self {
            links: vec![Vec::new(); size],
        };
        for d in devices {
            let (voltage, slope) = match d.element {
                Element::Voltage(v) => (drive.source(d.name, v).re, Slope::Source(d.name)),
                Element::Inductor(0.) => (0., Slope::Source(d.name)),
                Element::Capacitor(cap) if storage && cap > 0. => (
                    drive.history(d.name).re,
                    Slope::Capacitor {
                        row: drive.extra_branches[d.name],
                        cap,
                    },
                ),
                _ => continue,
            };
            rails.connect(d.p, d.n, voltage, slope);
        }
        rails
    }

    pub fn imposed_rate(
        &self,
        edge: Option<&Edge<'_>>,
        p: usize,
        n: usize,
    ) -> Result<Option<f64>, Error> {
        let Some(path) = self.path(p, n) else {
            return Ok(None);
        };
        let mut rate = 0.;
        for link in path {
            let Slope::Source(name) = link.slope else {
                return Ok(None);
            };
            if let Some(edge) = edge
                && let Some((_, wave)) = edge.waves.iter().find(|(key, _)| *key == name)
            {
                rate = link.sign.mul_add(wave.right_slope(edge.time)?, rate);
            }
        }
        Ok(Some(rate))
    }

    fn connect(&mut self, p: usize, n: usize, voltage: f64, slope: Slope<'a>) {
        self.links[p].push(Link {
            next: n,
            sign: 1.,
            voltage,
            slope,
        });
        self.links[n].push(Link {
            next: p,
            sign: -1.,
            voltage: -voltage,
            slope,
        });
    }

    // Walk from n to p so the backtrace carries the orientation of Vp - Vn.
    fn path(&self, p: usize, n: usize) -> Option<Vec<Link<'a>>> {
        let mut previous = vec![None; self.links.len()];
        let mut stack = vec![n];
        while let Some(node) = stack.pop() {
            if node == p {
                let mut path = Vec::new();
                let mut at = p;
                while at != n {
                    let step: Link<'a> = previous[at]?;
                    path.push(step);
                    at = step.next;
                }
                return Some(path);
            }
            for link in &self.links[node] {
                if link.next != n && previous[link.next].is_none() {
                    previous[link.next] = Some(Link {
                        next: node,
                        sign: -link.sign,
                        voltage: -link.voltage,
                        slope: link.slope,
                    });
                    stack.push(link.next);
                }
            }
        }
        None
    }

    pub fn hold(
        &mut self,
        edge: &Edge<'_>,
        name: &str,
        nodes: [usize; 2],
        voltage: f64,
        row: usize,
        cap: f64,
    ) -> Result<Option<CurrentRule>, Error> {
        if cap <= 0. || !cap.is_finite() {
            return Err(Error::NonFinite);
        }
        let [p, n] = nodes;
        let Some(path) = self.path(p, n) else {
            self.connect(p, n, voltage, Slope::Capacitor { row, cap });
            return Ok(None);
        };
        let mut difference = voltage;
        let mut scale = voltage.abs();
        let mut imposed = 0.;
        let mut smallest = cap;
        let mut terms = vec![(row, cap)];
        for link in path {
            difference -= link.voltage;
            scale = scale.max(link.voltage.abs());
            match link.slope {
                Slope::Source(source) => {
                    if let Some((_, wave)) = edge.waves.iter().find(|(key, _)| *key == source) {
                        imposed = link.sign.mul_add(wave.right_slope(edge.time)?, imposed);
                    }
                }
                Slope::Capacitor { row, cap } => {
                    smallest = smallest.min(cap);
                    terms.push((row, -link.sign * cap));
                }
            }
        }
        if !difference.is_finite() || difference.abs() > 64. * f64::EPSILON * scale {
            return Err(Error::InvalidValue(format!(
                "{name}: inconsistent held junction voltages"
            )));
        }
        // I/C = dV/dt. Scale by the smallest differential capacitance so
        // coefficients remain bounded even for subnormal capacitances.
        for (_, denominator) in &mut terms {
            *denominator = smallest / *denominator;
            if *denominator == 0. {
                return Err(Error::NonFinite);
            }
        }
        let rhs = smallest * imposed;
        if !rhs.is_finite() {
            return Err(Error::NonFinite);
        }
        Ok(Some(CurrentRule { terms, rhs }))
    }
}
