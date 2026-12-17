// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! **Check 12: opaque response blocking.** What the first process lets a content process read of
//! another site's answer to a `no-cors` request.
//!
//! A `no-cors` request to another site carries that site's cookies (the network picks the cookies
//! by the address, not by the origin that the request is made for), and its answer is *opaque*:
//! a page's script cannot read it. But the network sends the whole body and the unfiltered
//! headers to the process that asked, and the page's script is only one thing that runs there. A
//! process that has been taken over reads them. A page needs the bytes of some opaque answers
//! (an `<img>`, a `<script>` or a `<link rel=stylesheet>` of another site), and does not need
//! those of others (a page of HTML, JSON, XML).
//!
//! This follows **Opaque Response Blocking** (ORB, the specification that Chromium's CORB became
//! and that Firefox ships): <https://github.com/annevk/orb>, being upstreamed to the Fetch
//! Standard (whatwg/fetch#1442). Chromium and Firefox run it in the network process or in the
//! parent process, for the same reason as here: the check must not be in the process that is
//! being checked. It is the algorithm of the explainer, with these differences:
//!
//! * The last step, "if the body parses as JavaScript and does not parse as JSON, allow", is not
//!   run: there is no JavaScript parser in the first process, and parsing what any site sends in
//!   the process that is meant to be the trusted one is not something to start with (Firefox runs
//!   its validator in a process of its own). The specification would **allow** a script that is
//!   served as `text/plain`, `application/octet-stream` or the like and is not sniffed as an
//!   image or media, and **block** the rest. Here an answer that reaches that step gets neither:
//!   it is **emptied** (see [`Verdict::Empty`]): the content process is given a successful opaque
//!   answer with no body and no headers, the same whether the body would have parsed or not, so
//!   that nothing of the answer crosses and the answer is no oracle for what it holds. A page's
//!   `fetch(url, { mode: "no-cors" })` of such an answer is resolved with an opaque response, as
//!   it is where the specification allows the answer (the specification rejects it for a body
//!   that is not JavaScript); a `<script>` that is served that way runs as an empty script,
//!   and does not run its code. An answer of an HTML, JSON or XML type that reaches the step is
//!   still blocked: a script of such a type is an HTML page that is also JavaScript, which is
//!   rare. Follow-up F18 is the parser in a process of its own.
//! * The request's "no-cors media request state" is not kept (the script of Servo does not set
//!   it), so every answer that sniffs as audio or video is treated as that of an initial request
//!   and allowed. The specification blocks one that a later range request gets.
//! * The answer is cut where it is in the first process, and a blocked answer is a **network
//!   error** (as in the specification), with no body, headers or length.
//! * `Set-Cookie` and `Set-Cookie2` are removed from the headers of an answer that is allowed.
//!   A page's script never sees them, the network has stored the cookies already, and a
//!   process that has been taken over must not read the value of an `HttpOnly` cookie that the
//!   other site set in that answer.
//!
//! What is not touched: answers that the network does not mark opaque (same-origin and
//! CORS-allowed ones, and navigations). Those are what the page may read.

use std::sync::LazyLock;

use http::header::{CONTENT_TYPE, HeaderMap, SET_COOKIE, X_CONTENT_TYPE_OPTIONS};
use mime::Mime;
use net_traits::mime_classifier::{ApacheBugFlag, MimeClassifier, NoSniffFlag};
use net_traits::{
    FetchMetadata, FetchResponseMsg, FilteredMetadata, LoadContext, Metadata, NetworkError,
    ResourceFetchTiming, ResourceTimingType,
};

/// How much of the answer is waited for before it is sniffed.
const SNIFF_LENGTH: usize = 1024;

