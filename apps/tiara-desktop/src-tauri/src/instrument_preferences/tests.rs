use super::*;
#[cfg(feature = "ipc-tests")]
mod ipc;
use std::sync::atomic::{AtomicU32, Ordering};

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> io::Result<Self> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("tiara-meter-{}-{id}", std::process::id()));
        fs::create_dir(&path)?;
        Ok(Self(path))
    }

    fn store(&self) -> Store {
        Store::new(self.0.join("instruments"))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const FIRST: Key = Key {
    device: Device::Impedance,
    slot: NonZeroU16::MIN,
};
const LCR: Key = Key {
    device: Device::Lcr,
    ..FIRST
};
const DC: Profile = Profile::Impedance(Impedance::Resistance {});

fn save(key: Key, revision: u32, profile: Profile) -> Action {
    Action::Save {
        key,
        revision,
        profile,
    }
}

#[test]
fn new_slots_reopen_and_reset_independently() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Scratch::new()?;
    let store = dir.store();
    let second = Key {
        slot: NonZeroU16::new(2).ok_or("Missing slot")?,
        ..FIRST
    };
    let initial = store.apply(Action::Read { key: FIRST })?;
    assert_eq!(initial.revision, 0);
    assert!(!store.directory.exists());
    let saved = store.apply(save(FIRST, 0, DC))?;
    let other = store.apply(save(
        second,
        0,
        Profile::Impedance(Impedance::Impedance {
            frequency_hz: 120.0,
        }),
    ))?;
    let lcr = store.apply(save(
        LCR,
        0,
        Profile::Lcr(Lcr {
            threshold: 40,
            ..Lcr::default()
        }),
    ))?;
    let reopened = dir.store();
    assert_eq!(reopened.read(FIRST)?, saved);
    assert!(
        reopened
            .apply(Action::Reset {
                key: FIRST,
                revision: 0
            })
            .is_err()
    );
    let reset = reopened.apply(Action::Reset {
        key: FIRST,
        revision: 1,
    })?;
    assert_eq!(reset.revision, 2);
    assert_eq!(reset.profile, initial.profile);
    assert!(store.apply(save(FIRST, 0, DC)).is_err());
    assert_eq!(store.read(FIRST)?, reset);
    assert_eq!(store.read(second)?, other);
    assert_eq!(store.read(LCR)?, lcr);
    Ok(())
}

#[test]
fn corrupted_future_and_misplaced_records_are_preserved() -> Result<(), Box<dyn std::error::Error>>
{
    let dir = Scratch::new()?;
    let store = dir.store();
    let record = store.apply(save(FIRST, 0, DC))?;
    let path = store.path(FIRST);
    let unknown = store.directory.join("new-device-1.json");
    fs::write(&unknown, b"future")?;
    for bytes in [
        b"{".to_vec(),
        serde_json::to_vec(&Record {
            version: 2,
            profile: record.profile.clone(),
            ..record
        })?,
        serde_json::to_vec(&Record {
            slot: NonZeroU16::MAX,
            ..record
        })?,
        serde_json::to_vec(&Record {
            profile: Device::Lcr.defaults(),
            ..record
        })?,
        serde_json::to_vec(&Record {
            profile: Profile::Impedance(Impedance::Impedance { frequency_hz: 0.0 }),
            ..record
        })?,
    ] {
        fs::write(&path, &bytes)?;
        assert!(store.read(FIRST).is_err());
        assert!(store.apply(save(FIRST, 1, DC)).is_err());
        assert!(
            store
                .apply(Action::Reset {
                    key: FIRST,
                    revision: 1
                })
                .is_err()
        );
        assert_eq!(fs::read(&path)?, bytes);
    }
    store.apply(save(LCR, 0, Device::Lcr.defaults()))?;
    assert_eq!(fs::read(unknown)?, b"future");
    Ok(())
}

#[test]
fn bad_edits_and_failed_writes_leave_the_old_record() -> Result<(), Box<dyn std::error::Error>> {
    let dir = Scratch::new()?;
    let store = dir.store();
    let saved = store.apply(save(LCR, 0, Device::Lcr.defaults()))?;
    assert!(store.apply(save(LCR, 1, DC)).is_err());
    assert!(
        store
            .apply(save(
                LCR,
                1,
                Profile::Lcr(Lcr {
                    threshold: 0,
                    ..Lcr::default()
                })
            ))
            .is_err()
    );
    let staging = store.directory.join(".temp");
    fs::remove_dir(&staging)?;
    fs::write(&staging, [])?;
    assert!(
        store
            .apply(Action::Reset {
                key: LCR,
                revision: 1
            })
            .is_err()
    );
    assert_eq!(store.read(LCR)?, saved);
    Ok(())
}
