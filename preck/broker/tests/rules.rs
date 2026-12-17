// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The rules of the first process, one check to a test (issue #95).
//!
//! Each test says what a content process that holds one site may ask for and may not, for every
//! message that its check covers. Take the check out of the code (the function named in the
//! comment of each test) and its test fails, and the others do not: that is how each one was shown
//! to be needed. The table of `docs/design/process-broker.md` lists the checks by the same
//! numbers.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::{Duration, Instant};

use cookie::Cookie;
use embedder_traits::{
    ClipboardReader, EmbedderMsg, PermissionAnswer, PermissionFeature, PermissionSource,
};
use hyper_serde::Serde;
use net_traits::blob_url_store::UrlWithBlobClaim;
use net_traits::policy_container::PolicyContainer;
use net_traits::request::{
    InsecureRequestsPolicy, Origin, PreloadedResources, Referrer, RequestBuilder, RequestClient,
    RequestMode,
};
use net_traits::{CookieSource, CoreResourceMsg, FetchChannels, ResourceThreads};
use preck_broker::{
    ProcessRecord, USER_ACTION_WINDOW, admit_worker, embedder, may_start_worker, resource, storage,
    worker_origin,
};
use servo_base::generic_channel::{GenericCallback, channel};
use servo_base::id::{CookieStoreId, PipelineNamespace, TEST_NAMESPACE, TEST_WEBVIEW_ID};
// The list of public suffixes is read through the resource reader, as in the engine.
use servo_default_resources as _;
use servo_url::{ImmutableOrigin, ServoUrl};
use storage_traits::cache_storage::CacheStorageThreadMessage;
use storage_traits::client_storage::{
    ClientStorageThreadHandle, ClientStorageThreadMessage, StorageProxyMap,
};
use storage_traits::indexeddb::{IndexedDBThreadMsg, SyncOperation};
use storage_traits::webstorage_thread::{WebStorageThreadMsg, WebStorageType};
use uuid::Uuid;

fn url(text: &str) -> ServoUrl {
    ServoUrl::parse(text).expect("an address")
}

fn own() -> ServoUrl {
    url("http://www.own.example/page.html")
}

fn other() -> ServoUrl {
    url("https://shop.other.example/basket")
}

fn origin(url: &ServoUrl) -> ImmutableOrigin {
    url.origin()
}

/// A process that holds one site and nothing else.
fn holding_one_site() -> std::sync::Arc<ProcessRecord> {
    let record = ProcessRecord::quiet("test");
    record.hold_url(&own());
    record
}

fn cookie_store_id() -> CookieStoreId {
    // The namespace of ids is one for each thread, and each test runs on a thread of its own.
    thread_local! {
        static INSTALLED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    }
    INSTALLED.with(|installed| {
        if !installed.replace(true) {
            PipelineNamespace::install(TEST_NAMESPACE);
        }
    });
    CookieStoreId::new()
}

fn proxy(bottle_id: i64) -> StorageProxyMap {
    let (handle, _port) = channel::<ClientStorageThreadMessage>().expect("a channel");
    StorageProxyMap {
        bottle_id,
        handle: ClientStorageThreadHandle::new(handle),
    }
}

/// One message of the network for each kind that asks for the cookies of an address. (Not
/// `DeleteCookie`: check 6 refuses it from a content process whatever the address.)
fn cookie_messages(of: &ServoUrl, source: CookieSource) -> Vec<(&'static str, CoreResourceMsg)> {
    let (string_reply, _a) = channel().expect("a channel");
    let (list_reply, _b) = channel().expect("a channel");
    let (confirm_reply, _c) = channel().expect("a channel");
    let listener = GenericCallback::new(|_| {}).expect("a callback");
    vec![
        (
            "SetCookieForUrl",
            CoreResourceMsg::SetCookieForUrl(
                of.clone(),
                Serde(Cookie::new("a", "b")),
                source,
                Some(confirm_reply),
            ),
        ),
        (
            "SetCookiesForUrl",
            CoreResourceMsg::SetCookiesForUrl(of.clone(), Vec::new(), source),
        ),
        (
            "SetCookieForUrlAsync",
            CoreResourceMsg::SetCookieForUrlAsync(
                cookie_store_id(),
                of.clone(),
                Serde(Cookie::new("a", "b")),
                source,
            ),
        ),
        (
            "GetCookieStringForUrl",
            CoreResourceMsg::GetCookieStringForUrl(of.clone(), string_reply, source),
        ),
        (
            "GetCookiesForUrl",
            CoreResourceMsg::GetCookiesForUrl(of.clone(), list_reply, source),
        ),
        (
            "GetCookieDataForUrlAsync",
            CoreResourceMsg::GetCookieDataForUrlAsync(cookie_store_id(), of.clone(), None),
        ),
        (
            "GetAllCookieDataForUrlAsync",
            CoreResourceMsg::GetAllCookieDataForUrlAsync(cookie_store_id(), of.clone(), None),
        ),
        (
            "NewCookieListener",
            CoreResourceMsg::NewCookieListener(cookie_store_id(), listener, of.clone()),
        ),
    ]
}

