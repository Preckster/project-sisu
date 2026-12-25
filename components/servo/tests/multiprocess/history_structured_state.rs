// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A `history.state` that holds more than plain data comes back whole (issue #1454): after a
//! traversal, and in a page that history loads again because it was let go.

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
    test_structured_history_state_of_a_page_let_go_in_one_process,
    test_structured_history_state_of_a_page_let_go_in_several_processes,
];

const PAGE: &str = r#"<!DOCTYPE html><script>
window.atLoad = history.state === null ? 'null' : 'state';

async function make() {
    const image = new ImageData(new Uint8ClampedArray([1, 2, 3, 255, 4, 5, 6, 255]), 2, 1);
    return {
        image,
        bitmap: await createImageBitmap(image),
        blob: new Blob(['blob text'], {type: 'text/plain'}),
        file: new File(['file text'], 'a.txt', {type: 'text/plain', lastModified: 5}),
        rect: new DOMRect(1, 2, 3, 4),
        point: new DOMPoint(5, 6, 7, 8),
        matrix: new DOMMatrix([1, 2, 3, 4, 5, 6]),
        quad: new DOMQuad({x: 9}, {y: 10}, {x: 11}, {y: 12}),
        exception: new DOMException('gone', 'NotFoundError'),
        quota: new QuotaExceededError('full', {quota: 5, requested: 9}),
        key: await crypto.subtle.importKey(
            'raw', new Uint8Array([1, 2, 3, 4]), {name: 'HMAC', hash: 'SHA-256'}, true, ['sign']),
    };
}

async function describe(s) {
    const canvas = document.createElement('canvas');
    canvas.width = 2;
    canvas.height = 1;
    const context = canvas.getContext('2d');
    context.drawImage(s.bitmap, 0, 0);
    return [
        s.image.width, s.image.height, s.image.data.join(),
        context.getImageData(0, 0, 2, 1).data.join(),
        s.blob.type, await s.blob.text(),
        s.file.name, s.file.lastModified, await s.file.text(),
        s.rect.x, s.rect.y, s.rect.width, s.rect.height,
        s.point.x, s.point.y, s.point.z, s.point.w,
        s.matrix.toString(),
        s.quad.p1.x, s.quad.p2.y, s.quad.p3.x, s.quad.p4.y,
        s.exception.name, s.exception.message,
        s.quota.message, s.quota.quota, s.quota.requested,
        new Uint8Array(await crypto.subtle.exportKey('raw', s.key)).join(),
    ].join('|');
}

// Says 'same' if `state` holds what `make` makes.
function compare(state) {
    window.said = '';
    (async () => {
        const got = await describe(state);
        const wanted = await describe(await make());
        window.said = got === wanted ? 'same' : got + ' instead of ' + wanted;
    })().catch(error => window.said = String(error));
}

function push(path) {
    window.said = '';
    make().then(state => {
        history.pushState(state, '', path);
        window.said = 'pushed';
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

/// The window whose history is moved: the tab's, or that of the frame in it.
struct Case<'a> {
    servo_test: &'a ServoTest,
    webview: WebView,
    window: &'static str,
}

impl Case<'_> {
    fn run(&self, script: &str) {
        evaluate_javascript(
            self.servo_test,
            self.webview.clone(),
            format!("{{ const w = {}; {script}; }} null", self.window),
        )
        .expect("the script runs");
    }

    fn wait(&self, script: &str, wanted: &str) {
        let script = format!(
            "(() => {{ const w = {}; return {script}; }})()",
            self.window
        );
        wait_for(self.servo_test, &self.webview, &script, wanted);
    }

    /// Where the window is, once a document there has run its script.
    fn wait_for_path(&self, path: &str) {
        self.wait(
            "typeof w.compare === 'function' ? w.location.pathname : 'loading'",
            path,
        );
    }

    fn push(&self, path: &str) {
        self.run(&format!("w.push('{path}')"));
        self.wait("String(w.said)", "pushed");
    }

    /// `history.state` is whole.
    fn state_is_whole(&self) {
        self.run("w.compare(w.history.state)");
        self.wait("String(w.said)", "same");
    }
}

fn traversals(case: &Case) {
    case.push("/pushed");
    case.state_is_whole();
    // The second round reads the stored data again.
    for _ in 0..2 {
        case.run("w.history.back()");
        case.wait(
            "w.location.pathname + ' ' + w.history.state",
            case.path_and_no_state(),
        );
        case.run("w.history.forward()");
        case.wait_for_path("/pushed");
        case.state_is_whole();
    }

    // A state that was read earlier keeps its blob after a later reading is collected.
    case.run("w.history.back()");
    case.wait("String(w.history.state)", "null");
    case.run("w.history.forward()");
    case.wait_for_path("/pushed");
    case.run("w.kept = w.history.state; w.history.back()");
    case.wait("String(w.history.state)", "null");
    case.run("w.history.forward()");
    case.wait_for_path("/pushed");
    case.run("w.history.back()");
    case.wait("String(w.history.state)", "null");
    for _ in 0..3 {
        case.run("w.collected = 'no'; w.TestUtils.gc().then(() => w.collected = 'yes')");
        case.wait("w.collected", "yes");
    }
    case.run("w.compare(w.kept)");
    case.wait("String(w.said)", "same");
}

impl Case<'_> {
    fn path_and_no_state(&self) -> &'static str {
        if self.window == "window" {
            "/page null"
        } else {
            "/frame null"
        }
    }
}

