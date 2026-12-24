// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A channel that the first process cannot make, because it has no descriptors left, is an error
//! for the one message, and no panic: the gate goes on (issue #1197).
//!
//! The limit on open descriptors is the whole program's, so this file has one test.

#![cfg(target_os = "linux")]

use std::fs::File;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use fonts_traits::{SystemFontServiceMessage, SystemFontServiceProxySender};
use net_traits::blob_url_store::{BlobResolver, UrlWithBlobClaim};
use net_traits::filemanager_thread::{FileManagerThreadMsg, GetTokenForFileReply};
use net_traits::{BlobTokenRefreshRequest, CoreResourceMsg, ResourceThreads};
use paint_api::PaintMessage;
use preck_broker::{ProcessRecord, admit_font_service, files, paint, resource, storage};
use servo_base::generic_channel::{GenericReceiver, GenericSender, channel};
use servo_base::id::{
    Index, PainterId, PipelineId, PipelineNamespace, PipelineNamespaceId, WebViewId,
};
use servo_config::opts::{self, Opts};
// The list of public suffixes is read through the resource reader, as in the engine.
use servo_default_resources as _;
use servo_url::ServoUrl;
use storage_traits::client_storage::{
    ClientStorageThreadMessage, StorageIdentifier, StorageProxyMap, StorageType,
};
use uuid::Uuid;
use webrender_api::{FontKey, IdNamespace, ImageKey};

/// The soft limit on open descriptors of this program: few enough to fill quickly, and far more
/// than the test holds.
const LIMIT: libc::rlim_t = 256;

fn set_limit() {
    let mut limit = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: `getrlimit` writes a `rlimit` into the pointer, which is valid for the call.
    #[allow(unsafe_code)]
    let read = unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut limit) };
    assert_eq!(read, 0, "the limit on descriptors");
    limit.rlim_cur = LIMIT;
    // SAFETY: as above; the pointer is valid for the call.
    #[allow(unsafe_code)]
    let set = unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &limit) };
    assert_eq!(set, 0, "a lower limit on descriptors");
}

/// Run `what` while the program can open `free` descriptors and no more.
fn with_free_descriptors<T>(free: usize, what: impl FnOnce() -> T) -> T {
    // What the threads of the earlier steps still close is closed by now.
    thread::sleep(Duration::from_millis(300));
    let mut taken = Vec::new();
    while let Ok(file) = File::open("/dev/null") {
        taken.push(file);
    }
    taken.truncate(taken.len() - free);
    what()
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(
            start.elapsed() < Duration::from_secs(20),
            "waited for {what} for 20 seconds"
        );
        thread::sleep(Duration::from_millis(5));
    }
}

/// Whether `record` has refused a `message` because there was no channel for it.
fn refused_for_a_channel(record: &ProcessRecord, message: &str) -> bool {
    record.refusals().iter().any(|refusal| {
        refusal.message == message && refusal.reason.contains("could not make a channel")
    })
}

fn received<T: for<'de> serde::Deserialize<'de> + serde::Serialize>(
    receiver: &GenericReceiver<T>,
) -> Option<T> {
    receiver.try_recv_timeout(Duration::from_secs(10)).ok()
}

fn own() -> ServoUrl {
    ServoUrl::parse("https://own.example/page.html").expect("an address")
}

fn process() -> (Arc<ProcessRecord>, WebViewId) {
    let record = ProcessRecord::quiet("test");
    let webview = WebViewId::new(PainterId::from(IdNamespace(3)));
    record.hold_url(&own());
    record.hold_pipeline(
        PipelineId {
            namespace_id: PipelineNamespaceId(1),
            index: Index::new(1).expect("an index"),
        },
        webview,
        &own(),
    );
    (record, webview)
}