/// A client of a request, whose origin is `origin`.
fn client_of(origin: Origin) -> RequestClient {
    RequestClient {
        preloaded_resources: PreloadedResources::default(),
        policy_container: Arc::new(PolicyContainer::default()),
        origin,
        is_nested_browsing_context: false,
        insecure_requests_policy: InsecureRequestsPolicy::DoNotUpgrade,
        upgrade_insecure_navigations_set: HashSet::new(),
        has_trustworthy_ancestor_origin: false,
        network_partition_key: None,
        top_level_url: None,
    }
}

fn fetch(of: &str) -> CoreResourceMsg {
    CoreResourceMsg::Fetch(
        RequestBuilder::new(
            Some(TEST_WEBVIEW_ID),
            UrlWithBlobClaim::for_url(url(of)).expect("not a blob address"),
            Referrer::NoReferrer,
        )
        // A request that is made for the process's own origin, as a page's requests are. One whose
        // origin is its client's names a client (check 7).
        .origin(origin(&own())),
        FetchChannels::Prefetch,
    )
}

/// Check 1, cookies: `cookies_of` in `src/resource.rs`.
#[test]
fn check_1_cookies_of_a_site_that_the_process_does_not_hold_are_refused() {
    let record = holding_one_site();
    for (name, message) in cookie_messages(&other(), CookieSource::NonHTTP) {
        let refused = resource::check(&record, &message)
            .expect_err(&format!("{name} for another site must be refused"));
        assert_eq!(refused.message, name);
        assert!(
            refused.reason.contains("other.example"),
            "{}",
            refused.reason
        );
        assert!(refused.reason.contains("own.example"), "{}", refused.reason);
    }
    // Its own site, on another host of it, is allowed for every one of them.
    for of in [own(), url("https://login.own.example/")] {
        for (name, message) in cookie_messages(&of, CookieSource::NonHTTP) {
            resource::check(&record, &message)
                .unwrap_or_else(|refused| panic!("{name} for {of}: {}", refused.reason));
        }
    }
    // An address that names no site names no other site's cookies.
    for (name, message) in cookie_messages(&url("data:text/plain,hi"), CookieSource::NonHTTP) {
        resource::check(&record, &message)
            .unwrap_or_else(|refused| panic!("{name}: {}", refused.reason));
    }
}

/// Check 1, the source: `cookie_source` in `src/resource.rs`. A content process cannot read or
/// set an `HttpOnly` cookie, not even of a site that it holds.
#[test]
fn check_1_a_content_process_cannot_read_or_set_an_httponly_cookie_of_a_site_it_holds() {
    let record = holding_one_site();
    let has_a_source = [
        "SetCookieForUrl",
        "SetCookiesForUrl",
        "SetCookieForUrlAsync",
        "GetCookieStringForUrl",
        "GetCookiesForUrl",
    ];
    let mut refused_count = 0;
    for (name, message) in cookie_messages(&own(), CookieSource::HTTP) {
        let result = resource::check(&record, &message);
        if has_a_source.contains(&name) {
            let refused = result.expect_err(&format!("{name} with the HTTP source"));
            assert_eq!(refused.message, name);
            assert!(refused.reason.contains("HttpOnly"), "{}", refused.reason);
            refused_count += 1;
        } else {
            // The messages that have no source are the other half of check 1's business.
            result.unwrap_or_else(|refused| panic!("{name}: {}", refused.reason));
        }
    }
    assert_eq!(refused_count, has_a_source.len());
    // The same messages as a script sends them are passed on.
    for (name, message) in cookie_messages(&own(), CookieSource::NonHTTP) {
        resource::check(&record, &message)
            .unwrap_or_else(|refused| panic!("{name}: {}", refused.reason));
    }

    // Through the channel that a content process is given: its question about its own site's
    // cookies with the HTTP source is answered with nothing, counted, and not passed on; the
    // same question as a script asks it goes on.
    let (core, core_port) = channel::<CoreResourceMsg>().expect("a channel");
    let worker = admit_worker(
        "test http source".to_owned(),
        &origin(&own()),
        &ResourceThreads::new(core),
    );
    let patience = Duration::from_secs(60);
    let (reply, answer) = channel().expect("a channel");
    worker
        .resource_threads
        .core_thread
        .send(CoreResourceMsg::GetCookieStringForUrl(
            own(),
            reply,
            CookieSource::HTTP,
        ))
        .expect("the gate takes the message");
    match answer.try_recv_timeout(patience) {
        Ok(answered) => assert_eq!(answered, None),
        Err(_) => panic!("the gate did not answer the refused request"),
    }
    assert_eq!(worker.record.refused(), 1);
    let (reply, _answer) = channel().expect("a channel");
    worker
        .resource_threads
        .core_thread
        .send(CoreResourceMsg::GetCookieStringForUrl(
            own(),
            reply,
            CookieSource::NonHTTP,
        ))
        .expect("the gate takes the message");
    match core_port.try_recv_timeout(patience) {
        Ok(CoreResourceMsg::GetCookieStringForUrl(asked, _, source)) => {
            assert_eq!(asked, own());
            assert_eq!(source, CookieSource::NonHTTP);
        },
        _ => panic!("the network was not asked for the cookies of the process's own site"),
    }
}

