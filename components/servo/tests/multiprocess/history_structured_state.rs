// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Going back and forward within a page to a `history.state` that holds more than plain data
//! (issue #1675). The stored state does not keep such a value yet (issue #1454), so it is not
//! there after a traversal, and the page's script goes on.

use std::time::Duration;

use http::header::{CONTENT_TYPE, HeaderValue};
use http_body_util::combinators::BoxBody;
use hyper::body::{Bytes, Incoming};
use hyper::{Request as HyperRequest, Response as HyperResponse};
use net::test_util::{make_body, make_server};
use servo::{JSValue, LoadStatus, WebView, WebViewBuilder};
use servo_config::opts;

use crate::common::{ServoTest, evaluate_javascript};
use crate::spin_for_at_most;

tests![
    test_structured_history_state_in_one_process,
    test_structured_history_state_in_several_processes,
];

/// One entry for each kind of value, between two of plain data.
const KINDS: &[&str] = &[
    "image",
    "bitmap",
    "blob",
    "file",
    "rect",
    "point",
    "matrix",
    "quad",
    "exception",
    "quota",
    "key",
];

const PAGE: &str = r#"<!DOCTYPE html><script>
// A state as text: 'none' if there is none.
window.shown = state => state == null ? 'none' : JSON.stringify(state);
window.popped = '';
onpopstate = event => popped = shown(event.state);

async function make(kind) {
    const image = new ImageData(new Uint8ClampedArray([1, 2, 3, 255]), 1, 1);
    switch (kind) {
        case 'plain': return 'plain';
        case 'image': return image;
        case 'bitmap': return createImageBitmap(image);
        case 'blob': return new Blob(['text']);
        case 'file': return new File(['text'], 'a.txt');
        case 'rect': return new DOMRect(1, 2, 3, 4);
        case 'point': return new DOMPoint(1, 2);
        case 'matrix': return new DOMMatrix();
        case 'quad': return new DOMQuad();
        case 'exception': return new DOMException('gone', 'NotFoundError');
        case 'quota': return new QuotaExceededError('full');
        case 'key': return crypto.subtle.importKey(
            'raw', new Uint8Array([1]), {name: 'HMAC', hash: 'SHA-256'}, true, ['sign']);
    }
}

// The value is inside an object, so that plain data beside it is at stake too.
function push(kind) {
    window.said = '';
    make(kind).then(value => {
        history.pushState({kind, value}, '', '/' + kind);
        // Right after the push the value is there, as one of its own kind.
        const stored = history.state.value;
        window.said = stored.constructor === value.constructor ? 'pushed' : String(stored);
    }).catch(error => window.said = String(error));
}
</script>"#;

/// Run `script` until it gives `wanted`, and fail if it does not.
fn wait_for(servo_test: &ServoTest, webview: &WebView, script: &str, wanted: &str) {
    let wanted = Ok(JSValue::String(wanted.to_owned()));
    let mut last = evaluate_javascript(servo_test, webview.clone(), script);
    for _ in 0..1000 {
        if last == wanted {
            return;
        }
        spin_for_at_most(servo_test, Duration::from_millis(10), || true);
        last = evaluate_javascript(servo_test, webview.clone(), script);
    }
    panic!("{script}: wanted {wanted:?}, got {last:?}");
}

fn check(servo_test: &ServoTest, url: url::Url, window: &str) {
    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(url)
        .build();
    spin_for_at_most(servo_test, Duration::from_secs(15), || {
        webview.load_status() != LoadStatus::Complete
    });

    let run = |script: String| {
        evaluate_javascript(
            servo_test,
            webview.clone(),
            format!("{{ const w = {window}; {script}; }} null"),
        )
        .expect("the script runs");
    };
    let wait = |script: &str, wanted: &str| {
        let script = format!("(() => {{ const w = {window}; return {script}; }})()");
        wait_for(servo_test, &webview, &script, wanted);
    };
    wait("typeof w.push", "function");

    let entries: Vec<&str> = std::iter::once("plain")
        .chain(KINDS.iter().copied())
        .chain(["plain"])
        .collect();
    for kind in &entries {
        run(format!("w.push('{kind}')"));
        wait("String(w.said)", "pushed");
    }

    let plain = r#"{"kind":"plain","value":"plain"}"#;
    // What the page shows on an entry: its path, its state and the state of `popstate`.
    let arrives = |step: &str, kind: &str| {
        let state = if kind == "plain" { plain } else { "none" };
        run(format!("w.popped = ''; w.history.{step}()"));
        wait(
            "[w.location.pathname, w.shown(w.history.state), w.popped].join(' ')",
            &format!("/{kind} {state} {state}"),
        );
    };
    // Back to the first entry and forward again, which reads each stored state twice.
    for kind in entries[..entries.len() - 1].iter().rev() {
        arrives("back", kind);
    }
    for kind in &entries[1..] {
        arrives("forward", kind);
    }
}

fn test_structured_history_state(multiprocess: bool) {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = multiprocess;
        let mut preferences = servo::Preferences::default();
        preferences.network_proxy_mode = "none".into();
        preferences.dom_crypto_subtle_enabled = true;
        builder.opts(opts).preferences(preferences)
    });
    let (_server, url) = make_server(
        |request: HyperRequest<Incoming>,
         response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            let body = match request.uri().path() {
                "/with-frame" => "<!DOCTYPE html><iframe src='/frame'></iframe>",
                _ => PAGE,
            };
            response
                .headers_mut()
                .insert(CONTENT_TYPE, HeaderValue::from_static("text/html"));
            *response.body_mut() = make_body(body.as_bytes().to_vec());
        },
    );
    let url = url.url().into_url();

    check(&servo_test, url.join("page").unwrap(), "window");
    check(
        &servo_test,
        url.join("with-frame").unwrap(),
        "document.querySelector('iframe').contentWindow",
    );
}

fn test_structured_history_state_in_one_process() {
    test_structured_history_state(false);
}

fn test_structured_history_state_in_several_processes() {
    test_structured_history_state(true);
}
