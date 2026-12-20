// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the first process lets a worker's manager say to the constellation (issue #400, check 37,
//! F11 (b) and F21 of `docs/design/process-broker.md`).
//!
//! The manager of the shared workers of an origin is a process of its own. Its workers were given
//! the constellation's own sender, so a manager that had been taken over said any page message
//! for any page. Now its channel ends in a gate (`admit_worker_script_to_constellation`): the
//! messages that only a page sends are refused, and the rest pass the rules of a page's process
//! against the pages that connected to the manager.

use std::sync::{Arc, Once, mpsc};
use std::time::Duration;

use preck_broker::constellation::{self, Message};
use preck_broker::{ProcessRecord, admit_worker_script_to_constellation};
use servo_base::generic_channel::{GenericCallback, channel};
use servo_base::id::{
    BroadcastChannelRouterId, MessagePortId, MessagePortRouterId, PainterId, PipelineId,
    PipelineNamespace, PipelineNamespaceId, TEST_PIPELINE_ID, TEST_WEBVIEW_ID, WebViewId, WorkerId,
};
use servo_config::opts::{self, Opts};
use servo_constellation_traits::{
    BroadcastChannelMsg, ConstellationInterest, LoadData, NavigationHistoryBehavior,
    PortMessageTask, ScriptToConstellationMessage as M,
};
// The list of public suffixes is read through the resource reader, as in the engine.
use servo_default_resources as _;
use servo_url::ServoUrl;
use webrender_api::IdNamespace;

fn in_several_processes() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        opts::initialize_options(Opts {
            multiprocess: true,
            ..Opts::default()
        })
    });
}

fn url(text: &str) -> ServoUrl {
    ServoUrl::parse(text).expect("an address")
}

fn page(index: u32) -> PipelineId {
    PipelineId {
        namespace_id: PipelineNamespaceId(1),
        index: servo_base::id::Index::new(index).expect("an index"),
    }
}

/// The record of a shared worker manager for the origin of `www.own.example`, which one page
/// connected to; and the web view of that page.
fn manager() -> (Arc<ProcessRecord>, WebViewId, PipelineId) {
    // The namespace of ids is one for each thread, and each test runs on a thread of its own.
    PipelineNamespace::install(PipelineNamespaceId(9));
    let at = url("http://www.own.example/page.html");
    let record = ProcessRecord::for_origin("SharedWorkerManager(test)", &at.origin());
    let webview = WebViewId::new(PainterId::from(IdNamespace(3)));
    let connected = page(1);
    record.hold_pipeline(connected, webview, &at);
    (record, webview, connected)
}