/// Check 2, storage by origin: `storage_of` in `src/storage.rs`.
#[test]
fn check_2_storage_of_an_origin_that_the_process_does_not_hold_is_refused() {
    let record = holding_one_site();
    let web_storage = |of: &ServoUrl| {
        let o = origin(of);
        let (length, _a) = channel().expect("a channel");
        let (key, _b) = channel().expect("a channel");
        let (keys, _c) = channel().expect("a channel");
        let (get, _d) = channel().expect("a channel");
        let (set, _e) = channel().expect("a channel");
        let (remove, _f) = channel().expect("a channel");
        let (clear, _g) = channel().expect("a channel");
        vec![
            (
                "Length",
                WebStorageThreadMsg::Length(
                    length,
                    WebStorageType::Local,
                    TEST_WEBVIEW_ID,
                    o.clone(),
                ),
            ),
            (
                "Key",
                WebStorageThreadMsg::Key(key, WebStorageType::Local, TEST_WEBVIEW_ID, o.clone(), 0),
            ),
            (
                "Keys",
                WebStorageThreadMsg::Keys(
                    keys,
                    WebStorageType::Session,
                    TEST_WEBVIEW_ID,
                    o.clone(),
                ),
            ),
            (
                "GetItem",
                WebStorageThreadMsg::GetItem(
                    get,
                    WebStorageType::Local,
                    TEST_WEBVIEW_ID,
                    o.clone(),
                    "k".to_owned(),
                ),
            ),
            (
                "SetItem",
                WebStorageThreadMsg::SetItem(
                    set,
                    WebStorageType::Local,
                    TEST_WEBVIEW_ID,
                    o.clone(),
                    "k".to_owned(),
                    "v".to_owned(),
                ),
            ),
            (
                "RemoveItem",
                WebStorageThreadMsg::RemoveItem(
                    remove,
                    WebStorageType::Local,
                    TEST_WEBVIEW_ID,
                    o.clone(),
                    "k".to_owned(),
                ),
            ),
            (
                "Clear",
                WebStorageThreadMsg::Clear(clear, WebStorageType::Local, TEST_WEBVIEW_ID, o),
            ),
        ]
    };
    for (name, message) in web_storage(&other()) {
        let refused = storage::check_web_storage(&record, &message)
            .expect_err(&format!("{name} on another origin must be refused"));
        assert_eq!(refused.message, name);
        assert!(
            refused.reason.contains("https://shop.other.example"),
            "{}",
            refused.reason
        );
    }
    for (name, message) in web_storage(&own()) {
        storage::check_web_storage(&record, &message)
            .unwrap_or_else(|refused| panic!("{name}: {}", refused.reason));
    }

    // IndexedDB, the client-storage thread's questions about an origin, and the Cache API.
    let databases = |of: &ServoUrl| {
        let callback =
            profile_traits::generic_callback::GenericCallback::new(|_| {}).expect("a callback");
        IndexedDBThreadMsg::Sync(SyncOperation::GetDatabases(callback, origin(of)))
    };
    assert!(storage::check_indexed_db(&record, &databases(&other())).is_err());
    assert!(storage::check_indexed_db(&record, &databases(&own())).is_ok());

    let persisted = |of: &ServoUrl| {
        let (callback, _r) = GenericCallback::new_blocking().expect("a callback");
        ClientStorageThreadMessage::Persisted {
            origin: origin(of),
            sender: callback,
        }
    };
    assert!(storage::check_client_storage(&record, &persisted(&other())).is_err());
    assert!(storage::check_client_storage(&record, &persisted(&own())).is_ok());

    let names = |of: &ServoUrl| {
        let (callback, _r) = GenericCallback::new_blocking().expect("a callback");
        CacheStorageThreadMessage::CacheNames {
            origin: origin(of),
            callback,
        }
    };
    assert!(storage::check_cache_storage(&record, &names(&other())).is_err());
    assert!(storage::check_cache_storage(&record, &names(&own())).is_ok());

    // An opaque origin names no site.
    let (reply, _r) = channel().expect("a channel");
    assert!(
        storage::check_web_storage(
            &record,
            &WebStorageThreadMsg::Length(
                reply,
                WebStorageType::Local,
                TEST_WEBVIEW_ID,
                ImmutableOrigin::new_opaque()
            )
        )
        .is_ok()
    );
}