/// The essences of the types that ORB never sniffs: a page has no use for them, and what they
/// carry is the other site's.
const NEVER_SNIFFED: &[&str] = &[
    "application/dash+xml",
    "application/gzip",
    "application/msexcel",
    "application/mspowerpoint",
    "application/msword",
    "application/msword-template",
    "application/pdf",
    "application/vnd.apple.mpegurl",
    "application/vnd.ces-quickpoint",
    "application/vnd.ces-quicksheet",
    "application/vnd.ces-quickword",
    "application/vnd.ms-excel",
    "application/vnd.ms-excel.sheet.macroenabled.12",
    "application/vnd.ms-powerpoint",
    "application/vnd.ms-powerpoint.presentation.macroenabled.12",
    "application/vnd.ms-word",
    "application/vnd.ms-word.document.12",
    "application/vnd.ms-word.document.macroenabled.12",
    "application/vnd.msword",
    "application/vnd.openxmlformats-officedocument.presentationml.presentation",
    "application/vnd.openxmlformats-officedocument.presentationml.template",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.template",
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
    "application/vnd.openxmlformats-officedocument.wordprocessingml.template",
    "application/vnd.presentation-openxml",
    "application/vnd.presentation-openxmlm",
    "application/vnd.spreadsheet-openxml",
    "application/vnd.wordprocessing-openxml",
    "application/x-gzip",
    "application/x-protobuf",
    "application/x-protobuffer",
    "application/zip",
    "audio/mpegurl",
    "multipart/byteranges",
    "multipart/signed",
    "text/event-stream",
    "text/csv",
    "text/vtt",
];

fn essence(mime: &Mime) -> &str {
    mime.essence_str()
}

/// A JavaScript MIME type (<https://mimesniff.spec.whatwg.org/#javascript-mime-type>).
fn is_javascript(mime: &Mime) -> bool {
    MimeClassifier::is_javascript(mime)
}

/// An HTML, JSON or XML MIME type: what a page never needs of another site.
fn is_blocklisted(mime: &Mime) -> bool {
    // <https://mimesniff.spec.whatwg.org/#html-mime-type>, `#xml-mime-type`, `#json-mime-type`.
    essence(mime) == "text/html" ||
        MimeClassifier::is_json(mime) ||
        essence(mime) == "text/xml" ||
        essence(mime) == "application/xml" ||
        mime.suffix() == Some(mime::XML)
}

/// An opaque-safelisted MIME type: JavaScript, CSS and SVG, which a page loads across origins
/// and which the network has no way to tell from any other text.
fn is_safelisted(mime: &Mime) -> bool {
    is_javascript(mime) || essence(mime) == "text/css" || essence(mime) == "image/svg+xml"
}

/// The MIME type of the answer, from its `Content-Type` header (the last one, as the standard
/// extracts it), or, if there are no headers, from what the network parsed.
fn mime_of(metadata: &Metadata) -> Option<Mime> {
    if let Some(headers) = &metadata.headers {
        let mut found = None;
        for value in headers.0.get_all(CONTENT_TYPE) {
            if let Some(mime) = value
                .to_str()
                .ok()
                .and_then(|text| text.parse::<Mime>().ok())
            {
                found = Some(mime);
            }
        }
        return found;
    }
    metadata
        .content_type
        .as_ref()
        .map(|content_type| Mime::from(content_type.0.clone()))
}

/// <https://fetch.spec.whatwg.org/#determine-nosniff>
fn nosniff(headers: Option<&HeaderMap>) -> bool {
    headers
        .and_then(|headers| headers.get(X_CONTENT_TYPE_OPTIONS))
        .and_then(|value| value.to_str().ok())
        .and_then(|text| text.split(',').next())
        .is_some_and(|first| first.trim().eq_ignore_ascii_case("nosniff"))
}

/// The classifier of the standard's sniffing tables, made once.
static CLASSIFIER: LazyLock<MimeClassifier> = LazyLock::new(MimeClassifier::default);

fn sniffs_as_image(bytes: &[u8]) -> bool {
    let classified = CLASSIFIER.classify(
        LoadContext::Image,
        NoSniffFlag::Off,
        ApacheBugFlag::Off,
        &None,
        bytes,
    );
    classified != mime::APPLICATION_OCTET_STREAM
}

fn sniffs_as_audio_or_video(bytes: &[u8]) -> bool {
    let classified = CLASSIFIER.classify(
        LoadContext::AudioVideo,
        NoSniffFlag::Off,
        ApacheBugFlag::Off,
        &None,
        bytes,
    );
    classified != mime::APPLICATION_OCTET_STREAM
}

/// What ORB says of an answer, as far as it can be said with what has arrived.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Verdict {
    /// The content process may read it.
    Allow,
    /// It may not: it is replaced by a network error.
    Block,
    /// It would have been decided by parsing the body as JavaScript, which the first process does
    /// not do: the answer goes on as a successful opaque answer with no body and no headers.
    Empty,
    /// The first 1024 bytes of the body (or its end) are needed to tell.
    NeedBytes,
}

