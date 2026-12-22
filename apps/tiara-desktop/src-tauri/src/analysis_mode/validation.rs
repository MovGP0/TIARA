use super::{Mode, Settings, Stored, SweepType};

fn number(text: &str, label: &str) -> Result<f64, String> {
    text.trim()
        .parse::<f64>()
        .ok()
        .filter(|value| value.is_finite())
        .ok_or_else(|| format!("Enter a finite number for {label}."))
}
fn count(text: &str) -> Result<(), String> {
    text.trim()
        .parse::<i16>()
        .map(|_| ())
        .map_err(|_| "Enter a whole number of cases from -32768 through 32767.".into())
}

#[allow(
    clippy::float_cmp,
    reason = "The recovered endpoint rule uses exact equality, including signed zero."
)]
pub(super) fn selected_page(
    stored: &Stored,
    draft: &Stored,
    settings: Settings,
    list_accepted: bool,
) -> Result<Stored, String> {
    let mut result = stored.clone();
    if list_accepted {
        result.temperatures.clone_from(&draft.temperatures);
        result.settings.temperature_cases = draft.temperatures.len().to_string();
    }
    result.settings.mode = settings.mode;
    match settings.mode {
        Mode::Single => {}
        Mode::TemperatureStepping => {
            let start = number(&settings.temperature_start, "Start temperature")?;
            let end = number(&settings.temperature_end, "End temperature")?;
            count(&settings.temperature_cases)?;
            if !(-100.0..=500.0).contains(&start)
                || !(-100.0..=500.0).contains(&end)
                || start == end
            {
                return Err(
                    "Enter different start and end temperatures from -100 through 500.".into(),
                );
            }
            if settings.sweep_type == SweepType::List && draft.temperatures.len() < 2 {
                return Err("Set a temperature list with at least two rows.".into());
            }
            result.settings.temperature_start = settings.temperature_start;
            result.settings.temperature_end = settings.temperature_end;
            result.settings.temperature_cases = if settings.sweep_type == SweepType::List {
                draft.temperatures.len().to_string()
            } else {
                settings.temperature_cases
            };
            result.settings.temperature_separate_views = settings.temperature_separate_views;
            result.settings.sweep_type = settings.sweep_type;
            result.temperatures.clone_from(&draft.temperatures);
        }
        Mode::ParameterStepping => {
            result.settings.stepping = settings.stepping;
            result.settings.parameter_separate_views = settings.parameter_separate_views;
        }
        Mode::WorstCase => {
            count(&settings.worst_case_cases)?;
            result.settings.worst_case_cases = settings.worst_case_cases;
            result.settings.worst_case_draw_nominal = settings.worst_case_draw_nominal;
            result.settings.worst_case_method = settings.worst_case_method;
        }
        Mode::MonteCarlo => {
            let percent = number(&settings.monte_carlo_population, "Percent of population")?;
            count(&settings.monte_carlo_cases)?;
            if !(0.0..=100.0).contains(&percent) {
                return Err("Enter Percent of population from 0 through 100.".into());
            }
            result.settings.monte_carlo_population = settings.monte_carlo_population;
            result.settings.monte_carlo_cases = settings.monte_carlo_cases;
            result.settings.monte_carlo_draw_nominal = settings.monte_carlo_draw_nominal;
        }
    }
    Ok(result)
}