/// Check 3, bottles: `bottle_of` in `src/storage.rs`.
#[test]
fn check_3_a_bottle_that_the_first_process_did_not_give_is_refused() {
    let record = holding_one_site();
    let (reply, _a) = channel().expect("a channel");
    let create = ClientStorageThreadMessage::CreateDatabase {
        bottle_id: 41,
        name: "d".to_owned(),
        sender: reply,
    };
    let refused =
        storage::check_client_storage(&record, &create).expect_err("a bottle it was not given");
    assert!(refused.reason.contains("41"), "{}", refused.reason);

    let callback =
        profile_traits::generic_callback::GenericCallback::new(|_| {}).expect("a callback");
    let open = IndexedDBThreadMsg::Sync(SyncOperation::OpenDatabase(
        callback,
        origin(&own()),
        "d".to_owned(),
        None,
        Uuid::nil(),
        proxy(41),
    ));
    assert!(
        storage::check_indexed_db(&record, &open).is_err(),
        "its own origin, a bottle it was not given"
    );

    let (callback, _c) = GenericCallback::new_blocking().expect("a callback");
    let has = CacheStorageThreadMessage::HasCache {
        cache_name: "c".to_owned(),
        callback,
        proxy: proxy(41),
        origin: origin(&own()),
    };
    assert!(storage::check_cache_storage(&record, &has).is_err());

    // Once the first process has given it the bottle, all three pass.
    record.grant_bottle(41);
    let (reply, _d) = channel().expect("a channel");
    let create = ClientStorageThreadMessage::CreateDatabase {
        bottle_id: 41,
        name: "d".to_owned(),
        sender: reply,
    };
    assert!(storage::check_client_storage(&record, &create).is_ok());
    let (callback, _e) = GenericCallback::new_blocking().expect("a callback");
    let has = CacheStorageThreadMessage::HasCache {
        cache_name: "c".to_owned(),
        callback,
        proxy: proxy(41),
        origin: origin(&own()),
    };
    assert!(storage::check_cache_storage(&record, &has).is_ok());
}

/// Check 4, `file:`: `file_request` in `src/resource.rs`.
#[test]
fn check_4_a_file_request_from_a_page_that_is_not_a_file_page_is_refused() {
    let record = holding_one_site();
    let refused =
        resource::check(&record, &fetch("file:///etc/hostname")).expect_err("a file: request");
    assert_eq!(refused.message, "Fetch");
    assert!(
        refused.reason.contains("file:///etc/hostname"),
        "{}",
        refused.reason
    );
    assert!(resource::check(&record, &fetch("http://www.own.example/picture.png")).is_ok());
    assert!(resource::check(&record, &fetch("https://shop.other.example/picture.png")).is_ok());

    // The same for the request of a redirect.
    let (callback, _r) = GenericCallback::new_blocking().expect("a callback");
    let redirect = CoreResourceMsg::FetchRedirect(
        RequestBuilder::new(
            Some(TEST_WEBVIEW_ID),
            UrlWithBlobClaim::for_url(url("file:///etc/hostname")).expect("not a blob address"),
            Referrer::NoReferrer,
        )
        .origin(origin(&own())),
        net_traits::response::ResponseInit {
            url: url("http://www.own.example/"),
            headers: http::HeaderMap::new(),
            status_code: 302,
            referrer: None,
            location_url: None,
        },
        callback,
    );
    assert!(resource::check(&record, &redirect).is_err());

    // A process that holds a file: page may ask for file: resources.
    record.hold_url(&url("file:///home/user/page.html"));
    assert!(resource::check(&record, &fetch("file:///home/user/picture.png")).is_ok());
}

/// Check 5, the clipboard: `clipboard_read` in `src/embedder.rs`.
#[test]
fn check_5_the_clipboard_is_read_only_after_a_user_action() {
    let record = holding_one_site();
    let read = || {
        let (callback, _r) = GenericCallback::new_blocking().expect("a callback");
        EmbedderMsg::GetClipboardText(TEST_WEBVIEW_ID, ClipboardReader::Person, callback)
    };
    let refused = embedder::check(&record, &read()).expect_err("no user action yet");
    assert_eq!(refused.message, "GetClipboardText");
    assert!(
        refused.reason.contains("done nothing"),
        "{}",
        refused.reason
    );

    record.note_user_action();
    assert!(embedder::check(&record, &read()).is_ok());

    // A user action that is older than the window does not count.
    record.note_user_action_at(Instant::now() - USER_ACTION_WINDOW - Duration::from_secs(1));
    assert!(embedder::check(&record, &read()).is_err());

    // The clipboard can be written and cleared as before (not checked: see the table).
    assert!(
        embedder::check(
            &record,
            &EmbedderMsg::SetClipboardText(TEST_WEBVIEW_ID, "x".to_owned())
        )
        .is_ok()
    );
}