fn let_go(case: &Case) {
    case.push("/pushed");
    case.run("w.history.pushState('second', '', '/second')");
    case.run("w.location.href = '/other'");
    case.wait_for_path("/other");

    // Back to the entry that the page was left on: it is loaded again, and has its state before
    // its first script runs.
    case.run("w.history.back()");
    case.wait_for_path("/second");
    case.wait("w.atLoad + ' ' + w.history.state", "state second");
    // An entry of the page that was let go, in the page that took its place.
    case.run("w.history.back()");
    case.wait_for_path("/pushed");
    case.state_is_whole();

    // And straight to such an entry from elsewhere.
    case.run("w.location.href = '/other'");
    case.wait_for_path("/other");
    case.run("w.history.back()");
    case.wait_for_path("/pushed");
    case.wait("w.atLoad", "state");
    case.state_is_whole();

    // The new document may replace a state that the one before stored, and push beside it.
    case.run("w.history.replaceState('again', '')");
    case.wait("String(w.history.state)", "again");
    case.run("w.history.pushState('more', '', '/more'); w.history.back()");
    case.wait(
        "w.location.pathname + ' ' + w.history.state",
        "/pushed again",
    );
    case.run("w.location.href = '/other'");
    case.wait_for_path("/other");
    case.run("w.history.back()");
    case.wait_for_path("/pushed");
    case.wait("w.atLoad + ' ' + w.history.state", "state again");
}

fn test_structured_history_state(multiprocess: bool, history_length: i64, steps: fn(&Case)) {
    let servo_test = ServoTest::new_with_builder(|builder| {
        let mut opts = opts::Opts::default();
        opts.multiprocess = multiprocess;
        let mut preferences = servo::Preferences::default();
        preferences.network_proxy_mode = "none".into();
        preferences.dom_testutils_enabled = true;
        preferences.dom_crypto_subtle_enabled = true;
        preferences.session_history_max_length = history_length;
        builder.opts(opts).preferences(preferences)
    });
    let (_server, url) = make_server(
        move |request: HyperRequest<Incoming>,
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

    for (path, window) in [
        ("page", "window"),
        (
            "with-frame",
            "document.querySelector('iframe').contentWindow",
        ),
    ] {
        let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
            .url(url.join(path).unwrap())
            .build();
        spin_for_at_most(&servo_test, Duration::from_secs(15), || {
            webview.load_status() != LoadStatus::Complete
        });
        let case = Case {
            servo_test: &servo_test,
            webview,
            window,
        };
        case.wait_for_path(if window == "window" {
            "/page"
        } else {
            "/frame"
        });
        steps(&case);
    }
}

fn test_structured_history_state_in_one_process() {
    test_structured_history_state(false, 20, traversals);
}

fn test_structured_history_state_in_several_processes() {
    test_structured_history_state(true, 20, traversals);
}

fn test_structured_history_state_of_a_page_let_go_in_one_process() {
    test_structured_history_state(false, 0, let_go);
}

fn test_structured_history_state_of_a_page_let_go_in_several_processes() {
    test_structured_history_state(true, 0, let_go);
}
