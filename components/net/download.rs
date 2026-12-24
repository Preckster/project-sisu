// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Downloads: a navigation of a tab whose answer is a file, not a page.
//!
//! The page that a tab shows is made from the answer of a navigation request. When that answer
//! is an attachment, or a type that the engine cannot show, the document must not be replaced:
//! the answer is handed to the embedder instead (`NetToEmbedderMsg::Download`), chunk by chunk,
//! and the navigation is ended as an answer with no content, which leaves the tab on its page.
//!
//! This is the whole of the engine's part. The embedder decides where the file goes and what
//! the person is shown; it stops the transfer by dropping the [`Download`].

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, Sender, channel};

use bytes::Bytes;
use content_security_policy as csp;
use content_security_policy::Destination;
use embedder_traits::GenericEmbedderProxy;
use http::header::{
    ACCEPT_RANGES, CONTENT_DISPOSITION, CONTENT_ENCODING, CONTENT_LENGTH, CONTENT_TYPE, ETAG,
    LAST_MODIFIED,
};
use http::{HeaderMap, StatusCode};
use net_traits::FetchTaskTarget;
use net_traits::http_status::HttpStatus;
use net_traits::request::{Request, RequestMode};
use net_traits::response::Response;

use crate::embedder::NetToEmbedderMsg;
use crate::fetch::methods::CancellationListener;

/// What the answer said about the file, before its first byte.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct DownloadHead {
    /// The address that the answer came from, after redirects.
    pub url: String,
    /// The address that the request was first made to.
    pub requested_url: String,
    /// The method of the request. A `POST` cannot be asked for again.
    pub method: String,
    /// The `Content-Disposition` header, as it was sent.
    pub content_disposition: Option<String>,
    /// The `Content-Type` header, as it was sent.
    pub content_type: Option<String>,
    /// The number of bytes that will arrive, if the server said and nothing is decoded on the
    /// way (a file with a `Content-Encoding` has no known length).
    pub length: Option<u64>,
    /// Whether the server said that it takes ranges (`Accept-Ranges: bytes`).
    pub accepts_ranges: bool,
    /// `ETag` and `Last-Modified`, the validators that a later request for the rest needs.
    pub etag: Option<String>,
    pub last_modified: Option<String>,
    /// The page that the request was made from, if it said.
    pub referrer: Option<String>,
}

/// What reaches the embedder after the head, in order.
#[derive(Debug)]
pub enum DownloadEvent {
    /// The first thing a file that the embedder asked for itself says (`NetworkManager`'s
    /// `fetch_download`): what the answer was, and its status. A file from a navigation has its
    /// head already, in [`Download::head`], and never sends this.
    Answer(DownloadHead, u16),
    Chunk(Bytes),
    /// The whole file has arrived.
    Done,
    /// The transfer ended before the end of the file.
    Failed(String),
}

/// A file that arrives. Dropping it stops the transfer.
#[derive(Debug)]
pub struct Download {
    pub head: DownloadHead,
    pub events: Receiver<DownloadEvent>,
    cancellation: Arc<CancellationListener>,
}

impl Drop for Download {
    /// At once, and not at the next chunk, which a server may never send.
    fn drop(&mut self) {
        self.cancellation.cancel();
    }
}

/// Whether a type of content is one that the engine shows as a page or a part of one.
fn is_shown(content_type: &str) -> bool {
    let essence = content_type
        .split(';')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    essence.starts_with("text/") ||
        essence.starts_with("image/") ||
        essence.starts_with("audio/") ||
        essence.starts_with("video/") ||
        essence.ends_with("+xml") ||
        essence.ends_with("+json") ||
        matches!(
            essence.as_str(),
            "application/json" |
                "application/xml" |
                "application/javascript" |
                "application/x-javascript" |
                "application/ecmascript" |
                "application/xhtml+xml" |
                "multipart/x-mixed-replace"
        )
}

fn header(headers: &HeaderMap, name: http::header::HeaderName) -> Option<String> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}

/// Whether `Content-Disposition` says attachment (RFC 6266: the first token).
fn is_attachment(disposition: &str) -> bool {
    disposition
        .split(';')
        .next()
        .is_some_and(|kind| kind.trim().eq_ignore_ascii_case("attachment"))
}

