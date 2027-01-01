//! Serial decoders operate on the complete settled transition history. A trigger
//! is timestamped at the last sample needed to qualify it, never at a guessed SOF.
use super::{PulseLevel, Transition, level};
use serde::{Deserialize, Serialize};
use tiara_simulation::instrument::LAST_TICK;
mod automotive;
mod clocked;
#[cfg(test)]
mod tests;
mod timed;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Parity {
    None,
    Even,
    Odd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Alignment {
    I2s,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "protocol",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Protocol {
    Uart {
        rx: Option<usize>,
        tx: Option<usize>,
        baud: u32,
        width: u8,
        lsb: bool,
        inverted: bool,
        parity: Parity,
        stop_halves: u8,
    },
    I2c {
        clock: usize,
        data: usize,
    },
    Spi {
        clock: usize,
        mosi: Option<usize>,
        miso: Option<usize>,
        select: Option<usize>,
        active_low: bool,
        timeout_ps: u64,
        falling: bool,
        width: u8,
        lsb: bool,
    },
    Can {
        input: usize,
        baud: u32,
        sample_percent: u8,
    },
    Lin {
        input: usize,
        baud: u32,
        length: u8,
        enhanced: bool,
    },
    FlexRay {
        input: usize,
        baud: u32,
        channel_b: bool,
    },
    I2s {
        clock: usize,
        ws: usize,
        data: usize,
        falling: bool,
        alignment: Alignment,
        width: u8,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Condition {
    Observe,
    Error,
    Data,
    Identifier,
    Frame,
    Parity,
    Framing,
    Start,
    Restart,
    Stop,
    MissingAck,
    Address,
    Sync,
    Symbol,
    Rx,
    Tx,
    Mosi,
    Miso,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Compare {
    Equal,
    Less,
    Greater,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Serial {
    pub bus: Protocol,
    pub on: Condition,
    pub value: i64,
    pub compare: Compare,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum SerialEventKind {
    #[serde(rename = "RX")]
    Rx,
    #[serde(rename = "TX")]
    Tx,
    #[serde(rename = "MOSI")]
    Mosi,
    #[serde(rename = "MISO")]
    Miso,
    Start,
    Restart,
    Stop,
    Sync,
    #[serde(rename = "CAN")]
    Can,
    Remote,
    #[serde(rename = "CAN extended")]
    CanExtended,
    #[serde(rename = "Remote extended")]
    RemoteExtended,
    #[serde(rename = "LIN")]
    Lin,
    #[serde(rename = "FlexRay A")]
    FlexRayA,
    #[serde(rename = "FlexRay B")]
    FlexRayB,
    #[serde(rename = "CAS/MTS")]
    CasMts,
    Left,
    Right,
    #[serde(rename = "I²C")]
    I2c,
    #[serde(rename = "I²S")]
    I2s,
    Data,
    Write,
    Read,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum SerialError {
    Truncated,
    #[serde(rename = "No stop observed")]
    NoStop,
    Parity,
    Framing,
    #[serde(rename = "Unknown (X)")]
    Unknown,
    #[serde(rename = "High impedance (Z)")]
    HighImpedance,
    #[serde(rename = "Partial byte")]
    PartialByte,
    #[serde(rename = "Partial word")]
    PartialWord,
    #[serde(rename = "Missing clock")]
    MissingClock,
    #[serde(rename = "Missing sync")]
    MissingSync,
    #[serde(rename = "Identifier parity")]
    IdentifierParity,
    Checksum,
    #[serde(rename = "Clock / byte start")]
    ByteStart,
    #[serde(rename = "Clock / frame start")]
    FrameStart,
    Header,
    #[serde(rename = "Frame end")]
    FrameEnd,
    #[serde(rename = "CRC")]
    Crc,
    #[serde(rename = "Clock / start sequence")]
    StartSequence,
    Stuff,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub start_ps: u64,
    pub end_ps: u64,
    pub kind: SerialEventKind,
    pub id: Option<u32>,
    pub value: Option<i64>,
    pub bytes: Vec<u8>,
    pub ack: Option<bool>,
    pub checksum: Option<u8>,
    pub cycle: Option<u8>,
    pub error: Option<SerialError>,
}

impl Event {
    const fn new(kind: SerialEventKind, start_ps: u64, end_ps: u64) -> Self {
        Self {
            start_ps,
            end_ps,
            kind,
            id: None,
            value: None,
            bytes: Vec::new(),
            ack: None,
            checksum: None,
            cycle: None,
            error: None,
        }
    }
    const fn fail(&mut self, reason: SerialError) {
        if self.error.is_none() {
            self.error = Some(reason);
        }
    }
}

impl Protocol {
    const fn lanes(self) -> [Option<usize>; 4] {
        match self {
            Self::Uart { rx, tx, .. } => [rx, tx, None, None],
            Self::I2c { clock, data } => [Some(clock), Some(data), None, None],
            Self::Spi {
                clock,
                mosi,
                miso,
                select,
                ..
            } => [Some(clock), mosi, miso, select],
            Self::Can { input, .. } | Self::Lin { input, .. } | Self::FlexRay { input, .. } => {
                [Some(input), None, None, None]
            }
            Self::I2s {
                clock, ws, data, ..
            } => [Some(clock), Some(ws), Some(data), None],
        }
    }

    /// # Errors
    /// All selected decoder inputs must be mapped and enabled before arming.
    pub fn connected(self, active: [bool; 16]) -> Result<(), String> {
        for lane in self.lanes().into_iter().flatten() {
            if active.get(lane) != Some(&true) {
                return Err(format!("Connect and enable serial input D{lane}"));
            }
        }
        Ok(())
    }
}

impl Serial {
    pub(super) fn validate(self) -> Result<(), String> {
        use Condition::{
            Address, Data, Error, Frame, Framing, Identifier, Left, Miso, MissingAck, Mosi,
            Observe, Parity, Restart, Right, Rx, Start, Stop, Symbol, Sync, Tx,
        };
        let mut used = [false; 16];
        for lane in self.bus.lanes().into_iter().flatten() {
            if lane >= 16 || used[lane] {
                return Err("Use distinct serial inputs D0 through D15".into());
            }
            used[lane] = true;
        }
        let common = matches!(self.on, Observe | Error);
        let width = match self.bus {
            Protocol::Uart {
                rx,
                tx,
                baud,
                width,
                stop_halves,
                parity,
                ..
            } if (rx.is_some() || tx.is_some())
                && (1..=100_000_000).contains(&baud)
                && (5..=9).contains(&width)
                && (2..=4).contains(&stop_halves)
                && (common
                    || matches!(self.on, Data | Framing)
                    || self.on == Parity && parity != self::Parity::None
                    || self.on == Rx && rx.is_some()
                    || self.on == Tx && tx.is_some()) =>
            {
                width
            }
            Protocol::I2c { .. }
                if common
                    || matches!(
                        self.on,
                        Address | Data | Start | Restart | Stop | MissingAck
                    ) =>
            {
                if self.on == Address {
                    7
                } else {
                    8
                }
            }
            Protocol::Spi {
                mosi,
                miso,
                width,
                timeout_ps,
                ..
            } if (mosi.is_some() || miso.is_some())
                && (1..=32).contains(&width)
                && (1..=LAST_TICK).contains(&timeout_ps)
                && (common
                    || self.on == Data
                    || self.on == Mosi && mosi.is_some()
                    || self.on == Miso && miso.is_some()) =>
            {
                width
            }
            Protocol::Can {
                baud,
                sample_percent,
                ..
            } if (1..=1_000_000).contains(&baud)
                && (5..=95).contains(&sample_percent)
                && (common || matches!(self.on, Frame | Identifier | Data | MissingAck)) =>
            {
                if self.on == Identifier { 29 } else { 32 }
            }
            Protocol::Lin { baud, length, .. }
                if (1..=20_000).contains(&baud)
                    && (1..=8).contains(&length)
                    && (common || matches!(self.on, Sync | Identifier | Frame)) =>
            {
                6
            }
            Protocol::FlexRay {
                baud: 2_500_000 | 5_000_000 | 10_000_000,
                ..
            } if common || matches!(self.on, Frame | Symbol | Identifier) => 11,
            Protocol::I2s { width, .. }
                if (1..=32).contains(&width) && (common || matches!(self.on, Left | Right)) =>
            {
                width
            }
            _ => return Err("Check serial lanes, framing, rate and trigger condition".into()),
        };
        let signed = matches!(self.on, Left | Right);
        let base = if signed { -(1_i64 << (width - 1)) } else { 0 };
        if !(base..base + (1_i64 << width)).contains(&self.value)
            || !signed && self.compare != Compare::Equal
        {
            return Err("Serial comparison exceeds the selected width".into());
        }
        Ok(())
    }

    fn matches(self, e: &Event) -> bool {
        if let Some(error) = e.error {
            return match self.on {
                Condition::Error => error != SerialError::Truncated && error != SerialError::NoStop,
                Condition::Parity => error == SerialError::Parity,
                Condition::Framing => error == SerialError::Framing,
                _ => false,
            };
        }
        let data = e.value == Some(self.value);
        match self.on {
            Condition::Observe | Condition::Error | Condition::Parity | Condition::Framing => false,
            Condition::Data => data,
            Condition::Rx => e.kind == SerialEventKind::Rx && data,
            Condition::Tx => e.kind == SerialEventKind::Tx && data,
            Condition::Mosi => e.kind == SerialEventKind::Mosi && data,
            Condition::Miso => e.kind == SerialEventKind::Miso && data,
            Condition::Address | Condition::Identifier => e.id.map(i64::from) == Some(self.value),
            Condition::Start => e.kind == SerialEventKind::Start,
            Condition::Restart => e.kind == SerialEventKind::Restart,
            Condition::Stop => e.kind == SerialEventKind::Stop,
            Condition::MissingAck => e.ack == Some(false),
            Condition::Sync => e.kind == SerialEventKind::Sync,
            Condition::Frame => matches!(
                e.kind,
                SerialEventKind::Can
                    | SerialEventKind::Remote
                    | SerialEventKind::CanExtended
                    | SerialEventKind::RemoteExtended
                    | SerialEventKind::Lin
                    | SerialEventKind::FlexRayA
                    | SerialEventKind::FlexRayB
            ),
            Condition::Symbol => e.kind == SerialEventKind::CasMts,
            Condition::Left | Condition::Right => {
                e.kind
                    == if self.on == Condition::Left {
                        SerialEventKind::Left
                    } else {
                        SerialEventKind::Right
                    }
                    && e.value.is_some_and(|v| match self.compare {
                        Compare::Equal => v == self.value,
                        Compare::Less => v < self.value,
                        Compare::Greater => v > self.value,
                    })
            }
        }
    }

    pub(super) fn trigger(self, events: &[Event], first: u64, last: u64) -> Option<u64> {
        events
            .iter()
            .find(|e| (first..=last).contains(&e.end_ps) && self.matches(e))
            .map(|e| e.end_ps)
    }

    pub(super) fn decode(
        self,
        inputs: &[&[Transition]; 16],
        limit: u64,
    ) -> Result<Vec<Event>, String> {
        self.bus.connected(inputs.map(|edges| !edges.is_empty()))?;
        let lanes = inputs.map(|edges| &edges[..edges.partition_point(|edge| edge.at_ps <= limit)]);
        let mut events = Vec::new();
        match self.bus {
            Protocol::Uart { rx, tx, .. } => {
                for (name, lane) in [(SerialEventKind::Rx, rx), (SerialEventKind::Tx, tx)] {
                    if let Some(i) = lane {
                        timed::uart(self.bus, lanes[i], name, limit, &mut events);
                    }
                }
            }
            Protocol::I2c { clock, data } => {
                clocked::i2c(lanes[clock], lanes[data], limit, &mut events);
            }
            Protocol::Spi {
                clock,
                mosi,
                miso,
                select,
                ..
            } => {
                for (name, lane) in [(SerialEventKind::Mosi, mosi), (SerialEventKind::Miso, miso)] {
                    if let Some(i) = lane {
                        clocked::spi(
                            self.bus,
                            lanes[clock],
                            lanes[i],
                            select.map(|s| lanes[s]),
                            name,
                            limit,
                            &mut events,
                        );
                    }
                }
            }
            Protocol::Can {
                input,
                baud,
                sample_percent,
            } => automotive::can(lanes[input], baud, sample_percent, limit, &mut events),
            Protocol::Lin {
                input,
                baud,
                length,
                enhanced,
            } => timed::lin(lanes[input], baud, length, enhanced, limit, &mut events),
            Protocol::FlexRay {
                input,
                baud,
                channel_b,
            } => automotive::flexray(lanes[input], baud, channel_b, limit, &mut events),
            Protocol::I2s {
                clock, ws, data, ..
            } => clocked::audio(
                self.bus,
                lanes[clock],
                lanes[ws],
                lanes[data],
                limit,
                &mut events,
            ),
        }
        events.sort_by_key(|e| e.end_ps);
        Ok(events)
    }
}

const fn binary(value: PulseLevel) -> Result<bool, SerialError> {
    match value {
        PulseLevel::High => Ok(true),
        PulseLevel::Low => Ok(false),
        PulseLevel::DontCare => Err(SerialError::Unknown),
        PulseLevel::HighImpedance => Err(SerialError::HighImpedance),
    }
}

fn edge(pair: &[Transition], falling: bool) -> bool {
    pair[0].level == PulseLevel::from(falling) && pair[1].level == PulseLevel::from(!falling)
}
