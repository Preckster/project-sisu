// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Check 65 (issue #1600): the ports that a process sends on, takes or passes on.

use std::sync::Arc;

use embedder_traits::{EventLoopWaker, ScriptToEmbedderChan};
use net_traits::ResourceThreads;
use net_traits::blob_url_store::UrlWithBlobClaim;
use net_traits::policy_container::PolicyContainer;
use net_traits::request::{CredentialsMode, InsecureRequestsPolicy, Referrer};
use preck_broker::{ProcessRecord, constellation};
use servo_base::generic_channel::{GenericCallback, GenericSender, channel};
use servo_base::id::{
    BrowsingContextId, Index, MessagePortId, MessagePortRouterId, PipelineId, PipelineNamespace,
    PipelineNamespaceId, WebViewId, WorkerId,
};
use servo_constellation_traits::{
    DOMMessage, MessagePortImpl, PortMessageTask, PortTransferInfo,
    ScriptToConstellationMessage as M, SharedWorkerConnect, SharedWorkerCreationData,
    SharedWorkerOptions, SharedWorkerType, StructuredSerializedData, TransformStreamData,
    WorkerGlobalScopeInit,
};
// The list of public suffixes is read through the resource reader, as in the engine.
use servo_default_resources as _;
use servo_url::ServoUrl;
use storage_traits::StorageThreads;
use uuid::Uuid;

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

/// Data with a transform stream of the sender's own, one side of which goes through `port`.
fn streaming(port: MessagePortId, readable: bool) -> StructuredSerializedData {
    let (_, stream) = numbers_of(OWN);
    let (_, other) = numbers_of(OWN);
    let side = |id| (id, MessagePortImpl::new(id));
    let (first, second) = if readable {
        (port, other)
    } else {
        (other, port)
    };
    let data = TransformStreamData {
        readable: side(first),
        writable: side(second),
    };
    StructuredSerializedData {
        transform_streams: Some([(stream, data)].into_iter().collect()),
        ..Default::default()
    }
}

fn post(data: StructuredSerializedData) -> M {
    M::PostMessage {
        target: BrowsingContextId {
            namespace_id: PipelineNamespaceId(OWN),
            index: Index::new(1).expect("an index"),
        },
        source: page().1,
        source_origin: address().origin(),
        target_origin: None,
        data,
    }
}

#[derive(Clone)]
struct NoWaker;

impl EventLoopWaker for NoWaker {
    fn clone_box(&self) -> Box<dyn EventLoopWaker> {
        Box::new(self.clone())
    }

    fn wake(&self) {}
}

/// A channel that nobody reads: the gate only looks at the message.
fn unread<T>() -> GenericSender<T>
where
    T: for<'de> serde::Deserialize<'de> + serde::Serialize,
{
    channel().expect("a channel").0
}

/// The wish to connect to a shared worker, which hands `port` to the worker's manager.
fn connect(port: MessagePortImpl) -> M {
    let (_, connection_id) = numbers_of(OWN);
    let (webview_id, pipeline_id) = page();
    let init = WorkerGlobalScopeInit {
        resource_threads: ResourceThreads::new(unread()),
        storage_threads: StorageThreads::new(unread(), unread(), unread(), unread()),
        mem_profiler_chan: profile_traits::mem::ProfilerChan(unread()),
        time_profiler_chan: profile_traits::time::ProfilerChan(None),
        to_devtools_sender: None,
        from_devtools_sender: None,
        script_to_constellation_chan: unread(),
        script_to_embedder_chan: ScriptToEmbedderChan::new(
            crossbeam_channel::unbounded().0,
            Box::new(NoWaker),
        ),
        worker_id: WorkerId(Uuid::new_v4()),
        animation_frame_provider_supported: false,
        pipeline_id,
        owned_by_a_page: true,
        top_level_url: Some(address()),
        origin: address().origin(),
        inherited_secure_context: None,
        inherited_upgrade_insecure_navigations_set: Default::default(),
        unminify_js: false,
        webgl_chan: None,
        online: true,
    };
    M::ConnectSharedWorker(Box::new(SharedWorkerConnect {
        connection_id,
        port,
        reply: GenericCallback::new(|_| {}).expect("a callback"),
        creation: SharedWorkerCreationData {
            init,
            webview_id,
            browsing_context_id: BrowsingContextId {
                namespace_id: PipelineNamespaceId(OWN),
                index: Index::new(1).expect("an index"),
            },
            top_level_site: None,
            options: SharedWorkerOptions {
                name: String::new(),
                worker_type: SharedWorkerType::Classic,
                credentials: CredentialsMode::CredentialsSameOrigin,
                extended_lifetime: false,
            },
            url: UrlWithBlobClaim::new(address(), None).into_transfer(),
            referrer: Referrer::NoReferrer,
            policy_container: Arc::new(PolicyContainer::default()),
            insecure_requests_policy: InsecureRequestsPolicy::DoNotUpgrade,
            has_trustworthy_ancestor_origin: false,
            is_nested_browsing_context: false,
        },
    }))
}

/// A port of the sender's own in which a message waits that carries `port`.
fn holding(port: MessagePortId) -> MessagePortImpl {
    let (_, outer) = carrying(port)
        .ports
        .and_then(|ports| ports.into_iter().next())
        .expect("the outer port");
    outer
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
        post(carrying(port)),
        post(streaming(port, true)),
        post(streaming(port, false)),
        connect(MessagePortImpl::new(port)),
        connect(holding(port)),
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
