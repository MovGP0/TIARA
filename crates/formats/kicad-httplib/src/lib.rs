//! Local `.kicad_httplib` profiles and the `KiCad` library REST v1 wire protocol.
//! No filesystem or network access. Errors never echo input or server messages.
#![forbid(unsafe_code)]
pub mod codec;
mod response;
pub use response::{Categories, Choices, PartDetails, validate_endpoints};
use std::io::{Error, ErrorKind, Result};
use tiara_format_ports::{Format, Import, ImportMapper};
use tiara_parts::remote::Profile;
use url::{Host, Url};

pub const FORMAT: Format = Format {
    id: "kicad-httplib",
    name: "KiCad HTTP library",
    extensions: &["kicad_httplib"],
};
pub const MAX_BYTES: usize = 1024 * 1024;
pub const MAX_RESPONSE: usize = 4 * 1024 * 1024;
pub struct HttpLibrary;
pub struct Mapper;

fn invalid(message: &'static str) -> Error {
    Error::new(ErrorKind::InvalidData, message)
}

impl Import<Profile> for HttpLibrary {
    type Error = Error;
    fn import(&self, bytes: &[u8]) -> Result<Profile> {
        if bytes.len() > MAX_BYTES {
            return Err(invalid("HTTP library profile exceeds 1 MiB."));
        }
        let doc = serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes))
            .map_err(|_| {
                invalid("Invalid HTTP library profile. Check the JSON and required fields.")
            })?;
        Mapper.to_model(&doc)
    }
}

impl ImportMapper<codec::Document, Profile> for Mapper {
    type Error = Error;
    fn to_model(&self, doc: &codec::Document) -> Result<Profile> {
        let s = &doc.source;
        if doc.meta.version.to_bits() != 1.0_f64.to_bits()
            || s.kind != "REST_API"
            || s.api_version != "v1"
        {
            return Err(invalid(
                "Expected a version 1 REST_API profile with API v1.",
            ));
        }
        let token = &s.token;
        if token.is_empty() || token.len() > 8192 || !token.bytes().all(|c| c.is_ascii_graphic()) {
            return Err(invalid(
                "Expected a non-empty access token without whitespace.",
            ));
        }
        let fail = || {
            invalid(
                "Use an HTTPS root URL without credentials, query or fragment. HTTP is allowed on loopback only.",
            )
        };
        if s.root_url.len() > 4096
            || s.root_url.contains('\\')
            || s.root_url.chars().any(char::is_control)
        {
            return Err(fail());
        }
        let mut endpoint = Url::parse(&s.root_url).map_err(|_| fail())?;
        let local = match endpoint.host() {
            Some(Host::Domain("localhost")) => true,
            Some(Host::Ipv4(ip)) => ip.is_loopback(),
            Some(Host::Ipv6(ip)) => ip.is_loopback(),
            _ => false,
        };
        if !(endpoint.scheme() == "https" || (endpoint.scheme() == "http" && local))
            || !endpoint.username().is_empty()
            || endpoint.password().is_some()
            || endpoint.query().is_some()
            || endpoint.fragment().is_some()
            || endpoint.host().is_none()
        {
            return Err(fail());
        }
        endpoint
            .path_segments_mut()
            .map_err(|()| fail())?
            .pop_if_empty()
            .push("v1")
            .push("");
        let origin = endpoint.origin().ascii_serialization();
        if [&doc.name, &doc.description, &s.root_url, &origin]
            .iter()
            .any(|v| v.contains(token))
        {
            return Err(invalid(
                "Keep the access token separate from the URL and profile metadata.",
            ));
        }
        Ok(Profile {
            name: doc.name.clone(),
            description: doc.description.clone(),
            origin,
            endpoint: endpoint.into(),
            token: token.clone(),
            categories_seconds: s.timeout_categories_seconds.unwrap_or(600),
            parts_seconds: s.timeout_parts_seconds.unwrap_or(60),
        })
    }
}