/// Run ORB on the answer `metadata`, whose body begins with `bytes` (at most the first 1024 are
/// looked at). `complete` says that `bytes` is the whole body: nothing more will come.
///
/// This is the algorithm of <https://github.com/annevk/orb>, with the differences that the
/// module's header lists.
pub fn judge(metadata: &Metadata, bytes: &[u8], complete: bool) -> Verdict {
    let mime = mime_of(metadata);
    let nosniff = nosniff(metadata.headers.as_ref().map(|headers| &headers.0));
    let status = metadata.status.raw_code();

    // 3. If mimeType is not failure:
    if let Some(mime) = &mime {
        // 3.1 An opaque-safelisted MIME type: allowed.
        if is_safelisted(mime) {
            return Verdict::Allow;
        }
        // 3.2 An opaque-blocklisted-never-sniffed MIME type: blocked.
        if NEVER_SNIFFED.contains(&essence(mime)) {
            return Verdict::Block;
        }
        // 3.3 A partial answer of an opaque-blocklisted MIME type: blocked.
        if status == 206 && is_blocklisted(mime) {
            return Verdict::Block;
        }
        // 3.4 `nosniff`, and an opaque-blocklisted MIME type or `text/plain`: blocked.
        if nosniff && (is_blocklisted(mime) || essence(mime) == "text/plain") {
            return Verdict::Block;
        }
    }

    // 6. Wait for 1024 bytes of the answer, or its end.
    if bytes.len() < SNIFF_LENGTH && !complete {
        return Verdict::NeedBytes;
    }
    let head = &bytes[..bytes.len().min(SNIFF_LENGTH)];

    // 7. Audio or video: allowed if the status is 200 or 206 (the request is taken to be an
    // initial one: see the header of this module).
    if sniffs_as_audio_or_video(head) {
        return if status == 200 || status == 206 {
            Verdict::Allow
        } else {
            Verdict::Block
        };
    }
    // 9. An image: allowed.
    if sniffs_as_image(head) {
        return Verdict::Allow;
    }
    // 10. `nosniff`: blocked.
    if nosniff {
        return Verdict::Block;
    }
    // 11. Not an ok status: blocked.
    if !(200..300).contains(&status) {
        return Verdict::Block;
    }
    // 12. No MIME type: allowed.
    let Some(mime) = mime else {
        return Verdict::Allow;
    };
    // 13. An audio, image or video MIME type that did not sniff as one: blocked.
    if essence(&mime).starts_with("audio/") ||
        essence(&mime).starts_with("image/") ||
        essence(&mime).starts_with("video/")
    {
        return Verdict::Block;
    }
    // 14. to 16. The body is parsed as JavaScript, and allowed if it is that and not JSON. Not
    // done here. A type that a page never needs (HTML, JSON, XML) is blocked, as nearly every body
    // of those types is not JavaScript; the others are emptied.
    if is_blocklisted(&mime) {
        return Verdict::Block;
    }
    Verdict::Empty
}

/// What the content process is given of an emptied answer: the address, and a successful status.
/// None of the headers (the type, the length, the cookies, anything the other site said).
fn emptied_metadata(metadata: &Metadata) -> FetchMetadata {
    FetchMetadata::Filtered {
        filtered: FilteredMetadata::Opaque,
        unsafe_: Metadata::default(metadata.final_url.clone()),
    }
}

/// The metadata of an allowed opaque answer, with what a content process has no use for taken
/// out: the cookies that the other site set in it.
fn without_cookies(metadata: FetchMetadata) -> FetchMetadata {
    match metadata {
        FetchMetadata::Filtered {
            filtered,
            mut unsafe_,
        } => {
            if let Some(headers) = &mut unsafe_.headers {
                headers.0.remove(SET_COOKIE);
                headers.0.remove("set-cookie2");
            }
            FetchMetadata::Filtered { filtered, unsafe_ }
        },
        other => other,
    }
}