/// Check 7, on whose behalf a request is made: `made_for_a_held_origin` in `src/resource.rs`.
#[test]
fn check_7_a_request_made_for_an_origin_that_the_process_does_not_hold_is_refused() {
    let record = holding_one_site();
    let request_for = |origin_of: &ServoUrl| {
        RequestBuilder::new(
            Some(TEST_WEBVIEW_ID),
            UrlWithBlobClaim::for_url(url("https://shop.other.example/api"))
                .expect("not a blob address"),
            Referrer::NoReferrer,
        )
        .origin(origin(origin_of))
    };
    let fetch = |builder| CoreResourceMsg::Fetch(builder, FetchChannels::Prefetch);

    // Another site's address, asked for by a page of its own site: an ordinary request.
    assert!(resource::check(&record, &fetch(request_for(&own()))).is_ok());
    // The same request, made for another site's origin, would carry that site's cookies.
    let refused = resource::check(&record, &fetch(request_for(&other())))
        .expect_err("a request made for another origin");
    assert_eq!(refused.message, "Fetch");
    assert!(
        refused.reason.contains("https://shop.other.example"),
        "{}",
        refused.reason
    );
    // An opaque origin names no site.
    assert!(resource::check(&record, &fetch(request_for(&url("data:text/plain,hi")))).is_ok());

    // An origin that is the client's must have a client: the network panics on a request that
    // says `Origin::Client` and names none.
    let no_client = RequestBuilder::new(
        Some(TEST_WEBVIEW_ID),
        UrlWithBlobClaim::for_url(url("https://shop.other.example/api")).expect("not a blob"),
        Referrer::NoReferrer,
    );
    assert!(matches!(no_client.origin, Origin::Client) && no_client.client.is_none());
    let refused = resource::check(&record, &fetch(no_client.clone()))
        .expect_err("an origin that is the client's, and no client");
    assert!(
        refused.reason.contains("named no client"),
        "{}",
        refused.reason
    );
    // With a client of its own site it is an ordinary request.
    assert!(
        resource::check(
            &record,
            &fetch(
                no_client
                    .clone()
                    .client(client_of(Origin::Origin(origin(&own()))))
            )
        )
        .is_ok()
    );

    // The origin of a client is an origin, never "the client's": the network panics on a request
    // whose client says `Origin::Client`, so it is refused in both shapes, whatever the request
    // says its own origin is (and the same request with an origin as the client's is passed).
    for (shape, builder) in [
        ("origin of the request is the client's", no_client),
        ("origin of the request is its own", request_for(&own())),
    ] {
        let refused = resource::check(&record, &fetch(builder.client(client_of(Origin::Client))))
            .expect_err(&format!("a client whose origin is the client's: {shape}"));
        assert!(
            refused.reason.contains("which no client has"),
            "{shape}: {}",
            refused.reason
        );
    }

    // The origin of the client is held to the same rule, whatever the origin of the request says.
    let own_request = request_for(&own());
    let refused = resource::check(
        &record,
        &fetch(
            own_request
                .clone()
                .client(client_of(Origin::Origin(origin(&other())))),
        ),
    )
    .expect_err("a client of another site's origin");
    assert!(
        refused.reason.contains("https://shop.other.example"),
        "{}",
        refused.reason
    );
    assert!(
        resource::check(
            &record,
            &fetch(own_request.client(client_of(Origin::Origin(origin(&own())))))
        )
        .is_ok()
    );

    // An IP address is a site of its own: a process that holds one loopback address does not
    // hold another.
    let by_ip = ProcessRecord::quiet("test");
    by_ip.hold_url(&url("http://127.0.0.1:8000/page.html"));
    assert!(
        resource::check(&by_ip, &fetch(request_for(&url("http://127.0.0.1:9000/")))).is_ok(),
        "the same host on another port is the same site"
    );
    let refused = resource::check(&by_ip, &fetch(request_for(&url("http://127.0.0.2:8000/"))))
        .expect_err("another IP address");
    assert!(refused.reason.contains("127.0.0.2"), "{}", refused.reason);
    assert!(
        resource::check(
            &by_ip,
            &CoreResourceMsg::GetCookieStringForUrl(
                url("http://127.0.0.2:8000/"),
                channel().expect("a channel").0,
                CookieSource::NonHTTP
            )
        )
        .is_err()
    );
}

/// Check 8, navigation: `navigation_to_a_held_site` in `src/resource.rs`.
#[test]
fn check_8_a_navigation_to_a_page_that_the_first_process_did_not_put_there_is_refused() {
    let record = holding_one_site();
    let navigation = |to: &str| {
        CoreResourceMsg::Fetch(
            RequestBuilder::new(
                Some(TEST_WEBVIEW_ID),
                UrlWithBlobClaim::for_url(url(to)).expect("not a blob address"),
                Referrer::NoReferrer,
            )
            .origin(origin(&own()))
            .mode(RequestMode::Navigate),
            FetchChannels::Prefetch,
        )
    };
    assert!(resource::check(&record, &navigation("http://www.own.example/next.html")).is_ok());
    let refused = resource::check(&record, &navigation("https://shop.other.example/basket"))
        .expect_err("a navigation to another site");
    assert!(
        refused.reason.contains("navigated to"),
        "{}",
        refused.reason
    );
    // Another site's address asked for by a request that is no navigation is not this check's.
    assert!(resource::check(&record, &fetch("https://shop.other.example/basket")).is_ok());
    // Once the first process has put a page of that site in the process, it is held.
    record.hold_url(&url("https://shop.other.example/"));
    assert!(resource::check(&record, &navigation("https://shop.other.example/basket")).is_ok());
}

