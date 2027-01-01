//! Simulation dialog fields. Keep drafts in the view while the native dialog is busy.
use dioxus::prelude::*;

mod analysis;
mod batch;
mod global;
mod interactive;
mod optimization;
mod steady;

fn focus(event: MountedEvent) {
    spawn(async move {
        let _ = event.set_focus(true).await;
    });
}

struct Editor<T: 'static> {
    draft: Signal<T>,
    send: Callback<T>,
}

impl<T> Copy for Editor<T> {}
impl<T> Clone for Editor<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T: Clone> Editor<T> {
    fn new(initial: &T, send: Callback<T>) -> Self {
        Self {
            draft: use_signal(|| initial.clone()),
            send,
        }
    }

    fn change(mut self, update: impl FnOnce(&mut T)) {
        let mut state = self.draft.write();
        update(&mut state);
        let next = state.clone();
        drop(state);
        self.send.call(next);
    }

    fn text(
        self,
        label: &str,
        access: fn(&mut T) -> &mut String,
        first: bool,
        required: bool,
        limit: usize,
    ) -> Element {
        let mut current = (self.draft)();
        let value = access(&mut current);
        rsx! {
            label {
                class: "dialog-field",
                "{label}"
                input {
                    value: "{value}",
                    maxlength: "{limit}",
                    required,
                    onmounted: move |event| if first { focus(event); },
                    oninput: move |event| self.change(|draft| *access(draft) = event.value()),
                }
            }
        }
    }
}
