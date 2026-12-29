//! Where a part's pins are, read from the installed and migrated symbol libraries.
//!
//! The catalogue says which symbol a part uses - a device in one of the
//! named `.DDB` files, or one in `DEVICES.DDB` named by number - and
//! [`crate::ddb_device`] says where that device's pins sit. This joins the
//! two, so that placing a part on the sheet can give it its pins.
//!
//! A library is read the first time something in it is asked for and kept
//! after that. Reading one is not cheap - `DEVICES.DDB` is twenty-eight
//! megabytes - and a circuit uses the same few libraries over and over, so
//! the first part of a kind pays for it and the rest do not.
//!
//! Unresolved catalogue symbols have no pins. Native classes can use
//! TIARA's own geometry when their installed stock drawing is absent.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::ddb_device::{self, Figure, Place};
use crate::device_catalogue::Symbol;
use crate::obss::Container;
use crate::schematic_document::{Pin, Point};

mod native;
pub use native::native_fallback;

/// What the library holding the numbered devices is called.
pub const DEFAULT_LIBRARY: &str = "DEVICES";

// Disk libraries are single stems. Generated drawings use colon-separated
// cache keys and must never be selectable as a DDB through a saved draft.
pub(crate) fn valid_library_stem(stem: &str) -> bool {
    !stem.is_empty()
        && stem.trim() == stem
        && !stem.starts_with('.')
        && !stem.ends_with('.')
        && stem.chars().count() <= 128
        && !stem
            .chars()
            .any(|c| c.is_control() || r#"<>:"/\|?*"#.contains(c))
        && !Path::new(stem)
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("ddb"))
}

/// Verified stock identities. Registry component codes name the DDB devices;
/// neither the TSC tag nor a nearby device number is a substitute for this ID.
#[must_use]
pub fn stock_symbol(kind: &str) -> Option<Symbol> {
    crate::stock_components::code_for_name(kind).map(|code| Symbol::Default(code.to_string()))
}

/// Three-terminal transparent D latch.
pub const LATCH_TAG: u16 = 0x05f0;
/// Seven-terminal JK storage with both asynchronous controls.
pub const JK_FLIP_FLOP_TAG: u16 = 0x05f7;
/// Six-terminal D storage with both asynchronous controls.
pub const D_FLIP_FLOP_TAG: u16 = 0x05f8;

/// The installed DDB symbol for a verified native record class.
#[must_use]
pub fn stock_symbol_for_native_tag(tag: u16) -> Option<Symbol> {
    // The wiper is terminal 3. Use a numbered drawing because the
    // orientation of the ends cannot be inferred from wire geometry.
    if tag == crate::schematic_file::potentiometer::TAG {
        return Some(Symbol::Default("36".into()));
    }
    crate::stock_components::code_for_native_tag(tag)
        .or_else(|| crate::schematic_file::digital::symbol_code(tag))
        .map(|code| Symbol::Default(code.to_string()))
}

/// The geometry and electrical terminals of one installed symbol.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SymbolDrawing {
    pub designator: String,
    pub figures: Vec<Figure>,
    pub pins: Vec<Pin>,
}

// A package ID belongs to an instance. Placement and paste allocate IDs
// after the geometry is resolved, so they cannot participate in its cache key.
fn library_key(symbol: &Symbol) -> Option<String> {
    let mut definition;
    let key = if matches!(symbol,Symbol::Library{drawing:Some(d),..} if d.package.is_some()) {
        definition = symbol.clone();
        if let Symbol::Library {
            drawing: Some(d), ..
        } = &mut definition
            && let Some(package) = &mut d.package
        {
            package.instance = 0;
        }
        &definition
    } else {
        symbol
    };
    Some(format!("library:{}", serde_json::to_string(key).ok()?))
}

/// The pins of every symbol, read as they are wanted.
#[derive(Debug, Default, Clone)]
pub struct SymbolLibrary {
    /// Where the original is installed, if anywhere.
    installation: Option<PathBuf>,
    /// Where migration copies the user's older symbol libraries.
    user_catalogue: Option<PathBuf>,
    /// One table per library file read so far, by the name the catalogue
    /// uses for it, lowercased.
    read: BTreeMap<String, BTreeMap<String, SymbolDrawing>>,
    /// Separate native catalogue namespace; a DDB file can have any stem.
    components: Option<BTreeMap<u16, SymbolDrawing>>,
}