/// Check 6, what is not a content process's to send: `first_process_only` in `src/resource.rs`
/// and `src/storage.rs`.
#[test]
fn check_6_what_only_the_first_process_sends_is_refused_from_a_content_process() {
    let record = holding_one_site();
    let (list, _a) = channel().expect("a channel");
    let (session, _b) = channel().expect("a channel");
    let (entries, _c) = channel().expect("a channel");
    let (disk, _d) = channel().expect("a channel");
    let (sites, _e) = channel().expect("a channel");
    let (web_list, _f) = channel().expect("a channel");
    let (web_clear, _g) = channel().expect("a channel");
    let (web_exit, _h) = channel().expect("a channel");
    let (client_exit, _i) = channel().expect("a channel");
    for (name, message) in [
        ("ListCookies", CoreResourceMsg::ListCookies(list)),
        (
            "DeleteSessionCookies",
            CoreResourceMsg::DeleteSessionCookies(session),
        ),
        ("GetCacheEntries", CoreResourceMsg::GetCacheEntries(entries)),
        ("StoreCacheToDisk", CoreResourceMsg::StoreCacheToDisk(disk)),
        (
            "DeleteCookiesForSites",
            CoreResourceMsg::DeleteCookiesForSites(vec!["x".to_owned()], sites),
        ),
        (
            "DeleteCookie",
            CoreResourceMsg::DeleteCookie(own(), "a".to_owned()),
        ),
        ("DeleteCookies", CoreResourceMsg::DeleteCookies(None, None)),
        ("ClearCache", CoreResourceMsg::ClearCache(None)),
    ] {
        let refused = resource::check(&record, &message).expect_err(name);
        assert_eq!(refused.message, name);
        assert!(
            refused.reason.contains("only the first process"),
            "{}",
            refused.reason
        );
    }
    for (name, message) in [
        (
            "ListOrigins",
            WebStorageThreadMsg::ListOrigins(web_list, WebStorageType::Local),
        ),
        (
            "ClearDataForSites",
            WebStorageThreadMsg::ClearDataForSites(web_clear, WebStorageType::Local, Vec::new()),
        ),
        ("Exit", WebStorageThreadMsg::Exit(web_exit)),
    ] {
        let refused = storage::check_web_storage(&record, &message).expect_err(name);
        assert_eq!(refused.message, name);
    }
    assert!(
        storage::check_client_storage(&record, &ClientStorageThreadMessage::Exit(client_exit))
            .is_err()
    );
}

/// Check 6, `DeleteCookie`: `first_process_only` in `src/resource.rs`. The network deletes the
/// cookie of that name from the jar whatever it is, an `HttpOnly` one too, and the message has no
/// source to refuse it by. A content process that could send it for a site that it holds could
/// delete the site's `HttpOnly` session cookie and then set one of its own of the same name as a
/// script (`NonHTTP`), which is allowed. So the delete is refused, for its own site as for
/// another's, and through the channel it never reaches the network, while the set that a script
/// is entitled to does.
#[test]
fn check_6_a_content_process_cannot_delete_a_cookie_even_of_a_site_it_holds() {
    let record = holding_one_site();
    for of in [own(), other(), url("data:text/plain,hi")] {
        let refused = resource::check(
            &record,
            &CoreResourceMsg::DeleteCookie(of.clone(), "session".to_owned()),
        )
        .expect_err(&format!("DeleteCookie for {of}"));
        assert_eq!(refused.message, "DeleteCookie");
        assert!(
            refused.reason.contains("only the first process"),
            "{}",
            refused.reason
        );
    }

    let (core, core_port) = channel::<CoreResourceMsg>().expect("a channel");
    let worker = admit_worker(
        "test delete cookie".to_owned(),
        &origin(&own()),
        &ResourceThreads::new(core),
    );
    let patience = Duration::from_secs(60);
    worker
        .resource_threads
        .core_thread
        .send(CoreResourceMsg::DeleteCookie(own(), "session".to_owned()))
        .expect("the gate takes the message");
    // The same process's set of a cookie of that name, as a script does it, is passed on; the
    // delete before it was not, or it would have been received first.
    let (confirm, _confirmed) = channel().expect("a channel");
    worker
        .resource_threads
        .core_thread
        .send(CoreResourceMsg::SetCookieForUrl(
            own(),
            Serde(Cookie::new("session", "mine")),
            CookieSource::NonHTTP,
            Some(confirm),
        ))
        .expect("the gate takes the message");
    match core_port.try_recv_timeout(patience) {
        Ok(CoreResourceMsg::SetCookieForUrl(asked, cookie, source, _)) => {
            assert_eq!(asked, own());
            assert_eq!(cookie.0.name(), "session");
            assert_eq!(source, CookieSource::NonHTTP);
        },
        Ok(CoreResourceMsg::DeleteCookie(..)) => {
            panic!("a content process's delete of a cookie reached the network")
        },
        _ => panic!("the network was not asked to set the process's own cookie"),
    }
    assert_eq!(worker.record.refused(), 1);
}

