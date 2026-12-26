use super::{Editor, OptimizationReport, PreparedOptimization, number};
use serde::{Deserialize, Serialize};
use std::sync::{
    Arc,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
use tiara_simulation::optimizer::temperature::{Settings, optimise};

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct TemperatureOptimizationDraft {
    pub celsius: String,
    pub ppm: String,
    pub volts: String,
    pub from: String,
    pub to: String,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TemperatureOptimizationInfo {
    pub document_id: String,
    pub session: String,
    pub control: String,
    pub target: String,
    pub node: String,
    pub draft: TemperatureOptimizationDraft,
}

#[derive(Debug, Clone)]
pub(super) struct Session {
    token: String,
    prepared: PreparedOptimization,
    cancelled: Arc<AtomicBool>,
}

#[derive(Debug)]
pub struct PreparedTemperatureOptimization {
    session: Session,
    settings: Settings,
}

#[derive(Debug)]
pub struct CompletedTemperatureOptimization {
    session: Session,
    report: OptimizationReport,
}

impl Editor {
    /// Start a mode-4 local temperature optimization on this target and control.
    /// # Errors
    /// Requires a supported draft, signal node and resistor control.
    pub fn open_temperature_optimization(&mut self) -> Result<TemperatureOptimizationInfo, String> {
        let prepared = self.prepare_voltage_control(false)?;
        if !prepared.control.starts_with(['R', 'r']) {
            return Err("Temperature optimization needs a resistor control.".into());
        }
        let token = format!(
            "temperature-{}",
            NEXT_SESSION.fetch_add(1, Ordering::Relaxed)
        );
        let info = TemperatureOptimizationInfo {
            session: token.clone(),
            document_id: format!("document-{}", self.document_generation),
            control: prepared.control.clone(),
            target: prepared.target.clone(),
            node: prepared.goal.node.clone(),
            draft: TemperatureOptimizationDraft {
                celsius: String::new(),
                ppm: String::new(),
                volts: String::new(),
                from: prepared.from.to_string(),
                to: prepared.to.to_string(),
            },
        };
        if let Some(old) = self.optimization.temperature_session.replace(Session {
            token,
            prepared,
            cancelled: Arc::default(),
        }) {
            old.cancelled.store(true, Ordering::Release);
        }
        Ok(info)
    }

    /// # Errors
    /// Rejects stale session tokens, changed circuit ownership and invalid inputs.
    pub fn prepare_temperature_optimization(
        &self,
        token: &str,
        draft: &TemperatureOptimizationDraft,
    ) -> Result<PreparedTemperatureOptimization, String> {
        let mut session = self
            .optimization
            .temperature_session
            .as_ref()
            .filter(|s| s.token == token && s.prepared.source.is_current(self))
            .ok_or("The temperature optimization session or target changed. Reopen the dialog.")?
            .clone();
        let settings = Settings {
            celsius: number(&draft.celsius, "Resistor temperature")?,
            ppm: number(&draft.ppm, "TC1")?,
            lower: number(&draft.from, "Lower resistance")?,
            upper: number(&draft.to, "Upper resistance")?,
        };
        settings.validate()?;
        session.prepared.goal.value = number(&draft.volts, "Voltage goal")?;
        Ok(PreparedTemperatureOptimization { session, settings })
    }

    pub fn cancel_temperature_optimization(&mut self, token: &str) {
        if let Some(session) = self
            .optimization
            .temperature_session
            .take_if(|s| s.token == token)
        {
            session.cancelled.store(true, Ordering::Release);
        }
    }

    /// # Errors
    /// Late, cancelled and foreign results cannot replace an accepted result.
    pub fn finish_temperature_optimization(
        &mut self,
        completed: CompletedTemperatureOptimization,
    ) -> Result<OptimizationReport, String> {
        if self
            .optimization
            .temperature_session
            .as_ref()
            .is_none_or(|s| s.token != completed.session.token)
            || !completed.session.prepared.source.is_current(self)
        {
            return Err(
                "The temperature optimization session or target changed. Reopen the dialog.".into(),
            );
        }
        self.optimization.temperature_session = None;
        let report = completed.report.clone();
        self.optimization.last_temperature = Some(completed);
        Ok(report)
    }

    #[must_use]
    pub fn temperature_optimization_result(&self) -> Option<&OptimizationReport> {
        self.optimization
            .last_temperature
            .as_ref()
            .map(|done| &done.report)
    }
}

impl PreparedTemperatureOptimization {
    /// # Errors
    /// Returns cancellation, model, solver and unbracketed goal diagnostics.
    pub fn execute(self) -> Result<CompletedTemperatureOptimization, String> {
        let prepared = &self.session.prepared;
        let settings = self.settings;
        let found = optimise(
            &prepared.netlist,
            &prepared.control,
            &prepared.goal,
            settings,
            &self.session.cancelled,
        )?;
        let text = format!(
            "Temperature Optimization\nSuggested {} at 27 °C = {:.9e} Ω\nV({}) = {:.9e} V at {} °C with TC1 = {} ppm/K\nVoltage goal = {} V\nNominal resistance range = {} to {} Ω\n\nThe suggestion leaves the schematic unchanged.",
            prepared.control,
            found.value,
            prepared.goal.node,
            found.reached,
            settings.celsius,
            settings.ppm,
            prepared.goal.value,
            settings.lower,
            settings.upper
        );
        let report = OptimizationReport {
            control: prepared.control.clone(),
            target: prepared.target.clone(),
            node: prepared.goal.node.clone(),
            goal: prepared.goal.value,
            from: settings.lower,
            to: settings.upper,
            value: found.value,
            reached: found.reached,
            text,
        };
        Ok(CompletedTemperatureOptimization {
            session: self.session,
            report,
        })
    }
}
