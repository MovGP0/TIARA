//! Only an accepted Options change restarts the interval. Use a single
//! blocking worker so a slow disk cannot enqueue overlapping captures.
use super::SchematicEditorOptions;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::Duration;

#[derive(Clone, Copy)]
struct Plan {
    interval: Duration,
    depth: usize,
}

impl From<&SchematicEditorOptions> for Plan {
    fn from(options: &SchematicEditorOptions) -> Self {
        Self {
            interval: Duration::from_secs(u64::from(options.autosave_minutes) * 60),
            depth: options.autosave_history as usize,
        }
    }
}

enum Signal {
    Reset(Plan),
    Stop,
}

pub(super) struct Timer(Sender<Signal>);

impl Timer {
    pub(super) fn start(
        options: &SchematicEditorOptions,
        run: impl FnMut(usize) + Send + 'static,
    ) -> std::io::Result<Self> {
        let (sender, receiver) = mpsc::channel();
        let initial = options.into();
        std::thread::Builder::new()
            .name("tiara-autosave".into())
            .spawn(move || schedule(initial, &receiver, run))?;
        Ok(Self(sender))
    }
    pub(super) fn reset(&self, options: &SchematicEditorOptions) {
        let _ = self.0.send(Signal::Reset(options.into()));
    }
    pub(super) fn stop(&self) {
        let _ = self.0.send(Signal::Stop);
    }

    #[cfg(all(test, feature = "ipc-tests"))]
    pub(super) fn accelerate(&self) -> Result<(), String> {
        self.0
            .send(Signal::Reset(Plan {
                interval: Duration::from_millis(50),
                depth: 2,
            }))
            .map_err(|why| why.to_string())
    }
}

fn schedule(mut plan: Plan, receiver: &Receiver<Signal>, mut run: impl FnMut(usize)) {
    loop {
        let signal = if plan.interval.is_zero() {
            receiver.recv().map_err(|_| RecvTimeoutError::Disconnected)
        } else {
            receiver.recv_timeout(plan.interval)
        };
        match signal {
            Ok(Signal::Reset(next)) => plan = next,
            Ok(Signal::Stop) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => run(plan.depth),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn converts_minutes_to_seconds_and_retains_history_depth() {
        let defaults = crate::EditorPreferences::read(std::path::Path::new("")).schematic_options();
        let plan = Plan::from(&defaults);
        assert_eq!(plan.interval, Duration::from_secs(300));
        assert_eq!(plan.depth, 5);
        let options = SchematicEditorOptions {
            autosave_minutes: 0,
            ..defaults
        };
        assert!(Plan::from(&options).interval.is_zero());
    }
    #[test]
    fn disabled_timer_wakes_for_new_interval_and_stops_without_an_extra_capture()
    -> Result<(), String> {
        let (tx, rx) = mpsc::channel();
        let disabled = Plan {
            interval: Duration::ZERO,
            depth: 3,
        };
        let once = Plan {
            interval: Duration::from_millis(12),
            depth: 6,
        };
        std::thread::scope(|scope| {
            let (sender, receiver) = mpsc::channel();
            scope.spawn(move || {
                schedule(disabled, &receiver, |depth| {
                    let _ = tx.send(depth);
                });
            });
            assert!(rx.recv_timeout(Duration::from_millis(40)).is_err());
            sender
                .send(Signal::Reset(once))
                .map_err(|e| e.to_string())?;
            assert_eq!(
                rx.recv_timeout(Duration::from_secs(5))
                    .map_err(|e| e.to_string())?,
                6
            );
            sender
                .send(Signal::Reset(disabled))
                .map_err(|e| e.to_string())?;
            sender.send(Signal::Stop).map_err(|e| e.to_string())?;
            Ok(())
        })
    }
}