/// The messages that a worker sends, for the page that it was made for.
fn worker_messages() -> Vec<(&'static str, M)> {
    let origin = url("http://www.own.example/").origin();
    let routers = BroadcastChannelRouterId::new();
    vec![
        (
            "NewMessagePort",
            M::NewMessagePort(MessagePortRouterId::new(), MessagePortId::new()),
        ),
        (
            "EntanglePorts",
            M::EntanglePorts(MessagePortId::new(), MessagePortId::new()),
        ),
        (
            "DisentanglePorts",
            M::DisentanglePorts(MessagePortId::new(), None),
        ),
        (
            "MessagePortShipped",
            M::MessagePortShipped(MessagePortId::new()),
        ),
        (
            "RemoveMessagePortRouter",
            M::RemoveMessagePortRouter(MessagePortRouterId::new()),
        ),
        (
            "NewBroadcastChannelNameInRouter",
            M::NewBroadcastChannelNameInRouter(routers, "x".into(), origin.clone()),
        ),
        (
            "RemoveBroadcastChannelNameInRouter",
            M::RemoveBroadcastChannelNameInRouter(routers, "x".into(), origin.clone()),
        ),
        (
            "RemoveBroadcastChannelRouter",
            M::RemoveBroadcastChannelRouter(routers, origin.clone()),
        ),
        (
            "NewMessagePortRouter",
            M::NewMessagePortRouter(
                MessagePortRouterId::new(),
                GenericCallback::new(|_| {}).expect("a callback"),
            ),
        ),
        (
            "RerouteMessagePort",
            M::RerouteMessagePort(
                MessagePortId::new(),
                PortMessageTask {
                    origin: origin.clone(),
                    data: Default::default(),
                },
            ),
        ),
        (
            "CompleteMessagePortTransfer",
            M::CompleteMessagePortTransfer(MessagePortRouterId::new(), Vec::new()),
        ),
        (
            "MessagePortTransferResult",
            M::MessagePortTransferResult(None, Vec::new(), Default::default()),
        ),
        (
            "NewBroadcastChannelRouter",
            M::NewBroadcastChannelRouter(
                routers,
                GenericCallback::new(|_| {}).expect("a callback"),
                origin.clone(),
            ),
        ),
        (
            "ScheduleBroadcast",
            M::ScheduleBroadcast(
                routers,
                BroadcastChannelMsg {
                    origin: origin.clone(),
                    channel_name: "x".into(),
                    data: Default::default(),
                },
            ),
        ),
        (
            "RegisterWorkerAnimationFrameProvider",
            M::RegisterWorkerAnimationFrameProvider(
                WorkerId(uuid::Uuid::new_v4()),
                channel().expect("a channel").0,
            ),
        ),
        (
            "ChangeWorkerAnimationFrameProviderState",
            M::ChangeWorkerAnimationFrameProviderState(WorkerId(uuid::Uuid::new_v4()), true),
        ),
        (
            "UnregisterWorkerAnimationFrameProvider",
            M::UnregisterWorkerAnimationFrameProvider(WorkerId(uuid::Uuid::new_v4())),
        ),
    ]
}

/// The messages that only a page sends, which a worker's manager is refused.
fn page_messages(own_page: PipelineId, webview: WebViewId) -> Vec<(&'static str, M)> {
    let mut load = LoadData::new_for_new_unrelated_webview(url("http://www.own.example/else"));
    load.creator_pipeline_id = Some(own_page);
    vec![
        (
            "LoadUrl",
            M::LoadUrl(load, NavigationHistoryBehavior::Push, Default::default()),
        ),
        ("TitleChanged", M::TitleChanged(own_page, "a".into())),
        (
            "SetFinalUrl",
            M::SetFinalUrl(url("http://www.own.example/x")),
        ),
        ("ActivateDocument", M::ActivateDocument),
        ("DiscardDocument", M::DiscardDocument),
        ("PipelineExited", M::PipelineExited),
        ("TriggerGarbageCollection", M::TriggerGarbageCollection),
        (
            "RegisterInterest",
            M::RegisterInterest(ConstellationInterest::StorageEvent),
        ),
        (
            "DiscardTopLevelBrowsingContext",
            M::DiscardTopLevelBrowsingContext,
        ),
        (
            "PostMessage",
            M::PostMessage {
                target: webview.into(),
                source: own_page,
                target_origin: None,
                source_origin: url("http://www.own.example/").origin(),
                data: Default::default(),
            },
        ),
    ]
}

#[test]
fn check_37_a_worker_manager_sends_what_a_worker_sends_and_no_page_message() {
    // `constellation::worker_may_send` and `worker_rule`.
    let (record, webview, connected) = manager();
    // For the page that connected, with its web view or with the worker's placeholder.
    for view in [webview, TEST_WEBVIEW_ID] {
        for (name, message) in worker_messages() {
            let passed = constellation::worker_rule(&record, (view, connected, message));
            assert!(
                passed.is_some(),
                "{name} for the page that connected ({view:?})"
            );
        }
    }
    assert_eq!(record.refused(), 0);

    for (name, message) in page_messages(connected, webview) {
        let passed = constellation::worker_rule(&record, (webview, connected, message));
        assert!(passed.is_none(), "{name} is a page's message");
    }
    assert_eq!(record.refused(), page_messages(connected, webview).len());

    // What waits for an answer gets one, so that the worker does not wait for ever.
    let (sender, receiver) = channel().expect("a channel");
    let passed = constellation::worker_rule(
        &record,
        (
            webview,
            connected,
            M::GetBrowsingContextInfo(connected, sender),
        ),
    );
    assert!(
        passed.is_none(),
        "GetBrowsingContextInfo is a page's message"
    );
    assert_eq!(receiver.recv().expect("an answer"), None);
}

