use super::*;

#[test]
fn only_one_draw_mode_finishes_the_short_way() {
    assert!(mode_finishes_short(0));

    for mode in [1, 2, 3, 7, 8, 200] {
        assert!(!mode_finishes_short(mode), "mode {mode}");
    }
}

#[test]
fn a_page_rectangle_of_a_size_sits_at_the_origin() {
    assert_eq!(
        PageRect::of_size(2400, 3400),
        PageRect {
            left: 0,
            top: 0,
            right: 2400,
            bottom: 3400,
        }
    );
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Step {
    Title(String),
    Progress(usize),
    TargetPrinter(usize),
    Mode(usize, u8),
    LayOut(usize, PageRect),
    Draw(usize),
    TargetScreen(usize),
    ResetScroll(usize),
    FinishShort(usize),
    NewSheet,
}

#[derive(Debug, Default)]
struct Document {
    layout: PageRect,
    draw_mode: u8,
    short_finish: bool,
    steps: Vec<Step>,
}

impl Document {
    fn ready() -> Self {
        Self {
            layout: PageRect {
                left: 10,
                top: 20,
                right: 810,
                bottom: 620,
            },
            draw_mode: 5,
            ..Self::default()
        }
    }
}

impl PagePrintHost for Document {
    fn page_title(&mut self, page: usize) -> String {
        format!("Page {page}")
    }

    fn set_printer_title(&mut self, title: &str) {
        self.steps.push(Step::Title(title.to_owned()));
    }

    fn report_progress(&mut self, page: usize) {
        self.steps.push(Step::Progress(page));
    }

    fn borrow_page(&mut self, _page: usize) -> BorrowedPageState {
        BorrowedPageState {
            layout: self.layout,
            draw_mode: self.draw_mode,
        }
    }

    fn target_printer(&mut self, page: usize) {
        self.steps.push(Step::TargetPrinter(page));
    }

    fn set_draw_mode(&mut self, page: usize, mode: u8) {
        self.draw_mode = mode;
        self.steps.push(Step::Mode(page, mode));
    }

    fn printer_page_size(&mut self) -> (i32, i32) {
        (2400, 3400)
    }

    fn lay_out(&mut self, page: usize, rect: PageRect) {
        self.layout = rect;
        self.steps.push(Step::LayOut(page, rect));
    }

    fn draw(&mut self, page: usize) {
        self.steps.push(Step::Draw(page));
    }

    fn target_screen(&mut self, page: usize) {
        self.steps.push(Step::TargetScreen(page));
    }

    fn reset_scroll(&mut self, page: usize) {
        self.steps.push(Step::ResetScroll(page));
    }

    fn wants_short_finish(&mut self, _page: usize) -> bool {
        self.short_finish
    }

    fn finish_short(&mut self, page: usize) {
        self.steps.push(Step::FinishShort(page));
    }

    fn new_sheet(&mut self) {
        self.steps.push(Step::NewSheet);
    }
}

#[test]
fn one_page_is_borrowed_drawn_and_put_back() {
    let original = Document::ready();
    let mut host = Document::ready();

    assert_eq!(print_pages(&mut host, 1, 1), 1);

    assert_eq!(host.layout, original.layout);
    assert_eq!(host.draw_mode, original.draw_mode);
}

#[test]
fn the_page_is_laid_out_to_the_printer_then_back_to_the_screen() {
    let mut host = Document::ready();
    print_pages(&mut host, 1, 1);

    let layouts: Vec<_> = host
        .steps
        .iter()
        .filter_map(|step| match step {
            Step::LayOut(_, rect) => Some(*rect),
            _ => None,
        })
        .collect();

    assert_eq!(
        layouts,
        [
            PageRect::of_size(2400, 3400),
            PageRect {
                left: 10,
                top: 20,
                right: 810,
                bottom: 620,
            },
        ]
    );
}

#[test]
fn the_draw_mode_is_overridden_and_then_restored() {
    let mut host = Document::ready();
    print_pages(&mut host, 1, 1);

    let modes: Vec<_> = host
        .steps
        .iter()
        .filter_map(|step| match step {
            Step::Mode(_, mode) => Some(*mode),
            _ => None,
        })
        .collect();

    assert_eq!(modes, [PRINTING_DRAW_MODE, 5]);
}

#[test]
fn nothing_is_drawn_before_the_page_is_pointed_at_the_printer() {
    let mut host = Document::ready();
    print_pages(&mut host, 1, 1);

    let targeted = host
        .steps
        .iter()
        .position(|step| matches!(step, Step::TargetPrinter(_)))
        .expect("the printer is targeted");
    let drawn = host
        .steps
        .iter()
        .position(|step| matches!(step, Step::Draw(_)))
        .expect("it is drawn");

    assert!(targeted < drawn);
}

#[test]
fn a_new_sheet_is_started_between_pages_but_not_after_the_last() {
    let mut host = Document::ready();

    assert_eq!(print_pages(&mut host, 1, 3), 3);
    assert_eq!(
        host.steps.iter().filter(|s| **s == Step::NewSheet).count(),
        2
    );
    assert_ne!(host.steps.last(), Some(&Step::NewSheet));
}

#[test]
fn a_single_page_run_starts_no_new_sheet_at_all() {
    let mut host = Document::ready();
    print_pages(&mut host, 2, 2);

    assert!(!host.steps.contains(&Step::NewSheet));
}

#[test]
fn a_range_that_runs_backwards_prints_nothing() {
    let mut host = Document::ready();

    assert_eq!(print_pages(&mut host, 3, 1), 0);
    assert!(host.steps.is_empty());
}

#[test]
fn each_page_titles_the_print_job_with_its_own_caption() {
    let mut host = Document::ready();
    print_pages(&mut host, 1, 2);

    assert!(host.steps.contains(&Step::Title("Page 1".to_owned())));
    assert!(host.steps.contains(&Step::Title("Page 2".to_owned())));
}

#[test]
fn the_short_finish_needs_both_the_pages_flag_and_its_restored_mode() {
    let mut neither = Document::ready();
    print_pages(&mut neither, 1, 1);
    assert!(
        !neither
            .steps
            .iter()
            .any(|step| matches!(step, Step::FinishShort(_)))
    );

    // The flag alone is not enough while the mode is outside the mask.
    let mut flag_only = Document {
        short_finish: true,
        ..Document::ready()
    };
    print_pages(&mut flag_only, 1, 1);
    assert!(
        !flag_only
            .steps
            .iter()
            .any(|step| matches!(step, Step::FinishShort(_)))
    );

    let mut both = Document {
        short_finish: true,
        draw_mode: 0,
        ..Document::ready()
    };
    print_pages(&mut both, 1, 1);
    assert!(both.steps.contains(&Step::FinishShort(1)));
}

#[test]
fn the_scroll_offsets_go_back_to_the_origin_rather_than_to_what_they_were() {
    let mut host = Document::ready();
    print_pages(&mut host, 1, 1);

    assert!(host.steps.contains(&Step::ResetScroll(1)));
}
