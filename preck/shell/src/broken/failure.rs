// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A page that could not be loaded (section 5 of `docs/design/ux/broken-site.md`, rules NP1 to
//! NP8).
//!
//! When the tab's own document cannot be shown, the window shows a page of its own in its place:
//! a heading that names the trouble, what happened, what to try, and the buttons. There are
//! twelve kinds. The engine cannot tell most of them apart yet (section 16 of the document), so
//! [`kind_from_engine`] makes the page "unknown" of what it does say, which claims nothing (NV3),
//! and the pages "name", "offline", "connect", "cut" and "empty" are here, tested, and wait for
//! the engine to say which of them it was.

use super::report::engine_words;
use crate::strings::broken as words;

/// The twelve pages of section 5.2.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Kind {
    /// The name of the host could not be looked up. Waits for the engine (NP7).
    Name,
    /// The computer has no network. Waits for the engine.
    Offline,
    /// The host does not answer. Waits for the engine.
    Connect,
    /// The connection broke off while the page arrived. Waits for the engine.
    Cut,
    /// The connection was cut off while encryption was being set up, on both tries.
    Handshake,
    /// The site answers every request by pointing elsewhere.
    Redirect,
    /// The site's answer cannot be read.
    Unreadable,
    /// The site answered with an error and no page. Waits for the engine to say the number.
    Empty,
    /// The address names a port that browsers do not connect to.
    Port,
    /// A `file:` address names no file that can be read.
    File,
    /// The part of the browser that shows the page stopped.
    Crash,
    /// The load failed and the engine gave no reason that has a row above.
    Unknown,
}

impl Kind {
    pub const ALL: [Kind; 12] = [
        Kind::Name,
        Kind::Offline,
        Kind::Connect,
        Kind::Cut,
        Kind::Handshake,
        Kind::Redirect,
        Kind::Unreadable,
        Kind::Empty,
        Kind::Port,
        Kind::File,
        Kind::Crash,
        Kind::Unknown,
    ];

    /// Whether the engine can say today that a load was of this kind. The other five are for the
    /// day it can (NP7): until then nothing is shipped under their words.
    pub fn is_reported_by_engine(self) -> bool {
        matches!(
            self,
            Kind::Handshake |
                Kind::Redirect |
                Kind::Unreadable |
                Kind::Port |
                Kind::File |
                Kind::Crash |
                Kind::Unknown
        )
    }

    /// The buttons of the page, in order, before "Details" (NP3, NP4): "Try again" is first where
    /// it is offered, and "Report this site" stands wherever a site was asked for and the fault
    /// may be the browser's. Three pages are not about a site and have none.
    pub fn buttons(self) -> &'static [Button] {
        match self {
            Kind::Name |
            Kind::Connect |
            Kind::Cut |
            Kind::Handshake |
            Kind::Redirect |
            Kind::Unreadable |
            Kind::Empty |
            Kind::Crash |
            Kind::Unknown => &[Button::TryAgain, Button::Report],
            Kind::Offline | Kind::File => &[Button::TryAgain],
            Kind::Port => &[],
        }
    }

    fn heading(self) -> &'static str {
        match self {
            Kind::Name => words::FAIL_NAME_H,
            Kind::Offline => words::FAIL_OFFLINE_H,
            Kind::Connect => words::FAIL_CONNECT_H,
            Kind::Cut => words::FAIL_CUT_H,
            Kind::Handshake => words::FAIL_HANDSHAKE_H,
            Kind::Redirect => words::FAIL_REDIRECT_H,
            Kind::Unreadable => words::FAIL_UNREADABLE_H,
            Kind::Empty => words::FAIL_EMPTY_H,
            Kind::Port => words::FAIL_PORT_H,
            Kind::File => words::FAIL_FILE_H,
            Kind::Crash => words::FAIL_CRASH_H,
            Kind::Unknown => words::FAIL_UNKNOWN_H,
        }
    }

    fn happened(self) -> &'static str {
        match self {
            Kind::Name => words::FAIL_NAME_B,
            Kind::Offline => words::FAIL_OFFLINE_B,
            Kind::Connect => words::FAIL_CONNECT_B,
            Kind::Cut => words::FAIL_CUT_B,
            Kind::Handshake => words::FAIL_HANDSHAKE_B,
            Kind::Redirect => words::FAIL_REDIRECT_B,
            Kind::Unreadable => words::FAIL_UNREADABLE_B,
            Kind::Empty => words::FAIL_EMPTY_B,
            Kind::Port => words::FAIL_PORT_B,
            Kind::File => words::FAIL_FILE_B,
            Kind::Crash => words::FAIL_CRASH_B,
            Kind::Unknown => words::FAIL_UNKNOWN_B,
        }
    }

    fn to_try(self) -> &'static str {
        match self {
            Kind::Name => words::FAIL_NAME_T,
            Kind::Offline => words::FAIL_OFFLINE_T,
            Kind::Connect => words::FAIL_CONNECT_T,
            Kind::Cut => words::FAIL_CUT_T,
            Kind::Handshake => words::FAIL_HANDSHAKE_T,
            Kind::Redirect => words::FAIL_REDIRECT_T,
            Kind::Unreadable => words::FAIL_UNREADABLE_T,
            Kind::Empty => words::FAIL_EMPTY_T,
            Kind::Port => words::FAIL_PORT_T,
            Kind::File => words::FAIL_FILE_T,
            Kind::Crash => words::FAIL_CRASH_T,
            Kind::Unknown => words::FAIL_UNKNOWN_T,
        }
    }
}

