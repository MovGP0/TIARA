use super::*;
use reqwest::header::HeaderValue;
use std::io;

type Checked = Result<(), Box<dyn std::error::Error>>;

#[test]
fn rejects_local_literals_credentials_and_ambiguous_addresses_before_dns() {
    for link in [
        "file:///test.lib",
        "http://vendor.example/model.lib",
        "https://vendor.example:8443/library.zip",
        "https://name:password@vendor.example/model",
        "https://name@vendor.example/model",
        "https://localhost/a",
        "https://intranet/a",
        "https://internal.local/a",
        "https://router.home.arpa/a",
        "https://127.1/a",
        "https://[::1]/a",
        "https://vendor.example\\local",
        "https://vendor.example/\nsecret",
    ] {
        assert!(Target::parse(link).is_err_and(|e| e == ADDRESS), "{link}");
    }
}

#[test]
fn validates_every_dns_answer_and_never_uses_a_private_fallback() -> Checked {
    let v4 = "1.1.1.1:443".parse::<SocketAddr>()?;
    let v6 = "[2606:4700:4700::1111]:443".parse::<SocketAddr>()?;
    assert_eq!(checked(vec![v4, v6])?, [v4, v6]);
    assert!(checked(Vec::new()).is_err());
    for address in [
        "0.0.0.0",
        "127.0.0.1",
        "10.1.2.3",
        "172.20.1.1",
        "192.168.9.9",
        "100.72.0.1",
        "169.254.169.254",
        "192.0.2.1",
        "198.19.0.1",
        "224.1.2.3",
        "255.255.255.255",
        "::",
        "::1",
        "fd00::1",
        "fe80::1",
        "ff02::1",
        "::ffff:127.0.0.1",
        "64:ff9b::a00:1",
        "2001:db8::1",
        "2002:7f00:1::",
        "3fff:123::1",
    ] {
        let local = SocketAddr::new(address.parse()?, 443);
        assert!(checked(vec![v4, local]).is_err(), "{address}");
    }
    Ok(())
}

#[test]
fn follows_only_the_confirmed_origin_and_returns_a_leaf_without_the_query() -> Checked {
    let target = Target::parse("HTTPS://Vendor.Example:443/get?sig=secret#fragment")?;
    assert!(target.display().starts_with("https://vendor.example/get"));
    assert!(!target.display().contains("secret"));
    let data = b".subckt RC x y\nR1 x y 1k\n.ends\n";
    let (name, bytes) = target.retrieve(|url, remaining| {
        assert!(remaining <= REQUEST);
        assert_eq!(url.fragment(), None);
        if url.path() == "/get" {
            assert_eq!(url.query(), Some("sig=secret"));
            let mut headers = HeaderMap::new();
            headers.insert(
                LOCATION,
                HeaderValue::from_static("/a/Comparator.LIB?sig=another"),
            );
            return Ok((StatusCode::FOUND, headers, &[][..]));
        }
        assert_eq!(url.path(), "/a/Comparator.LIB");
        Ok((StatusCode::OK, HeaderMap::new(), &data[..]))
    })?;
    assert_eq!(name, "Comparator.LIB");
    assert_eq!(bytes, data.as_slice());
    Ok(())
}

#[test]
fn stops_unsafe_redirects_before_the_second_request_and_caps_loops() -> Checked {
    for link in [
        "http://vendor.example/a",
        "https://vendor.example:444/a",
        "//other.example/model",
        "//user@vendor.example/a",
        "//127.0.0.1/a",
        "/again",
    ] {
        let mut calls = 0;
        let result = Target::parse("https://vendor.example/a?secret")?.retrieve(|_, _| {
            calls += 1;
            let mut headers = HeaderMap::new();
            headers.insert(LOCATION, HeaderValue::from_static(link));
            Ok((StatusCode::TEMPORARY_REDIRECT, headers, io::empty()))
        });
        assert!(result.is_err_and(|e| e == REDIRECT));
        assert_eq!(calls, if link == "/again" { 4 } else { 1 });
    }
    Ok(())
}

#[test]
fn rejects_oversized_truncated_and_html_responses_without_saving_a_path() -> Checked {
    let url = Url::parse("https://vendor.example/get?key=hidden")?;
    let mut headers = HeaderMap::new();
    let zip = b"PK\x03\x04...";
    assert_eq!(receive(&url, &headers, &zip[..])?.0, "downloaded.zip");
    for path in [
        "download",
        "CON.lib",
        "NUL.other.lib",
        "COM2.mod",
        "%2Fbad.lib",
        "%5Cbad.lib",
    ] {
        assert_eq!(file_name(&url.join(path)?, false), "downloaded.lib");
    }
    assert!(receive(&url, &headers, io::empty()).is_err());
    assert!(receive(&url, &headers, &b"\xef\xbb\xbf \n<HTML>"[..]).is_err_and(|e| e == HTML));
    assert!(receive(&url, &headers, io::repeat(b'*')).is_err_and(|e| e.contains("8 MiB")));
    headers.insert(CONTENT_LENGTH, HeaderValue::from_static("33554433"));
    assert!(receive(&url, &headers, &zip[..]).is_err_and(|e| e.contains("32 MiB")));
    headers.insert(CONTENT_LENGTH, HeaderValue::from_static("92"));
    assert!(receive(&url, &headers, &zip[..]).is_err_and(|e| e.contains("incomplete")));
    headers.insert(
        CONTENT_TYPE,
        HeaderValue::from_static("text/html; charset=utf-8"),
    );
    assert!(receive(&url, &headers, &b"body"[..]).is_err_and(|e| e == HTML));
    Ok(())
}

#[test]
fn transport_failures_and_http_status_never_reveal_the_request() -> Checked {
    let target = || Target::parse("https://vendor.example/get?key=secret");
    let result = target()?.retrieve::<io::Empty>(|_, _| Err(TIMEOUT));
    assert!(result.is_err_and(|e| e == TIMEOUT));
    let result =
        target()?.retrieve(|_, _| Ok((StatusCode::FORBIDDEN, HeaderMap::new(), io::empty())));
    assert!(result.is_err_and(|e| e.contains("403") && !e.contains("secret")));
    Ok(())
}
