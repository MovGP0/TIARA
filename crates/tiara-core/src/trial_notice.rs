#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrialPage {
    Order,
    Distributors,
}

impl TrialPage {
    #[must_use]
    pub const fn url(self) -> &'static str {
        match self {
            Self::Order => "https://www.designsoftware.com/orders/order01.php?id=tina",
            Self::Distributors => {
                "http://www.designsoftware.com/home/English/start.php?page=/distribution.php"
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StartupOutcome {
    #[default]
    Continue,
    Stop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TrialPeriod {
    pub elapsed_days: u32,
    pub total_days: u32,
}

impl TrialPeriod {
    #[must_use]
    pub const fn remaining_days(self) -> u32 {
        self.total_days.saturating_sub(self.elapsed_days)
    }
}

#[cfg(test)]
#[path = "trial_notice_tests.rs"]
mod trial_notice_tests;