#[test]
fn check_37_a_worker_manager_speaks_only_for_the_pages_that_connected_to_it() {
    // The pipeline rule of `constellation::check`, reached by `worker_rule`.
    let (record, webview, connected) = manager();
    let other_page = page(500);
    let other_webview = WebViewId::new(PainterId::from(IdNamespace(4)));
    let say = |view: WebViewId, pipeline: PipelineId| {
        constellation::worker_rule(
            &record,
            (
                view,
                pipeline,
                M::EntanglePorts(MessagePortId::new(), MessagePortId::new()),
            ),
        )
        .is_some()
    };
    assert!(say(webview, connected), "the page that connected");
    assert!(
        say(TEST_WEBVIEW_ID, connected),
        "the same, as a worker names it"
    );
    assert!(!say(webview, other_page), "a page that did not connect");
    assert!(
        !say(TEST_WEBVIEW_ID, other_page),
        "the same, as a worker names it"
    );
    assert!(
        !say(other_webview, connected),
        "a web view that is not the page's"
    );
    // A second page connects: now it is spoken for as well.
    record.hold_pipeline(
        other_page,
        other_webview,
        &url("http://www.own.example/second"),
    );
    assert!(
        say(other_webview, other_page),
        "a second page that connected"
    );
    assert!(say(webview, connected), "and the first still");
    // The log is for no page.
    let logged = constellation::worker_rule(
        &record,
        (
            TEST_WEBVIEW_ID,
            TEST_PIPELINE_ID,
            M::LogEntry(
                None,
                None,
                servo_constellation_traits::LogEntry::Panic("a".into(), "b".into()),
            ),
        ),
    );
    assert!(logged.is_some());
}

#[test]
fn check_37_the_channel_of_a_worker_manager_is_a_gate_that_applies_the_rule() {
    // `admit_worker_script_to_constellation`: what the manager's process sends goes through
    // `worker_rule` on the gate's thread, in order, and only what passes reaches the constellation.
    in_several_processes();
    let (record, webview, connected) = manager();
    let (constellation_sender, constellation_port) = channel::<Message>().expect("a channel");
    let (heard, heard_port) = mpsc::channel::<&'static str>();
    std::thread::spawn(move || {
        while let Ok((_, _, message)) = constellation_port.recv() {
            let _ = heard.send(constellation::variant_name(&message));
        }
    });
    let gate = admit_worker_script_to_constellation(&record, constellation_sender);
    let say = |message: M| gate.send((webview, connected, message)).expect("the gate");
    say(M::NewMessagePort(
        MessagePortRouterId::new(),
        MessagePortId::new(),
    ));
    say(M::TriggerGarbageCollection);
    say(M::EntanglePorts(MessagePortId::new(), MessagePortId::new()));
    let wait = Duration::from_secs(10);
    assert_eq!(heard_port.recv_timeout(wait), Ok("NewMessagePort"));
    assert_eq!(heard_port.recv_timeout(wait), Ok("EntanglePorts"));
    assert_eq!(record.refused(), 1, "the page's message");
    assert_eq!(record.refusals()[0].message, "TriggerGarbageCollection");

    // A page that did not connect.
    gate.send((
        webview,
        page(500),
        M::EntanglePorts(MessagePortId::new(), MessagePortId::new()),
    ))
    .expect("the gate");
    say(M::DisentanglePorts(MessagePortId::new(), None));
    assert_eq!(heard_port.recv_timeout(wait), Ok("DisentanglePorts"));
    assert_eq!(record.refused(), 2);
}
