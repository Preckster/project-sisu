// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rules that the first process applies to what a content process asks the network for: the
//! cookies of an address, a `file:` resource, and the messages that only the first process sends.
//!
//! `check` has no wildcard arm: a new kind of message in `CoreResourceMsg` does not compile here
//! until someone has said which of the three it is. The table of
//! `docs/design/process-broker.md` is this match.

use std::sync::Arc;

use net_traits::request::{Origin, RequestBuilder, RequestMode};
use net_traits::{
    CookieSource, CoreResourceMsg, FetchChannels, FetchResponseMsg, NetworkError,
    ResourceFetchTiming, ResourceTimingType,
};
use servo_base::generic_channel::{GenericCallback, SendError};
use servo_url::{ImmutableOrigin, ServoUrl};

use crate::Refused;
use crate::record::ProcessRecord;

/// The channel's name in the log.
pub const CHANNEL: &str = "resource";

/// **Check 1, cookies.** A process may ask for, set and listen to the cookies of an address only
/// if it holds the address's site, and only as a script does: never as the network's own HTTP
/// API. (`DeleteCookie` is not among them: see [`check`].)
fn cookies_of(
    record: &ProcessRecord,
    message: &'static str,
    url: &ServoUrl,
) -> Result<(), Refused> {
    if record.holds_site_of_url(url) {
        return Ok(());
    }
    Err(Refused::new(
        message,
        format!(
            "it asked for the cookies of {url}, whose site it does not hold (it holds {:?})",
            record.sites()
        ),
    ))
}

/// **Check 1, the source.** The source of a cookie message is the sender's to say. `HTTP` is what
/// the network uses for cookies it reads from and writes to headers, and it is the only source
/// that sees and sets `HttpOnly` cookies. A page's script has no need of them, so a content
/// process may not use it, even for a site that it holds.
fn cookie_source(
    message: &'static str,
    url: &ServoUrl,
    source: &CookieSource,
) -> Result<(), Refused> {
    match source {
        CookieSource::NonHTTP => Ok(()),
        CookieSource::HTTP => Err(Refused::new(
            message,
            format!(
                "it used the HTTP source for the cookies of {url}, which is the only one that reads and sets HttpOnly cookies"
            ),
        )),
    }
}

/// Both parts of check 1, for a message that has a source.
fn cookies_with_source(
    record: &ProcessRecord,
    message: &'static str,
    url: &ServoUrl,
    source: &CookieSource,
) -> Result<(), Refused> {
    cookies_of(record, message, url)?;
    cookie_source(message, url, source)
}

/// **Check 4, `file:`.** A request for a `file:` address is passed on only for a process that
/// holds a `file:` page.
fn file_request(
    record: &ProcessRecord,
    message: &'static str,
    url: &ServoUrl,
) -> Result<(), Refused> {
    if url.scheme() != "file" || record.holds_file_page() {
        return Ok(());
    }
    Err(Refused::new(
        message,
        format!("it asked for {url}, and it holds no file: page"),
    ))
}

/// **Check 7, on whose behalf.** A request is made *for* an origin, which the network uses for the
/// `Origin` header, for the checks of CORS (an answer that a server allows to one origin is
/// readable by a process that says it is that origin) and for whether the request is same-site.
/// It does **not** choose the cookies: the network attaches the cookies of the request's *URL*
/// (section 3 of `docs/design/process-broker.md` says what that leaves open). A process may make
/// a request for an origin only if it holds that origin's site: the origin of the request, and
/// the origin of the client that the request names. A request whose origin is its client's must
/// name a client, and a client's own origin must be an origin: the network panics on either
/// otherwise.
fn made_for_a_held_origin(
    record: &ProcessRecord,
    message: &'static str,
    builder: &RequestBuilder,
) -> Result<(), Refused> {
    if matches!(builder.origin, Origin::Client) && builder.client.is_none() {
        return Err(Refused::new(
            message,
            "it made a request whose origin is that of its client, and named no client".to_owned(),
        ));
    }
    // The origin of a client is never "the client's": it is the origin of the settings object
    // (`Origin::Origin`, opaque or not). The network panics on a request whose client says
    // `Origin::Client` (`do_settings_prohibit_mixed_security_contexts`), whatever the request's
    // own origin is, so this is refused for both.
    if let Some(client) = &builder.client &&
        matches!(client.origin, Origin::Client)
    {
        return Err(Refused::new(
            message,
            "it made a request whose client has the origin \"client\", which no client has"
                .to_owned(),
        ));
    }
    let named = [
        Some(&builder.origin),
        builder.client.as_ref().map(|client| &client.origin),
    ];
    for origin in named.into_iter().flatten() {
        let Origin::Origin(origin) = origin else {
            continue;
        };
        if !record.holds_site_of_origin(origin) {
            return Err(Refused::new(
                message,
                format!(
                    "it made a request for {}, an origin whose site it does not hold (it holds {:?})",
                    origin.ascii_serialization(),
                    record.sites()
                ),
            ));
        }
    }
    Ok(())
}

