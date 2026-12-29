//! Only the native confirmation flow may fetch a model. Keep the requested
//! URL in memory only. Saved macros receive a leaf name and the model bytes.
use reqwest::{
    StatusCode,
    blocking::Client,
    header::{CONTENT_ENCODING, CONTENT_LENGTH, CONTENT_TYPE, HeaderMap, LOCATION},
    redirect::Policy,
};
use std::{
    io::Read,
    net::{IpAddr, SocketAddr, ToSocketAddrs},
    sync::mpsc,
    time::{Duration, Instant},
};
use tiara_format_spice_library::MAX_BYTES as MODEL_LIMIT;
use tiara_zip::MAX_BYTES as ZIP_LIMIT;
use url::Url;

const ADDRESS: &str =
    "Enter a direct HTTPS link on a public website without a username or password.";
const DNS: &str = "Cannot resolve the model website to public addresses.";
const REDIRECT: &str =
    "The model link redirected. Use a direct HTTPS link on the destination website.";
const HTML: &str = "This is a web page. Copy the direct link to the SPICE model or ZIP file.";
const TIMEOUT: &str = "The model download timed out.";
const MAX_URL: usize = 8192;
const CONNECT: Duration = Duration::from_secs(5);
const REQUEST: Duration = Duration::from_secs(20);

pub(super) struct Target(Url);

impl Target {
    pub(super) fn parse(raw: &str) -> Result<Self, String> {
        let raw = raw.trim();
        if raw.len() > MAX_URL
            || raw.chars().any(|c| c.is_control() || c == '\\')
            || !raw
                .get(..8)
                .is_some_and(|p| p.eq_ignore_ascii_case("https://"))
        {
            return Err(ADDRESS.into());
        }
        let mut url = Url::parse(raw).map_err(|_| ADDRESS)?;
        url.set_fragment(None);
        let domain = url.domain().ok_or(ADDRESS)?;
        if !url.username().is_empty()
            || url.password().is_some()
            || url.port().is_some()
            || !valid_domain(domain)
            || url.as_str().len() > MAX_URL
        {
            return Err(ADDRESS.into());
        }
        Ok(Self(url))
    }

    pub(super) fn display(&self) -> String {
        let mut url = self.0.clone();
        if url.query().is_some() {
            url.set_query(Some("[hidden]"));
        }
        url.into()
    }

    pub(super) fn fetch(self) -> Result<(String, Vec<u8>), String> {
        let domain = self.0.domain().ok_or(ADDRESS)?;
        let addresses = resolve(domain)?;
        let client = Client::builder()
            .https_only(true)
            .no_proxy()
            .no_gzip()
            .no_brotli()
            .no_zstd()
            .no_deflate()
            .resolve_to_addrs(domain, &addresses)
            .redirect(Policy::none())
            .retry(reqwest::retry::never())
            .connect_timeout(CONNECT)
            .timeout(REQUEST)
            .build()
            .map_err(|_| "Cannot start the HTTPS client.")?;
        self.retrieve(|url, remaining| {
            let response = client
                .get(url.clone())
                .timeout(remaining)
                .send()
                .map_err(|why| {
                    if why.is_timeout() {
                        TIMEOUT
                    } else {
                        "Cannot download the model. Check connectivity and TLS."
                    }
                })?;
            Ok((response.status(), response.headers().clone(), response))
        })
    }

    fn retrieve<R: Read>(
        self,
        mut get: impl FnMut(&Url, Duration) -> Result<(StatusCode, HeaderMap, R), &'static str>,
    ) -> Result<(String, Vec<u8>), String> {
        let start = Instant::now();
        let mut url = self.0;
        for _ in 0..=3 {
            let remaining = REQUEST.checked_sub(start.elapsed()).ok_or(TIMEOUT)?;
            let (status, headers, body) = get(&url, remaining)?;
            match status.as_u16() {
                200 => return receive(&url, &headers, body),
                301 | 302 | 303 | 307 | 308 => {
                    let location = headers
                        .get(LOCATION)
                        .and_then(|v| v.to_str().ok())
                        .ok_or(REDIRECT)?;
                    let next = url.join(location).map_err(|_| REDIRECT)?;
                    // Stick to the single confirmed origin and its pinned DNS answers.
                    if next.origin() != url.origin() {
                        return Err(REDIRECT.into());
                    }
                    url = Self::parse(next.as_str()).map_err(|_| REDIRECT)?.0;
                }
                n => return Err(format!("The model website returned HTTP status {n}.")),
            }
        }
        Err(REDIRECT.into())
    }
}

