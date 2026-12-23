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

use crate::broken::line;
use crate::strings;

/// Why a typed address could not be used.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum AddressError {
    /// Nothing was typed.
    Empty,
    /// The text is not an address this window can load.
    NotAnAddress,
    /// The address is of a kind that the browser cannot open (`ftp`, `mailto`, and the others of
    /// rule S5 of the address field and NM8 of the broken-site specification): the kind, in small
    /// letters. The window says so with the sentence of the line under the toolbar.
    CannotOpen(String),
}

impl fmt::Display for AddressError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AddressError::Empty => f.write_str(strings::NOTHING_TYPED),
            AddressError::NotAnAddress => f.write_str(strings::NOT_AN_ADDRESS),
            AddressError::CannotOpen(kind) => f.write_str(&line::scheme_sentence(kind)),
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
    read(typed).map(without_user)
}

/// The address without a user name and a password (rules D3 and S4 of the address field): they
/// can be mistaken for the host, so they are neither loaded nor shown.
fn without_user(mut url: Url) -> Url {
    if !url.username().is_empty() || url.password().is_some() {
        // Both fail only for an address with no host, which has no user name either.
        let _ = url.set_username("");
        let _ = url.set_password(None);
    }
    url
}

/// The address of a page as the field keeps it: the same text, unless it carries a user name or
/// a password.
pub fn shown_address(address: &str) -> String {
    match Url::parse(address) {
        Ok(url) if !url.username().is_empty() || url.password().is_some() => {
            without_user(url).into()
        },
        _ => address.to_owned(),
    }
}

fn read(typed: &str) -> Result<Url, AddressError> {
    let typed = typed.trim();
    if typed.is_empty() {
        return Err(AddressError::Empty);
    }
    // A kind of address that the browser cannot open has its own sentence, whatever else is
    // wrong with the text (NM8).
    if let Some(kind) = line::cannot_open(typed) {
        return Err(AddressError::CannotOpen(kind));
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
    fn a_user_name_is_neither_loaded_nor_shown() {
        assert_eq!(ok("https://example.com@evil.test/a"), "https://evil.test/a");
        assert_eq!(
            ok("https://ana:secret@example.org/"),
            "https://example.org/"
        );
        assert_eq!(ok("example.com@evil.test"), "https://evil.test/");
        assert_eq!(
            shown_address("https://:secret@example.org/"),
            "https://example.org/"
        );
        // Anything else is left exactly as it is.
        for address in ["https://example.org", "about:blank", "not an address"] {
            assert_eq!(shown_address(address), address);
        }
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
            "example.o_rg",
        ] {
            assert_eq!(
                parse_address(typed),
                Err(AddressError::NotAnAddress),
                "{typed:?} should be refused"
            );
        }
    }

    #[test]
    fn a_kind_of_address_that_the_browser_cannot_open_has_its_own_sentence() {
        for (typed, kind) in [
            ("ftp://example.org/", "ftp"),
            ("ftp://files.example/a.zip", "ftp"),
            ("mailto:ana@example.org", "mailto"),
            ("TEL:112", "tel"),
            ("magnet:?xt=urn:btih:abc", "magnet"),
            ("steam://run/440", "steam"),
            ("view-source:https://example.org/", "view-source"),
        ] {
            let error = parse_address(typed).expect_err(typed);
            assert_eq!(error, AddressError::CannotOpen(kind.to_owned()), "{typed}");
            assert_eq!(
                error.to_string(),
                format!("This browser cannot open {kind} addresses.")
            );
        }
        // The other refusals keep their own words.
        assert_eq!(
            AddressError::NotAnAddress.to_string(),
            strings::NOT_AN_ADDRESS
        );
        assert_eq!(AddressError::Empty.to_string(), strings::NOTHING_TYPED);
        // An address with a port is not a kind of address.
        assert!(parse_address("localhost:8080").is_ok());
        assert!(parse_address("example.org:8443/x").is_ok());
    }
}
