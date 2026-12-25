// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The `lastModified` of a `File` (issue #1602): any number a page can give, and the date of
//! a chosen file.

use std::rc::Rc;
use std::time::{Duration, UNIX_EPOCH};

use http::header::{CONTENT_TYPE, HeaderValue};
use http_body_util::combinators::BoxBody;
use hyper::body::{Bytes, Incoming};
use hyper::{Request as HyperRequest, Response as HyperResponse};
use net::test_util::{make_body, make_server};
use servo::{Preferences, WebViewBuilder};

use crate::common::{ServoTest, WebViewDelegateImpl};
use crate::wait_for_title;

tests![test_file_dates_are_the_numbers_that_were_given];

/// `FILE` stands for the path of a file that was changed 1.5 seconds before the Unix epoch.
const DATES: &str = r#"<!DOCTYPE html><title>reading</title><input type="file"><script>
// What is given and what `long long` makes of it: not a number and the infinities are 0, and
// the rest is taken modulo 2^64.
const cases = [
    [NaN, 0],
    [Infinity, 0],
    [-Infinity, 0],
    [Number.MAX_VALUE, 0],
    [-Number.MAX_VALUE, 0],
    [Number.MIN_VALUE, 0],
    [2 ** 63, -(2 ** 63)],
    [-(2 ** 63), -(2 ** 63)],
    [2 ** 62, 2 ** 62],
    [-(2 ** 62), -(2 ** 62)],
    [2 ** 64 + 4096, 4096],
    [Number.MAX_SAFE_INTEGER, Number.MAX_SAFE_INTEGER],
    [Number.MIN_SAFE_INTEGER, Number.MIN_SAFE_INTEGER],
    [8.64e15, 8.64e15],
    [-8.64e15, -8.64e15],
    [-1, -1],
    [42, 42],
];

const failures = [];
const expect = (what, seen, wanted) => {
    if (!Object.is(seen, wanted)) {
        failures.push(`${what}: ${seen}, not ${wanted}`);
    }
};

const request = made => new Promise((resolve, reject) => {
    made.onsuccess = () => resolve(made.result);
    made.onerror = event => {
        event.preventDefault();
        reject(made.error);
    };
});

async function run() {
    const open = indexedDB.open('dates');
    open.onupgradeneeded = () =>
        open.result.createObjectStore('files', { keyPath: 'lastModifiedDate' });
    const database = await request(open);

    for (const [given, wanted] of cases) {
        const file = new File(['x'], 'name', { lastModified: given });
        expect(`${given}`, file.lastModified, wanted);

        expect(`${given} cloned`, structuredClone(file).lastModified, wanted);

        const form = new FormData();
        form.append('file', file, 'other');
        expect(`${given} renamed`, form.get('file').lastModified, wanted);

        // The key of the store is a Date of that number, which there is only up to 8.64e15.
        const store = database.transaction('files', 'readwrite').objectStore('files');
        let key;
        try {
            key = (await request(store.put(file))).getTime();
        } catch (error) {
            key = error.name;
        }
        expect(`${given} as a key`, key, Math.abs(wanted) <= 8.64e15 ? wanted : 'DataError');
    }

    const input = document.querySelector('input');
    input.selectFiles([FILE]);
    while (!input.files.length) {
        await new Promise(resolve => setTimeout(resolve, 10));
    }
    expect('chosen file', input.files[0].lastModified, -1500);
}

run().then(
    () => document.title = failures.length ? failures.slice(0, 5).join('; ') : 'read',
    error => document.title = `error: ${error}`,
);
</script>"#;

/// Issue #1602: a date that no date of the system can hold is kept, and the page goes on.
fn test_file_dates_are_the_numbers_that_were_given() {
    let servo_test = ServoTest::new_with_builder(|builder| {
        builder.preferences(Preferences {
            dom_indexeddb_enabled: true,
            dom_testing_html_input_element_select_files_enabled: true,
            ..Preferences::default()
        })
    });
    let directory = tempfile::tempdir().expect("a directory");
    let path = directory.path().join("old");
    std::fs::File::create(&path)
        .expect("a file")
        .set_modified(UNIX_EPOCH - Duration::from_millis(1500))
        .expect("a date");
    let page = DATES.replace("FILE", &format!("{:?}", path.to_str().expect("a path")));
    let (server, url) = make_server(
        move |_: HyperRequest<Incoming>,
              response: &mut HyperResponse<BoxBody<Bytes, hyper::Error>>| {
            response
                .headers_mut()
                .insert(CONTENT_TYPE, HeaderValue::from_static("text/html"));
            *response.body_mut() = make_body(page.clone().into_bytes());
        },
    );

    let webview = WebViewBuilder::new(servo_test.servo(), servo_test.rendering_context.clone())
        .url(url.join("/page").expect("a URL").into_url())
        .delegate(Rc::new(WebViewDelegateImpl::default()))
        .build();
    let read = wait_for_title(&servo_test, &webview, "read");
    let title = webview.page_title();
    let _ = server.close();

    assert!(read, "title: {title:?}");
}