/// A button of a page of ours, or of a warning.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Button {
    /// "Try again": asks for the same address again, as Reload does (NP3).
    TryAgain,
    /// "Report this site": opens the report in a new tab, and sends nothing (NR1).
    Report,
    /// "Details": opens and closes the engine's own words.
    Details,
}

impl Button {
    pub fn words(self) -> &'static str {
        match self {
            Button::TryAgain => words::FAIL_TRY,
            Button::Report => words::FAIL_REPORT,
            Button::Details => words::FAIL_DETAILS,
        }
    }
}

/// What the window knows when it shows the page.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    /// The host of the address that failed.
    pub host: String,
    /// The number of an answer that came with no page (NP6), for the page "empty".
    pub status: Option<u16>,
    /// The port, for the page "port".
    pub port: Option<u16>,
    /// What the engine said, in its own words.
    pub engine_said: Option<String>,
}

/// What a number means (section 5.3): four numbers have a meaning of their own, and every number
/// from 500 to 599 shares a fifth. Any other number is shown without one.
pub fn meaning(status: u16) -> Option<&'static str> {
    match status {
        403 => Some(words::MEAN_403),
        404 => Some(words::MEAN_404),
        410 => Some(words::MEAN_410),
        429 => Some(words::MEAN_429),
        500..=599 => Some(words::MEAN_5XX),
        _ => None,
    }
}

/// A page for one failure (NP2): four parts, in one order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Page {
    pub kind: Kind,
    /// Names the trouble and, where there is one, the host. It is also the tab's title (NA5).
    pub heading: String,
    /// What happened, in one or two sentences.
    pub happened: String,
    /// What to try, in one or two.
    pub to_try: String,
    /// The buttons, "Try again" first where it is offered. "Details" is last, and there only
    /// where the engine said something that is more than spaces (NP5).
    pub buttons: Vec<Button>,
    /// What stands behind "Details": the note, then the engine's words as one line, with each
    /// address in them shortened. Empty where there is no "Details".
    pub details: Vec<String>,
}

impl Page {
    /// The button that has the keyboard when the page appears (NK2): the first. On the one page
    /// that has no button of its own it is "Details" where the engine said something, and
    /// nothing, so that it is the page itself, where it did not.
    pub fn focus(&self) -> Option<Button> {
        self.buttons.first().copied()
    }

    /// Whether the page speaks of a report: its sentence of what to try says when to use the
    /// button. A page has the one exactly when it has the other (NP4).
    pub fn speaks_of_a_report(&self) -> bool {
        self.to_try.contains("report the site")
    }

    /// Every sentence of the page, for the description that a screen reader is given (NA2).
    pub fn description(&self) -> String {
        format!("{} {}", self.happened, self.to_try)
    }
}

/// The page for one failure.
pub fn page(kind: Kind, facts: &Facts) -> Page {
    let status = facts.status.map(|status| status.to_string());
    let port = facts.port.map(|port| port.to_string());
    let values = [
        ("host", facts.host.as_str()),
        ("status", status.as_deref().unwrap_or("")),
        ("port", port.as_deref().unwrap_or("")),
    ];
    let happened = if kind == Kind::Empty {
        match facts.status.and_then(meaning) {
            Some(means) => words::fill(
                words::FAIL_EMPTY_B_MEANS,
                &[("status", values[1].1), ("meaning", means)],
            ),
            None => words::fill(words::FAIL_EMPTY_B, &values),
        }
    } else {
        words::fill(kind.happened(), &values)
    };
    let said = facts
        .engine_said
        .as_deref()
        .map(engine_words)
        .filter(|said| !said.is_empty());
    let mut buttons = kind.buttons().to_vec();
    let mut details = Vec::new();
    if let Some(said) = said {
        buttons.push(Button::Details);
        details = vec![words::FAIL_DETAILS_NOTE.to_owned(), said];
    }
    Page {
        kind,
        heading: words::fill(kind.heading(), &values),
        happened,
        to_try: words::fill(kind.to_try(), &values),
        buttons,
        details,
    }
}

