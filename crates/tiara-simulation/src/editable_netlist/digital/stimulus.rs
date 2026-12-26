//! Binary STIM vectors. Expand repeats only as far as the display stop.
use super::{Diagnostic, Fields, Network, PulseLevel, Signal, Token, Transition, time, width};

struct Pattern {
    at: Option<u64>,
    step: Option<u64>,
    lanes: Vec<Signal>,
    end: u64,
}

impl Pattern {
    fn push(
        &mut self,
        when: &Token<'_>,
        value: &Token<'_>,
        points: &mut usize,
    ) -> Result<(), Diagnostic> {
        let relative = when.text.starts_with('+');
        let raw = when.text.strip_prefix('+').unwrap_or(when.text);
        let offset = if let Some(cycles) = raw.strip_suffix(['c', 'C']) {
            let step = self
                .step
                .ok_or_else(|| Diagnostic::at(when, "Cycle units require TIMESTEP."))?;
            cycles
                .parse::<u64>()
                .ok()
                .and_then(|n| n.checked_mul(step))
                .ok_or_else(|| Diagnostic::at(when, "Invalid cycle count."))?
        } else {
            time(raw, when)?
        };
        let base = if relative {
            self.at.unwrap_or_default()
        } else {
            0
        };
        let at = base
            .checked_add(offset)
            .ok_or_else(|| Diagnostic::at(when, "Stimulus time overflow."))?;
        if self.at.map_or(at != 0, |t| at <= t) {
            return Err(Diagnostic::at(
                when,
                "Stimulus times must begin at zero and increase.",
            ));
        }
        self.at = Some(at);
        if value.text.len() != self.lanes.len() {
            return Err(Diagnostic::at(
                value,
                "Expected one binary level per STIM output.",
            ));
        }
        *points += self.lanes.len();
        if *points > 1_000_000 {
            return Err(Diagnostic::at(
                when,
                "More than one million stimulus values. Shorten the run.",
            ));
        }
        for (signal, bit) in self.lanes.iter_mut().zip(value.text.bytes()) {
            let level = match bit.to_ascii_uppercase() {
                b'0' => PulseLevel::Low,
                b'1' => PulseLevel::High,
                b'X' => PulseLevel::DontCare,
                b'Z' => PulseLevel::HighImpedance,
                _ => return Err(Diagnostic::at(value, "Expected 0, 1, X or Z.")),
            };
            if at <= self.end && signal.edges.last().is_none_or(|edge| edge.level != level) {
                signal.edges.push(Transition { at_ps: at, level });
            }
        }
        Ok(())
    }

    fn sequence(&mut self, fields: Fields<'_, '_>, points: &mut usize) -> Result<(), Diagnostic> {
        let mut i = 0;
        let mut repeat = None;
        while let Some(word) = fields.get(i) {
            if word.text.eq_ignore_ascii_case("REPEAT") {
                if repeat.is_some() || self.at.is_none() {
                    return Err(Diagnostic::at(
                        word,
                        "Use a single repeat level after the initial state.",
                    ));
                }
                let count = match &fields[i + 1..] {
                    [forever, ..] if forever.text.eq_ignore_ascii_case("FOREVER") => {
                        i += 2;
                        usize::MAX
                    }
                    [count, times, ..] if times.text.eq_ignore_ascii_case("TIMES") => {
                        i += 3;
                        count
                            .text
                            .parse::<usize>()
                            .ok()
                            .filter(|n| *n > 0)
                            .ok_or_else(|| {
                                Diagnostic::at(count, "Expected a positive repeat count.")
                            })?
                    }
                    _ => {
                        return Err(Diagnostic::at(
                            word,
                            "Use REPEAT FOREVER or REPEAT n TIMES.",
                        ));
                    }
                };
                repeat = Some((i, count));
            } else if word.text.eq_ignore_ascii_case("ENDREPEAT") {
                let Some((start, count)) = repeat.take() else {
                    return Err(Diagnostic::at(word, "Unexpected ENDREPEAT."));
                };
                if start == i {
                    return Err(Diagnostic::at(word, "Empty repeat."));
                }
                if count > 1 && self.at.is_some_and(|t| t < self.end) {
                    repeat = Some((start, count - 1));
                    i = start;
                } else {
                    i += 1;
                }
            } else {
                let value = fields
                    .get(i + 1)
                    .ok_or_else(|| Diagnostic::at(word, "Missing stimulus level."))?;
                if repeat.is_some() && !word.text.starts_with('+') {
                    return Err(Diagnostic::at(word, "Use relative times inside REPEAT."));
                }
                self.push(word, value, points)?;
                i += 2;
            }
        }
        if let Some((start, _)) = repeat {
            return Err(Diagnostic::at(&fields[start - 1], "Missing ENDREPEAT."));
        }
        Ok(())
    }
}

impl Network {
    pub(super) fn stimulus(
        &mut self,
        device: &Token<'_>,
        args: Fields<'_, '_>,
        fields: Fields<'_, '_>,
        end: u64,
    ) -> Result<(), Diagnostic> {
        let [n, comma, radix] = args else {
            return Err(Diagnostic::at(
                device,
                "Expected STIM(width, binary format).",
            ));
        };
        let count = width(n, 1)?;
        if comma.text != "," || radix.text != "1".repeat(count) {
            return Err(Diagnostic::at(
                radix,
                "Use binary STIM format with one 1 per output.",
            ));
        }
        if fields.len() <= count || !fields[count].text.eq_ignore_ascii_case("IO_STM") {
            return Err(Diagnostic::at(
                device,
                "Expected STIM output names followed by IO_STM.",
            ));
        }
        let mut rows = &fields[count + 1..];
        let mut step = None;
        if let [key, equals, value, rest @ ..] = rows
            && key.text.eq_ignore_ascii_case("TIMESTEP")
            && equals.text == "="
        {
            let ticks = time(value.text, value)?;
            if ticks == 0 {
                return Err(Diagnostic::at(value, "TIMESTEP must be positive."));
            }
            step = Some(ticks);
            rows = rest;
        }
        if rows.is_empty() {
            return Err(Diagnostic::at(
                device,
                "Provide an initial STIM value at zero.",
            ));
        }
        let lanes = fields[..count]
            .iter()
            .map(|t| {
                self.net(t).map(|net| Signal {
                    net,
                    edges: Vec::new(),
                })
            })
            .collect::<Result<_, _>>()?;
        let mut pattern = Pattern {
            at: None,
            step,
            lanes,
            end,
        };
        pattern.sequence(rows, &mut self.points)?;
        self.drivers.extend(pattern.lanes);
        Ok(())
    }
}
