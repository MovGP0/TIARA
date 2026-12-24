//! Projection between standard SPICE cards and TIARA's single-analysis netlist.
//! The external deck keeps line layout and comments. The solver receives
//! logical cards with continuations joined and no standalone comment lines.

use std::io;
use tiara_format_ports::{Export, ExportMapper, Import, ImportMapper};
use tiara_format_spice::{self as wire, Card, Deck, Scale, Startup};

use super::{Analysis, DcSweepRange, Netlist, Sweep, TransientInitialState};

pub struct Spice;

fn invalid(message: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

impl From<&DcSweepRange> for wire::DcRange {
    fn from(range: &DcSweepRange) -> Self {
        Self {
            source: range.source.clone(),
            from: range.from.clone(),
            to: range.to.clone(),
            step: range.step.clone(),
        }
    }
}

impl From<&Analysis> for wire::Analysis {
    fn from(request: &Analysis) -> Self {
        match request {
            Analysis::OperatingPoint => Self::OperatingPoint,
            Analysis::DcNested { main, nested } => Self::Dc {
                linear_keyword: false,
                main: main.into(),
                nested: Some(nested.into()),
            },
            Analysis::DcSweep {
                source,
                from,
                to,
                step,
            } => Self::Dc {
                linear_keyword: false,
                main: wire::DcRange {
                    source: source.clone(),
                    from: from.clone(),
                    to: to.clone(),
                    step: step.clone(),
                },
                nested: None,
            },
            Analysis::Ac {
                sweep,
                points,
                from,
                to,
            } => Self::Ac {
                scale: match sweep {
                    Sweep::Decade => Scale::Decade,
                    Sweep::Octave => Scale::Octave,
                    Sweep::Linear => Scale::Linear,
                },
                points: *points,
                from: from.clone(),
                to: to.clone(),
            },
            Analysis::Transient { step, stop, start }
            | Analysis::TransientConfigured {
                step, stop, start, ..
            } => {
                let (max_step, startup) = match request {
                    Analysis::TransientConfigured {
                        max_step,
                        initial_state,
                        ..
                    } => (
                        max_step.clone(),
                        (*initial_state != TransientInitialState::OperatingPoint)
                            .then_some(Startup::Uic),
                    ),
                    _ => (None, None),
                };
                let start = if max_step.is_none()
                    && start.trim().parse::<f64>().is_ok_and(|it| it == 0.0)
                {
                    startup.map(|_| "0".into())
                } else {
                    Some(start.clone())
                };
                Self::Transient {
                    step: step.clone(),
                    stop: stop.clone(),
                    start,
                    max_step,
                    startup,
                }
            }
        }
    }
}

fn dc_range(range: wire::DcRange) -> io::Result<DcSweepRange> {
    let parse = |text: &str| crate::spice_commands::parse_number(text).map_err(invalid);
    let from = parse(&range.from)?;
    let to = parse(&range.to)?;
    let step = parse(&range.step)?;
    if step == 0.0 || (to - from) * step < 0.0 {
        return Err(invalid("The DC step must advance toward the final value."));
    }
    Ok(DcSweepRange {
        source: range.source,
        from: range.from,
        to: range.to,
        step: range.step,
    })
}

impl TryFrom<wire::Analysis> for Analysis {
    type Error = io::Error;
    fn try_from(request: wire::Analysis) -> io::Result<Self> {
        Ok(match request {
            wire::Analysis::OperatingPoint => Self::OperatingPoint,
            wire::Analysis::Ac {
                scale,
                points,
                from,
                to,
            } => {
                let start = crate::spice_commands::parse_number(&from).map_err(invalid)?;
                let end = crate::spice_commands::parse_number(&to).map_err(invalid)?;
                if start <= 0.0 || end < start {
                    return Err(invalid("Invalid AC frequency bounds."));
                }
                Self::Ac {
                    sweep: match scale {
                        Scale::Decade => Sweep::Decade,
                        Scale::Octave => Sweep::Octave,
                        Scale::Linear => Sweep::Linear,
                    },
                    points,
                    from,
                    to,
                }
            }
            wire::Analysis::Dc { main, nested, .. } => {
                let main = dc_range(main)?;
                if let Some(other) = nested {
                    Self::DcNested {
                        main,
                        nested: dc_range(other)?,
                    }
                } else {
                    main.analysis()
                }
            }
            wire::Analysis::Transient {
                ref step,
                ref stop,
                ref start,
                ref max_step,
                startup,
            } => {
                crate::spice_commands::transient::parse(
                    request.to_string().trim_start_matches(".TRAN "),
                )
                .map_err(invalid)?;
                let start = start.clone().unwrap_or_else(|| "0".into());
                if startup.is_some() || max_step.is_some() {
                    Self::TransientConfigured {
                        step: step.clone(),
                        stop: stop.clone(),
                        start,
                        max_step: max_step.clone(),
                        initial_state: if startup.is_some() {
                            TransientInitialState::Saved
                        } else {
                            TransientInitialState::OperatingPoint
                        },
                        integration: None,
                    }
                } else {
                    Self::Transient {
                        step: step.clone(),
                        stop: stop.clone(),
                        start,
                    }
                }
            }
        })
    }
}

pub(super) fn deck(netlist: &Netlist) -> Deck {
    deck_with_lines(netlist, &[], &netlist.lines)
}

pub(super) fn deck_with_lines(netlist: &Netlist, models: &[String], lines: &[String]) -> Deck {
    let directive = netlist.asking.as_ref().map(Analysis::directive);
    Deck::assemble(
        wire::Spice,
        &netlist.title,
        models
            .iter()
            .chain(lines)
            .map(String::as_str)
            .chain(directive.as_deref()),
        &[],
        false,
        Some(wire::END),
    )
}

impl ImportMapper<Deck, Netlist> for Spice {
    type Error = io::Error;
    fn to_model(&self, source: &Deck) -> io::Result<Netlist> {
        source.validate()?;
        let mut model = Netlist {
            title: source.title.text.clone(),
            ..Netlist::default()
        };
        let mut subcircuits = 0usize;
        let mut control = false;
        let mut ended = false;
        for statement in source.statements() {
            if let Card::Directive { keyword, .. } = statement.card() {
                if control {
                    control = !keyword.eq_ignore_ascii_case(".ENDC");
                } else if keyword.eq_ignore_ascii_case(".CONTROL") {
                    control = true;
                } else if keyword.eq_ignore_ascii_case(".SUBCKT") {
                    subcircuits += 1;
                } else if keyword.eq_ignore_ascii_case(".ENDS") {
                    subcircuits = subcircuits.saturating_sub(1);
                } else if keyword.eq_ignore_ascii_case(wire::END) {
                    ended = true;
                    continue;
                } else if subcircuits == 0
                    && let Some(request) = wire::Analysis::parse(statement.card())?
                {
                    if model.asking.is_some() {
                        return Err(invalid(
                            "TIARA's netlist can hold only one top-level SPICE analysis.",
                        ));
                    }
                    model.asking = Some(request.try_into()?);
                    continue;
                }
            }
            model.lines.push(statement.text.into_owned());
        }
        if !ended {
            return Err(invalid(
                "A standalone macro is not a complete simulation circuit.",
            ));
        }
        Ok(model)
    }
}

impl Import<Netlist> for Spice {
    type Error = io::Error;
    fn import(&self, bytes: &[u8]) -> io::Result<Netlist> {
        self.to_model(&wire::decode(bytes)?)
    }
}

impl ExportMapper<Netlist, Deck> for Spice {
    type Error = io::Error;
    fn to_record(&self, model: &Netlist) -> io::Result<Deck> {
        if let Some(problem) = model.wanting.first() {
            return Err(invalid(format!("Incomplete SPICE netlist: {problem}")));
        }
        if let Some(Analysis::TransientConfigured {
            integration,
            initial_state,
            ..
        }) = &model.asking
            && (integration.is_some() || *initial_state == TransientInitialState::Zero)
        {
            return Err(invalid(
                "The generic SPICE directive cannot preserve this integration or zero-state policy.",
            ));
        }
        let source = deck(model);
        let reopened = self.to_model(&source)?;
        if reopened.lines != model.lines
            || reopened.asking.as_ref().map(Analysis::directive)
                != model.asking.as_ref().map(Analysis::directive)
        {
            return Err(invalid("The SPICE netlist would change when read back."));
        }
        Ok(source)
    }
}

impl Export<Netlist> for Spice {
    type Error = io::Error;
    fn export(&self, model: &Netlist, output: &mut dyn io::Write) -> io::Result<()> {
        output.write_all(&self.to_record(model)?.encode()?)
    }
}
