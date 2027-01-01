use super::Decoded;
use tiara_simulation::instrument::can::{DecodeError, Receiver};

#[derive(Debug, Clone, Default)]
pub(super) struct Can {
    start: Option<f64>,
    next: f64,
    receiver: Receiver,
    intermission: Option<f64>,
    overload: Option<f64>,
}

impl Can {
    pub(super) fn sample(
        &mut self,
        [before, high]: [bool; 2],
        now: f64,
        dt: f64,
        bit: f64,
        position: f64,
    ) -> Option<Decoded> {
        if self.start.is_none() {
            if let Some(t) = self.overload {
                if high {
                    self.overload = None;
                } else if now - t >= 5.5 * bit {
                    *self = Self::default();
                    return Some(Decoded::new(t, now, "Overload", None));
                }
                return None;
            }
            if !before || high {
                return None;
            }
            let edge = now - dt / 2.0;
            if self
                .intermission
                .take()
                .is_some_and(|t| edge - t < 2.5 * bit)
            {
                self.overload = Some(edge);
                return None;
            }
            self.start = Some(edge);
            self.next = bit.mul_add(position, edge);
            return Some(Decoded::new(edge, now, "Start", None));
        }
        if now < self.next {
            return None;
        }
        self.next += bit;

        let mut out = Decoded::new(self.start?, now, "CAN", None);
        match self.receiver.push(high) {
            Ok(None) => return None,
            Err(error) => {
                out.error = Some(error.label());
                *self = Self::default();
            }
            Ok(Some(frame)) => {
                out.kind = if frame.remote { "Remote" } else { "CAN" };
                out.id = Some(frame.id);
                out.extended = frame.extended;
                out.ack = Some(frame.ack);
                out.error = frame.error.map(DecodeError::label);
                out.value = frame.data();
                out.bytes = frame.bytes;
                *self = Self {
                    intermission: Some(now),
                    ..Self::default()
                };
            }
        }
        Some(out)
    }
}