/// **Check 8, navigation.** A request that loads a page into the process is for a page that the
/// first process put there, or that a redirect from one led to ([`observe_navigation`]).
fn navigation_to_a_held_site(
    record: &ProcessRecord,
    message: &'static str,
    builder: &RequestBuilder,
) -> Result<(), Refused> {
    let url = builder.url.url();
    if builder.mode != RequestMode::Navigate || record.holds_site_of_url(&url) {
        return Ok(());
    }
    Err(Refused::new(
        message,
        format!(
            "it navigated to {url}, a page that the first process did not put in it (it holds {:?})",
            record.sites()
        ),
    ))
}

/// **Check 9, the mediator.** A service worker's manager tells the network that it answers the
/// requests of an origin (`NetworkMediator`); the network then hands it those requests. A process
/// may name only an origin whose site it holds, or it would be sent another site's requests.
fn mediator_for_a_held_origin(
    record: &ProcessRecord,
    message: &'static str,
    origin: &ImmutableOrigin,
) -> Result<(), Refused> {
    if record.holds_site_of_origin(origin) {
        return Ok(());
    }
    Err(Refused::new(
        message,
        format!(
            "it asked to answer the requests of {}, an origin whose site it does not hold (it holds {:?})",
            origin.ascii_serialization(),
            record.sites()
        ),
    ))
}

/// Everything that is checked of a request.
fn request_rules(
    record: &ProcessRecord,
    message: &'static str,
    builder: &RequestBuilder,
) -> Result<(), Refused> {
    file_request(record, message, &builder.url.url())?;
    made_for_a_held_origin(record, message, builder)?;
    navigation_to_a_held_site(record, message, builder)
}

/// **Check 6, what is not a content process's to send.** The message is the first process's own.
fn first_process_only(message: &'static str) -> Result<(), Refused> {
    Err(Refused::new(
        message,
        "only the first process sends this message".to_owned(),
    ))
}

/// Whether `record`'s process may send `message`.
pub fn check(record: &ProcessRecord, message: &CoreResourceMsg) -> Result<(), Refused> {
    match message {
        // Requests. The address, the origin and the mode of a request are the content process's
        // to say. A `file:` address is the page's own only when the page is a `file:` page, the
        // origin must be one the process holds, and a navigation must be to one of its pages.
        CoreResourceMsg::Fetch(builder, _) => request_rules(record, "Fetch", builder),
        CoreResourceMsg::FetchRedirect(builder, ..) => {
            request_rules(record, "FetchRedirect", builder)
        },

        // Cookies by address.
        CoreResourceMsg::SetCookieForUrl(url, _, source, _) => {
            cookies_with_source(record, "SetCookieForUrl", url, source)
        },
        CoreResourceMsg::SetCookiesForUrl(url, _, source) => {
            cookies_with_source(record, "SetCookiesForUrl", url, source)
        },
        CoreResourceMsg::SetCookieForUrlAsync(_, url, _, source) => {
            cookies_with_source(record, "SetCookieForUrlAsync", url, source)
        },
        CoreResourceMsg::GetCookieStringForUrl(url, _, source) => {
            cookies_with_source(record, "GetCookieStringForUrl", url, source)
        },
        CoreResourceMsg::GetCookiesForUrl(url, _, source) => {
            cookies_with_source(record, "GetCookiesForUrl", url, source)
        },
        CoreResourceMsg::GetCookieDataForUrlAsync(_, url, _) => {
            cookies_of(record, "GetCookieDataForUrlAsync", url)
        },
        CoreResourceMsg::GetAllCookieDataForUrlAsync(_, url, _) => {
            cookies_of(record, "GetAllCookieDataForUrlAsync", url)
        },
        CoreResourceMsg::NewCookieListener(_, _, url) => {
            cookies_of(record, "NewCookieListener", url)
        },

        // The origin that a service worker's manager answers the requests of.
        CoreResourceMsg::NetworkMediator(_, origin) => {
            mediator_for_a_held_origin(record, "NetworkMediator", origin)
        },

        // Not a content process's to send: the embedder's and the first process's own.
        // `DeleteCookie` is here although it names an address: it has no source, and the network
        // deletes the cookie of that name whatever it is, an `HttpOnly` one too, after which a
        // script's own set of the same name takes its place (session fixation). Only WebDriver
        // sends it (follow-up F16).
        CoreResourceMsg::DeleteCookie(..) => first_process_only("DeleteCookie"),
        CoreResourceMsg::EmbedderGetCookiesForUrl(..) => {
            first_process_only("EmbedderGetCookiesForUrl")
        },
        CoreResourceMsg::EmbedderSetCookieForUrl(..) => {
            first_process_only("EmbedderSetCookieForUrl")
        },
        CoreResourceMsg::EmbedderClearCookies(_) => first_process_only("EmbedderClearCookies"),
        CoreResourceMsg::EmbedderClearSessionCookies(_) => {
            first_process_only("EmbedderClearSessionCookies")
        },
        CoreResourceMsg::DeleteCookiesForSites(..) => first_process_only("DeleteCookiesForSites"),
        CoreResourceMsg::DeleteCookies(..) => first_process_only("DeleteCookies"),
        CoreResourceMsg::DeleteSessionCookies(_) => first_process_only("DeleteSessionCookies"),
        CoreResourceMsg::ListCookies(_) => first_process_only("ListCookies"),
        CoreResourceMsg::GetCacheEntries(_) => first_process_only("GetCacheEntries"),
        CoreResourceMsg::ClearCache(_) => first_process_only("ClearCache"),
        CoreResourceMsg::StoreCacheToDisk(_) => first_process_only("StoreCacheToDisk"),
        CoreResourceMsg::CollectMemoryReport(_) => first_process_only("CollectMemoryReport"),
        CoreResourceMsg::Exit(_) => first_process_only("Exit"),

        // Not checked. Each of these names what it is about by an identifier that the process was
        // given (a request, a listener, a history state, a pipeline, a file or a blob token) and
        // not by an address or an origin. The table says why, and what is left to do.
        CoreResourceMsg::Cancel(_) |
        CoreResourceMsg::SetResponseBackpressure(..) |
        CoreResourceMsg::RemoveCookieListener(_) |
        CoreResourceMsg::GetHistoryState(..) |
        CoreResourceMsg::SetHistoryState(..) |
        CoreResourceMsg::RemoveHistoryStates(_) |
        CoreResourceMsg::ToFileManager(_) |
        CoreResourceMsg::TotalSizeOfInFlightKeepAliveRecords(..) |
        CoreResourceMsg::RevokeTokenForFile(_) |
        CoreResourceMsg::RefreshTokenForFile(_) => Ok(()),
    }
}

