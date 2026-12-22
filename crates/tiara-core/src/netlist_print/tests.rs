use super::*;

fn metrics() -> PageMetrics {
    PageMetrics {
        width: 80,
        height: 100,
        font_height: 10,
        average_char_width: 2,
    }
}

fn fixed(text: &str, width: i32) -> Result<TextFit, String> {
    if width < 0 {
        return Err("The available width is negative.".into());
    }
    let count = usize::try_from(width / 2)
        .unwrap()
        .min(text.chars().count());
    Ok(TextFit {
        bytes: text.chars().take(count).map(char::len_utf8).sum(),
        width: i32::try_from(count).unwrap() * 2,
        height: 10,
    })
}

fn job(lines: &[&str]) -> PrintJobRequest {
    PrintJobRequest {
        title: "owned.cir".into(),
        lines: lines.iter().map(|line| (*line).into()).collect(),
    }
}

#[test]
fn every_line_wraps_at_measured_width_without_splitting_unicode_characters() {
    let dimensions = PageMetrics {
        width: 6,
        ..metrics()
    };
    let pages = paginate(&job(&["AΩ😀BC", "last"]), dimensions, fixed).unwrap();
    assert_eq!(
        pages[0].runs,
        [
            TextRun {
                x: 0,
                y: 0,
                text: "AΩ😀".into()
            },
            TextRun {
                x: 0,
                y: 12,
                text: "BC".into()
            },
            TextRun {
                x: 0,
                y: 24,
                text: "las".into()
            },
            TextRun {
                x: 0,
                y: 36,
                text: "t".into()
            },
        ]
    );
}

#[test]
fn recovered_controls_use_eight_average_width_tabs_cr_flush_and_explicit_form_feed() {
    let pages = paginate(&job(&["A\tB\rC\tD\x0cnext"]), metrics(), fixed).unwrap();
    assert_eq!(pages.len(), 2);
    assert_eq!(
        pages[0].runs,
        [
            TextRun {
                x: 0,
                y: 0,
                text: "A".into()
            },
            TextRun {
                x: 16,
                y: 0,
                text: "B".into()
            },
            TextRun {
                x: 18,
                y: 0,
                text: "C".into()
            },
            TextRun {
                x: 32,
                y: 0,
                text: "D".into()
            },
        ]
    );
    assert_eq!(
        pages[1].runs,
        [TextRun {
            x: 0,
            y: 0,
            text: "next".into()
        }]
    );
}

#[test]
fn page_transition_uses_recovered_two_line_reserve_and_keeps_source_order() {
    let dimensions = PageMetrics {
        height: 48,
        ..metrics()
    };
    let pages = paginate(&job(&["1", "2", "3", "4"]), dimensions, fixed).unwrap();
    // Each non-empty row advances by 10 + 2; a new page starts when y > 48 - 2 * 12.
    assert_eq!(
        pages
            .iter()
            .map(|page| page
                .runs
                .iter()
                .map(|run| run.text.as_str())
                .collect::<Vec<_>>())
            .collect::<Vec<_>>(),
        [vec!["1", "2", "3"], vec!["4"]]
    );
    assert_eq!(
        pages[0].runs.iter().map(|run| run.y).collect::<Vec<_>>(),
        [0, 12, 24]
    );
    assert_eq!(pages[1].runs[0].y, 0);
}

#[test]
fn blank_rows_keep_height_and_never_clip_the_next_nonempty_row() {
    let dimensions = PageMetrics {
        height: 30,
        ..metrics()
    };
    let pages = paginate(&job(&["", "", "", "last"]), dimensions, fixed).unwrap();
    assert!(pages[0].runs.is_empty());
    assert_eq!(
        pages[1].runs[0],
        TextRun {
            x: 0,
            y: 0,
            text: "last".into()
        }
    );
}

#[test]
fn a_tab_beyond_the_right_edge_advances_a_line_and_combining_zero_width_runs_progress() {
    let pages = paginate(
        &job(&["\tx"]),
        PageMetrics {
            width: 10,
            ..metrics()
        },
        fixed,
    )
    .unwrap();
    assert_eq!(
        pages[0].runs[0],
        TextRun {
            x: 0,
            y: 10,
            text: "x".into()
        }
    );
    let pages = paginate(&job(&["\u{301}"]), metrics(), |text, _| {
        Ok(TextFit {
            bytes: text.len(),
            width: 0,
            height: 10,
        })
    })
    .unwrap();
    assert_eq!(pages[0].runs[0].text, "\u{301}");
}

#[test]
fn invalid_metrics_and_measurement_results_are_refused_before_output() {
    for dimensions in [
        PageMetrics {
            width: 0,
            ..metrics()
        },
        PageMetrics {
            height: -1,
            ..metrics()
        },
        PageMetrics {
            average_char_width: 0,
            ..metrics()
        },
        PageMetrics {
            font_height: 101,
            ..metrics()
        },
    ] {
        assert!(
            paginate(&job(&["x"]), dimensions, |_, _| panic!(
                "Invalid page must not measure"
            ))
            .is_err()
        );
    }
    for measured in [
        TextFit {
            bytes: 1,
            width: 2,
            height: 10,
        },
        TextFit {
            bytes: 50,
            width: 2,
            height: 10,
        },
        TextFit {
            bytes: 0,
            width: 0,
            height: 10,
        },
        TextFit {
            bytes: 2,
            width: -1,
            height: 10,
        },
        TextFit {
            bytes: 2,
            width: 81,
            height: 10,
        },
        TextFit {
            bytes: 2,
            width: 2,
            height: 101,
        },
    ] {
        assert!(paginate(&job(&["Ω"]), metrics(), |_, _| Ok(measured)).is_err());
    }
}