impl SymbolLibrary {
    /// Prefer the original stock drawing. Only native records have the
    /// verified grid and terminal conventions needed by the owned fallback.
    pub fn native_drawing(&mut self, tag: u16) -> Option<SymbolDrawing> {
        stock_symbol_for_native_tag(tag)
            .and_then(|symbol| self.drawing_of(&symbol))
            .or_else(|| native_fallback(tag).cloned())
    }

    /// Look up the corresponding native drawing during presentation.
    #[must_use]
    pub fn cached_native_drawing(&self, tag: u16) -> Option<&SymbolDrawing> {
        stock_symbol_for_native_tag(tag)
            .and_then(|symbol| self.cached_drawing_of(&symbol))
            .or_else(|| native_fallback(tag))
    }

    /// Resolves a numbered symbol through the native catalogue when its DDB
    /// device is absent. Stores the actual source in the resulting identity.
    pub fn drawing_with_component_fallback(
        &mut self,
        symbol: &mut Symbol,
    ) -> Option<SymbolDrawing> {
        if let Some(drawing) = self.drawing_of(symbol) {
            return Some(drawing);
        }
        let Symbol::Default(code) = symbol else {
            return None;
        };
        let source = Symbol::Component(code.parse().ok()?);
        let drawing = self.drawing_of(&source)?;
        *symbol = source;
        Some(drawing)
    }

    /// A decoded library supplied by its owner, without filesystem access.
    #[must_use]
    pub fn holding(library: &str, drawings: BTreeMap<String, SymbolDrawing>) -> Self {
        Self {
            read: BTreeMap::from([(library.to_ascii_lowercase(), drawings)]),
            ..Self::default()
        }
    }

    /// A library over an installation.
    #[must_use]
    pub const fn at(installation: Option<PathBuf>) -> Self {
        Self {
            installation,
            user_catalogue: None,
            read: BTreeMap::new(),
            components: None,
        }
    }

    /// Includes DDB files from the editable user catalogue. An installed
    /// drawing keeps its identity when the same library and device occur there.
    #[must_use]
    pub fn with_user_catalogue(installation: Option<PathBuf>, directory: PathBuf) -> Self {
        Self {
            user_catalogue: Some(directory),
            ..Self::at(installation)
        }
    }

    /// A runtime library with the catalogue used by the TINA migration dialog.
    #[must_use]
    pub fn with_migrated_catalogue(installation: Option<PathBuf>) -> Self {
        use tiara_formats::application_paths::{catalogue_directory, user_data_directory};

        Self::with_user_catalogue(installation, catalogue_directory(&user_data_directory()))
    }

    /// The pins of a symbol, reading its library if that has not happened.
    ///
    /// Empty for a symbol the original draws itself, one whose pinout the
    /// catalogue never resolved, or anything that cannot be found.
    pub fn pins_of(&mut self, symbol: &Symbol) -> Vec<Pin> {
        self.drawing_of(symbol)
            .map_or_else(Vec::new, |drawing| drawing.pins)
    }

