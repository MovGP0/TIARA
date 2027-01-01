use dioxus::prelude::*;

enum Span<'a> {
    Plain(&'a str),
    Mark(char, Vec<Self>),
}

fn parse<'a>(input: &mut &'a str, depth: u8) -> Option<Vec<Span<'a>>> {
    if depth > 16 {
        return None;
    }
    let mut spans = Vec::new();
    while let Some(index) = input.find(['{', '}']) {
        let before = &input[..index];
        let close = input.as_bytes()[index] == b'}';
        let mark = before
            .chars()
            .last()
            .filter(|c| !close && matches!(c, '~' | '_' | '^'));
        let plain = &before[..before.len() - usize::from(mark.is_some())];
        if !plain.is_empty() {
            spans.push(Span::Plain(plain));
        }
        *input = &input[index + 1..];
        if close {
            return (depth > 0).then_some(spans);
        }
        let nested = parse(input, depth + 1)?;
        if let Some(kind) = mark {
            if nested.is_empty() {
                return None;
            }
            spans.push(Span::Mark(kind, nested));
        } else {
            spans.push(Span::Plain("{"));
            spans.extend(nested);
            spans.push(Span::Plain("}"));
        }
    }
    if depth > 0 {
        return None;
    }
    if !input.is_empty() {
        spans.push(Span::Plain(input));
    }
    Some(spans)
}

fn render(spans: &[Span<'_>]) -> Element {
    rsx! {
        for span in spans {
            match span {
                Span::Plain(value) => rsx! { "{value}" },
                Span::Mark('~', children) => rsx! {
                    tspan {
                        "text-decoration": "overline",
                        {render(children)}
                    }
                },
                Span::Mark(kind, children) => rsx! {
                    tspan {
                        font_size: "75%",
                        "baseline-shift": if *kind == '^' { "super" } else { "sub" },
                        {render(children)}
                    }
                }
            }
        }
    }
}

pub(super) fn formatted(value: &str) -> Element {
    if value == "-" {
        return rsx! { "−" };
    }
    if ["~{", "_{", "^{"].iter().any(|mark| value.contains(mark))
        && let Some(spans) = parse(&mut &*value, 0)
    {
        return render(&spans);
    }
    rsx! { "{value}" }
}