/// The font gate, with the message read off the gate's own channel while there are few
/// descriptors: first none for the sender that the first process answers into, then none for the
/// channel on which the service answers. The same gate answers afterwards.
fn font_gate() {
    let (record, webview) = process();
    let painter = PainterId::from(webview);
    let (service, port) = channel::<SystemFontServiceMessage>().expect("a channel");
    let key = FontKey::new(IdNamespace(77), 1);
    let asked = Arc::new(Mutex::new(0));
    let count = Arc::clone(&asked);
    thread::spawn(move || {
        while let Ok(message) = port.recv() {
            if let SystemFontServiceMessage::GetFontKey(_, reply) = message {
                *count.lock().unwrap_or_else(PoisonError::into_inner) += 1;
                let _ = reply.send(key);
            }
        }
    });
    let gate = admit_font_service(&record, &SystemFontServiceProxySender(service)).0;
    let ask = |reply: GenericSender<FontKey>| {
        gate.send(SystemFontServiceMessage::GetFontKey(painter, reply))
            .expect("the gate takes it");
    };
    let answered_as_usual = || {
        let (reply, answer) = channel::<FontKey>().expect("a channel");
        ask(reply);
        assert_eq!(received(&answer), Some(key), "the gate goes on");
    };
    // What the gate starts for its first answer is started while there are descriptors.
    answered_as_usual();

    // One free descriptor, which the sender of the message takes.
    let (reply, answer) = channel::<FontKey>().expect("a channel");
    with_free_descriptors(1, || {
        ask(reply);
        wait_until("the message to be turned away", || {
            refused_for_a_channel(&record, "(turned away)")
        });
    });
    assert_eq!(received(&answer), None, "the message is dropped");
    answered_as_usual();

    // Three: the sender of the message, and the two of the channel that replaces it.
    let (reply, answer) = channel::<FontKey>().expect("a channel");
    let dummy = with_free_descriptors(3, || {
        ask(reply);
        wait_until("the request to be refused", || {
            refused_for_a_channel(&record, "GetFontKey")
        });
        received(&answer)
    });
    assert_eq!(
        dummy,
        Some(FontKey::new(painter.into(), u32::MAX)),
        "the page goes on, with a key that no font has"
    );
    answered_as_usual();
    assert_eq!(*asked.lock().unwrap_or_else(PoisonError::into_inner), 3);
}

fn painting_and_storage() {
    let (record, webview) = process();

    let image = |reply| PaintMessage::GenerateImageKey(webview, reply);
    let (reply, answer) = channel::<ImageKey>().expect("a channel");
    let passed = with_free_descriptors(0, || paint::rule(&record, image(reply)));
    assert!(passed.is_none());
    assert!(refused_for_a_channel(&record, "GenerateImageKey"));
    assert!(
        received(&answer).is_none(),
        "the page sees the channel close"
    );
    let (reply, _answer) = channel::<ImageKey>().expect("a channel");
    assert!(paint::rule(&record, image(reply)).is_some());

    let bottle = |sender| ClientStorageThreadMessage::ObtainBottleMap {
        storage_type: StorageType::Local,
        webview: None,
        storage_identifier: StorageIdentifier::LocalStorage,
        origin: own().origin(),
        sender,
    };
    let (sender, answer) = channel::<Result<StorageProxyMap, String>>().expect("a channel");
    let passed = with_free_descriptors(0, || storage::client_storage_rule(&record, bottle(sender)));
    assert!(passed.is_none());
    assert!(refused_for_a_channel(&record, "ObtainBottleMap"));
    assert!(received(&answer).is_none());
    let (sender, _answer) = channel::<Result<StorageProxyMap, String>>().expect("a channel");
    assert!(storage::client_storage_rule(&record, bottle(sender)).is_some());
}

/// A request for a token of `blob` as it is passed on: the sender that the file manager answers
/// into.
fn pass_token_request(
    record: &Arc<ProcessRecord>,
    blob: Uuid,
    reply: GenericSender<GetTokenForFileReply>,
) -> Option<GenericSender<GetTokenForFileReply>> {
    let message =
        CoreResourceMsg::ToFileManager(FileManagerThreadMsg::GetTokenForFile(blob, reply));
    match resource::rule(record, message)? {
        CoreResourceMsg::ToFileManager(FileManagerThreadMsg::GetTokenForFile(_, reply)) => {
            Some(reply)
        },
        _ => panic!("a request for a token"),
    }
}

/// A claim on a blob address as a content process makes one, with `token`.
fn claim_on(address: &ServoUrl, token: Uuid) -> UrlWithBlobClaim {
    let (to_the_file_manager, requests) = channel::<CoreResourceMsg>().expect("a channel");
    thread::spawn(move || {
        if let Ok(CoreResourceMsg::ToFileManager(FileManagerThreadMsg::GetTokenForFile(_, reply))) =
            requests.recv()
        {
            let (revoke_sender, _) = channel::<CoreResourceMsg>().expect("a channel");
            let (refresh_sender, refreshes) = channel::<CoreResourceMsg>().expect("a channel");
            let _ = reply.send(GetTokenForFileReply {
                token: Some(token),
                revoke_sender,
                refresh_sender,
            });
            // A claim that is sent on asks for a token of its own: it is given the same one.
            if let Ok(CoreResourceMsg::RefreshTokenForFile(request)) = refreshes.recv() {
                let _ = request.new_token_sender.send(token);
            }
        }
    });
    let guard = BlobResolver {
        origin: own().origin(),
        resource_threads: &ResourceThreads::new(to_the_file_manager),
    }
    .acquire_blob_token_for(address)
    .expect("a token for a blob address");
    UrlWithBlobClaim::new(address.clone(), Some(guard))
}