    /// The complete drawing of a symbol, reading its library if necessary.
    pub fn drawing_of(&mut self, symbol: &Symbol) -> Option<SymbolDrawing> {
        if let Symbol::Component(code) = symbol {
            if self.components.is_none() {
                let table = self
                    .installation
                    .as_deref()
                    .and_then(|root| crate::component_catalogue::read(&root.join("clcf.cat")).ok())
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|(code, entry)| Some((code, entry.drawing?)))
                    .collect();
                self.components = Some(table);
            }
            return self.components.as_ref()?.get(code).cloned();
        }
        if let Symbol::Block(block) = symbol {
            let key = format!("block:{}", serde_json::to_string(block).ok()?);
            if !self.read.contains_key(&key) {
                let drawing = block.drawing().ok()?;
                self.read
                    .insert(key.clone(), BTreeMap::from([(String::new(), drawing)]));
            }
            return self.read.get(&key)?.get("").cloned();
        }
        if let Symbol::Library {
            drawing: Some(_), ..
        } = symbol
        {
            let key = library_key(symbol)?;
            if !self.read.contains_key(&key) {
                let drawing = crate::library_symbol::drawing(symbol)?;
                self.read
                    .insert(key.clone(), BTreeMap::from([(String::new(), drawing)]));
            }
            return self.read.get(&key)?.get("").cloned();
        }
        if let Symbol::Automatic(pins) | Symbol::Library { numbers: pins, .. } = symbol {
            let key = format!("automatic:{}", serde_json::to_string(pins).ok()?);
            if !self.read.contains_key(&key) {
                let drawing = crate::automatic_symbol::drawing(pins)?;
                self.read
                    .insert(key.clone(), BTreeMap::from([(String::new(), drawing)]));
            }
            return self.read.get(&key)?.get("").cloned();
        }
        if let Symbol::Macro(relative) = symbol {
            let key = format!("macro:{}", relative.to_ascii_lowercase());
            if !self.read.contains_key(&key) {
                let drawing = self
                    .installation
                    .as_deref()
                    .and_then(|root| crate::macro_symbol::file_in(root, relative))
                    .and_then(|path| crate::macro_symbol::read(&path));
                self.read.insert(
                    key.clone(),
                    drawing.map_or_else(BTreeMap::new, |drawing| {
                        BTreeMap::from([(String::new(), drawing)])
                    }),
                );
            }
            return self.read.get(&key)?.get("").cloned();
        }
        let (library, device) = match symbol {
            Symbol::Stored { library, device } => (library.clone(), device.clone()),
            Symbol::Default(device) => (DEFAULT_LIBRARY.to_owned(), device.clone()),
            // FUN_01c2a6e0 names these exact shapes as TinaICs:<name>.
            Symbol::Drawn(name) => (
                "TinaICs".to_owned(),
                format!("<{}>", name.trim_matches(['<', '>'])),
            ),
            Symbol::Component(_)
            | Symbol::Automatic(_)
            | Symbol::Library { .. }
            | Symbol::Block(_)
            | Symbol::Macro(_)
            | Symbol::Unresolved => {
                return None;
            }
        };

        self.drawings_in(&library).get(&device).cloned()
    }

    /// A drawing that has already been loaded, without file-system work.
    #[must_use]
    pub fn cached_drawing_of(&self, symbol: &Symbol) -> Option<&SymbolDrawing> {
        if let Symbol::Component(code) = symbol {
            return self.components.as_ref()?.get(code);
        }
        if let Symbol::Block(block) = symbol {
            return self
                .read
                .get(&format!("block:{}", serde_json::to_string(block).ok()?))?
                .get("");
        }
        if let Symbol::Library {
            drawing: Some(_), ..
        } = symbol
        {
            return self.read.get(&library_key(symbol)?)?.get("");
        }
        if let Symbol::Automatic(pins) | Symbol::Library { numbers: pins, .. } = symbol {
            return self
                .read
                .get(&format!("automatic:{}", serde_json::to_string(pins).ok()?))?
                .get("");
        }
        if let Symbol::Macro(relative) = symbol {
            return self
                .read
                .get(&format!("macro:{}", relative.to_ascii_lowercase()))?
                .get("");
        }
        let drawn = if let Symbol::Drawn(name) = symbol {
            format!("<{}>", name.trim_matches(['<', '>']))
        } else {
            String::new()
        };
        let (library, device) = match symbol {
            Symbol::Stored { library, device } => (library.as_str(), device.as_str()),
            Symbol::Default(device) => (DEFAULT_LIBRARY, device.as_str()),
            Symbol::Drawn(_) => ("TinaICs", drawn.as_str()),
            Symbol::Component(_)
            | Symbol::Automatic(_)
            | Symbol::Library { .. }
            | Symbol::Block(_)
            | Symbol::Macro(_)
            | Symbol::Unresolved => {
                return None;
            }
        };
        self.read
            .get(&library.to_ascii_lowercase())
            .and_then(|table| table.get(device))
    }

    /// Whether a library has been read already.
    #[must_use]
    pub fn has_read(&self, library: &str) -> bool {
        self.read.contains_key(&library.to_ascii_lowercase())
    }

    /// Discover DDB stems without decoding their contents. Preserve the
    /// installed spelling when a migrated library shares the same name.
    #[must_use]
    pub fn library_names(&self) -> Vec<String> {
        let mut names = BTreeMap::from([(
            DEFAULT_LIBRARY.to_ascii_lowercase(),
            DEFAULT_LIBRARY.to_owned(),
        )]);
        for root in [&self.installation, &self.user_catalogue]
            .into_iter()
            .flatten()
        {
            let Ok(entries) = std::fs::read_dir(root) else {
                continue;
            };
            for entry in entries.flatten() {
                if let Some(name) = ddb_stem(&entry).filter(|s| valid_library_stem(s)) {
                    names.entry(name.to_ascii_lowercase()).or_insert(name);
                }
            }
        }
        for (key, table) in &self.read {
            if !table.is_empty() && valid_library_stem(key) {
                names.entry(key.clone()).or_insert_with(|| key.clone());
            }
        }
        names.into_values().collect()
    }

    /// Search across libraries without retaining every decoded drawing.
    /// Existing cached tables are borrowed. Other tables live for one visit.
    pub fn visit_libraries(&self, mut visit: impl FnMut(&str, &BTreeMap<String, SymbolDrawing>)) {
        for name in self.library_names() {
            if let Some(table) = self.read.get(&name.to_ascii_lowercase()) {
                visit(&name, table);
            } else {
                let table = load_drawings(
                    [self.installation.as_deref(), self.user_catalogue.as_deref()],
                    &name,
                );
                visit(&name, &table);
            }
        }
    }

    /// The drawings for one library, reading the two roots on first use.
    pub fn drawings_in(&mut self, library: &str) -> &BTreeMap<String, SymbolDrawing> {
        let key = library.to_ascii_lowercase();
        self.read.entry(key).or_insert_with(|| {
            load_drawings(
                [self.installation.as_deref(), self.user_catalogue.as_deref()],
                library,
            )
        })
    }
}