/// Whether a request is for the page of a tab itself: a navigation, for a document, and not one of
/// a frame.
///
/// Only the first process's rules make this true to the letter. A content process writes all three
/// fields, and the gate holds a navigation to what its page is
/// (`docs/design/process-broker.md`, check 42). It lets any other request say that it is for a
/// document, because a service worker's `fetch(event.request)` honestly does, so the destination
/// alone says nothing.
pub fn is_navigation_of_a_tab(request: &Request) -> bool {
    request.mode == RequestMode::Navigate &&
        request.destination == Destination::Document &&
        request
            .client
            .as_ref()
            .is_some_and(|client| !client.is_nested_browsing_context)
}

/// Whether the answer to a navigation is a file to download, and not a page.
///
/// Only the navigations of a tab itself are taken. A navigation of a frame inside the page (its
/// own script, or a link in it) keeps its old way: HTML's sandboxed downloads flag stops a frame
/// that is sandboxed without `allow-downloads`, and the net crate does not know which frames
/// are, so none is trusted. Files from frames are a follow-up (DL1).
pub fn is_download(request: &Request, response: &Response) -> bool {
    if !is_navigation_of_a_tab(request) || request.target_webview_id.is_none() {
        return false;
    }
    if response.is_network_error() || !response.status.in_range(200..300) {
        return false;
    }
    // 204 and 205 leave the page where it is; there is no file.
    if matches!(response.status.raw_code(), 204 | 205) {
        return false;
    }
    let answer = response.actual_response();
    let scheme = answer.url().map(|url| url.scheme()).unwrap_or_default();
    if !matches!(scheme, "http" | "https") {
        return false;
    }
    if header(&answer.headers, CONTENT_DISPOSITION)
        .as_deref()
        .is_some_and(is_attachment)
    {
        return true;
    }
    header(&answer.headers, CONTENT_TYPE).is_some_and(|content_type| !is_shown(&content_type))
}

impl DownloadHead {
    /// What an answer's headers say of the file. `url` is where the answer came from.
    pub fn from_headers(
        headers: &HeaderMap,
        url: String,
        requested_url: String,
        method: String,
        referrer: Option<String>,
    ) -> DownloadHead {
        let decoded = header(headers, CONTENT_ENCODING).is_some_and(|value| {
            let value = value.trim().to_ascii_lowercase();
            !value.is_empty() && value != "identity"
        });
        DownloadHead {
            url,
            requested_url,
            method,
            content_disposition: header(headers, CONTENT_DISPOSITION),
            content_type: header(headers, CONTENT_TYPE),
            length: if decoded {
                None
            } else {
                header(headers, CONTENT_LENGTH).and_then(|value| value.trim().parse().ok())
            },
            accepts_ranges: header(headers, ACCEPT_RANGES)
                .is_some_and(|value| value.trim().eq_ignore_ascii_case("bytes")),
            etag: header(headers, ETAG),
            last_modified: header(headers, LAST_MODIFIED),
            referrer,
        }
    }
}

fn head_of(request: &Request, response: &Response) -> DownloadHead {
    let answer = response.actual_response();
    DownloadHead::from_headers(
        &answer.headers,
        answer
            .url()
            .map(|url| url.to_string())
            .unwrap_or_else(|| request.url().to_string()),
        request.url().to_string(),
        request.method.to_string(),
        request.referrer.to_url().map(|url| url.to_string()),
    )
}

/// What the end of the answer means for the file.
fn end_of_file(response: &Response) -> DownloadEvent {
    if let Some(error) = response.get_network_error() {
        DownloadEvent::Failed(format!("{error:?}"))
    } else if response.aborted.load(Ordering::Acquire) {
        // Not a network error, but the file is not whole.
        DownloadEvent::Failed("The transfer was aborted".to_owned())
    } else {
        DownloadEvent::Done
    }
}

/// Stands between a navigation and the page that asked for it. An answer that is a page goes
/// on to the page untouched; an answer that is a file goes to the embedder, and the page is
/// told that the load was cancelled.
pub(crate) struct DownloadSplitter<T> {
    inner: T,
    embedder: GenericEmbedderProxy<NetToEmbedderMsg>,
    cancellation: Arc<CancellationListener>,
    /// Set once the answer has been taken as a file.
    file: Option<Sender<DownloadEvent>>,
    /// The embedder stopped listening: the rest of the answer is dropped.
    stopped: bool,
    /// Set once the target has been told of an answer.
    answered: bool,
}

impl<T: FetchTaskTarget> DownloadSplitter<T> {
    pub(crate) fn new(
        inner: T,
        embedder: GenericEmbedderProxy<NetToEmbedderMsg>,
        cancellation: Arc<CancellationListener>,
    ) -> Self {
        DownloadSplitter {
            inner,
            embedder,
            cancellation,
            file: None,
            stopped: false,
            answered: false,
        }
    }

