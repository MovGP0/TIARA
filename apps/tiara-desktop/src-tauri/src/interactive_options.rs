#![expect(
    clippy::empty_enums,
    reason = "Serde generates empty field enums for fieldless command objects"
)]

//! Application-wide Interactive Options and their modal commit boundary.

use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use tiara_core::interactive_options::{
    Fields, HELP_CONTEXT, InactiveRuntime, InteractiveModeSettings, RuntimeTimingRefresher,
    StandardFloatEditorParser, TRANSIENT_MODES,
};

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InteractiveOptionsInfo {
    pub session: String,
    pub fields: Fields,
    pub transient_modes: [&'static str; 3],
    pub help_available: bool,
    pub help_context: u32,
    pub error: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum InteractiveOptionsAction {
    Open {},
    Accept { session: String, fields: Fields },
    Cancel { session: String },
}

#[derive(Debug, Serialize)]
pub struct InteractiveOptionsReply {
    pub info: Option<InteractiveOptionsInfo>,
}

#[derive(Debug, Default)]
pub struct InteractiveOptionsState {
    settings: InteractiveModeSettings,
    session: Option<String>,
}

impl InteractiveOptionsState {
    /// Uses main's inactive runtime adapter. This does not invent a mapping
    /// for the recovered active-engine mode byte or alter solver timing.
    /// # Errors
    /// Rejects stale dialog requests and invalid transport choices.
    pub fn handle(
        &mut self,
        action: InteractiveOptionsAction,
        help_available: bool,
    ) -> Result<InteractiveOptionsReply, String> {
        self.handle_with(action, help_available, &mut InactiveRuntime)
    }

    /// # Errors
    /// Rejects Help, OK and Cancel requests for a replaced or closed dialog.
    pub fn validate_session(&self, session: &str) -> Result<(), String> {
        if self.session.as_deref() == Some(session) {
            Ok(())
        } else {
            Err("The Interactive Options dialog has changed. Reopen it.".into())
        }
    }

    fn handle_with(
        &mut self,
        action: InteractiveOptionsAction,
        help_available: bool,
        refresher: &mut impl RuntimeTimingRefresher,
    ) -> Result<InteractiveOptionsReply, String> {
        match action {
            InteractiveOptionsAction::Open {} => {
                let session = format!(
                    "interactive-options-{}",
                    NEXT_SESSION.fetch_add(1, Ordering::Relaxed)
                );
                self.session = Some(session.clone());
                Ok(Self::reply(
                    session,
                    Fields::from(&self.settings),
                    help_available,
                    None,
                ))
            }
            InteractiveOptionsAction::Accept { session, fields } => {
                self.validate_session(&session)?;
                if fields
                    .transient_mode_index
                    .is_some_and(|index| index >= TRANSIENT_MODES.len())
                {
                    return Err("Unknown transient initial-value choice.".into());
                }
                match fields.commit(
                    &mut self.settings,
                    &mut StandardFloatEditorParser,
                    refresher,
                ) {
                    Ok(()) => {
                        self.session = None;
                        Ok(InteractiveOptionsReply { info: None })
                    }
                    Err(error) => Ok(Self::reply(
                        session,
                        fields,
                        help_available,
                        Some(error.to_string()),
                    )),
                }
            }
            InteractiveOptionsAction::Cancel { session } => {
                self.validate_session(&session)?;
                self.session = None;
                Ok(InteractiveOptionsReply { info: None })
            }
        }
    }

    const fn reply(
        session: String,
        fields: Fields,
        help_available: bool,
        error: Option<String>,
    ) -> InteractiveOptionsReply {
        InteractiveOptionsReply {
            info: Some(InteractiveOptionsInfo {
                session,
                fields,
                transient_modes: TRANSIENT_MODES,
                help_available,
                help_context: HELP_CONTEXT,
                error,
            }),
        }
    }
}

#[cfg(test)]
mod tests;
