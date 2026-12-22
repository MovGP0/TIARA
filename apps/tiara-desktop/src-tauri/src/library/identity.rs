use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

static NEXT_INVENTORY: AtomicU64 = AtomicU64::new(1);
static NEXT_MODEL: AtomicUsize = AtomicUsize::new(1);

/// Selection IDs belong to one loaded inventory, never a mutable array index.
#[derive(Debug)]
pub(super) struct Identity {
    pub revision: String,
    model_start: OnceLock<Result<usize, String>>,
}

impl Default for Identity {
    fn default() -> Self {
        Self {
            revision: format!("library-{}", NEXT_INVENTORY.fetch_add(1, Ordering::Relaxed)),
            model_start: OnceLock::new(),
        }
    }
}

impl Identity {
    pub fn component(&self, id: &str) -> String {
        format!("{}:{id}", self.revision)
    }

    pub fn raw_component<'a>(&self, key: &'a str) -> Result<&'a str, String> {
        key.strip_prefix(&format!("{}:", self.revision))
            .ok_or_else(|| "The component library changed. Select the component again.".into())
    }

    pub fn model_start(&self, count: usize) -> Result<usize, String> {
        self.model_start
            .get_or_init(|| {
                NEXT_MODEL
                    .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |current| {
                        current.checked_add(count.max(1)).filter(|next| {
                            u64::try_from(*next).is_ok_and(|next| next <= 9_007_199_254_740_991)
                        })
                    })
                    .map_err(|_| {
                        "The component library exceeds the supported selection ID range.".into()
                    })
            })
            .clone()
    }
}
