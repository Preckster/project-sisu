// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Turning what a person types in the address bar into an address to load.
//!
//! There is no search yet, so text that is not an address is refused with a message, and the
//! window stays where it was.

use std::fmt;
use std::net::IpAddr;
use std::path::Path;

use url::{Host, Url};

use crate::strings;

/// Why a typed address could not be used.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AddressError {
    /// Nothing was typed.
    Empty,
    /// The text is not an address this window can load.
    NotAnAddress,
}

impl fmt::Display for AddressError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AddressError::Empty => f.write_str(strings::NOTHING_TYPED),
            AddressError::NotAnAddress => f.write_str(strings::NOT_AN_ADDRESS),
        }
    }
}

/// Whether the address is one that is fetched without encryption, which the window says in
/// words next to the field.
pub fn is_unencrypted(address: &str) -> bool {
    Url::parse(address.trim()).is_ok_and(|url| url.scheme() == "http")
}

impl std::error::Error for AddressError {}

/// The schemes that are loaded as they are typed.
const SCHEMES: [&str; 5] = ["http", "https", "file", "about", "data"];

/// Reads typed text as an address.
///
/// * A full address with a scheme the window knows (`http`, `https`, `file`, `about`, `data`) is
///   used as it is.
/// * The absolute path of a file becomes a `file:` address.
/// * A host name, with or without a port and a path, gets `https://` in front, or `http://` for
///   `localhost` and for numeric addresses, which seldom have a certificate.
pub fn parse_address(typed: &str) -> Result<Url, AddressError> {
    let typed = typed.trim();
    if typed.is_empty() {
        return Err(AddressError::Empty);
    }
    if typed.chars().any(char::is_whitespace) {
        return Err(AddressError::NotAnAddress);
    }

    if let Ok(url) = Url::parse(typed) &&
        SCHEMES.contains(&url.scheme())
    {
        return Ok(url);
    }

    if Path::new(typed).is_absolute() {
        return Url::from_file_path(typed).map_err(|()| AddressError::NotAnAddress);
    }

    // Text that carries some other scheme (`ftp://x`, `javascript:alert(1)`) is not guessed at.
    if typed.contains("://") {
        return Err(AddressError::NotAnAddress);
    }

    let candidate =
        Url::parse(&format!("https://{typed}")).map_err(|_| AddressError::NotAnAddress)?;
    match candidate.host() {
        Some(Host::Ipv4(_)) | Some(Host::Ipv6(_)) => with_scheme("http", typed),
        Some(Host::Domain(domain)) if domain.eq_ignore_ascii_case("localhost") => {
            with_scheme("http", typed)
        },
        Some(Host::Domain(domain)) if looks_like_domain(domain) => Ok(candidate),
        _ => Err(AddressError::NotAnAddress),
    }
}

fn with_scheme(scheme: &str, typed: &str) -> Result<Url, AddressError> {
    Url::parse(&format!("{scheme}://{typed}")).map_err(|_| AddressError::NotAnAddress)
}

/// A name with at least one dot and a last part of letters (`example.org`, not `example` and not
/// `1.2.3`). A single word is far more likely to be a mistake than a machine on the local network.
fn looks_like_domain(domain: &str) -> bool {
    if domain.parse::<IpAddr>().is_ok() {
        return true;
    }
    let mut parts = domain.rsplit('.');
    let last = parts.next().unwrap_or_default();
    let has_more = parts.next().is_some();
    has_more && last.len() >= 2 && last.chars().all(|c| c.is_ascii_alphabetic())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ok(typed: &str) -> String {
        parse_address(typed)
            .unwrap_or_else(|error| panic!("{typed:?} should be an address: {error}"))
            .to_string()
    }

    #[test]
    fn full_addresses_are_kept() {
        assert_eq!(
            ok("https://example.org/a?b=c#d"),
            "https://example.org/a?b=c#d"
        );
        assert_eq!(ok("http://example.org"), "http://example.org/");
        assert_eq!(ok("  about:blank  "), "about:blank");
        assert_eq!(ok("file:///tmp/page.html"), "file:///tmp/page.html");
    }

    #[test]
    fn host_names_get_https() {
        assert_eq!(ok("example.org"), "https://example.org/");
        assert_eq!(ok("www.example.org/a/b"), "https://www.example.org/a/b");
        assert_eq!(ok("example.org:8443/x"), "https://example.org:8443/x");
    }

    #[test]
    fn local_machines_get_http() {
        assert_eq!(ok("localhost"), "http://localhost/");
        assert_eq!(
            ok("localhost:8000/index.html"),
            "http://localhost:8000/index.html"
        );
        assert_eq!(ok("127.0.0.1:3000"), "http://127.0.0.1:3000/");
        assert_eq!(ok("[::1]:3000"), "http://[::1]:3000/");
    }

    #[cfg(unix)]
    #[test]
    fn absolute_paths_become_file_addresses() {
        assert_eq!(ok("/tmp/page.html"), "file:///tmp/page.html");
    }

    #[cfg(windows)]
    #[test]
    fn absolute_paths_become_file_addresses() {
        assert_eq!(ok(r"C:\temp\page.html"), "file:///C:/temp/page.html");
    }

    #[test]
    fn nothing_typed_is_refused() {
        assert_eq!(parse_address(""), Err(AddressError::Empty));
        assert_eq!(parse_address("   "), Err(AddressError::Empty));
    }

    #[test]
    fn text_that_is_not_an_address_is_refused() {
        for typed in [
            "hello world",
            "hello",
            "javascript:alert(1)",
            "ftp://example.org/",
            "example.o_rg",
        ] {
            assert_eq!(
                parse_address(typed),
                Err(AddressError::NotAnAddress),
                "{typed:?} should be refused"
            );
        }
    }
}
