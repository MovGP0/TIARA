use super::{Kind, Level, Mode, Runtime, Settings, State, picoseconds, ramp};

fn transition(settings: &Settings, level: Level) -> Result<u64, String> {
    let rise = settings.slew_amperes_per_second;
    let rate = match level {
        Level::A => rise,
        Level::B => settings.program.fall_amperes_per_second.unwrap_or(rise),
    };
    picoseconds((settings.high_amperes - settings.amperes) / rate)
}

pub(super) fn validate(settings: &Settings) -> Result<(), String> {
    if settings.mode != Mode::Cc || settings.high_amperes < settings.amperes {
        return Err("Dynamic CC needs level A at or above level B.".into());
    }
    if settings.program.kind == Kind::Continuous
        && (settings.low_seconds + settings.high_seconds < 1.0 / 15_000.0
            || transition(settings, Level::A)? > picoseconds(settings.high_seconds)?
            || transition(settings, Level::B)? > picoseconds(settings.low_seconds)?)
    {
        return Err(
            "Allow enough time for each CC transition and keep the rate at or below 15 kHz.".into(),
        );
    }
    Ok(())
}

impl Runtime {
    pub(super) fn dynamic_point(
        &mut self,
        s: &Settings,
        tick: u64,
        elapsed: u64,
    ) -> Result<(), String> {
        let low = s.amperes;
        let high = s.high_amperes;
        let rise = transition(s, Level::A)?;
        let fall = transition(s, Level::B)?;
        let high_time = picoseconds(s.high_seconds)?;
        let (level, value) = match s.program.kind {
            Kind::Continuous => {
                // Preserve the initial low interval and the existing uniform
                // sampling cadence. Clip it only at a change of level.
                let low_time = picoseconds(s.low_seconds)?;
                let period = low_time + high_time;
                let phase = elapsed % period;
                self.panel.cycle = Some(1 + elapsed / period);
                if phase < low_time {
                    self.schedule(tick, low_time - phase)?;
                    let value = if elapsed < low_time {
                        low
                    } else {
                        ramp(high, low, phase, fall)
                    };
                    (Level::B, value)
                } else {
                    self.schedule(tick, period - phase)?;
                    (Level::A, ramp(low, high, phase - low_time, rise))
                }
            }
            Kind::Pulsed if elapsed < rise => {
                self.schedule(tick, rise - elapsed)?;
                (Level::A, ramp(low, high, elapsed, rise))
            }
            Kind::Pulsed if elapsed < rise + high_time => {
                // Pulse width is the time *at* A, excluding both transitions.
                self.schedule(tick, rise + high_time - elapsed)?;
                (Level::A, high)
            }
            Kind::Pulsed => {
                let since_a = elapsed - rise - high_time;
                self.triggered_ramp(tick, since_a, fall)?;
                (Level::B, ramp(high, low, since_a, fall))
            }
            Kind::Toggled if self.panel.level == Some(Level::A) => {
                self.triggered_ramp(tick, elapsed, rise)?;
                (Level::A, ramp(low, high, elapsed, rise))
            }
            Kind::Toggled => {
                self.triggered_ramp(tick, elapsed, fall)?;
                (Level::B, ramp(high, low, elapsed, fall))
            }
        };
        self.panel.level = Some(level);
        self.panel.value = Some(value);
        Ok(())
    }

    fn triggered_ramp(&mut self, tick: u64, elapsed: u64, duration: u64) -> Result<(), String> {
        if elapsed < duration {
            self.schedule(tick, duration - elapsed)
        } else {
            self.panel.state = State::Armed;
            self.origin = None;
            Ok(())
        }
    }
}
