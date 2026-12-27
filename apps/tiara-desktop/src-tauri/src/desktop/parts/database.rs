//! ODBC is confined to the native boundary. Only an explicit confirmation
//! for an already inspected profile can reach the driver manager.
use super::{Asset, Item, Key, Kind, Store};
use odbc_api::{ConnectionOptions, Cursor, environment};
// iODBC uses a different wide character ABI. Request UTF-8 there.
#[cfg(target_os = "macos")]
use odbc_api::parameter::VarCharArray as TextCell;
#[cfg(not(target_os = "macos"))]
use odbc_api::parameter::VarWCharArray as TextCell;
use serde::Serialize;
use std::{collections::BTreeMap, path::PathBuf, sync::Arc};
use tiara_parts::database::{Connection, Part, Profile, Row, Table};

#[derive(Serialize)]
pub(super) struct Database {
    #[serde(skip)]
    pub path: PathBuf,
    #[serde(flatten)]
    pub profile: Profile,
}

pub(super) async fn load(
    store: &Store,
    library: String,
    db: Arc<Database>,
) -> Result<Option<usize>, String> {
    let method = match &db.profile.connection {
        Connection::Dsn { .. } => "the named ODBC data source",
        Connection::Driver { .. } => "the ODBC connection string",
    };
    let prompt = format!(
        "Use {method} from this file to read {} tables?\n\n{}\n\n\
         Only continue if you trust this profile and have checked its destination and credentials. \
         This can contact a remote server.",
        db.profile.tables.len(),
        db.path.display()
    );
    let answer = rfd::AsyncMessageDialog::new()
        .set_title("Connect to the parts database?")
        .set_description(prompt)
        .set_buttons(rfd::MessageButtons::OkCancel)
        .show()
        .await;
    if answer != rfd::MessageDialogResult::Ok {
        return Ok(None);
    }
    store
        .blocking(move |catalogue| catalogue.add_parts(&library, read(&db.profile)?).map(Some))
        .await
}

fn missing(part: &Part) -> String {
    format!(
        "Load the source symbol {}:{} first.",
        part.library, part.symbol
    )
}

fn source_key(part: &Part) -> Key {
    Key::Named(Kind::Symbol, part.library.clone(), part.symbol.clone())
}

#[cfg(test)]
impl super::Catalogue {
    pub(super) fn add_parts(&mut self, library: &str, parts: Vec<Part>) -> Result<usize, String> {
        let items = expand(library, parts, |part| {
            let id = *self
                .keys
                .get(&source_key(part))
                .ok_or_else(|| missing(part))?;
            Ok((id, self.item(id)?.clone()))
        })?;
        self.add(items)
    }
}

impl Store {
    // ODBC rows and HTTP results are always scoped to the session. A part can
    // use either a previously configured variant or a saved local symbol.
    pub(super) fn add_parts(&self, library: &str, parts: Vec<Part>) -> Result<usize, String> {
        let _writer = self.writer()?;
        let db = self.symbols()?;
        let check_names = db.libraries()?.iter().any(|entry| entry.name == library);
        let items = expand(library, parts, |part| {
            if check_names && db.lookup(library, &part.key)?.is_some() {
                return Err(format!("Already loaded symbol {library}:{}", part.key));
            }
            let session_id = self.get()?.keys.get(&source_key(part)).copied();
            let id = match session_id {
                Some(id) => id,
                None => db
                    .lookup(&part.library, &part.symbol)?
                    .ok_or_else(|| missing(part))?,
            };
            Ok((id, self.item(id)?))
        })?;
        self.get()?.add(items)
    }
}

/// Build the complete set before publishing any rows. Relative assets are
/// resolved against the source symbol folder, not the database profile.
fn expand(
    library: &str,
    parts: Vec<Part>,
    resolve: impl Fn(&Part) -> Result<(usize, Item), String>,
) -> Result<Vec<Item>, String> {
    let mut items = Vec::new();
    let mut sizes = BTreeMap::new();
    let mut remaining = 128_usize * 1024 * 1024;
    for part in parts {
        let (id, source) = resolve(&part)?;
        let Asset::Symbol(base) = &source.asset else {
            return Err("Expected a source symbol.".into());
        };
        let size = if let Some(size) = sizes.get(&id) {
            *size
        } else {
            let size = serde_json::to_vec(base)
                .map_err(|_| "Invalid symbol.")?
                .len();
            sizes.insert(id, size);
            size
        };
        remaining = remaining
            .checked_sub(size)
            .ok_or("Expanded library exceeds 128 MiB.")?;
        let mut symbol = part.apply(base);
        symbol.simulation = tiara_format_kicad_symbol::simulation(&symbol);
        items.push(Item::symbol(&source.root, library, symbol));
    }
    Ok(items)
}