#[derive(Default)]
struct Device {
    events: Vec<String>,
    fail: Option<&'static str>,
    panic_at: Option<&'static str>,
}
impl Device {
    fn event(&mut self, name: &str) -> Result<(), String> {
        self.events.push(name.into());
        assert_ne!(self.panic_at, Some(name), "Simulated printer panic");
        if self.fail == Some(name) {
            Err(format!("failed: {name}"))
        } else {
            Ok(())
        }
    }
}
impl TextPrinter for Device {
    fn fit(&mut self, text: &str, width: i32) -> Result<TextFit, String> {
        if self.fail == Some("measure") || (self.fail == Some("measure-second") && text == "second")
        {
            return Err("measurement failed".into());
        }
        fixed(text, width)
    }
    fn begin_document(&mut self, title: &str) -> Result<(), String> {
        assert_eq!(title, "owned.cir");
        self.event("begin")
    }
    fn begin_page(&mut self) -> Result<(), String> {
        self.event("page")
    }
    fn draw(&mut self, run: &TextRun) -> Result<(), String> {
        self.event(&format!("draw:{}", run.text))
    }
    fn end_page(&mut self) -> Result<(), String> {
        self.event("end-page")
    }
    fn end_document(&mut self) -> Result<(), String> {
        self.event("end")
    }
    fn abort_document(&mut self) {
        self.events.push("abort".into());
    }
}

#[test]
fn job_submits_all_measured_pages_then_finishes_once() {
    let mut device = Device::default();
    print(&job(&["first\x0csecond"]), metrics(), &mut device).unwrap();
    assert_eq!(
        device.events,
        [
            "begin",
            "page",
            "draw:first",
            "end-page",
            "page",
            "draw:second",
            "end-page",
            "end"
        ]
    );
}

#[test]
fn each_spool_failure_aborts_the_job_once_and_does_not_continue_output() {
    for failure in ["page", "draw:first", "end-page", "end"] {
        let mut device = Device {
            fail: Some(failure),
            ..Device::default()
        };
        assert!(print(&job(&["first"]), metrics(), &mut device).is_err());
        assert_eq!(device.events.last().unwrap(), "abort");
        assert_eq!(
            device.events.iter().filter(|name| *name == "abort").count(),
            1
        );
        assert_eq!(device.events[device.events.len() - 2], failure);
    }
}

#[test]
fn measurement_validation_and_begin_failure_never_abort_a_job_that_did_not_start() {
    for failure in ["measure", "begin"] {
        let mut device = Device {
            fail: Some(failure),
            ..Device::default()
        };
        assert!(print(&job(&["first"]), metrics(), &mut device).is_err());
        assert!(!device.events.iter().any(|event| event == "abort"));
    }
    let mut request = job(&["source"]);
    request.title.push('\0');
    let mut device = Device::default();
    assert!(print(&request, metrics(), &mut device).is_err());
    assert!(device.events.is_empty());
}

#[test]
fn form_feed_keeps_the_pending_line_height_before_the_next_source_row() {
    let pages = paginate(&job(&["A\x0c", "B"]), metrics(), fixed).unwrap();
    // The recovered form-feed routine resets x/y, but does not clear the
    // current text height. The line terminator therefore advances by 10 + 2.
    assert_eq!(
        pages[1].runs[0],
        TextRun {
            x: 0,
            y: 12,
            text: "B".into()
        }
    );
}

#[test]
fn core_job_keeps_crlf_blank_rows_and_the_trailing_empty_line() {
    let mut document = crate::netlist_editor::NetlistEditorDocument::default();
    document
        .editor
        .record_editor_text("first\r\n\r\nlast\n".into());
    let request = crate::netlist_editor::print_job(&document);
    assert_eq!(request.lines, ["first\r", "\r", "last", ""]);
    let pages = paginate(&request, metrics(), fixed).unwrap();
    assert_eq!(
        pages[0].runs,
        [
            TextRun {
                x: 0,
                y: 0,
                text: "first".into()
            },
            TextRun {
                x: 0,
                y: 22,
                text: "last".into()
            }
        ]
    );
}

#[test]
fn late_measurement_failure_never_starts_a_partial_document() {
    let mut device = Device {
        fail: Some("measure-second"),
        ..Device::default()
    };
    assert!(print(&job(&["first", "second"]), metrics(), &mut device).is_err());
    assert!(device.events.is_empty());
}

#[test]
fn unwinding_output_aborts_the_active_document_once() {
    let mut device = Device {
        panic_at: Some("draw:first"),
        ..Device::default()
    };
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        print(&job(&["first"]), metrics(), &mut device)
    }));
    assert!(result.is_err());
    assert_eq!(device.events, ["begin", "page", "draw:first", "abort"]);
}