/// The two messages that stand for an answer that was blocked: a network error for the response,
/// and the same for its end.
fn blocked_answer(request: net_traits::request::RequestId) -> Vec<FetchResponseMsg> {
    let error = NetworkError::ResourceLoadError(
        "blocked by the broker: an opaque answer that a page has no use for (ORB)".to_owned(),
    );
    vec![
        FetchResponseMsg::ProcessResponse(request, Err(error.clone())),
        FetchResponseMsg::ProcessResponseEOF(
            request,
            Err(error),
            ResourceFetchTiming::new(ResourceTimingType::Error),
        ),
    ]
}

enum Stage {
    /// No response has arrived.
    Before,
    /// What arrives is passed on as it is: the answer is not opaque, or it was allowed.
    Pass,
    /// What arrives is held until 1024 bytes of the body, or its end, have.
    Sniffing {
        metadata: Box<Metadata>,
        held: Vec<FetchResponseMsg>,
        bytes: Vec<u8>,
    },
    /// The answer was replaced by a network error; what arrives is dropped.
    Blocked,
    /// The answer was emptied: the body is dropped as it arrives, and the end of it goes on.
    Emptied,
}

/// What the first process does with the answers to one request: it passes them on, holds them
/// until it can tell, or replaces them with a network error (ORB). Feed it every message in the
/// order the network sent it; it returns what is to go to the content process.
pub struct OpaqueResponseBlocking {
    stage: Stage,
}

impl Default for OpaqueResponseBlocking {
    fn default() -> OpaqueResponseBlocking {
        OpaqueResponseBlocking {
            stage: Stage::Before,
        }
    }
}

impl OpaqueResponseBlocking {
    pub fn feed(&mut self, message: FetchResponseMsg) -> Vec<FetchResponseMsg> {
        match self.stage {
            Stage::Pass => vec![message],
            Stage::Blocked => Vec::new(),
            Stage::Emptied => Self::while_emptied(message),
            Stage::Before => self.first(message),
            Stage::Sniffing { .. } => self.while_sniffing(message),
        }
    }

    /// Whether the answer was blocked (for the tests and the log).
    pub fn blocked(&self) -> bool {
        matches!(self.stage, Stage::Blocked)
    }

    /// Whether the answer was emptied (for the tests and the log).
    pub fn emptied(&self) -> bool {
        matches!(self.stage, Stage::Emptied)
    }

    /// What goes on of an answer that was emptied, after the answer itself: its end (so that
    /// whoever waits for it stops waiting), what is not about the body (a report of the page's
    /// content security policy), and nothing of the body.
    fn while_emptied(message: FetchResponseMsg) -> Vec<FetchResponseMsg> {
        match message {
            FetchResponseMsg::ProcessResponseChunk(..) |
            FetchResponseMsg::ProcessContentLength(..) => Vec::new(),
            other => vec![other],
        }
    }

    fn first(&mut self, message: FetchResponseMsg) -> Vec<FetchResponseMsg> {
        let is_opaque = matches!(
            &message,
            FetchResponseMsg::ProcessResponse(
                _,
                Ok(FetchMetadata::Filtered {
                    filtered: FilteredMetadata::Opaque,
                    ..
                })
            )
        );
        if !is_opaque {
            // Not an opaque answer (or not an answer yet): not ORB's.
            if matches!(message, FetchResponseMsg::ProcessResponse(..)) {
                self.stage = Stage::Pass;
            }
            return vec![message];
        }
        let FetchResponseMsg::ProcessResponse(request, Ok(FetchMetadata::Filtered { unsafe_, .. })) =
            message
        else {
            unreachable!("checked above")
        };
        let rebuilt = |unsafe_: Metadata| {
            FetchResponseMsg::ProcessResponse(
                request,
                Ok(FetchMetadata::Filtered {
                    filtered: FilteredMetadata::Opaque,
                    unsafe_,
                }),
            )
        };
        match judge(&unsafe_, &[], false) {
            Verdict::Allow => {
                self.stage = Stage::Pass;
                vec![without_cookies_message(rebuilt(unsafe_))]
            },
            Verdict::Block => {
                self.stage = Stage::Blocked;
                blocked_answer(request)
            },
            Verdict::Empty => {
                self.stage = Stage::Emptied;
                vec![FetchResponseMsg::ProcessResponse(
                    request,
                    Ok(emptied_metadata(&unsafe_)),
                )]
            },
            Verdict::NeedBytes => {
                let held = vec![rebuilt(unsafe_.clone())];
                self.stage = Stage::Sniffing {
                    metadata: Box::new(unsafe_),
                    held,
                    bytes: Vec::new(),
                };
                Vec::new()
            },
        }
    }

