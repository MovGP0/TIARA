//! Native-only HTTP transport. Neither credentials nor caller-provided URLs
//! cross the webview boundary. Each profile has its own authorization and cache.
use super::{Asset, Store};
use reqwest::{
    blocking::Client,
    header::{AUTHORIZATION, HeaderValue},
    redirect::Policy,
};
use serde::{Deserialize, Serialize};
use std::{
    io::Read,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
use tiara_format_kicad_httplib::{
    Categories, Choices, MAX_RESPONSE, PartDetails, validate_endpoints,
};
use tiara_format_ports::Import;
use tiara_parts::{
    database::Part,
    remote::{Choice, Profile},
};
use url::Url;

#[derive(Serialize)]
pub(super) struct Library {
    #[serde(flatten)]
    pub profile: Profile,
    #[serde(skip)]
    pub path: PathBuf,
    #[serde(skip)]
    pub session: Mutex<Option<Session>>,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Action {
    Status,
    Connect,
    Disconnect,
    Category { category: String },
    Import { category: String, part: String },
}

#[derive(Clone, Serialize)]
pub struct View {
    categories: Arc<Vec<Choice>>,
    category: Option<String>,
    parts: Arc<Vec<Choice>>,
    imported: Option<usize>,
}

pub(super) struct Session {
    view: View,
    categories_at: Instant,
    parts_at: Instant,
}

#[tauri::command]
pub async fn http_library(
    store: tauri::State<'_, Store>,
    id: usize,
    action: Action,
) -> Result<Option<View>, String> {
    let (alias, library) = {
        let db = store.get()?;
        let item = db.item(id)?;
        let Asset::Http(profile) = &item.asset else {
            return Err("Select an HTTP library.".into());
        };
        let pair = (item.library.clone(), profile.clone());
        drop(db);
        pair
    };
    if matches!(action, Action::Connect) {
        let prompt = format!(
            "Send the access token to {} to browse and import parts?\n\nProfile file\n{}\n\nCheck that you trust this server and file. Access lasts until you disconnect or quit TIARA.",
            library.profile.origin,
            library.path.display()
        );
        let answer = rfd::AsyncMessageDialog::new()
            .set_title("Connect to the HTTP parts library?")
            .set_description(prompt)
            .set_buttons(rfd::MessageButtons::OkCancel)
            .show()
            .await;
        if answer != rfd::MessageDialogResult::Ok {
            return Ok(None);
        }
    }
    let (mut view, part) = tauri::async_runtime::spawn_blocking(move || library.run(action))
        .await
        .map_err(|_| "HTTP library request stopped unexpectedly.")??;
    if let (Some(view), Some(part)) = (&mut view, part) {
        view.imported = Some(
            store
                .blocking(move |catalogue| catalogue.add_parts(&alias, vec![part]))
                .await?,
        );
    }
    Ok(view)
}

impl Library {
    /// Called on a blocking worker, after any required native confirmation.
    pub(super) fn run(&self, action: Action) -> Result<(Option<View>, Option<Part>), String> {
        let mut state = self
            .session
            .try_lock()
            .map_err(|_| "HTTP library is busy.")?;
        let mut imported = None;
        match action {
            Action::Status => {}
            Action::Disconnect => *state = None,
            Action::Connect => {
                let api = Api::new(&self.profile)?;
                validate_endpoints(&api.get(&[])?).map_err(|e| e.to_string())?;
                let categories = api.categories()?;
                *state = Some(Session {
                    view: View {
                        categories,
                        category: None,
                        parts: Arc::default(),
                        imported: None,
                    },
                    categories_at: Instant::now(),
                    parts_at: Instant::now(),
                });
            }
            Action::Category { category } => {
                let session = state.as_mut().ok_or("Connect to the HTTP library first.")?;
                let api = Api::new(&self.profile)?;
                session.select(&api, &category)?;
            }
            Action::Import { category, part } => {
                let session = state.as_mut().ok_or("Connect to the HTTP library first.")?;
                let listed = session.listed(&category, &part)?;
                let api = Api::new(&self.profile)?;
                let bytes = api.get(&["parts", &format!("{}.json", listed.id)])?;
                imported = Some(
                    PartDetails {
                        requested: &listed.id,
                        listed_name: &listed.name,
                    }
                    .import(&bytes)
                    .map_err(|e| e.to_string())?,
                );
            }
        }
        let view = state.as_ref().map(|session| session.view.clone());
        drop(state);
        Ok((view, imported))
    }
}

impl Session {
    fn listed(&self, category: &str, part: &str) -> Result<&Choice, String> {
        if self.view.category.as_deref() != Some(category) {
            return Err("Select a current category.".into());
        }
        self.view
            .parts
            .iter()
            .find(|p| p.id == part)
            .ok_or_else(|| "Select a listed part.".into())
    }

    fn select(&mut self, api: &Api<'_>, category: &str) -> Result<(), String> {
        if !self.view.categories.iter().any(|c| c.id == category) {
            return Err("Select a listed category.".into());
        }
        let expired =
            self.categories_at.elapsed().as_secs() >= u64::from(api.profile.categories_seconds);
        let categories = if expired {
            api.categories()?
        } else {
            self.view.categories.clone()
        };
        if !categories.iter().any(|c| c.id == category) {
            return Err("Category changed. Reconnect to refresh the list.".into());
        }
        if expired
            || self.view.category.as_deref() != Some(category)
            || self.parts_at.elapsed().as_secs() >= u64::from(api.profile.parts_seconds)
        {
            let rows = api.get(&["parts", "category", &format!("{category}.json")])?;
            let parts = Choices.import(&rows).map_err(|e| e.to_string())?;
            if expired {
                self.categories_at = Instant::now();
            }
            self.view.categories = categories;
            self.view.category = Some(category.into());
            self.view.parts = Arc::new(parts);
            self.parts_at = Instant::now();
        }
        Ok(())
    }
}

struct Api<'a> {
    profile: &'a Profile,
    client: Client,
}

impl<'a> Api<'a> {
    fn new(profile: &'a Profile) -> Result<Self, String> {
        let client = Client::builder()
            .no_proxy()
            .resolve_to_addrs(
                "localhost",
                &[
                    std::net::SocketAddr::from((std::net::Ipv4Addr::LOCALHOST, 0)),
                    std::net::SocketAddr::from((std::net::Ipv6Addr::LOCALHOST, 0)),
                ],
            )
            .redirect(Policy::none())
            .retry(reqwest::retry::never())
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(15))
            .build()
            .map_err(|_| "Cannot start the HTTP client.")?;
        Ok(Self { profile, client })
    }

    fn categories(&self) -> Result<Arc<Vec<Choice>>, String> {
        Categories
            .import(&self.get(&["categories.json"])?)
            .map(Arc::new)
            .map_err(|e| e.to_string())
    }

    fn get(&self, segments: &[&str]) -> Result<Vec<u8>, String> {
        let mut url =
            Url::parse(&self.profile.endpoint).map_err(|_| "Invalid HTTP library address.")?;
        if !segments.is_empty() {
            url.path_segments_mut()
                .map_err(|()| "Invalid API path.")?
                .pop_if_empty()
                .extend(segments);
        }
        let mut auth = HeaderValue::from_str(&format!("Token {}", self.profile.token))
            .map_err(|_| "Invalid library token.")?;
        auth.set_sensitive(true);
        let response = self
            .client
            .get(url)
            .header(AUTHORIZATION, auth)
            .send()
            .map_err(|_| "HTTP library request failed. Check connectivity and TLS.")?;
        if response.status() != reqwest::StatusCode::OK {
            return Err(format!(
                "HTTP library returned status {}.",
                response.status().as_u16()
            ));
        }
        let mut body = Vec::new();
        response
            .take(MAX_RESPONSE as u64 + 1)
            .read_to_end(&mut body)
            .map_err(|_| "Incomplete HTTP library response.")?;
        if body.len() > MAX_RESPONSE {
            return Err("HTTP library response exceeds 4 MiB.".into());
        }
        // Never forward a token reflected by a server in a response field.
        let parsed: serde_json::Value =
            serde_json::from_slice(&body).map_err(|_| "Invalid HTTP library JSON.")?;
        if echoes(&parsed, &self.profile.token) {
            return Err("Unexpected credentials in HTTP library response.".into());
        }
        Ok(body)
    }
}

fn echoes(v: &serde_json::Value, token: &str) -> bool {
    match v {
        serde_json::Value::Object(o) => {
            o.iter().any(|(k, v)| k.contains(token) || echoes(v, token))
        }
        serde_json::Value::Array(a) => a.iter().any(|v| echoes(v, token)),
        serde_json::Value::String(s) => s.contains(token),
        _ => false,
    }
}
