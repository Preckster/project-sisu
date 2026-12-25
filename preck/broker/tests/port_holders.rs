// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Check 65 (issue #1600): the ports that a process sends on, takes or passes on.

use std::sync::Arc;

use preck_broker::{ProcessRecord, constellation};
use servo_base::id::{
    BrowsingContextId, Index, MessagePortId, MessagePortRouterId, PipelineId, PipelineNamespace,
    PipelineNamespaceId, WebViewId,
};
use servo_constellation_traits::{
    DOMMessage, MessagePortImpl, PortMessageTask, PortTransferInfo,
    ScriptToConstellationMessage as M, StructuredSerializedData,
};
// The list of public suffixes is read through the resource reader, as in the engine.
use servo_default_resources as _;
use servo_url::ServoUrl;

/// The namespace that the process was started with.
const OWN: u32 = 1;
/// One that another process was given.
const ANOTHERS: u32 = 8;

fn address() -> ServoUrl {
    ServoUrl::parse("http://www.own.example/page.html").expect("an address")
}

/// A router and a port that a thread with the namespace `namespace` makes first.
fn numbers_of(namespace: u32) -> (MessagePortRouterId, MessagePortId) {
    std::thread::spawn(move || {
        PipelineNamespace::install(PipelineNamespaceId(namespace));
        (MessagePortRouterId::new(), MessagePortId::new())
    })
    .join()
    .expect("the numbers")
}

fn page() -> (WebViewId, PipelineId) {
    // Written out: this thread has no namespace to make ids from, and each call gives the same.
    let webview = WebViewId::mock_for_testing(BrowsingContextId {
        namespace_id: PipelineNamespaceId(OWN),
        index: Index::new(1).expect("an index"),
    });
    let pipeline = PipelineId {
        namespace_id: PipelineNamespaceId(OWN),
        index: Index::new(1).expect("an index"),
    };
    (webview, pipeline)
}

fn process() -> Arc<ProcessRecord> {
    let record = ProcessRecord::quiet("test");
    let (webview, pipeline) = page();
    record.set_own_namespace(PipelineNamespaceId(OWN));
    record.hold_url(&address());
    record.hold_pipeline(pipeline, webview, &address());
    record
}

/// Data that carries `port`, inside a message that waits in a port of the sender's own.
fn carrying(port: MessagePortId) -> StructuredSerializedData {
    let (_, own) = numbers_of(OWN);
    let inner = StructuredSerializedData {
        ports: Some([(port, MessagePortImpl::new(port))].into_iter().collect()),
        ..Default::default()
    };
    let mut outer = MessagePortImpl::new(own);
    // A new port is not enabled: it keeps what comes.
    let not_dispatched = outer.handle_incoming(PortMessageTask {
        origin: address().origin(),
        data: inner,
    });
    assert!(not_dispatched.is_none());
    StructuredSerializedData {
        ports: Some([(own, outer)].into_iter().collect()),
        ..Default::default()
    }
}

/// Each message that names `port` to send it on, take it or pass it on.
fn messages(port: MessagePortId) -> Vec<M> {
    let (router, own) = numbers_of(OWN);
    let task = || PortMessageTask {
        origin: address().origin(),
        data: carrying(port),
    };
    let given_back = PortTransferInfo {
        port_message_queue: [task()].into_iter().collect(),
        disentangled: false,
    };
    vec![
        M::MessagePortShipped(port),
        M::CompleteMessagePortTransfer(router, vec![own, port]),
        M::MessagePortTransferResult(
            router,
            Vec::new(),
            [(own, given_back)].into_iter().collect(),
        ),
        M::RerouteMessagePort(own, task()),
        M::PostMessage {
            target: BrowsingContextId {
                namespace_id: PipelineNamespaceId(OWN),
                index: Index::new(1).expect("an index"),
            },
            source: page().1,
            source_origin: address().origin(),
            target_origin: None,
            data: carrying(port),
        },
        M::ForwardDOMMessage(
            DOMMessage {
                origin: address().origin(),
                pipeline_id: page().1,
                data: carrying(port),
            },
            address(),
        ),
    ]
}

#[track_caller]
fn all(record: &Arc<ProcessRecord>, port: MessagePortId, pass: bool) {
    let (webview, pipeline) = page();
    for message in messages(port) {
        let before = record.refused();
        let name = format!("{message:?}");
        let passed = constellation::rule(record, (webview, pipeline, message)).is_some();
        assert_eq!(passed, pass, "{name}");
        assert_eq!(record.refused() - before, usize::from(!pass), "{name}");
    }
}

#[test]
fn check_65_a_process_names_only_the_ports_that_it_made_or_was_handed() {
    let record = process();
    let (_, own) = numbers_of(OWN);
    let (_, another) = numbers_of(ANOTHERS);
    all(&record, own, true);
    all(&record, another, false);
    // Refused and counted, and not towards the end of the process.
    assert_eq!(record.why_to_end(std::time::Duration::ZERO), None);
    record.hand_port(another);
    all(&record, another, true);
}