fn load_drawings(roots: [Option<&Path>; 2], library: &str) -> BTreeMap<String, SymbolDrawing> {
    let mut table = BTreeMap::new();
    for root in roots.into_iter().flatten() {
        if let Some(file) = file_for(root, library) {
            for (device, drawing) in read_drawings(&file) {
                table.entry(device).or_insert(drawing);
            }
        }
    }
    table
}

fn ddb_stem(entry: &std::fs::DirEntry) -> Option<String> {
    let name = entry.file_name();
    let path = Path::new(&name);
    if path.extension()?.eq_ignore_ascii_case("ddb") && entry.file_type().ok()?.is_file() {
        Some(path.file_stem()?.to_str()?.to_owned())
    } else {
        None
    }
}

/// The file a library goes by, whatever case the catalogue wrote it in.
///
/// The installed files disagree with each other - `TEXAS.DDB` beside
/// `Infineon.ddb` - and the catalogue disagrees with both, so the stem is
/// matched without case rather than a name being guessed.
#[must_use]
pub fn file_for(installation: &Path, library: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(installation).ok()?;
    for entry in entries.flatten() {
        if ddb_stem(&entry).is_some_and(|stem| stem.eq_ignore_ascii_case(library)) {
            return Some(entry.path());
        }
    }
    None
}

/// Every device in one library, and where its pins are.
#[must_use]
pub fn read_pins(file: &Path) -> BTreeMap<String, Vec<Pin>> {
    read_drawings(file)
        .into_iter()
        .map(|(name, drawing)| (name, drawing.pins))
        .collect()
}

/// Every device in one library, including all drawable primitives.
#[must_use]
pub fn read_drawings(file: &Path) -> BTreeMap<String, SymbolDrawing> {
    let Ok(opened) = std::fs::File::open(file) else {
        return BTreeMap::new();
    };
    let Ok(mut container) = Container::open(std::io::BufReader::new(opened)) else {
        return BTreeMap::new();
    };
    let Ok(devices) = ddb_device::read_all(&mut container) else {
        return BTreeMap::new();
    };

    let mut table = BTreeMap::new();
    for device in devices {
        let drawing = drawing_from_device(&device);
        table.entry(device.name).or_insert(drawing);
    }
    table
}

/// Extract the canonical drawing and terminals from one decoded DDB device.
#[must_use]
pub fn drawing_from_device(device: &ddb_device::Device) -> SymbolDrawing {
    // The first element can be a rotated picture style. Select a recorded
    // unrotated variant before the sheet applies its own orientation.
    let figures = device
        .canonical_element()
        .map_or_else(Vec::new, crate::ddb_device::Element::figures);
    let pins = figures
        .iter()
        .filter_map(|figure| match figure {
            Figure::Pin { name, at, facing } => {
                Some(Pin::new(name.clone(), as_offset(*at)).facing(*facing))
            }
            _ => None,
        })
        .collect();
    SymbolDrawing {
        designator: device.label.clone(),
        figures,
        pins,
    }
}

/// A pin's place in the device's units, as an offset in grid squares.
fn as_offset(at: Place) -> Point {
    let (x, y) = at.in_squares();
    Point::new(i32::from(x), i32::from(y))
}

#[cfg(test)]
#[path = "symbol_library_tests.rs"]
mod symbol_library_tests;
