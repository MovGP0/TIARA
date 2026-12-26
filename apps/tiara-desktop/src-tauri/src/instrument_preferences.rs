//! Last-used panel controls, independent of circuit files and simulation sessions.
use serde::{Deserialize, Serialize};
use std::{fs, io, num::NonZeroU16, path::PathBuf};
use tiara_instrument_ammeter::Settings as Ammeter;
use tiara_instrument_electronic_load::Settings as Load;
use tiara_instrument_impedance_meter::Settings as Impedance;
use tiara_instrument_lcr_meter::Profile as Lcr;
use tiara_instrument_logic_analyzer::Settings as Analyzer;
use tiara_instrument_multimeter::Settings as Multimeter;
use tiara_instrument_network_analyzer::Settings as Network;
use tiara_instrument_oscilloscope::Settings as Oscilloscope;
use tiara_instrument_pattern_generator::Settings as Pattern;
use tiara_instrument_power_supply::Settings as Supply;
use tiara_instrument_rf_generator::Settings as Rf;
use tiara_instrument_signal_analyzer::Settings as Signal;
use tiara_instrument_spectrum_analyzer::Settings as Spectrum;
use tiara_instrument_voltmeter::Settings as Voltmeter;
use tiara_instrument_waveform_generator::Settings as Generator;
use tiara_instrument_xy_recorder::Settings as Xy;

