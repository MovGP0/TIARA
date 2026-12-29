use super::{Mode, Roster, Status};
use crate::lesson::session::{Answer, Grade};
use serde::Deserialize;
use tiara_format_csv::Csv;
use tiara_format_ports::Export;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Csv,
    Json,
}

impl Format {
    #[must_use]
    pub const fn extension(self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::Json => "json",
        }
    }
}

impl Roster {
    pub(super) fn encode(&self, format: Format) -> Result<Vec<u8>, String> {
        match format {
            Format::Json => {
                let snapshot = serde_json::json!({"format":"TIARA class results","version":1,
                    "title":self.title,"mode":self.mode,"students":self.students});
                serde_json::to_vec_pretty(&snapshot).map_err(|why| why.to_string())
            }
            Format::Csv => {
                let mut bytes = vec![];
                Csv.export(&self.rows(), &mut bytes)
                    .map_err(|why| why.to_string())?;
                Ok(bytes)
            }
        }
    }

    fn rows(&self) -> Vec<Vec<String>> {
        let header = [
            "Class",
            "Mode",
            "Student",
            "Status",
            "Seconds",
            "Total earned",
            "Total possible",
            "Task number",
            "Task",
            "Visited",
            "Attempts",
            "Hints",
            "Penalty (%)",
            "Last answer",
            "Expected",
            "Correct",
            "Earned",
            "Possible",
            "Fault version",
            "Replacements",
        ];
        let mut rows = vec![header.into_iter().map(String::from).collect()];
        let mode = match self.mode {
            Mode::Training => "Training",
            Mode::Exam => "Examination",
        };
        for progress in &self.students {
            let status = match progress.status {
                Status::Ready => "Ready",
                Status::Paused => "Paused",
                Status::Finished => "Finished",
            };
            let report = &progress.report;
            for (index, task) in report.tasks.iter().enumerate() {
                rows.push(vec![
                    text(&self.title),
                    mode.into(),
                    text(&report.student),
                    status.into(),
                    progress.elapsed.to_string(),
                    format!("{:.2}", report.earned),
                    report.possible.to_string(),
                    (index + 1).to_string(),
                    text(&task.name),
                    progress.visited[index].to_string(),
                    task.attempts.to_string(),
                    task.hints.to_string(),
                    task.penalty.to_string(),
                    task.answer
                        .as_ref()
                        .map_or_else(String::new, |a| answer(a, task)),
                    answer(&task.expected, task),
                    task.answer
                        .as_ref()
                        .map_or_else(String::new, |_| task.correct.to_string()),
                    format!("{:.2}", task.earned),
                    task.points.to_string(),
                    task.version.map_or_else(String::new, |v| v.to_string()),
                    components(&task.replacements, task),
                ]);
            }
        }
        rows
    }
}

// CSV quoting preserves field boundaries. Prevent spreadsheet readers from
// treating a name, label or answer supplied by the user as a formula.
fn text(value: &str) -> String {
    if value
        .trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
        .starts_with(['=', '+', '-', '@'])
    {
        format!("'{value}")
    } else {
        value.to_owned()
    }
}

fn components(ids: &[u32], grade: &Grade) -> String {
    text(
        &ids.iter()
            .map(|id| grade.labels[id].as_str())
            .collect::<Vec<_>>()
            .join(", "),
    )
}

fn answer(value: &Answer, grade: &Grade) -> String {
    match value {
        Answer::Choice { index } => text(&grade.choices[*index]),
        Answer::Troubleshooting { ids } => components(ids, grade),
        Answer::Dc { value, unit } => format!("{value} {unit}"),
        Answer::Ac { value, unit, phase } => format!("{value} {unit} ∠ {phase}°"),
    }
}