/// The members of `NetworkError` in `components/shared/net/lib.rs`, in the engine's order. This
/// is the left column of the table of section 5.4, and a test reads the engine's file and fails if
/// the two differ.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum EngineError {
    LoadCancelled,
    SslValidation,
    Crash,
    UnsupportedScheme,
    CorsGeneral,
    CrossOriginResponse,
    CorsCredentials,
    CorsAllowMethods,
    CorsAllowHeaders,
    CorsMethod,
    CorsAuthorization,
    CorsHeaders,
    ConnectionFailure,
    RedirectError,
    TooManyRedirects,
    TooManyInFlightKeepAliveRequests,
    InvalidMethod,
    ResourceLoadError,
    ContentSecurityPolicy,
    Nosniff,
    MimeType,
    SubresourceIntegrity,
    MixedContent,
    CacheError,
    InvalidPort,
    WebsocketConnectionFailure,
    LocalDirectoryError,
    PartialResponseToNonRangeRequestError,
    ProtocolHandlerSubstitutionError,
    BlobUrlStoreError,
    HttpError,
    DecompressionError,
    HandshakeCutOff,
    BrokenOff,
}

/// What an engine error becomes (section 5.4).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Becomes {
    /// No page: the next load shows one.
    NoPage,
    /// The warning of section 6, or the page that asks where NH6 says so.
    Warning,
    /// The line of section 4, with the kind of address; the tab stays on the page it was on.
    Line,
    Page(Kind),
}

impl EngineError {
    /// Every error, in the order of the engine's file.
    pub const ALL: [EngineError; 34] = [
        EngineError::LoadCancelled,
        EngineError::SslValidation,
        EngineError::Crash,
        EngineError::UnsupportedScheme,
        EngineError::CorsGeneral,
        EngineError::CrossOriginResponse,
        EngineError::CorsCredentials,
        EngineError::CorsAllowMethods,
        EngineError::CorsAllowHeaders,
        EngineError::CorsMethod,
        EngineError::CorsAuthorization,
        EngineError::CorsHeaders,
        EngineError::ConnectionFailure,
        EngineError::RedirectError,
        EngineError::TooManyRedirects,
        EngineError::TooManyInFlightKeepAliveRequests,
        EngineError::InvalidMethod,
        EngineError::ResourceLoadError,
        EngineError::ContentSecurityPolicy,
        EngineError::Nosniff,
        EngineError::MimeType,
        EngineError::SubresourceIntegrity,
        EngineError::MixedContent,
        EngineError::CacheError,
        EngineError::InvalidPort,
        EngineError::WebsocketConnectionFailure,
        EngineError::LocalDirectoryError,
        EngineError::PartialResponseToNonRangeRequestError,
        EngineError::ProtocolHandlerSubstitutionError,
        EngineError::BlobUrlStoreError,
        EngineError::HttpError,
        EngineError::DecompressionError,
        EngineError::HandshakeCutOff,
        EngineError::BrokenOff,
    ];