// No driver diagnostic strings reach the IPC channel. They can include
// credentials and entire connection strings.
fn connect(profile: &Profile) -> Result<odbc_api::Connection<'static>, String> {
    let env = environment().map_err(|_| "ODBC driver manager unavailable.")?;
    let options = ConnectionOptions {
        login_timeout_sec: Some(profile.timeout_seconds),
        ..Default::default()
    };
    match &profile.connection {
        Connection::Dsn {
            name,
            username,
            password,
        } => env.connect(name, username, password, options),
        Connection::Driver {
            name,
            connection_string,
        } => {
            if !env
                .drivers()
                .map_err(|_| "Unable to list ODBC drivers.")?
                .iter()
                .any(|d| d.description.eq_ignore_ascii_case(name))
            {
                return Err("The requested ODBC driver is not installed.".into());
            }
            env.connect_with_connection_string(connection_string, options)
        }
    }
    .map_err(|error| {
        if matches!(error, odbc_api::Error::Diagnostics { record, .. }
            if record.state.0 == *b"IM003" || record.state.0 == *b"IM014")
        {
            return format!(
                "Cannot load the ODBC driver. Check that the driver and its dependencies are installed for the {} version of TIARA.",
                std::env::consts::ARCH
            );
        }
        "Cannot connect. Check the ODBC profile, driver and credentials.".into()
    })
}

fn query(table: &Table, columns: &[&str], quote: char) -> Result<String, String> {
    let (left, right) = match quote {
        '"' | '`' => (quote, quote),
        '[' => ('[', ']'),
        _ => return Err("Unsupported ODBC identifier quoting.".into()),
    };
    let quoted = |s: &str| {
        if s.contains([left, right, '\\', ';']) || s.chars().any(char::is_control) {
            return Err("Unsupported database identifier.");
        }
        Ok(format!("{left}{s}{right}"))
    };
    let columns = columns
        .iter()
        .map(|name| quoted(name))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(format!(
        "SELECT {} FROM {}",
        columns.join(", "),
        quoted(&table.table)?
    ))
}

pub(super) fn read(profile: &Profile) -> Result<Vec<Part>, String> {
    let connection = connect(profile)?;
    let quote = connection
        .identifier_quote_char()
        .ok()
        .flatten()
        .ok_or("Cannot quote database identifiers.")?;
    let mut parts = Vec::new();
    let mut remaining = 32_usize * 1024 * 1024;
    for table in &profile.tables {
        let columns = table.columns().into_iter().collect::<Vec<_>>();
        let sql = query(table, &columns, quote)?;
        let mut statement = connection
            .preallocate()
            .map_err(|_| "Cannot allocate an ODBC statement.")?;
        // Some drivers (including Microsoft's Text driver) do not implement
        // SQL_ATTR_QUERY_TIMEOUT. Decide before submitting the query once.
        if let Err(error) = statement.set_query_timeout_sec(30)
            && !matches!(error,odbc_api::Error::Diagnostics{record,..} if record.state.0==*b"HYC00")
        {
            return Err("Cannot configure the database query timeout.".into());
        }
        let mut cursor = statement.execute(&sql, ()).ok().flatten().ok_or_else(|| {
            format!(
                "Cannot read {}. Check the table and mapped columns.",
                table.table
            )
        })?;
        while let Some(mut row) = cursor
            .next_row()
            .map_err(|_| "Failed to fetch database rows.")?
        {
            if parts.len() >= 50_000 {
                return Err("Too many database parts.".into());
            }
            let mut values = Row::new();
            for (index, column) in (1u16..).zip(&columns) {
                let mut value = TextCell::<4097>::NULL;
                row.get_data(index, &mut value)
                    .map_err(|_| "Cannot read database field.")?;
                if !value.is_complete() {
                    return Err("Database field exceeds 4096 characters.".into());
                }
                #[cfg(target_os = "macos")]
                let text = std::str::from_utf8(value.as_slice().unwrap_or_default())
                    .map_err(|_| "Invalid database text.")?
                    .to_owned();
                #[cfg(not(target_os = "macos"))]
                let text = String::from_utf16(value.as_slice().unwrap_or_default())
                    .map_err(|_| "Invalid database text.")?;
                values.insert((*column).into(), text);
            }
            let part = table.bind(&values, profile.global_keys)?;
            let cost = part
                .fields
                .iter()
                .map(|f| 64 + f.name.len() + f.value.len())
                .sum::<usize>()
                + part.library.len()
                + part.symbol.len()
                + part.key.len();
            remaining = remaining
                .checked_sub(cost)
                .ok_or("Database rows exceed 32 MiB.")?;
            parts.push(part);
        }
    }
    Ok(parts)
}
