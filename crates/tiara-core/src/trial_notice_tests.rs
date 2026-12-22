use super::{StartupOutcome, TrialPage, TrialPeriod};

#[test]
fn typed_pages_keep_the_recovered_fixed_urls() {
    assert_eq!(
        TrialPage::Order.url(),
        "https://www.designsoftware.com/orders/order01.php?id=tina"
    );
    assert_eq!(
        TrialPage::Distributors.url(),
        "http://www.designsoftware.com/home/English/start.php?page=/distribution.php"
    );
}

#[test]
fn remaining_trial_days_saturate_and_default_to_continue() {
    assert_eq!(
        TrialPeriod {
            elapsed_days: 5,
            total_days: 30,
        }
        .remaining_days(),
        25
    );
    assert_eq!(
        TrialPeriod {
            elapsed_days: 31,
            total_days: 30,
        }
        .remaining_days(),
        0
    );
    assert_eq!(StartupOutcome::default(), StartupOutcome::Continue);
}
