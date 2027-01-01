use crate::plot_options::font::{Font, FontEvent, fields};
use dioxus::prelude::*;
use serde::{Deserialize, Serialize};

#[derive(Deserialize)]
struct FontResponse {
    revision: u32,
    font: Font,
}

#[derive(Deserialize)]
struct Snapshot {
    initial: Font,
    picked: Option<FontResponse>,
}

#[derive(Serialize)]
enum FontCommand {
    Pick(Font),
    Draft(Option<Font>),
}

fn validated(font: &Font) -> FontCommand {
    let valid = !font.family.trim().is_empty()
        && font.family.len() <= 256
        && (1.0..=144.0).contains(&font.size_points)
        && font.size_points.fract() == 0.;
    FontCommand::Draft(valid.then(|| font.clone()))
}

crate::instrument_view!(SignalFontDialog, Snapshot, FontCommand, render);

fn render(view: &Snapshot, send: Callback<FontCommand>) -> Element {
    let source = use_context::<Signal<Snapshot>>();
    let mut font = use_signal(|| view.initial.clone());
    let revision = view.picked.as_ref().map(|response| response.revision);
    use_effect(use_reactive((&revision,), move |_| {
        if let Some(response) = &source.peek().picked {
            font.set(response.font.clone());
        }
        let draft = validated(&font.peek());
        send.call(draft);
    }));
    fields("Source", &font.read(), "source", move |event| {
        if matches!(event, FontEvent::Pick) {
            send.call(FontCommand::Pick(font()));
        } else {
            let mut draft_font = font;
            draft_font.write().change(event);
            let draft = validated(&font.peek());
            send.call(draft);
        }
    })
}
