//! SIMPLIS has distinct device, initial-state and transient output syntax.

use super::{
    Analysis, AnalysisDirectives, GeneratedNetlist, StockExportAnalyses, TransientInitialState,
};

mod format;
mod initial_state;

struct Card<'a> {
    name: &'a str,
    from: &'a str,
    to: &'a str,
    value: f64,
}

impl Card<'_> {
    const fn kind(&self) -> u8 {
        self.name.as_bytes()[0].to_ascii_uppercase()
    }
}

pub(super) fn generate(
    lines: &[String],
    requests: &StockExportAnalyses,
    title: &str,
) -> Result<GeneratedNetlist, String> {
    if requests.dc_transfer.is_some() {
        return Err("SIMPLIS does not support a DC sweep. Clear DC transfer before export.".into());
    }
    if requests.ac_transfer.is_some() {
        return Err("SIMPLIS AC requires a verified POP context and an actual trigger gate. This circuit has no POP configuration. Clear AC transfer before export.".into());
    }
    let cards = lines
        .iter()
        .map(|line| {
            let fields = line.split_whitespace().collect::<Vec<_>>();
            let [name, from, to, value] = fields.as_slice() else {
                return Err("SIMPLIS requires a verified stock device card.".into());
            };
            Ok(Card {
                name,
                from,
                to,
                value: value.parse::<f64>().map_err(|error| error.to_string())?,
            })
        })
        .collect::<Result<Vec<_>, String>>()?;
    let (transient, state) = requests.transient.as_ref().map_or_else(
        || Ok((None, TransientInitialState::OperatingPoint)),
        |analysis| transient(analysis).map(|(text, state)| (Some(text), state)),
    )?;
    let initial = initial_state::values(&cards, state)?;
    let statements = cards
        .iter()
        .zip(initial)
        .map(|(card, initial)| {
            let value = format::number(card.value)?;
            let text = match card.kind() {
                b'V' => format!("{} {} {} DC {value}", card.name, card.from, card.to),
                b'C' | b'L' => format!(
                    "{} {} {} {value} IC={}",
                    card.name,
                    card.from,
                    card.to,
                    format::number(initial.ok_or("SIMPLIS device has no initial conditions.")?)?
                ),
                _ => format!("{} {} {} {value}", card.name, card.from, card.to),
            };
            format::statement(&text)
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(GeneratedNetlist {
        title: title.into(),
        statements,
        analysis: AnalysisDirectives {
            transient,
            ..Default::default()
        },
        ..Default::default()
    })
}

fn transient(analysis: &Analysis) -> Result<(String, TransientInitialState), String> {
    if matches!(
        analysis,
        Analysis::TransientConfigured {
            max_step: Some(_),
            ..
        }
    ) {
        return Err(
            "SIMPLIS export has no verified mapping for the transient maximum timestep.".into(),
        );
    }
    let (interval, finish, save_from, state) = match analysis {
        Analysis::Transient {
            step: interval,
            stop: finish,
            start: save_from,
        } => (
            interval,
            finish,
            save_from,
            TransientInitialState::OperatingPoint,
        ),
        Analysis::TransientConfigured {
            step: interval,
            stop: finish,
            start: save_from,
            initial_state,
            ..
        } => (interval, finish, save_from, *initial_state),
        _ => return Err("SIMPLIS transient export requires a transient request.".into()),
    };
    let interval = super::scalar("SIMPLIS output interval", interval)?;
    let finish = super::scalar("SIMPLIS stop time", finish)?;
    let save_from = super::scalar("SIMPLIS save time", save_from)?;
    if interval <= 0.0 || save_from < 0.0 || finish <= save_from {
        return Err("SIMPLIS requires a positive interval and stop time greater than non-negative save time.".into());
    }
    let intervals = (finish - save_from) / interval;
    let count = intervals.round();
    if !intervals.is_finite() || !(1.0..=100_000_000.0).contains(&count) {
        return Err("SIMPLIS requires 2 to 100000001 output points.".into());
    }
    if (intervals - count).abs() > 64.0 * f64::EPSILON * count.abs().max(1.0) {
        return Err("SIMPLIS output interval must divide the saved time window exactly.".into());
    }
    let save_from = format::number(save_from)?;
    let finish = format::number(finish)?;
    let statements = [
        format!(".TRAN {finish} {save_from}"),
        format!(
            ".OPTIONS PSP_START={save_from} PSP_END={finish} PSP_NPT={:.0}",
            count + 1.0
        ),
        ".PRINT ALL".into(),
    ]
    .iter()
    .map(|line| format::statement(line))
    .collect::<Result<Vec<_>, _>>()?;
    Ok((statements.join("\n"), state))
}
