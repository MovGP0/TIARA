use super::{Calculated, CompletedInteractive, InteractiveStatus, Live, Mode, Pending, Workspace};

impl Workspace {
    /// Publishes only the matching worker against its captured document contents.
    /// # Errors
    /// Rejects cancelled or superseded work without changing the current session.
    pub fn finish_interactive(
        &mut self,
        completed: CompletedInteractive,
    ) -> Result<InteractiveStatus, String> {
        self.reconcile_interactive();
        if self
            .interactive
            .pending
            .as_ref()
            .is_none_or(|pending| pending.ticket != completed.ticket)
        {
            return Err("The Interactive worker is no longer active".into());
        }
        let pending = self
            .interactive
            .pending
            .take()
            .ok_or("The Interactive worker is no longer active")?;
        if !pending.context.is_current(&self.open[self.active].editor) {
            self.interactive.live = pending.previous;
            if self.interactive.live.is_none() {
                self.interactive.notice =
                    Some("The Interactive source changed; start again".into());
            }
            return Ok(self.interactive_status());
        }
        let accepted = completed
            .result
            .and_then(|calculated| self.accept_interactive(pending, calculated));
        if let Err(reason) = accepted {
            self.interactive.notice = Some(format!("Interactive stopped: {reason}"));
        }
        Ok(self.interactive_status())
    }

    fn accept_interactive(
        &mut self,
        pending: Pending,
        calculated: Calculated,
    ) -> Result<(), String> {
        let mut page = pending.previous.as_ref().and_then(|live| live.page.clone());
        if let Some(mut run) = calculated.run {
            run.curve_width = pending.width;
            let editor = &mut self.open[self.active].editor;
            let identity = run.id.clone();
            if page.is_some() {
                editor.result_pages.replace(run)?;
            } else {
                editor.result_pages.publish(run)?;
            }
            page = Some(identity);
            editor.last_request.clone_from(&pending.repeat);
            editor.digital_repeat = (pending.mode == Mode::Digital)
                .then_some(crate::editor::DigitalRepeat::Interactive);
            editor.symbolic.repeat = None;
            editor.series.repeat = None;
            editor.spectrum.repeat = false;
        }
        self.interactive.live = calculated.session.map(|session| Live {
            session,
            identity: pending.identity,
            owner: pending.owner,
            context: pending.context,
            page,
            width: pending.width,
            repeat: pending.repeat,
        });
        Ok(())
    }

    /// Discards a matching worker after a join or runtime failure.
    pub fn fail_interactive(&mut self, ticket: u64, reason: &str) {
        if self
            .interactive
            .pending
            .as_ref()
            .is_some_and(|pending| pending.ticket == ticket)
        {
            self.stop_interactive();
            self.interactive.notice = Some(format!("Interactive stopped: {reason}"));
        }
    }
}