    fn send(&mut self, event: DownloadEvent) {
        if self.stopped {
            return;
        }
        if let Some(file) = &self.file &&
            file.send(event).is_err()
        {
            // Nobody reads the file any more: the `Download` was dropped, which ends the
            // transfer.
            self.stopped = true;
        }
    }
}

impl<T> DownloadSplitter<T> {
    /// Whether the target has been told of an answer.
    pub(crate) fn answered(&self) -> bool {
        self.answered
    }
}

impl<T: FetchTaskTarget> FetchTaskTarget for DownloadSplitter<T> {
    fn process_request_body(&mut self, request: &Request) {
        self.inner.process_request_body(request);
    }

    fn process_response(&mut self, request: &Request, response: &Response) {
        self.answered = true;
        let (Some(webview_id), true) = (request.target_webview_id, is_download(request, response))
        else {
            self.inner.process_response(request, response);
            return;
        };
        let (sender, events) = channel();
        let download = Download {
            head: head_of(request, response),
            events,
            cancellation: self.cancellation.clone(),
        };
        self.file = Some(sender);
        // Before the page hears of the answer, since it cancels this load when it does.
        self.cancellation.keep_for_download();
        self.embedder
            .send(NetToEmbedderMsg::Download(webview_id, download));
        // The page that asked is told that there is nothing to show: "no content", which the
        // engine already answers by leaving the tab on its page and ending the navigation
        // cleanly (a 204 or 205 answer, HTML's "process a navigate response"). A cancelled load
        // would leave the navigation pending, and the next one of the tab would be ignored.
        let url = response
            .actual_response()
            .url()
            .cloned()
            .unwrap_or_else(|| request.url());
        let mut nothing = Response::new(url, response.get_resource_timing().inner().clone());
        nothing.status = HttpStatus::new(StatusCode::NO_CONTENT, b"No Content".to_vec());
        self.inner.process_response(request, &nothing);
        self.inner.process_response_eof(request, &nothing);
    }

    fn process_response_chunk(&mut self, request: &Request, chunk: Bytes) {
        if self.file.is_some() {
            self.send(DownloadEvent::Chunk(chunk));
        } else {
            self.inner.process_response_chunk(request, chunk);
        }
    }

    fn process_response_eof(&mut self, request: &Request, response: &Response) {
        if self.file.is_some() {
            // A transfer that was stopped on purpose ends here too, with nobody to tell.
            self.send(end_of_file(response));
            self.file = None;
        } else {
            self.inner.process_response_eof(request, response);
        }
    }

    fn process_csp_violations(&mut self, request: &Request, violations: Vec<csp::Violation>) {
        self.inner.process_csp_violations(request, violations);
    }

    fn process_response_length_hint(&mut self, request: &Request, length: usize) {
        if self.file.is_none() {
            self.inner.process_response_length_hint(request, length);
        }
    }

    fn accept_backpressure(&mut self) -> bool {
        self.inner.accept_backpressure()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_the_engine_shows_is_not_a_download() {
        for shown in [
            "text/html; charset=utf-8",
            "TEXT/PLAIN",
            "image/png",
            "video/mp4",
            "application/json",
            "application/xhtml+xml",
            "application/ld+json",
            "image/svg+xml",
        ] {
            assert!(is_shown(shown), "{shown}");
        }
        for file in [
            "application/octet-stream",
            "application/zip",
            "application/pdf",
            "application/x-msdownload",
        ] {
            assert!(!is_shown(file), "{file}");
        }
    }

    #[test]
    fn an_aborted_transfer_has_failed() {
        let response = Response::new(
            servo_url::ServoUrl::parse("http://example.com/a.zip").unwrap(),
            net_traits::ResourceFetchTiming::new(net_traits::ResourceTimingType::Navigation),
        );
        assert!(matches!(end_of_file(&response), DownloadEvent::Done));
        response.aborted.store(true, Ordering::Release);
        assert!(matches!(end_of_file(&response), DownloadEvent::Failed(_)));
    }

    #[test]
    fn an_attachment_is_told_by_its_first_token() {
        assert!(is_attachment("attachment; filename=\"a.zip\""));
        assert!(is_attachment("Attachment"));
        assert!(!is_attachment("inline; filename=\"attachment\""));
        assert!(!is_attachment(""));
    }
}