const VERSION: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Device {
    Voltmeter,
    Ammeter,
    Impedance,
    Lcr,
    Oscilloscope,
    Generator,
    Multimeter,
    Xy,
    Signal,
    Network,
    Spectrum,
    Rf,
    Supply,
    Load,
    Pattern,
    Analyzer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Key {
    device: Device,
    slot: NonZeroU16,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(
    tag = "device",
    content = "settings",
    rename_all = "camelCase",
    deny_unknown_fields
)]
pub enum Profile {
    Voltmeter(Voltmeter),
    Ammeter(Ammeter),
    Impedance(Impedance),
    Lcr(Lcr),
    Oscilloscope(Box<Oscilloscope>),
    Generator(Box<Generator>),
    Multimeter(Multimeter),
    Xy(Xy),
    Signal(Signal),
    Network(Network),
    Spectrum(Spectrum),
    Rf(Box<Rf>),
    Supply(Supply),
    Load(Box<Load>),
    Pattern(Box<Pattern>),
    Analyzer(Box<Analyzer>),
}

impl Device {
    fn defaults(self) -> Profile {
        match self {
            Self::Voltmeter => Profile::Voltmeter(Voltmeter::default()),
            Self::Ammeter => Profile::Ammeter(Ammeter::default()),
            Self::Impedance => Profile::Impedance(Impedance::default()),
            Self::Lcr => Profile::Lcr(Lcr::default()),
            Self::Oscilloscope => Profile::Oscilloscope(Box::default()),
            Self::Generator => Profile::Generator(Box::default()),
            Self::Multimeter => Profile::Multimeter(Multimeter::default()),
            Self::Xy => Profile::Xy(Xy::default()),
            Self::Signal => Profile::Signal(Signal::default()),
            Self::Network => Profile::Network(Network::default()),
            Self::Spectrum => Profile::Spectrum(Spectrum::default()),
            Self::Rf => Profile::Rf(Box::default()),
            Self::Supply => Profile::Supply(Supply::default()),
            Self::Load => Profile::Load(Box::default()),
            Self::Pattern => Profile::Pattern(Box::default()),
            Self::Analyzer => Profile::Analyzer(Box::default()),
        }
    }

    fn validate(self, profile: &Profile) -> Result<(), String> {
        match (self, profile) {
            // These devices represent every valid mode and range as enums.
            (Self::Voltmeter, Profile::Voltmeter(_)) | (Self::Ammeter, Profile::Ammeter(_)) => {
                Ok(())
            }
            (Self::Multimeter, Profile::Multimeter(settings)) => settings.validate(),
            (Self::Impedance, Profile::Impedance(settings)) => {
                settings.validate().map_err(String::from)
            }
            (Self::Lcr, Profile::Lcr(settings)) => settings.validate().map_err(String::from),
            (Self::Oscilloscope, Profile::Oscilloscope(settings)) => settings.validate(),
            (Self::Generator, Profile::Generator(settings)) => settings.validate(),
            (Self::Xy, Profile::Xy(settings)) => settings.validate(),
            (Self::Signal, Profile::Signal(settings)) => settings.validate(),
            (Self::Network, Profile::Network(settings)) => settings.validate(),
            (Self::Spectrum, Profile::Spectrum(settings)) => settings.validate(),
            (Self::Rf, Profile::Rf(settings)) => settings.validate(),
            (Self::Supply, Profile::Supply(settings)) => settings.validate(),
            (Self::Load, Profile::Load(settings)) => settings.validate(),
            (Self::Pattern, Profile::Pattern(settings)) => settings.validate(),
            (Self::Analyzer, Profile::Analyzer(settings)) => settings.validate(),
            _ => Err("These settings belong to another instrument type".into()),
        }
    }
}

#[derive(Clone, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase", deny_unknown_fields)]
pub enum Action {
    Read {
        key: Key,
    },
    Save {
        key: Key,
        revision: u32,
        profile: Profile,
    },
    Reset {
        key: Key,
        revision: u32,
    },
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {
    version: u32,
    slot: NonZeroU16,
    revision: u32,
    profile: Profile,
}

pub struct Store {
    directory: PathBuf,
}

impl Store {
    pub const fn new(directory: PathBuf) -> Self {
        Self { directory }
    }

    fn path(&self, key: Key) -> PathBuf {
        let name = match key.device {
            Device::Voltmeter => "voltmeter",
            Device::Ammeter => "ammeter",
            Device::Lcr => "lcr",
            Device::Oscilloscope => "oscilloscope",
            Device::Generator => "generator",
            Device::Multimeter => "multimeter",
            Device::Xy => "xy",
            Device::Signal => "signal",
            Device::Network => "network",
            Device::Spectrum => "spectrum",
            Device::Rf => "rf",
            Device::Supply => "supply",
            Device::Load => "load",
            Device::Pattern => "pattern",
            Device::Analyzer => "analyzer",
            Device::Impedance => "impedance",
        };
        self.directory.join(format!("{name}-{}.json", key.slot))
    }

    fn read(&self, key: Key) -> Result<Record, String> {
        let bytes = match fs::read(self.path(key)) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(Record {
                    version: VERSION,
                    slot: key.slot,
                    revision: 0,
                    profile: key.device.defaults(),
                });
            }
            Err(error) => return Err(format!("Cannot read instrument settings. {error}")),
        };
        let record: Record = serde_json::from_slice(&bytes)
            .map_err(|why| format!("Cannot decode instrument settings. {why}"))?;
        if record.version != VERSION || record.slot != key.slot || record.revision == 0 {
            return Err("Unsupported or misplaced instrument settings".into());
        }
        key.device.validate(&record.profile)?;
        Ok(record)
    }

    /// The app holds a single preferences lock during the revision check and write.
    pub fn apply(&self, action: Action) -> Result<Record, String> {
        let (key, revision, profile) = match action {
            Action::Read { key } => return self.read(key),
            Action::Save {
                key,
                revision,
                profile,
            } => (key, revision, profile),
            Action::Reset { key, revision } => (key, revision, key.device.defaults()),
        };
        key.device.validate(&profile)?;
        if self.read(key)?.revision != revision {
            return Err("Instrument settings changed in another window. Reload and retry.".into());
        }
        // Persist defaults on reset so a stale writer cannot reuse revision zero.
        let record = Record {
            version: VERSION,
            slot: key.slot,
            revision: revision
                .checked_add(1)
                .ok_or("Instrument settings revision exhausted")?,
            profile,
        };
        let bytes = serde_json::to_vec_pretty(&record).map_err(|why| why.to_string())?;
        tiara_formats::atomic_file::write(&self.path(key), &bytes)
            .map_err(|why| format!("Cannot save instrument settings. {why}"))?;
        Ok(record)
    }
}

#[cfg(feature = "desktop")]
pub type Shared = std::sync::Arc<std::sync::Mutex<Store>>;

#[cfg(feature = "desktop")]
#[tauri::command]
pub async fn instrument_preferences(
    state: tauri::State<'_, Shared>,
    action: Action,
) -> Result<Record, String> {
    let store = state.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        store.lock().map_err(|why| why.to_string())?.apply(action)
    })
    .await
    .map_err(|why| why.to_string())?
}

#[cfg(test)]
mod tests;