    fn while_sniffing(&mut self, message: FetchResponseMsg) -> Vec<FetchResponseMsg> {
        let Stage::Sniffing {
            metadata,
            held,
            bytes,
        } = &mut self.stage
        else {
            return vec![message];
        };
        let request = message.request_id();
        let complete = match &message {
            FetchResponseMsg::ProcessResponseChunk(_, chunk) => {
                bytes.extend_from_slice(chunk);
                false
            },
            FetchResponseMsg::ProcessResponseEOF(..) => true,
            _ => false,
        };
        held.push(message);
        if bytes.len() < SNIFF_LENGTH && !complete {
            return Vec::new();
        }
        match judge(metadata, bytes, complete) {
            Verdict::Allow => {
                let held = std::mem::take(held);
                self.stage = Stage::Pass;
                held.into_iter().map(without_cookies_message).collect()
            },
            Verdict::Empty => {
                // The answer goes on with no body. If its end is among what was held, that goes
                // on too, and nothing more is held; if not, the rest of the body is dropped as it
                // arrives.
                let metadata = emptied_metadata(metadata);
                let mut out = vec![FetchResponseMsg::ProcessResponse(request, Ok(metadata))];
                let mut ended = false;
                for message in std::mem::take(held) {
                    if matches!(message, FetchResponseMsg::ProcessResponseEOF(..)) {
                        ended = true;
                        out.push(message);
                    }
                }
                self.stage = if ended { Stage::Pass } else { Stage::Emptied };
                out
            },
            // `complete` or enough bytes: the answer is known.
            Verdict::Block | Verdict::NeedBytes => {
                self.stage = Stage::Blocked;
                blocked_answer(request)
            },
        }
    }
}