/// Answer a message that was not passed on, so that what waits for the answer does not wait for
/// ever: a request gets a network error, a cookie question gets an empty answer. What has no one
/// waiting is dropped, and a reply channel in it closes.
pub fn answer_refusal(message: CoreResourceMsg, reason: &str) {
    match message {
        CoreResourceMsg::Fetch(request, FetchChannels::ResponseMsg(callback)) => {
            let error = NetworkError::ResourceLoadError(format!("refused by the broker: {reason}"));
            let _ = callback.send(FetchResponseMsg::ProcessResponse(
                request.id,
                Err(error.clone()),
            ));
            let _ = callback.send(FetchResponseMsg::ProcessResponseEOF(
                request.id,
                Err(error),
                ResourceFetchTiming::new(ResourceTimingType::Error),
            ));
        },
        CoreResourceMsg::FetchRedirect(request, _, callback) => {
            let error = NetworkError::ResourceLoadError(format!("refused by the broker: {reason}"));
            let _ = callback.send(FetchResponseMsg::ProcessResponse(
                request.id,
                Err(error.clone()),
            ));
            let _ = callback.send(FetchResponseMsg::ProcessResponseEOF(
                request.id,
                Err(error),
                ResourceFetchTiming::new(ResourceTimingType::Error),
            ));
        },
        CoreResourceMsg::GetCookieStringForUrl(_, reply, _) => {
            let _ = reply.send(None);
        },
        CoreResourceMsg::GetCookiesForUrl(_, reply, _) => {
            let _ = reply.send(Vec::new());
        },
        CoreResourceMsg::SetCookieForUrl(_, _, _, Some(reply)) => {
            let _ = reply.send(());
        },
        _ => {},
    }
}

/// A navigation that is passed on is watched, for what the network says it led to. A page is
/// fetched by the process that is to run it, and a redirect can lead to another site: the answer
/// says where (`final_url`, and for a redirect that the process follows itself, `location_url`),
/// and the process holds that site from the moment the answer is on its way. The network is where
/// this is read, not the process: a process that says it was sent somewhere has not been.
fn observe_navigation(record: &Arc<ProcessRecord>, message: CoreResourceMsg) -> CoreResourceMsg {
    match message {
        CoreResourceMsg::Fetch(builder, FetchChannels::ResponseMsg(callback))
            if builder.mode == RequestMode::Navigate =>
        {
            let record = Arc::clone(record);
            let target = callback.clone();
            let observing =
                GenericCallback::new(move |received: Result<FetchResponseMsg, SendError>| {
                    let Ok(response) = received else {
                        return;
                    };
                    if let FetchResponseMsg::ProcessResponse(_, Ok(metadata)) = &response {
                        let metadata = metadata.metadata();
                        record.hold_url(&metadata.final_url);
                        if let Some(Ok(location)) = &metadata.location_url {
                            record.hold_url(location);
                        }
                    }
                    let _ = target.send(response);
                })
                .unwrap_or(callback);
            CoreResourceMsg::Fetch(builder, FetchChannels::ResponseMsg(observing))
        },
        other => other,
    }
}

/// Check `message` and pass it on, or refuse it, record the refusal and answer it.
pub fn rule(record: &Arc<ProcessRecord>, message: CoreResourceMsg) -> Option<CoreResourceMsg> {
    match check(record, &message) {
        Ok(()) => Some(observe_navigation(record, message)),
        Err(refused) => {
            record.refuse(CHANNEL, refused.message, refused.reason.clone());
            answer_refusal(message, &refused.reason);
            None
        },
    }
}
