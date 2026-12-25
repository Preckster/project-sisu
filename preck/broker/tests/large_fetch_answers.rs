// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Issue #1617: an answer of more than 32 MiB reaches its page, and what the first process keeps
//! for a process that does not read stays bounded.
//!
//! The network is a stand-in that answers a fetch with the three messages that the network sends
//! for a `data:` address. The process reads **only after all three are queued**, which is the
//! worst that an honest process can be late.

use std::sync::{Mutex, MutexGuard, Once, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use bytes::Bytes;
use net_traits::blob_url_store::UrlWithBlobClaim;
use net_traits::request::{Referrer, RequestBuilder};
use net_traits::{
    CoreResourceMsg, FetchChannels, FetchMetadata, FetchResponseMsg, Metadata, ResourceFetchTiming,
    ResourceTimingType,
};
use preck_broker::{ProcessRecord, gate_answering, resource};
use servo_base::generic_channel::{
    GenericCallback, GenericReceiver, GenericSender, ReceiveError, TryReceiveError, channel,
    use_ipc,
};
use servo_base::id::{TEST_PIPELINE_ID, TEST_WEBVIEW_ID};
use servo_config::opts::{self, Opts};
// The list of public suffixes is read through the resource reader, as in the engine.
use servo_default_resources as _;
use servo_url::ServoUrl;

const MIB: usize = 1 << 20;

/// Both tests hold hundreds of MiB, so they run one at a time.
fn ipc() -> MutexGuard<'static, ()> {
    static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
    static ONCE: Once = Once::new();
    let lock = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
    ONCE.call_once(|| {
        opts::initialize_options(Opts {
            multiprocess: true,
            ..Opts::default()
        });
    });
    assert!(use_ipc(), "the channels are between processes");
    lock
}

fn wait_until(what: &str, done: impl Fn() -> bool) {
    let start = Instant::now();
    while !done() {
        assert!(
            start.elapsed() < Duration::from_secs(120),
            "waited for {what} for 120 seconds"
        );
        thread::sleep(Duration::from_millis(5));
    }
}

struct Page {
    own: ServoUrl,
    record: std::sync::Arc<ProcessRecord>,
    to_network: GenericSender<CoreResourceMsg>,
    network: GenericReceiver<CoreResourceMsg>,
}

fn page(label: &str) -> Page {
    let own = ServoUrl::parse("http://www.own.example/page.html").expect("an address");
    let record = ProcessRecord::quiet(label);
    record.hold_url(&own);
    record.hold_pipeline(TEST_PIPELINE_ID, TEST_WEBVIEW_ID, &own);
    let (target, network) = channel::<CoreResourceMsg>().expect("a channel");
    let to_network = gate_answering(
        &record,
        resource::CHANNEL,
        target,
        resource::rule,
        resource::turned_away,
    );
    Page {
        own,
        record,
        to_network,
        network,
    }
}

impl Page {
    /// Fetch a `data:` address whose body has `size` bytes, and have the network answer it. The
    /// receiver is what the page holds; nothing has been read from it.
    fn fetch(&self, size: usize) -> GenericReceiver<FetchResponseMsg> {
        let address =
            ServoUrl::parse(&format!("data:text/plain,{}", "x".repeat(size))).expect("an address");
        let (callback, answers) =
            GenericCallback::<FetchResponseMsg>::new_blocking().expect("a callback");
        let builder = RequestBuilder::new(
            Some(TEST_WEBVIEW_ID),
            UrlWithBlobClaim::for_url(address).expect("not a blob address"),
            Referrer::NoReferrer,
        )
        .origin(self.own.origin());
        self.to_network
            .send(CoreResourceMsg::Fetch(
                builder,
                FetchChannels::ResponseMsg(callback),
            ))
            .expect("the gate takes it");
        let CoreResourceMsg::Fetch(builder, FetchChannels::ResponseMsg(callback)) =
            self.network.recv().expect("the gate passes it on")
        else {
            panic!("a fetch");
        };
        let timing = ResourceFetchTiming::new(ResourceTimingType::Resource);
        for message in [
            FetchResponseMsg::ProcessResponse(
                builder.id,
                Ok(FetchMetadata::Unfiltered(Metadata::default(
                    builder.url.url(),
                ))),
            ),
            FetchResponseMsg::ProcessResponseChunk(builder.id, Bytes::from(vec![b'x'; size])),
            FetchResponseMsg::ProcessResponseEOF(builder.id, Ok(()), timing),
        ] {
            callback.send(message).expect("the network answers");
        }
        answers
    }
}

fn next(answers: &GenericReceiver<FetchResponseMsg>) -> FetchResponseMsg {
    match answers.try_recv_timeout(Duration::from_secs(60)) {
        Ok(message) => message,
        Err(TryReceiveError::Empty) => panic!("a part of the answer did not come in 60 seconds"),
        Err(TryReceiveError::ReceiveError(error)) => {
            panic!("a part of the answer is missing: {error:?}")
        },
    }
}

/// The page gets the response, the whole body and the end.
fn assert_arrives(page: &Page, size: usize) {
    let answers = page.record.answers();
    let before = answers.written() + answers.unsent();
    let received = page.fetch(size);
    wait_until("the three messages to be queued or dropped", || {
        answers.written() + answers.unsent() + answers.dropped() >= before + 3
    });
    assert_eq!(
        answers.dropped(),
        0,
        "a part of an honest answer was dropped"
    );
    match next(&received) {
        FetchResponseMsg::ProcessResponse(_, Ok(_)) => {},
        _ => panic!("the response comes first"),
    }
    match next(&received) {
        FetchResponseMsg::ProcessResponseChunk(_, body) => {
            assert_eq!(body.len(), size);
            assert!(body.iter().all(|byte| *byte == b'x'));
        },
        _ => panic!("the body comes second"),
    }
    assert!(matches!(
        next(&received),
        FetchResponseMsg::ProcessResponseEOF(_, Ok(()), _)
    ));
    wait_until("the writer to be done", || answers.unsent() == 0);
}

#[test]
fn check_1617_a_data_address_of_32_mib_and_of_100_mib_reaches_its_page() {
    let _one = ipc();
    let page = page("large");
    assert_arrives(&page, 32 * MIB);
    assert_arrives(&page, 100 * MIB);
    // Again: the places for large answers are free once their answers are written.
    assert_arrives(&page, 32 * MIB);
}

#[test]
fn check_1617_a_process_that_does_not_read_makes_the_first_process_keep_no_more() {
    let _one = ipc();
    let page = page("does-not-read");
    let size = 32 * MIB;
    let unread: Vec<_> = (0..6).map(|_| page.fetch(size)).collect();
    let answers = page.record.answers();
    // Each of the six senders is closed at its first dropped answer.
    wait_until("answers to be dropped", || answers.dropped() >= 5);
    thread::sleep(Duration::from_millis(500));
    // Two large answers (each a little more than 32 MiB) and the bound.
    let most = 2 * (size + MIB) + answers.bounds().unsent_bytes;
    assert!(
        answers.unsent_bytes() <= most,
        "{} MiB wait for a process that reads nothing",
        answers.unsent_bytes() / MIB
    );
    // The last fetch got nothing, and sees its channel close: no answer with a piece missing.
    let last = unread.last().expect("six fetches");
    assert!(matches!(
        last.try_recv_timeout(Duration::from_secs(60)),
        Err(TryReceiveError::ReceiveError(ReceiveError::Disconnected))
    ));
}
