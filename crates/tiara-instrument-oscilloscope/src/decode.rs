//! Digital measurements derived from the scope's simultaneous analog samples.
//! Comparator and frame state live with the acquisition, never in the panel.
use crate::{Condition, Slope, Trigger};
use serde::{Deserialize, Serialize};

mod can;
mod serial;
#[cfg(test)]
mod tests;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Input {
    pub channel: usize,
    pub threshold: f64,
}

impl Input {
    fn value(self, s: &[f64; 4]) -> bool {
        s[self.channel] >= self.threshold
    }
    fn edge(self, before: &[f64; 4], now: &[f64; 4], slope: Slope) -> bool {
        let old = self.value(before);
        let new = self.value(now);
        new != old
            && if new {
                slope != Slope::Falling
            } else {
                slope != Slope::Rising
            }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Parity {
    None,
    Odd,
    Even,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CanSignal {
    High,
    Low,
    Transceiver,
    Differential,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "protocol",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Bus {
    Parallel {
        bits: [Option<Input>; 4],
        clock: Option<Input>,
        edge: Slope,
    },
    Uart {
        input: Input,
        tx: bool,
        inverted: bool,
        baud: u32,
        width: u8,
        lsb: bool,
        parity: Parity,
        stop: f64,
    },
    I2c {
        clock: Input,
        data: Input,
    },
    Spi {
        clock: Input,
        data: Input,
        select: Option<Input>,
        active_low: bool,
        idle: f64,
        edge: Slope,
        width: u8,
        lsb: bool,
    },
    Can {
        input: Input,
        signal: CanSignal,
        baud: u32,
        position: f64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "camelCase", deny_unknown_fields)]
pub enum BusMatch {
    Observe,
    Start,
    Stop,
    Repeat,
    MissingAck,
    Address {
        address: u8,
    },
    Data {
        value: u32,
        mask: u32,
    },
    Parity,
    Frame,
    Identifier {
        id: u32,
        extended: bool,
        remote: bool,
    },
    Combined {
        id: u32,
        extended: bool,
        value: u32,
        mask: u32,
    },
    Overload,
    Stuff,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Decoded {
    pub start_seconds: f64,
    pub end_seconds: f64,
    pub kind: &'static str,
    pub value: Option<u32>,
    pub id: Option<u32>,
    pub extended: bool,
    pub bytes: Vec<u8>,
    pub ack: Option<bool>,
    pub error: Option<&'static str>,
}

impl Decoded {
    fn new(start: f64, end: f64, kind: &'static str, value: Option<u32>) -> Self {
        Self {
            start_seconds: start * 1e-12,
            end_seconds: end * 1e-12,
            kind,
            value,
            id: None,
            extended: false,
            bytes: Vec::new(),
            ack: None,
            error: None,
        }
    }
}

impl BusMatch {
    pub(crate) fn matches(self, e: &Decoded) -> bool {
        let data = |value: u32, mask: u32| {
            e.error.is_none() && e.value.is_some_and(|v| v & mask == value & mask)
        };
        match self {
            Self::Observe => false,
            Self::Start => e.kind == "Start",
            Self::Repeat => e.kind == "Restart",
            Self::Stop => matches!(e.kind, "Stop" | "Remote" | "CAN") && e.error.is_none(),
            Self::Parity => e.error == Some("Parity"),
            Self::Frame => e.error == Some("Framing"),
            Self::MissingAck => e.ack == Some(false),
            Self::Address { address } => e.id == Some(u32::from(address)),
            Self::Data { value, mask } => data(value, mask),
            Self::Identifier {
                id,
                extended,
                remote,
            } => {
                e.id == Some(id)
                    && e.extended == extended
                    && (e.kind == "Remote") == remote
                    && e.error.is_none()
            }
            Self::Combined {
                id,
                extended,
                value,
                mask,
            } => e.id == Some(id) && e.extended == extended && data(value, mask),
            Self::Overload => e.kind == "Overload",
            Self::Stuff => e.error == Some("Stuff"),
        }
    }
}

impl Bus {
    const fn inputs(self) -> [Option<Input>; 5] {
        match self {
            Self::Parallel {
                bits: [a, b, c, d],
                clock,
                ..
            } => [a, b, c, d, clock],
            Self::Uart { input, .. } | Self::Can { input, .. } => {
                [Some(input), None, None, None, None]
            }
            Self::I2c { clock, data } => [Some(clock), Some(data), None, None, None],
            Self::Spi {
                clock,
                data,
                select,
                ..
            } => [Some(clock), Some(data), select, None, None],
        }
    }
    pub(crate) fn connected(self, active: [bool; 4]) -> bool {
        self.inputs()
            .into_iter()
            .flatten()
            .all(|i| active.get(i.channel) == Some(&true))
    }
    pub(crate) fn validate(self, on: BusMatch, dt: f64) -> Result<(), String> {
        use BusMatch::{
            Address, Combined, Data, Frame, Identifier, MissingAck, Observe, Overload, Parity,
            Repeat, Start, Stop, Stuff,
        };
        let mut used = [false; 4];
        for i in self.inputs().into_iter().flatten() {
            if i.channel >= 4 || used[i.channel] || !i.threshold.is_finite() {
                return Err("Use distinct connected bus channels and finite thresholds".into());
            }
            used[i.channel] = true;
        }
        let enough = |baud: u32| baud > 0 && dt * 4.0 * f64::from(baud) <= 1e12;
        let word_match = matches!(on, Observe | Data { .. });
        let width = match self {
            Self::Parallel { bits, .. } if bits.iter().any(Option::is_some) && word_match => 4,
            Self::Spi {
                width,
                select,
                idle,
                ..
            } if (1..=32).contains(&width)
                && word_match
                && (select.is_some() || ((1e-12..=10.0).contains(&idle) && idle * 1e12 >= dt)) =>
            {
                width
            }
            Self::Uart {
                width, baud, stop, ..
            } if (5..=9).contains(&width)
                && enough(baud)
                && matches!(stop, 1.0 | 1.5 | 2.0)
                && (word_match || matches!(on, Start | Frame | Parity)) =>
            {
                width
            }
            Self::I2c { .. }
                if word_match
                    || matches!(
                        on,
                        Start | Repeat | Stop | MissingAck | Address { address: 0..=127 }
                    ) =>
            {
                8
            }
            Self::Can { baud, position, .. }
                if enough(baud)
                    && (0.05..=0.95).contains(&position)
                    && (word_match
                        || matches!(
                            on,
                            Start | Stop | Identifier { .. } | Combined { .. } | Overload | Stuff
                        )) =>
            {
                32
            }
            _ => {
                return Err("Check bus condition, bit width, timing and sample resolution (at least four samples per serial bit)".into());
            }
        };
        match on {
            Identifier { id, extended, .. } | Combined { id, extended, .. }
                if id > if extended { 0x1fff_ffff } else { 0x7ff } =>
            {
                return Err("Invalid CAN identifier".into());
            }
            Data { value, mask } if width < 32 && (value | mask) >= (1 << width) => {
                return Err("Data or mask exceeds the bus word width".into());
            }
            _ => {}
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default)]
pub struct DecoderState {
    serial: serial::Serial,
    can: can::Can,
    parallel: Option<u32>,
}

impl DecoderState {
    pub(crate) fn step(
        &mut self,
        bus: Bus,
        prior: &[f64; 4],
        row: &[f64; 4],
        now: f64,
        dt: f64,
    ) -> Option<Decoded> {
        match bus {
            Bus::Parallel { bits, clock, edge } => {
                if clock.is_some_and(|c| !c.edge(prior, row, edge)) {
                    return None;
                }
                let mut value = 0;
                for (i, input) in bits.into_iter().enumerate() {
                    if input.is_some_and(|c| c.value(row)) {
                        value |= 1 << i;
                    }
                }
                if clock.is_none() && self.parallel.replace(value) == Some(value) {
                    return None;
                }
                Some(Decoded::new(now, now, "Parallel", Some(value)))
            }
            Bus::Can {
                input,
                signal,
                baud,
                position,
            } => {
                let invert = matches!(signal, CanSignal::High | CanSignal::Differential);
                self.can.sample(
                    [input.value(prior) ^ invert, input.value(row) ^ invert],
                    now,
                    dt,
                    1e12 / f64::from(baud),
                    position,
                )
            }
            _ => self.serial.step(bus, prior, row, now, dt),
        }
    }
}

impl Trigger {
    #[allow(clippy::cast_precision_loss)]
    pub(crate) fn decode(
        &self,
        rows: &[[f64; 4]],
        active: [bool; 4],
        start_ps: u64,
        step: u64,
    ) -> Result<Vec<Decoded>, String> {
        let mut result = Vec::new();
        if let Condition::Bus { bus, on } = self.condition {
            bus.validate(on, step as f64)?;
            if !bus.connected(active) {
                return Err("Connect every selected bus input".into());
            }
            let mut decoder = DecoderState::default();
            for (i, row) in rows.iter().enumerate() {
                let at = (start_ps + i as u64 * step) as f64;
                let prior = &rows[i.saturating_sub(1)];
                if let Some(evt) = decoder.step(bus, prior, row, at, step as f64) {
                    if matches!(bus, Bus::Parallel { .. })
                        && let Some(last) = result.last_mut()
                    {
                        let last: &mut Decoded = last;
                        last.end_seconds = evt.start_seconds;
                    }
                    result.push(evt);
                }
            }
            if matches!(bus, Bus::Parallel { .. })
                && let Some(last) = result.last_mut()
            {
                last.end_seconds = (start_ps + rows.len() as u64 * step) as f64 * 1e-12;
            }
        }
        Ok(result)
    }
}