fn valid_domain(domain: &str) -> bool {
    domain.len() <= 253
        && domain.contains('.')
        && ![".localhost", ".local", ".internal", ".home.arpa", ".onion"]
            .iter()
            .any(|s| domain.ends_with(s))
        && domain.split('.').all(|label| {
            (1..=63).contains(&label.len())
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
}

// Resolve an absolute DNS name once, before making any request. The system
// resolver can outlive our timeout, but its worker never initiates HTTP.
fn resolve(domain: &str) -> Result<Vec<SocketAddr>, String> {
    let name = format!("{domain}.");
    let (sender, receiver) = mpsc::sync_channel(1);
    std::thread::Builder::new()
        .spawn(move || {
            let result = (name.as_str(), 443)
                .to_socket_addrs()
                .map(Iterator::collect);
            let _ = sender.send(result);
        })
        .map_err(|_| DNS)?;
    let addresses = receiver
        .recv_timeout(CONNECT)
        .map_err(|_| TIMEOUT)?
        .map_err(|_| DNS)?;
    checked(addresses)
}

fn checked(addresses: Vec<SocketAddr>) -> Result<Vec<SocketAddr>, String> {
    if addresses.is_empty() || addresses.iter().any(|addr| !public(addr.ip())) {
        return Err(DNS.into());
    }
    Ok(addresses)
}

// Exclude special-use, transition, private and multicast ranges from the
// IANA IPv4/IPv6 special-purpose registries. Only native IPv6 global unicast.
const fn public(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => !matches!(
            v4.octets(),
            [0 | 10 | 127 | 224..=255, ..]
                | [100, 64..=127, ..]
                | [169, 254, ..]
                | [172, 16..=31, ..]
                | [192, 0, 0 | 2, _]
                | [192, 88, 99, _]
                | [192, 168, ..]
                | [198, 18 | 19, ..]
                | [198, 51, 100, _]
                | [203, 0, 113, _]
        ),
        IpAddr::V6(v6) => {
            let [first, second, ..] = v6.segments();
            matches!(first, 0x2000..=0x3fff)
                && !matches!(
                    (first, second),
                    (0x2001, 0..=0x01ff | 0x0db8) | (0x2002, _) | (0x3fff, 0..=0x0fff)
                )
        }
    }
}

fn receive(
    url: &Url,
    headers: &HeaderMap,
    mut body: impl Read,
) -> Result<(String, Vec<u8>), String> {
    if headers
        .get(CONTENT_ENCODING)
        .is_some_and(|v| !v.as_bytes().eq_ignore_ascii_case(b"identity"))
    {
        return Err("The model website returned an unsupported HTTP encoding.".into());
    }
    let content_type = headers
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or_default();
    if content_type.split(';').next().is_some_and(|mime| {
        mime.trim().eq_ignore_ascii_case("text/html")
            || mime.trim().eq_ignore_ascii_case("application/xhtml+xml")
    }) {
        return Err(HTML.into());
    }
    let advertised = headers
        .get(CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<usize>().ok());
    let mut bytes = Vec::new();
    let incomplete = "The model download was incomplete.";
    body.by_ref()
        .take(4)
        .read_to_end(&mut bytes)
        .map_err(|_| incomplete)?;
    let archive = matches!(bytes.as_slice(), b"PK\x03\x04" | b"PK\x05\x06");
    let limit = if archive { ZIP_LIMIT } else { MODEL_LIMIT };
    if advertised.is_none_or(|length| length <= limit) {
        body.take((limit + 1 - bytes.len()) as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| incomplete)?;
    }
    if bytes.len() > limit || advertised.is_some_and(|length| length > limit) {
        return Err(format!(
            "The download exceeds {} MiB.",
            limit / (1024 * 1024)
        ));
    }
    if advertised.is_some_and(|length| length != bytes.len()) {
        return Err(incomplete.into());
    }
    let text = bytes
        .strip_prefix(b"\xef\xbb\xbf")
        .unwrap_or(&bytes)
        .trim_ascii_start();
    if text.is_empty() {
        return Err("The model website returned an empty file.".into());
    }
    if [b"<!doctype html".as_slice(), b"<html", b"<head", b"<body"]
        .iter()
        .any(|tag| {
            text.get(..tag.len())
                .is_some_and(|start| start.eq_ignore_ascii_case(tag))
        })
    {
        return Err(HTML.into());
    }
    Ok((file_name(url, archive), bytes))
}

fn file_name(url: &Url, archive: bool) -> String {
    let fallback = if archive {
        "downloaded.zip"
    } else {
        "downloaded.lib"
    };
    let Some(name) = url
        .path_segments()
        .and_then(|mut segments| segments.next_back())
    else {
        return fallback.into();
    };
    let Some((stem, ext)) = name.rsplit_once('.') else {
        return fallback.into();
    };
    let allowed = if archive {
        ext.eq_ignore_ascii_case("zip")
    } else {
        ["lib", "mod", "sub", "sp", "cir", "spice"]
            .iter()
            .any(|s| ext.eq_ignore_ascii_case(s))
    };
    if allowed
        && name.len() <= 128
        && !stem.is_empty()
        && !stem.starts_with('.')
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
    {
        let base = stem
            .split('.')
            .next()
            .unwrap_or_default()
            .to_ascii_uppercase();
        if !matches!(base.as_str(), "CON" | "NUL" | "AUX" | "PRN")
            && !matches!(
                base.as_bytes(),
                [b'C', b'O', b'M', b'0'..=b'9'] | [b'L', b'P', b'T', b'0'..=b'9']
            )
        {
            return name.to_owned();
        }
    }
    fallback.into()
}

#[cfg(test)]
#[path = "macro_download_tests.rs"]
mod tests;