    /// The name of the member in the engine's file.
    pub fn name(self) -> &'static str {
        match self {
            EngineError::LoadCancelled => "LoadCancelled",
            EngineError::SslValidation => "SslValidation",
            EngineError::Crash => "Crash",
            EngineError::UnsupportedScheme => "UnsupportedScheme",
            EngineError::CorsGeneral => "CorsGeneral",
            EngineError::CrossOriginResponse => "CrossOriginResponse",
            EngineError::CorsCredentials => "CorsCredentials",
            EngineError::CorsAllowMethods => "CorsAllowMethods",
            EngineError::CorsAllowHeaders => "CorsAllowHeaders",
            EngineError::CorsMethod => "CorsMethod",
            EngineError::CorsAuthorization => "CorsAuthorization",
            EngineError::CorsHeaders => "CorsHeaders",
            EngineError::ConnectionFailure => "ConnectionFailure",
            EngineError::RedirectError => "RedirectError",
            EngineError::TooManyRedirects => "TooManyRedirects",
            EngineError::TooManyInFlightKeepAliveRequests => "TooManyInFlightKeepAliveRequests",
            EngineError::InvalidMethod => "InvalidMethod",
            EngineError::ResourceLoadError => "ResourceLoadError",
            EngineError::ContentSecurityPolicy => "ContentSecurityPolicy",
            EngineError::Nosniff => "Nosniff",
            EngineError::MimeType => "MimeType",
            EngineError::SubresourceIntegrity => "SubresourceIntegrity",
            EngineError::MixedContent => "MixedContent",
            EngineError::CacheError => "CacheError",
            EngineError::InvalidPort => "InvalidPort",
            EngineError::WebsocketConnectionFailure => "WebsocketConnectionFailure",
            EngineError::LocalDirectoryError => "LocalDirectoryError",
            EngineError::PartialResponseToNonRangeRequestError => {
                "PartialResponseToNonRangeRequestError"
            },
            EngineError::ProtocolHandlerSubstitutionError => "ProtocolHandlerSubstitutionError",
            EngineError::BlobUrlStoreError => "BlobURLStoreError",
            EngineError::HttpError => "HttpError",
            EngineError::DecompressionError => "DecompressionError",
            EngineError::HandshakeCutOff => "HandshakeCutOff",
            EngineError::BrokenOff => "BrokenOff",
        }
    }
}

/// NP7, section 5.4: what the engine's error becomes. `scheme` is the scheme of the address that
/// failed: a text and no kind (`ResourceLoadError`) is the page "file" for a `file:` address and
/// "unknown" for any other. Where a page would have to guess, the error becomes "unknown": that
/// a rule set by a page forbade the load is such a case, since the engine does not say whose
/// rule it was.
pub fn kind_from_engine(error: EngineError, scheme: &str) -> Becomes {
    match error {
        EngineError::LoadCancelled => Becomes::NoPage,
        EngineError::SslValidation => Becomes::Warning,
        EngineError::UnsupportedScheme => Becomes::Line,
        EngineError::Crash => Becomes::Page(Kind::Crash),
        EngineError::TooManyRedirects => Becomes::Page(Kind::Redirect),
        EngineError::Nosniff |
        EngineError::MimeType |
        EngineError::PartialResponseToNonRangeRequestError |
        EngineError::DecompressionError => Becomes::Page(Kind::Unreadable),
        EngineError::InvalidPort => Becomes::Page(Kind::Port),
        EngineError::HandshakeCutOff => Becomes::Page(Kind::Handshake),
        EngineError::ResourceLoadError if scheme == "file" => Becomes::Page(Kind::File),
        // `BrokenOff` comes after the answer has begun, so the tab keeps what arrived of its
        // document and shows no page of ours.
        // Twelve of these belong to a part of a page and not to the tab's own document, and
        // `RedirectError` and `LocalDirectoryError` look as if they had a page and have none.
        // `HttpError` is the engine's one error for a name that was not found, a refusal, a wait
        // that ran out and a connection that broke off, with the HTTP library's text and no
        // kind.
        _ => Becomes::Page(Kind::Unknown),
    }
}

/// The texts of `impl Debug for NetworkError` that are the same every time, in the engine's
/// order: the engine's page for an error of these members shows exactly this text as the reason.
/// The members that carry a text of their own (`ResourceLoadError`, `MimeType`, `HttpError`,
/// `BlobURLStoreError`, `WebsocketConnectionFailure`, `SslValidation`, `Crash`) are not here:
/// their page shows the text they carry, and for the first three it is the page's reason with
/// nothing before it. A test reads the engine's file and fails if this list and the file differ.
pub const ENGINE_TEXTS: [&str; 27] = [
    "Unsupported scheme",
    "CORS check failed",
    "Cross-origin response",
    "Cross-origin credentials check failed",
    "CORS ACAM check failed",
    "CORS ACAH check failed",
    "CORS method check failed",
    "CORS authorization check failed",
    "CORS headers check failed",
    "Request failed",
    "Redirect failed",
    "Too many redirects",
    "Too many in flight keep-alive requests",
    "Unexpected method",
    "Blocked by Content-Security-Policy",
    "Blocked by nosniff",
    "Subresource integrity validation failed",
    "Blocked as mixed content",
    "Couldn't find response in cache",
    "Request attempted on bad port",
    "Local directory access failed",
    "Load cancelled",
    "Refusing to provide partial response from earlier ranged request to API that did not make a range request",
    "Failed to parse substituted protocol handler url",
    "Decompression error",
    "Connection cut off while encryption was being set up",
    "The answer broke off",
];