fn file_tokens() {
    let (record, _) = process();
    let (blob, token) = (Uuid::new_v4(), Uuid::new_v4());
    let (network_revoke, revoked) = channel::<CoreResourceMsg>().expect("a channel");
    let (network_refresh, _refreshed) = channel::<CoreResourceMsg>().expect("a channel");
    let answer_of_the_file_manager = || GetTokenForFileReply {
        token: Some(token),
        revoke_sender: network_revoke.clone(),
        refresh_sender: network_refresh.clone(),
    };

    // No channel for the request itself.
    let (reply, answer) = channel::<GetTokenForFileReply>().expect("a channel");
    let passed = with_free_descriptors(0, || pass_token_request(&record, blob, reply));
    assert!(passed.is_none());
    assert!(refused_for_a_channel(&record, "GetTokenForFile"));
    assert!(received(&answer).is_none());

    // No channel for the gates that the answer needs: two descriptors, which the two senders of
    // the file manager's answer take.
    let (reply, answer) = channel::<GetTokenForFileReply>().expect("a channel");
    let to_the_file_manager = pass_token_request(&record, blob, reply).expect("passed on");
    let refused = record.refused();
    let message = answer_of_the_file_manager();
    let revocation = with_free_descriptors(2, || {
        to_the_file_manager.send(message).expect("the answer");
        wait_until("the answer to be refused", || record.refused() > refused);
        received(&revoked)
    });
    assert!(
        matches!(revocation, Some(CoreResourceMsg::RevokeTokenForFile(request)) if request.token == token),
        "the token that nobody is given is revoked"
    );
    assert!(received(&answer).is_none());
    assert!(!record.holds_token(blob, token));

    // With descriptors the next one is answered.
    let (reply, answer) = channel::<GetTokenForFileReply>().expect("a channel");
    pass_token_request(&record, blob, reply)
        .expect("passed on")
        .send(answer_of_the_file_manager())
        .expect("the answer");
    assert!(received(&answer).is_some());
    assert!(record.holds_token(blob, token));

    // No channel for a new token.
    let refresh = |new_token_sender| {
        CoreResourceMsg::RefreshTokenForFile(BlobTokenRefreshRequest {
            blob_id: blob,
            new_token_sender,
        })
    };
    let (sender, answer) = channel::<Uuid>().expect("a channel");
    let passed = with_free_descriptors(0, || resource::rule(&record, refresh(sender)));
    assert!(passed.is_none());
    assert!(refused_for_a_channel(&record, "RefreshTokenForFile"));
    assert!(received(&answer).is_none());
    let (sender, _answer) = channel::<Uuid>().expect("a channel");
    assert!(resource::rule(&record, refresh(sender)).is_some());

    // No channel for the gates of a shared worker's manager: the token stays the page's.
    let address = ServoUrl::parse(&format!("blob:https://own.example/{blob}")).expect("an address");
    let claim = claim_on(&address, token).into_transfer();
    let manager = ProcessRecord::quiet("manager");
    let handed = with_free_descriptors(0, || files::hand_over_claim(&record, &manager, &claim));
    assert!(!handed);
    assert!(refused_for_a_channel(&manager, "ConnectSharedWorker"));
    assert!(record.holds_token(blob, token));
    assert!(files::hand_over_claim(&record, &manager, &claim));
    assert!(!record.holds_token(blob, token));
    assert!(manager.holds_token(blob, token));
}

#[test]
fn a_channel_that_cannot_be_made_is_an_error_for_one_message() {
    opts::initialize_options(Opts {
        multiprocess: true,
        ..Opts::default()
    });
    // The namespace of ids is one for each thread: this thread makes the numbers of the pages.
    PipelineNamespace::install(PipelineNamespaceId(9));
    set_limit();

    painting_and_storage();
    file_tokens();
    font_gate();
}
