//! TIARA-8a4.2.95.11.2. The trace replaces one independent source only.
//! Every other branch retains its confirmed value and orientation.
use super::{Network, stimulus, with_circuit};
pub use tiara_spice::Integration;
use tiara_spice::Waveform;

const LIMIT: u32 = 10_000;

#[derive(Clone, Copy, Debug)]
pub enum Excitation {
    Constant {
        value: f64,
    },
    Sine {
        offset: f64,
        peak: f64,
        frequency: f64,
    },
    Pulse {
        low: f64,
        high: f64,
        delay: f64,
        rise: f64,
        width: f64,
        fall: f64,
        period: f64,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct TransientRequest {
    pub source: usize,
    pub output: usize,
    pub stop: f64,
    pub intervals: u32,
    pub waveform: Excitation,
    pub method: Integration,
    /// Skip the operating point and start with zero charge and flux.
    pub zero_storage: bool,
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 16. * f64::EPSILON * a.max(b)
}

impl TransientRequest {
    // Use the same knots for interpolation and scheduling. Compute each period
    // from its index to avoid accumulating drift over a long pulse train.
    fn signal(self) -> Result<(Waveform, Vec<f64>), String> {
        let mut edges = Vec::new();
        let wave = match self.waveform {
            Excitation::Constant { value } => Waveform::pwl([(0., value)]),
            Excitation::Sine {
                offset,
                peak,
                frequency,
            } => {
                if !(frequency > 0.
                    && peak >= 0.
                    && frequency * self.stop * 4. <= f64::from(self.intervals))
                {
                    return Err("Check sine peak, frequency and intervals per cycle.".into());
                }
                Waveform::sine(offset, peak, frequency, 0., 0., 0.)
            }
            Excitation::Pulse {
                low,
                high,
                delay,
                rise,
                width,
                fall,
                period,
            } => {
                let end = rise + width + fall;
                if ![low, high, delay, rise, width, fall, period, end, high - low]
                    .into_iter()
                    .all(f64::is_finite)
                    || delay < 0.
                    || rise <= 0.
                    || width <= 0.
                    || fall <= 0.
                    || (period < end && !close(period, end))
                {
                    return Err("Invalid delay, rise, width, fall or period.".into());
                }
                let mut knots = vec![(0., low)];
                'cycles: for n in 0..=LIMIT {
                    let start = f64::from(n).mul_add(period, delay);
                    for (dt, value) in [(0., low), (rise, high), (rise + width, high), (end, low)] {
                        let time = start + dt;
                        let &(last, previous) = knots.last().ok_or("Missing pulse origin.")?;
                        if !time.is_finite() {
                            return Err("Pulse timing overflow.".into());
                        }
                        if close(time, last) && previous.to_bits() == value.to_bits() && dt == 0. {
                            continue;
                        }
                        if time <= last || close(time, last) {
                            return Err("Pulse corners are too close to resolve.".into());
                        }
                        knots.push((time, value));
                        if time >= self.stop || close(time, self.stop) {
                            break 'cycles;
                        }
                        edges.push(time);
                        if edges.len() >= LIMIT as usize {
                            return Err("Too many pulse edges.".into());
                        }
                    }
                }
                Waveform::pwl(knots)
            }
        }
        .map_err(|e| e.to_string())?;
        Ok((wave, edges))
    }

    fn schedule(self) -> Result<(Waveform, Vec<f64>), String> {
        if !(2..=LIMIT).contains(&self.intervals) || !self.stop.is_finite() || self.stop <= 0. {
            return Err("Choose a positive duration and 2 to 10000 intervals.".into());
        }
        let (wave, edges) = self.signal()?;
        let mut grid = Vec::new();
        let mut corners = edges.into_iter().peekable();
        for i in 1..=self.intervals {
            let time = self.stop * (f64::from(i) / f64::from(self.intervals));
            while corners
                .peek()
                .is_some_and(|&edge| edge < time && !close(edge, time))
            {
                grid.push(corners.next().ok_or("Missing pulse edge.")?);
            }
            grid.push(corners.next_if(|&edge| close(time, edge)).unwrap_or(time));
        }
        if grid.len() > LIMIT as usize || grid[0] <= 0. || grid.windows(2).any(|p| p[0] >= p[1]) {
            return Err("Choose at most 10000 distinct steps including pulse edges.".into());
        }
        Ok((wave, grid))
    }
}

/// Each row gives absolute seconds, applied volts or amperes, and output
/// volts relative to ground.
///
/// A biased start uses the waveform at zero.
/// A zero-storage start has no DC sample and begins at the first step.
///
/// # Errors
/// Invalid times, unsafe sample counts, unconfirmed sources, unknown nets
/// and failed solves reject the whole trace.
pub fn transient(network: &Network, request: TransientRequest) -> Result<Vec<[f64; 3]>, String> {
    let branch = stimulus(network, request.source, request.output)?;
    let (wave, grid) = request.schedule()?;
    let initial = wave.at(0.).map_err(|e| e.to_string())?;
    with_circuit(network, Some((branch, initial)), |circuit, nodes, names| {
        let output = &nodes[request.output];
        let mut rows = Vec::with_capacity(grid.len() + 1);
        let mut run = if request.zero_storage {
            circuit.transient_with_ic(request.method, &[])
        } else {
            let value = circuit
                .op()
                .and_then(|p| p.voltage(output))
                .map_err(|e| e.to_string())?;
            rows.push([0., initial, value]);
            circuit.transient(request.method)
        }
        .map_err(|e| e.to_string())?;
        for time in grid {
            let drive = wave.at(time).map_err(|e| e.to_string())?;
            let voltage = run
                .step(time, &[(&names[branch], drive)])
                .and_then(|p| p.voltage(output))
                .map_err(|e| format!("Transient at {time} s: {e}"))?;
            rows.push([time, drive, voltage]);
        }
        if rows.iter().any(|row| !row[2].is_finite()) {
            return Err("Non-finite transient result.".into());
        }
        Ok(rows)
    })
}