/// Check 9, the mediator of a service worker's manager: `mediator_for_a_held_origin` in
/// `src/resource.rs`.
#[test]
fn check_9_a_mediator_for_an_origin_that_the_process_does_not_hold_is_refused() {
    let record = holding_one_site();
    let mediator = |of: &ServoUrl| {
        let (sender, _port) = channel().expect("a channel");
        CoreResourceMsg::NetworkMediator(sender, origin(of))
    };
    assert!(resource::check(&record, &mediator(&own())).is_ok());
    let refused = resource::check(&record, &mediator(&other()))
        .expect_err("a mediator for another site's origin");
    assert_eq!(refused.message, "NetworkMediator");
    assert!(
        refused.reason.contains("https://shop.other.example"),
        "{}",
        refused.reason
    );
}

/// The manager of a worker (a service worker's or a shared worker's) is a process of its own. It
/// is given channels of its own and a record that holds the site of its origin and no other
/// (`admit_worker`): the gate refuses it the cookies of another site, and passes on its own.
#[test]
fn a_worker_process_is_refused_the_cookies_and_storage_of_another_site() {
    let (core, core_port) = channel::<CoreResourceMsg>().expect("a channel");
    let worker = admit_worker(
        "test worker manager".to_owned(),
        &origin(&url("http://sw.own.example/")),
        &ResourceThreads::new(core),
    );
    assert_eq!(worker.record.sites(), vec!["own.example".to_owned()]);

    // Another site's cookies, through the channel that the worker was given: refused and answered.
    let patience = Duration::from_secs(60);
    let (reply, answer) = channel().expect("a channel");
    worker
        .resource_threads
        .core_thread
        .send(CoreResourceMsg::GetCookieStringForUrl(
            other(),
            reply,
            CookieSource::NonHTTP,
        ))
        .expect("the gate takes the message");
    match answer.try_recv_timeout(patience) {
        Ok(answered) => assert_eq!(answered, None),
        Err(_) => panic!("the gate did not answer the refused request"),
    }
    assert_eq!(worker.record.refused(), 1);
    let refusals = worker.record.refusals();
    assert_eq!(refusals[0].message, "GetCookieStringForUrl");
    assert!(refusals[0].process.contains("test worker manager"));

    // The cookies of its own site go on to the network.
    let (reply, _answer) = channel().expect("a channel");
    worker
        .resource_threads
        .core_thread
        .send(CoreResourceMsg::GetCookieStringForUrl(
            own(),
            reply,
            CookieSource::NonHTTP,
        ))
        .expect("the gate takes the message");
    match core_port.try_recv_timeout(patience) {
        Ok(CoreResourceMsg::GetCookieStringForUrl(asked, ..)) => assert_eq!(asked, own()),
        _ => panic!("the network was not asked for the worker's own cookies"),
    }
    assert_eq!(worker.record.refused(), 1);

    // The same record refuses the storage of another origin.
    let (length, _port) = channel().expect("a channel");
    let storage_of = |of: &ServoUrl| {
        WebStorageThreadMsg::Length(
            length.clone(),
            WebStorageType::Local,
            TEST_WEBVIEW_ID,
            origin(of),
        )
    };
    assert!(storage::check_web_storage(&worker.record, &storage_of(&own())).is_ok());
    assert!(storage::check_web_storage(&worker.record, &storage_of(&other())).is_err());
}

/// Check 10, the origin of a shared worker: `worker_origin` in `src/admit.rs`. The constellation
/// asks it before it makes the channels and the record of a manager (`shared_worker_threads`), so a
/// request that is refused here admits nothing.
#[test]
fn check_10_a_shared_worker_of_an_origin_that_the_requester_does_not_hold_is_not_started() {
    let record = holding_one_site();
    assert!(!may_start_worker(&record, &origin(&other())));
    assert_eq!(record.refused(), 1);
    let refusals = record.refusals();
    assert_eq!(refusals[0].channel, "constellation");
    assert_eq!(refusals[0].message, "ConnectSharedWorker");
    assert!(
        refusals[0].reason.contains("https://shop.other.example"),
        "{}",
        refusals[0].reason
    );
    assert!(worker_origin(&record, &origin(&other())).is_err());

    // Its own site, on any host and port of it, goes on, and nothing is counted.
    assert!(may_start_worker(&record, &origin(&own())));
    assert!(may_start_worker(
        &record,
        &origin(&url("https://login.own.example:8443/"))
    ));
    assert_eq!(record.refused(), 1);

    // A page that was redirected to another site holds it, and may ask for its workers.
    record.hold_url(&url("https://shop.other.example/"));
    assert!(may_start_worker(&record, &origin(&other())));
}