/// What the engine gives as the reason of a `MimeType` error: the one place that makes one
/// (`components/net/fetch/methods.rs`), with a text of its own.
const MIME_TYPE_TEXT: &str = "Blocked by MIME type";

/// The engine's text for `HandshakeCutOff`, the last but one of [`ENGINE_TEXTS`].
const CUT_OFF_TEXT: &str = ENGINE_TEXTS[ENGINE_TEXTS.len() - 2];

/// NP7, section 5.4, from what the engine's page says and no more: the page kind for the reason
/// that the engine's page for a load that failed gives, for an address with `scheme`.
///
/// The engine says the kind only for these: too many redirects, an answer that cannot be read
/// (`nosniff`, a wrong type of file, a partial answer, a decompression that failed), a port that
/// browsers do not connect to, a connection cut off twice while encryption was being set up,
/// and, for a `file:` address, any text that the engine makes up for
/// itself (`ResourceLoadError`). It reports a name that was not found, a refused connection, a
/// wait that ran out and a connection that broke off all as one `HttpError` text with no kind,
/// so each of those is [`Kind::Unknown`]: a page that guessed would say something that may not be
/// so (NV3).
pub fn kind_from_words(reason: &str, scheme: &str) -> Kind {
    let reason = reason.trim();
    match reason {
        "Too many redirects" => Kind::Redirect,
        "Blocked by nosniff" |
        MIME_TYPE_TEXT |
        "Refusing to provide partial response from earlier ranged request to API that did not make a range request" |
        "Decompression error" => Kind::Unreadable,
        "Request attempted on bad port" => Kind::Port,
        CUT_OFF_TEXT => Kind::Handshake,
        _ if scheme.eq_ignore_ascii_case("file") && !ENGINE_TEXTS.contains(&reason) => Kind::File,
        _ => Kind::Unknown,
    }
}

