//! SIMPLIS has distinct device, initial-state and transient output syntax.

use super::{
    Analysis, AnalysisDirectives, GeneratedNetlist, StockExportAnalyses, TransientInitialState,
};

mod initial_state;
use tiara_format_simplis::{Card, Transient};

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
        .map(|(card, initial)| card.render(initial))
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
    Ok((
        Transient {
            interval,
            finish,
            save_from,
        }
        .render()?,
        state,
    ))
}