fn without_cookies_message(message: FetchResponseMsg) -> FetchResponseMsg {
    match message {
        FetchResponseMsg::ProcessResponse(request, Ok(metadata)) => {
            FetchResponseMsg::ProcessResponse(request, Ok(without_cookies(metadata)))
        },
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use bytes::Bytes;
    use http::HeaderValue;
    use servo_url::ServoUrl;

    use super::*;

    fn metadata(content_type: Option<&str>, status: u16, extra: &[(&str, &str)]) -> Metadata {
        let mut metadata = Metadata::default(ServoUrl::parse("https://bank.example/x").unwrap());
        let mut headers = HeaderMap::new();
        if let Some(content_type) = content_type {
            headers.insert(CONTENT_TYPE, HeaderValue::from_str(content_type).unwrap());
        }
        for (name, value) in extra {
            headers.append(
                http::header::HeaderName::from_bytes(name.as_bytes()).unwrap(),
                HeaderValue::from_str(value).unwrap(),
            );
        }
        metadata.headers = Some(hyper_serde::Serde(headers));
        metadata.status = net_traits::http_status::HttpStatus::new_raw(status, Vec::new());
        metadata
    }

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR";

    fn judged(metadata: &Metadata, body: &[u8]) -> Verdict {
        judge(metadata, body, true)
    }

    #[test]
    fn script_style_and_svg_are_allowed_whatever_they_hold() {
        for essence in [
            "text/javascript",
            "application/javascript",
            "text/css",
            "image/svg+xml",
        ] {
            assert_eq!(
                judged(&metadata(Some(essence), 200, &[]), b"{\"secret\":1}"),
                Verdict::Allow,
                "{essence}"
            );
        }
    }

    #[test]
    fn html_json_and_xml_are_blocked() {
        for (essence, body) in [
            ("text/html", &b"<html><body>balance 100</body></html>"[..]),
            ("application/json", b"{\"balance\":100}"),
            ("application/vnd.api+json", b"{\"balance\":100}"),
            ("text/xml", b"<a>balance 100</a>"),
            ("application/xhtml+xml", b"<html></html>"),
        ] {
            assert_eq!(
                judged(&metadata(Some(essence), 200, &[]), body),
                Verdict::Block,
                "{essence}"
            );
        }
    }

    #[test]
    fn what_only_a_javascript_parser_could_tell_is_emptied_whatever_it_holds() {
        // The last steps of ORB parse the body. Whether it is JavaScript or not, the answer is
        // the same: an emptied one. No answer of these types is allowed whole.
        for (essence, body) in [
            ("text/plain", &b"balance=100"[..]),
            ("text/plain", b"top"),
            ("text/plain", b"{\"balance\":100}"),
            ("application/octet-stream", b"balance=100"),
            ("application/x-unknown", b"var token = 'secret';"),
            ("text/csv-ish", b"a,b\n1,2"),
        ] {
            assert_eq!(
                judged(&metadata(Some(essence), 200, &[]), body),
                Verdict::Empty,
                "{essence}"
            );
        }
        // A type that a page has no use for is still blocked, and so is what `nosniff` or an error
        // status says is not for a page.
        assert_eq!(
            judged(
                &metadata(
                    Some("text/plain"),
                    200,
                    &[("x-content-type-options", "nosniff")]
                ),
                b"top"
            ),
            Verdict::Block
        );
        assert_eq!(
            judged(&metadata(Some("text/plain"), 404, &[]), b"top"),
            Verdict::Block
        );
    }

    #[test]
    fn a_type_that_is_never_sniffed_is_blocked_even_if_it_looks_like_an_image() {
        assert_eq!(
            judged(&metadata(Some("application/pdf"), 200, &[]), PNG),
            Verdict::Block
        );
        assert_eq!(
            judged(
                &metadata(Some("text/event-stream"), 200, &[]),
                b"data: x\n\n"
            ),
            Verdict::Block
        );
    }

    #[test]
    fn an_image_is_allowed_by_its_bytes_whatever_it_is_called() {
        for essence in [
            "image/png",
            "application/octet-stream",
            "text/html",
            "text/plain",
        ] {
            // `text/html` and `text/plain` are not blocked by their name alone when the bytes
            // are an image and the answer is not `nosniff`: ORB sniffs.
            let verdict = judged(&metadata(Some(essence), 200, &[]), PNG);
            assert_eq!(verdict, Verdict::Allow, "{essence}");
        }
        // An image type with bytes that are not an image is blocked.
        assert_eq!(
            judged(&metadata(Some("image/png"), 200, &[]), b"{\"balance\":100}"),
            Verdict::Block
        );
    }

    #[test]
    fn nosniff_turns_a_wrong_name_into_a_block() {
        let nosniff = [("x-content-type-options", "nosniff")];
        assert_eq!(
            judged(&metadata(Some("text/html"), 200, &nosniff), b"<html>"),
            Verdict::Block
        );
        assert_eq!(
            judged(&metadata(Some("text/plain"), 200, &nosniff), b"balance=100"),
            Verdict::Block
        );
        assert_eq!(
            judged(&metadata(None, 200, &nosniff), b"balance=100"),
            Verdict::Block
        );
        // An image is still an image.
        assert_eq!(
            judged(
                &metadata(Some("application/octet-stream"), 200, &nosniff),
                PNG
            ),
            Verdict::Allow
        );
    }

    #[test]
    fn an_error_status_is_blocked_unless_it_is_an_image() {
        assert_eq!(
            judged(&metadata(None, 404, &[]), b"not found"),
            Verdict::Block
        );
        assert_eq!(
            judged(&metadata(None, 200, &[]), b"anything"),
            Verdict::Allow
        );
        assert_eq!(judged(&metadata(None, 404, &[]), PNG), Verdict::Allow);
    }

    #[test]
    fn audio_and_video_are_allowed_by_their_bytes_if_the_status_is_200_or_206() {
        let ogg = b"OggS\0\x02\0\0\0\0\0\0\0\0";
        assert_eq!(
            judged(&metadata(Some("audio/ogg"), 200, &[]), ogg),
            Verdict::Allow
        );
        assert_eq!(
            judged(&metadata(Some("audio/ogg"), 206, &[]), ogg),
            Verdict::Allow
        );
        assert_eq!(
            judged(&metadata(Some("audio/ogg"), 404, &[]), ogg),
            Verdict::Block
        );
        // Called audio, but not audio.
        assert_eq!(
            judged(&metadata(Some("audio/ogg"), 200, &[]), b"{\"a\":1}"),
            Verdict::Block
        );
    }

    #[test]
    fn the_bytes_are_waited_for_only_when_the_name_does_not_say() {
        // Said by the name: no wait.
        assert_eq!(
            judge(&metadata(Some("text/css"), 200, &[]), &[], false),
            Verdict::Allow
        );
        assert_eq!(
            judge(&metadata(Some("application/pdf"), 200, &[]), &[], false),
            Verdict::Block
        );
        assert_eq!(
            judge(
                &metadata(
                    Some("text/html"),
                    200,
                    &[("x-content-type-options", "nosniff")]
                ),
                &[],
                false
            ),
            Verdict::Block
        );
        // Not said: wait for 1024 bytes or the end.
        assert_eq!(
            judge(&metadata(Some("text/html"), 200, &[]), b"<html>", false),
            Verdict::NeedBytes
        );
        assert_eq!(
            judge(&metadata(Some("text/html"), 200, &[]), &[0u8; 1024], false),
            Verdict::Block
        );
    }

    fn opaque(unsafe_: Metadata) -> FetchResponseMsg {
        FetchResponseMsg::ProcessResponse(
            net_traits::request::RequestId::default(),
            Ok(FetchMetadata::Filtered {
                filtered: FilteredMetadata::Opaque,
                unsafe_,
            }),
        )
    }

    fn chunk(bytes: &'static [u8]) -> FetchResponseMsg {
        FetchResponseMsg::ProcessResponseChunk(
            net_traits::request::RequestId::default(),
            Bytes::from_static(bytes),
        )
    }

    fn end() -> FetchResponseMsg {
        FetchResponseMsg::ProcessResponseEOF(
            net_traits::request::RequestId::default(),
            Ok(()),
            ResourceFetchTiming::new(ResourceTimingType::Resource),
        )
    }

    fn is_error(message: &FetchResponseMsg) -> bool {
        matches!(
            message,
            FetchResponseMsg::ProcessResponse(_, Err(_)) |
                FetchResponseMsg::ProcessResponseEOF(_, Err(_), _)
        )
    }

    #[test]
    fn a_blocked_answer_is_a_network_error_and_nothing_of_its_body_goes_on() {
        let mut orb = OpaqueResponseBlocking::default();
        let out = orb.feed(opaque(metadata(Some("application/json"), 200, &[])));
        // JSON is not said to be blocked by the name alone: the bytes are waited for.
        assert!(out.is_empty());
        assert!(orb.feed(chunk(b"{\"balance\":")).is_empty());
        let out = orb.feed(chunk(b"100}"));
        assert!(out.is_empty());
        let out = orb.feed(end());
        assert_eq!(out.len(), 2, "{out:?}");
        assert!(out.iter().all(is_error), "{out:?}");
        assert!(orb.blocked());
        // Later messages are dropped.
        assert!(orb.feed(chunk(b"more")).is_empty());
    }

    #[test]
    fn an_emptied_answer_has_no_body_no_headers_and_ends() {
        let mut orb = OpaqueResponseBlocking::default();
        let headers = [("set-cookie", "sid=secret; HttpOnly"), ("x-secret", "1")];
        assert!(
            orb.feed(opaque(metadata(Some("text/plain"), 200, &headers)))
                .is_empty()
        );
        assert!(orb.feed(chunk(b"top")).is_empty());
        let out = orb.feed(end());
        assert_eq!(out.len(), 2, "{out:?}");
        let FetchResponseMsg::ProcessResponse(_, Ok(FetchMetadata::Filtered { filtered, unsafe_ })) =
            &out[0]
        else {
            panic!("{out:?}");
        };
        assert!(matches!(filtered, FilteredMetadata::Opaque));
        assert!(unsafe_.headers.is_none(), "{unsafe_:?}");
        assert!(unsafe_.content_type.is_none());
        assert_eq!(unsafe_.status.raw_code(), 200);
        assert!(matches!(
            out[1],
            FetchResponseMsg::ProcessResponseEOF(_, Ok(()), _)
        ));
        assert!(!orb.blocked());
        // The same, when the answer is long: the first 1024 bytes settle it, and the rest of the
        // body is dropped as it arrives.
        let mut orb = OpaqueResponseBlocking::default();
        assert!(
            orb.feed(opaque(metadata(Some("text/plain"), 200, &[])))
                .is_empty()
        );
        static LONG: [u8; 1100] = [b'x'; 1100];
        let out = orb.feed(FetchResponseMsg::ProcessResponseChunk(
            net_traits::request::RequestId::default(),
            Bytes::from_static(&LONG),
        ));
        assert_eq!(out.len(), 1, "{out:?}");
        assert!(matches!(
            out[0],
            FetchResponseMsg::ProcessResponse(_, Ok(_))
        ));
        assert!(orb.emptied());
        assert!(orb.feed(chunk(b"more")).is_empty());
        let out = orb.feed(end());
        assert_eq!(out.len(), 1);
        assert!(matches!(
            out[0],
            FetchResponseMsg::ProcessResponseEOF(_, Ok(()), _)
        ));
    }

    #[test]
    fn an_allowed_answer_is_passed_on_in_order_without_the_cookies_it_set() {
        let mut orb = OpaqueResponseBlocking::default();
        let headers = [("set-cookie", "sid=secret; HttpOnly"), ("etag", "x")];
        let out = orb.feed(opaque(metadata(Some("text/css"), 200, &headers)));
        assert_eq!(out.len(), 1);
        let FetchResponseMsg::ProcessResponse(_, Ok(FetchMetadata::Filtered { unsafe_, .. })) =
            &out[0]
        else {
            panic!("{out:?}");
        };
        let headers = unsafe_.headers.as_ref().expect("headers");
        assert!(headers.0.get(SET_COOKIE).is_none());
        assert!(headers.0.get("etag").is_some());
        assert_eq!(orb.feed(chunk(b"a{}")).len(), 1);
        assert_eq!(orb.feed(end()).len(), 1);
    }

    #[test]
    fn an_answer_that_is_sniffed_is_held_until_it_can_be_told_and_then_goes_on_whole() {
        let mut orb = OpaqueResponseBlocking::default();
        let out = orb.feed(opaque(metadata(Some("application/octet-stream"), 200, &[])));
        assert!(out.is_empty(), "held until the bytes are known");
        // 1024 bytes of an image arrive in two chunks.
        assert!(orb.feed(chunk(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR")).is_empty());
        static REST: [u8; 1024] = [0; 1024];
        let out = orb.feed(FetchResponseMsg::ProcessResponseChunk(
            net_traits::request::RequestId::default(),
            Bytes::from_static(&REST),
        ));
        assert_eq!(out.len(), 3, "{out:?}");
        assert!(matches!(
            out[0],
            FetchResponseMsg::ProcessResponse(_, Ok(_))
        ));
        assert!(matches!(out[1], FetchResponseMsg::ProcessResponseChunk(..)));
        assert!(matches!(out[2], FetchResponseMsg::ProcessResponseChunk(..)));
        assert!(!orb.blocked());
        assert_eq!(orb.feed(end()).len(), 1);
    }

    #[test]
    fn what_is_not_opaque_is_not_touched() {
        let mut orb = OpaqueResponseBlocking::default();
        let message = FetchResponseMsg::ProcessResponse(
            net_traits::request::RequestId::default(),
            Ok(FetchMetadata::Unfiltered(metadata(
                Some("application/json"),
                200,
                &[("set-cookie", "a=b")],
            ))),
        );
        let out = orb.feed(message);
        assert_eq!(out.len(), 1);
        let FetchResponseMsg::ProcessResponse(_, Ok(FetchMetadata::Unfiltered(metadata))) = &out[0]
        else {
            panic!("{out:?}");
        };
        // Cookies of a same-origin answer are still there: it is the page's own.
        assert!(
            metadata
                .headers
                .as_ref()
                .unwrap()
                .0
                .get(SET_COOKIE)
                .is_some()
        );
        assert_eq!(orb.feed(chunk(b"{}")).len(), 1);
    }

    #[test]
    fn a_network_error_goes_on_as_it_is() {
        let mut orb = OpaqueResponseBlocking::default();
        let error = FetchResponseMsg::ProcessResponse(
            net_traits::request::RequestId::default(),
            Err(NetworkError::ConnectionFailure),
        );
        assert_eq!(orb.feed(error).len(), 1);
    }
}