/// The port that an address names, for the page "port": the number after the host, if there is
/// one that is not the scheme's own.
pub fn port_of(address: &str) -> Option<u16> {
    url::Url::parse(address.trim()).ok()?.port()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example() -> Facts {
        Facts {
            host: "example.org".to_owned(),
            status: Some(404),
            port: Some(25),
            engine_said: None,
        }
    }

    /// The table of section 5.2: the heading, what happened, what to try and the buttons of
    /// each kind, for `example.org`, the number 404 and the port 25.
    #[test]
    fn the_twelve_pages_of_section_5_2() {
        use Button::{Report, TryAgain};
        let table: [(Kind, &str, &str, &str, &[Button]); 12] = [
            (
                Kind::Name,
                "example.org could not be found",
                "The name example.org could not be looked up. It may be misspelt, or this computer may have no connection.",
                "Check the address for typing mistakes, and check that this computer is connected to a network. If the site opens in another browser on this computer, report the site.",
                &[TryAgain, Report],
            ),
            (
                Kind::Offline,
                "This computer is not connected to a network",
                "No network was found, so nothing could be loaded.",
                "Connect to a network, then try again.",
                &[TryAgain],
            ),
            (
                Kind::Connect,
                "example.org did not answer",
                "This browser asked example.org for the page and got no answer. The site may be down, or something on the network may be in the way.",
                "Try again in a little while. If the site opens in another browser on this computer, report the site.",
                &[TryAgain, Report],
            ),
            (
                Kind::Cut,
                "The connection to example.org broke off",
                "The connection ended before the page had arrived.",
                "Try again. If it keeps happening here and not in another browser, report the site.",
                &[TryAgain, Report],
            ),
            (
                Kind::Handshake,
                "The connection to example.org was cut off",
                "The connection was cut off while encryption was being set up.",
                "Try again. If it keeps happening here and not in another browser, report the site.",
                &[TryAgain, Report],
            ),
            (
                Kind::Redirect,
                "example.org kept sending this browser elsewhere",
                "The site answered each request by pointing to another address, and never with a page. That is usually a fault of the site.",
                "Try again later. If it keeps happening here and not in another browser, report the site.",
                &[TryAgain, Report],
            ),
            (
                Kind::Unreadable,
                "The answer from example.org could not be read",
                "The site answered, but not in a form that this browser understands. The fault may be this browser's.",
                "If the page opens in another browser, report the site.",
                &[TryAgain, Report],
            ),
            (
                Kind::Empty,
                "example.org answered with an error and no page",
                "The site's answer was the number 404, which means that there is no page at this address, and it sent nothing to show.",
                "Check the address. If the page opens in another browser, report the site: some sites turn away browsers they do not know.",
                &[TryAgain, Report],
            ),
            (
                Kind::Port,
                "This address cannot be opened",
                "The address has :25 after the name of the site. That is a port number which browsers do not connect to, because it is used for other things than web pages.",
                "Check the address.",
                &[],
            ),
            (
                Kind::File,
                "This file could not be opened",
                "There is no file with this name in this folder, or this browser is not allowed to read it.",
                "Check the name of the file and of the folder.",
                &[TryAgain],
            ),
            (
                Kind::Crash,
                "This page stopped working",
                "The part of the browser that was showing this page has stopped. The fault is this browser's.",
                "Try again. If it happens again on this page, report the site.",
                &[TryAgain, Report],
            ),
            (
                Kind::Unknown,
                "This page could not be loaded",
                "This browser could not tell why.",
                "Check the address, and check that this computer is connected to a network. Then try again. If it keeps happening here and not in another browser, report the site.",
                &[TryAgain, Report],
            ),
        ];
        for (kind, heading, happened, to_try, buttons) in table {
            let page = page(kind, &example());
            assert_eq!(page.heading, heading, "{kind:?}");
            assert_eq!(page.happened, happened, "{kind:?}");
            assert_eq!(page.to_try, to_try, "{kind:?}");
            assert_eq!(page.buttons, buttons, "{kind:?}");
            assert!(page.details.is_empty(), "{kind:?}");
        }
        assert_eq!(table.map(|row| row.0), Kind::ALL);
    }

    #[test]
    fn a_page_speaks_of_a_report_exactly_where_it_has_the_button() {
        for kind in Kind::ALL {
            let page = page(kind, &example());
            assert_eq!(
                page.speaks_of_a_report(),
                page.buttons.contains(&Button::Report),
                "{kind:?}"
            );
            // "Try again" is first, where it is offered, and it is where focus is (NK2).
            if page.buttons.contains(&Button::TryAgain) {
                assert_eq!(page.buttons[0], Button::TryAgain);
                assert_eq!(page.focus(), Some(Button::TryAgain));
            }
            // Three pages are not about a site; nine are (NP4).
        }
        let with_report = Kind::ALL
            .into_iter()
            .filter(|kind| kind.buttons().contains(&Button::Report))
            .count();
        assert_eq!(with_report, 9);
        assert!(!Kind::Offline.buttons().contains(&Button::Report));
        assert!(!Kind::Port.buttons().contains(&Button::Report));
        assert!(!Kind::File.buttons().contains(&Button::Report));
    }

    #[test]
    fn the_engines_words_are_behind_details_and_nowhere_else() {
        let mut facts = example();
        facts.engine_said = Some("Decompression error".to_owned());
        let shown = page(Kind::Unreadable, &facts);
        assert_eq!(
            shown.buttons,
            [Button::TryAgain, Button::Report, Button::Details]
        );
        assert_eq!(
            shown.details,
            [
                "What the browser's engine reported, in its own words:",
                "Decompression error"
            ]
        );
        for part in [&shown.heading, &shown.happened, &shown.to_try] {
            assert!(!part.contains("Decompression"), "{part}");
        }
        // Words that are nothing but spaces bring no "Details".
        facts.engine_said = Some("  \n ".to_owned());
        assert!(!page_has_details(Kind::Unreadable, &facts));
        facts.engine_said = None;
        assert!(!page_has_details(Kind::Unreadable, &facts));
        // An address in them is shortened, and they are one line.
        facts.engine_said = Some("failed\nhttps://u:p@a.example/x?k=v#f".to_owned());
        assert_eq!(
            page(Kind::Unknown, &facts).details[1],
            "failed https://a.example/x"
        );
    }

    fn page_has_details(kind: Kind, facts: &Facts) -> bool {
        page(kind, facts).buttons.contains(&Button::Details)
    }

    #[test]
    fn focus_is_on_the_first_button_and_on_the_page_where_there_is_none() {
        let mut facts = example();
        assert_eq!(page(Kind::Port, &facts).focus(), None);
        facts.engine_said = Some("Invalid port".to_owned());
        // On the one page that has no button of its own it is "Details" where the engine said
        // something.
        assert_eq!(page(Kind::Port, &facts).focus(), Some(Button::Details));
        assert_eq!(page(Kind::Unknown, &facts).focus(), Some(Button::TryAgain));
    }

    /// The table of section 5.3, and every number from 100 to 699.
    #[test]
    fn what_a_number_means() {
        let table = [
            (
                403,
                "that the site will not show this page to this browser or to you",
            ),
            (404, "that there is no page at this address"),
            (410, "that the page has been taken away"),
            (429, "that the site was asked too often"),
            (500, "that something went wrong on the site's side"),
            (503, "that something went wrong on the site's side"),
        ];
        for (status, means) in table {
            assert_eq!(meaning(status), Some(means), "{status}");
        }
        for status in 100..700u16 {
            let has = matches!(status, 403 | 404 | 410 | 429 | 500..=599);
            assert_eq!(meaning(status).is_some(), has, "{status}");
        }
        let said = |status| {
            page(
                Kind::Empty,
                &Facts {
                    host: "example.org".to_owned(),
                    status: Some(status),
                    ..Facts::default()
                },
            )
            .happened
        };
        assert_eq!(
            said(503),
            "The site's answer was the number 503, which means that something went wrong on the \
             site's side, and it sent nothing to show."
        );
        // Any other number is shown without a meaning.
        assert_eq!(
            said(418),
            "The site's answer was the number 418, and it sent nothing to show."
        );
    }

    /// The engine's own list, member for member.
    #[test]
    fn the_table_of_engine_errors_is_the_engines_list() {
        let source = include_str!("../../../../components/shared/net/lib.rs");
        let start = source
            .find("pub enum NetworkError {")
            .expect("the engine's list of errors");
        let body = &source[start..];
        let body = &body[..body.find("\n}").expect("the end of the list")];
        let members: Vec<&str> = body
            .lines()
            .skip(1)
            .filter(|line| line.starts_with("    ") && !line.starts_with("     "))
            .map(str::trim)
            .filter(|line| line.starts_with(|c: char| c.is_ascii_uppercase()))
            .map(|line| {
                line.split(|c: char| !c.is_ascii_alphanumeric())
                    .next()
                    .unwrap_or_default()
            })
            .collect();
        let ours: Vec<&str> = EngineError::ALL.iter().map(|error| error.name()).collect();
        assert_eq!(ours, members);
    }

    #[test]
    fn what_each_engine_error_becomes() {
        use EngineError::*;
        let table = [
            (LoadCancelled, Becomes::NoPage),
            (SslValidation, Becomes::Warning),
            (Crash, Becomes::Page(Kind::Crash)),
            (UnsupportedScheme, Becomes::Line),
            (CorsGeneral, Becomes::Page(Kind::Unknown)),
            (CrossOriginResponse, Becomes::Page(Kind::Unknown)),
            (CorsCredentials, Becomes::Page(Kind::Unknown)),
            (CorsAllowMethods, Becomes::Page(Kind::Unknown)),
            (CorsAllowHeaders, Becomes::Page(Kind::Unknown)),
            (CorsMethod, Becomes::Page(Kind::Unknown)),
            (CorsAuthorization, Becomes::Page(Kind::Unknown)),
            (CorsHeaders, Becomes::Page(Kind::Unknown)),
            (ConnectionFailure, Becomes::Page(Kind::Unknown)),
            (RedirectError, Becomes::Page(Kind::Unknown)),
            (TooManyRedirects, Becomes::Page(Kind::Redirect)),
            (
                TooManyInFlightKeepAliveRequests,
                Becomes::Page(Kind::Unknown),
            ),
            (InvalidMethod, Becomes::Page(Kind::Unknown)),
            (ResourceLoadError, Becomes::Page(Kind::Unknown)),
            (ContentSecurityPolicy, Becomes::Page(Kind::Unknown)),
            (Nosniff, Becomes::Page(Kind::Unreadable)),
            (MimeType, Becomes::Page(Kind::Unreadable)),
            (SubresourceIntegrity, Becomes::Page(Kind::Unknown)),
            (MixedContent, Becomes::Page(Kind::Unknown)),
            (CacheError, Becomes::Page(Kind::Unknown)),
            (InvalidPort, Becomes::Page(Kind::Port)),
            (WebsocketConnectionFailure, Becomes::Page(Kind::Unknown)),
            (LocalDirectoryError, Becomes::Page(Kind::Unknown)),
            (
                PartialResponseToNonRangeRequestError,
                Becomes::Page(Kind::Unreadable),
            ),
            (
                ProtocolHandlerSubstitutionError,
                Becomes::Page(Kind::Unknown),
            ),
            (BlobUrlStoreError, Becomes::Page(Kind::Unknown)),
            (HttpError, Becomes::Page(Kind::Unknown)),
            (DecompressionError, Becomes::Page(Kind::Unreadable)),
            (HandshakeCutOff, Becomes::Page(Kind::Handshake)),
            (BrokenOff, Becomes::Page(Kind::Unknown)),
        ];
        assert_eq!(table.map(|row| row.0), EngineError::ALL);
        for (error, becomes) in table {
            assert_eq!(kind_from_engine(error, "https"), becomes, "{error:?}");
        }
        // A text and no kind is the page "file" for a `file:` address only.
        assert_eq!(
            kind_from_engine(ResourceLoadError, "file"),
            Becomes::Page(Kind::File)
        );
        assert_eq!(
            kind_from_engine(ResourceLoadError, "https"),
            Becomes::Page(Kind::Unknown)
        );
    }

    #[test]
    fn only_what_the_engine_can_say_is_shipped_under_its_words() {
        // The pages that the engine's errors can become today (NV3).
        for error in EngineError::ALL {
            for scheme in ["https", "file"] {
                if let Becomes::Page(kind) = kind_from_engine(error, scheme) {
                    assert!(kind.is_reported_by_engine(), "{error:?} -> {kind:?}");
                }
            }
        }
        let waiting: Vec<Kind> = Kind::ALL
            .into_iter()
            .filter(|kind| !kind.is_reported_by_engine())
            .collect();
        assert_eq!(
            waiting,
            [
                Kind::Name,
                Kind::Offline,
                Kind::Connect,
                Kind::Cut,
                Kind::Empty
            ]
        );
    }

    /// The texts that the engine's page can show as the reason, read from the engine's file, so
    /// that a text that is changed there, or a member added, fails here.
    #[test]
    fn the_engines_own_texts_are_those_of_its_file() {
        let source = include_str!("../../../../components/shared/net/lib.rs");
        let start = source
            .find("impl fmt::Debug for NetworkError {")
            .expect("the engine's Debug for its errors");
        let body = &source[start..];
        let body = &body[..body.find("\n}\n").expect("the end of the impl")];
        // The text of every `write!` that has no `{}` in it, in the order of the file.
        let found: Vec<&str> = body
            .split('"')
            .skip(1)
            .step_by(2)
            .filter(|text| !text.contains('{'))
            .collect();
        assert_eq!(found, ENGINE_TEXTS);
        // The one `MimeType` text of its own.
        let fetch = include_str!("../../../../components/net/fetch/methods.rs");
        assert!(fetch.contains(&format!(
            "NetworkError::MimeType(\"{MIME_TYPE_TEXT}\".into())"
        )));
    }

    /// Section 5.4: the engine's own words, and the page that they make.
    #[test]
    fn the_kind_from_the_engines_words() {
        let partial = "Refusing to provide partial response from earlier ranged request to API that did not make a range request";
        let table = [
            ("Too many redirects", "https", Kind::Redirect),
            ("Blocked by nosniff", "https", Kind::Unreadable),
            ("Blocked by MIME type", "https", Kind::Unreadable),
            (partial, "https", Kind::Unreadable),
            ("Decompression error", "http", Kind::Unreadable),
            ("Request attempted on bad port", "http", Kind::Port),
            (
                "Connection cut off while encryption was being set up",
                "https",
                Kind::Handshake,
            ),
            ("Opening file failed", "file", Kind::File),
            ("Unable to access directory: denied", "file", Kind::File),
            // The one error of a name that was not found, a refusal and the rest: no kind.
            ("error trying to connect: dns error", "https", Kind::Unknown),
            ("error sending request for url", "http", Kind::Unknown),
            ("Opening file failed", "https", Kind::Unknown),
            ("Local directory access failed", "file", Kind::Unknown),
            ("Request failed", "file", Kind::Unknown),
            ("", "https", Kind::Unknown),
        ];
        for (reason, scheme, kind) in table {
            assert_eq!(kind_from_words(reason, scheme), kind, "{reason} ({scheme})");
        }
        // Every other text of the engine's own is "unknown" on any scheme.
        let known = [
            "Too many redirects",
            "Blocked by nosniff",
            "Decompression error",
            "Request attempted on bad port",
            CUT_OFF_TEXT,
        ];
        for text in ENGINE_TEXTS {
            if known.contains(&text) || text.starts_with("Refusing") {
                continue;
            }
            for scheme in ["https", "file"] {
                assert_eq!(kind_from_words(text, scheme), Kind::Unknown, "{text}");
            }
        }
    }

    #[test]
    fn the_port_of_an_address() {
        assert_eq!(port_of("http://example.org:25/"), Some(25));
        assert_eq!(port_of(" http://127.0.0.1:8080/a "), Some(8080));
        assert_eq!(port_of("http://example.org/"), None);
        assert_eq!(port_of("https://example.org:443/"), None);
        assert_eq!(port_of("not an address"), None);
    }
}