/// Check 11, the document that asks: `document_that_asks` in `src/embedder.rs`, for a read of the
/// clipboard that names a page and for a request for a permission.
#[test]
fn check_11_a_document_of_another_site_cannot_ask_for_the_clipboard_or_a_permission() {
    let record = holding_one_site();
    // The user did something, so that check 5 is not what refuses.
    record.note_user_action();
    let source = |origin: &str| PermissionSource {
        origin: origin.to_owned(),
        is_frame: false,
    };
    let read = |reader: ClipboardReader| {
        let (callback, receiver) = GenericCallback::new_blocking().expect("a callback");
        (
            EmbedderMsg::GetClipboardText(TEST_WEBVIEW_ID, reader, callback),
            receiver,
        )
    };
    let ask = |origin: &str| {
        let (callback, receiver) = GenericCallback::new_blocking().expect("a callback");
        (
            EmbedderMsg::RequestPermission(
                TEST_WEBVIEW_ID,
                PermissionFeature::Notifications,
                source(origin),
                callback,
            ),
            receiver,
        )
    };

    // The page's own site, as the web writes its origin, and a frame of it on another host and
    // port: allowed. An opaque origin names no site: allowed.
    for origin in [
        "http://www.own.example",
        "https://shop.own.example:8443",
        "null",
    ] {
        let (message, _r) = read(ClipboardReader::Page(source(origin)));
        assert!(embedder::check(&record, &message).is_ok(), "{origin}");
        let (message, _r) = ask(origin);
        assert!(embedder::check(&record, &message).is_ok(), "{origin}");
    }
    // The person reads: believed (F3), so any process that has had a user action is allowed.
    let (message, _r) = read(ClipboardReader::Person);
    assert!(embedder::check(&record, &message).is_ok());

    // Another site's origin, and text that is not an origin as the web writes it: refused, with
    // the site that was named and the site that the process holds in the reason.
    for origin in [
        "https://shop.other.example",
        "https://other.example",
        "http://www.own.example@other.example",
        "http://www.own.example/path",
        "HTTP://WWW.OWN.EXAMPLE",
        "own.example",
        "",
        "file:///etc",
    ] {
        let (message, _r) = read(ClipboardReader::Page(source(origin)));
        let refused = embedder::check(&record, &message).expect_err(origin);
        assert_eq!(refused.message, "GetClipboardText", "{origin}");
        assert!(
            refused.reason.contains("own.example") && refused.reason.contains(origin),
            "{}",
            refused.reason
        );
        let (message, _r) = ask(origin);
        let refused = embedder::check(&record, &message).expect_err(origin);
        assert_eq!(refused.message, "RequestPermission", "{origin}");
    }

    // A refusal is logged and answered: the read gets an error that says the broker refused it,
    // and the request gets `NotNow`, so that the document remembers nothing.
    let (message, receiver) = read(ClipboardReader::Page(source("https://other.example")));
    assert!(embedder::rule(&record, message).is_none());
    let answer = receiver
        .try_recv_timeout(Duration::from_secs(10))
        .unwrap_or_else(|_| panic!("no answer"));
    assert!(answer.expect_err("an error").contains("broker"));
    let (message, receiver) = ask("https://other.example");
    assert!(embedder::rule(&record, message).is_none());
    assert_eq!(
        receiver
            .try_recv_timeout(Duration::from_secs(10))
            .unwrap_or_else(|_| panic!("no answer")),
        PermissionAnswer::NotNow
    );
    let refusals = record.refusals();
    assert_eq!(refusals.len(), 2);
    assert_eq!(refusals[0].channel, "embedder");
    assert_eq!(refusals[1].message, "RequestPermission");

    // With no user action, a page of the process's own site is still refused the clipboard
    // (check 5), and may still ask for a permission, which has no window of time.
    let idle = holding_one_site();
    let (message, _r) = read(ClipboardReader::Page(source("http://www.own.example")));
    assert!(embedder::check(&idle, &message).is_err());
    let (message, _r) = ask("http://www.own.example");
    assert!(embedder::check(&idle, &message).is_ok());
}

/// What is not checked is passed on: the table lists it, and a test that it is not refused by
/// mistake keeps the checks from growing past what the table says.
#[test]
fn what_the_table_says_is_not_checked_is_passed_on() {
    let record = holding_one_site();
    assert!(resource::check(&record, &CoreResourceMsg::Cancel(Vec::new())).is_ok());
    assert!(resource::check(&record, &CoreResourceMsg::RemoveHistoryStates(Vec::new())).is_ok());
    let (reply, _r) = channel().expect("a channel");
    assert!(
        resource::check(
            &record,
            &CoreResourceMsg::TotalSizeOfInFlightKeepAliveRecords(
                servo_base::id::TEST_PIPELINE_ID,
                reply
            )
        )
        .is_ok()
    );
    assert!(embedder::check(&record, &EmbedderMsg::Status(TEST_WEBVIEW_ID, None)).is_ok());
}
