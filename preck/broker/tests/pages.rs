// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a content process may say to the constellation and to painting, one check to a test
//! (issue #396, F4 and F10 of `docs/design/process-broker.md`; checks 13 to 17).
//!
//! As for #95, each test names the function that its check is in, and each was shown to be needed
//! by taking that function out (section 4.1 of the design note).

use std::collections::HashSet;
use std::sync::Arc;
use std::thread;

use embedder_traits::{AnimationState, ViewportDetails};
use paint_api::PaintMessage;
use preck_broker::constellation::{self, Named, Pages};
use preck_broker::{ProcessRecord, paint};
use servo_base::Epoch;
use servo_base::generic_channel::channel;
use servo_base::id::{
    BrowsingContextId, HistoryStateId, PainterId, PipelineId, PipelineNamespace,
    PipelineNamespaceId, WebViewId,
};
use servo_constellation_traits::{
    HistoryTraversalSource, IFrameLoadInfo, IFrameLoadInfoWithData, KeyboardScroll, LoadData,
    NavigationHistoryBehavior, ScriptToConstellationMessage as M, SessionHistoryTraversalRequest,
    TraversalDirection,
};
// The list of public suffixes is read through the resource reader, as in the engine.
use servo_default_resources as _;
use servo_url::{ImmutableOrigin, ServoUrl};
use webrender_api::{IdNamespace, PipelineId as WebRenderPipelineId};

/// The namespace of the numbers that the content process makes for itself.
const OWN_NAMESPACE: u32 = 9;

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

fn pipeline(namespace: u32, index: u32) -> PipelineId {
    PipelineId {
        namespace_id: PipelineNamespaceId(namespace),
        index: servo_base::id::Index::new(index).expect("an index"),
    }
}

fn context(namespace: u32, index: u32) -> BrowsingContextId {
    BrowsingContextId {
        namespace_id: PipelineNamespaceId(namespace),
        index: servo_base::id::Index::new(index).expect("an index"),
    }
}

/// One content process that holds one page, and what is not its own.
struct World {
    record: Arc<ProcessRecord>,
    /// The web view of the page, and its painter's number.
    webview: WebViewId,
    /// The page that the constellation put into the process.
    page: PipelineId,
    /// A web view of another window, in another process, and a page of it.
    foreign_webview: WebViewId,
    foreign_page: PipelineId,
}

fn world() -> World {
    // The namespace of ids is one for each thread, and each test runs on a thread of its own: the
    // thread is the content process's, and makes numbers of its own.
    PipelineNamespace::install(PipelineNamespaceId(OWN_NAMESPACE));
    let record = ProcessRecord::quiet("test");
    record.set_own_namespace(PipelineNamespaceId(OWN_NAMESPACE));
    let webview = WebViewId::new(PainterId::from(IdNamespace(3)));
    let page = pipeline(1, 1);
    record.hold_url(&own());
    record.hold_pipeline(page, webview, &own());
    World {
        record,
        webview,
        page,
        foreign_webview: WebViewId::new(PainterId::from(IdNamespace(4))),
        foreign_page: pipeline(1, 500),
    }
}

fn load_of(url: ServoUrl, creator: Option<PipelineId>) -> LoadData {
    let mut load = LoadData::new_for_new_unrelated_webview(url);
    load.creator_pipeline_id = creator;
    load
}

fn iframe_load(
    parent: PipelineId,
    webview: WebViewId,
    new_pipeline: PipelineId,
    new_context: BrowsingContextId,
    at: ServoUrl,
) -> IFrameLoadInfoWithData {
    IFrameLoadInfoWithData {
        info: IFrameLoadInfo {
            parent_pipeline_id: parent,
            browsing_context_id: new_context,
            webview_id: webview,
            new_pipeline_id: new_pipeline,
            is_private: false,
            inherited_secure_context: None,
            history_handling: NavigationHistoryBehavior::Push,
            target_snapshot_params: Default::default(),
            name: None,
        },
        load_data: load_of(at, Some(parent)),
        old_pipeline_id: None,
        viewport_details: ViewportDetails::default(),
    }
}

fn says(world: &World, message: M) -> Result<(), String> {
    says_for(world, world.webview, world.page, message)
}

fn says_for(
    world: &World,
    webview: WebViewId,
    pipeline: PipelineId,
    message: M,
) -> Result<(), String> {
    constellation::check(&world.record, &(webview, pipeline, message))
        .map_err(|refused| format!("{}: {}", refused.message, refused.reason))
}

#[test]
fn check_13_a_message_for_a_page_that_the_first_process_did_not_put_in_the_process_is_refused() {
    // `constellation::check`, the first `if`.
    let world = world();
    let messages = || -> Vec<(&'static str, M)> {
        vec![
            ("TitleChanged", M::TitleChanged(world.page, "a".into())),
            ("SetFinalUrl", M::SetFinalUrl(own())),
            ("ActivateDocument", M::ActivateDocument),
            ("DiscardDocument", M::DiscardDocument),
            ("PipelineExited", M::PipelineExited),
            ("TriggerGarbageCollection", M::TriggerGarbageCollection),
        ]
    };

    for (name, message) in messages() {
        assert_eq!(says(&world, message), Ok(()), "{name} for its own page");
    }

    // The page of another process, of the process's web view; the process's page, of another web
    // view; the page of another process, of its own web view.
    for (name, message) in messages() {
        let refused = says_for(&world, world.webview, world.foreign_page, message);
        assert!(
            refused.is_err(),
            "{name} for a page of another process: {refused:?}"
        );
    }
    for (name, message) in messages() {
        let refused = says_for(&world, world.foreign_webview, world.page, message);
        assert!(
            refused.is_err(),
            "{name} for a web view of another window: {refused:?}"
        );
    }

    // A page that the process made a number for (an iframe of its page) is its own, in its own
    // web view and in no other; a number in another namespace is not, whoever claims it.
    let made = PipelineId::new();
    assert_eq!(
        says_for(&world, world.webview, made, M::ActivateDocument),
        Ok(())
    );
    assert!(says_for(&world, world.foreign_webview, made, M::ActivateDocument).is_err());
    let not_made = pipeline(OWN_NAMESPACE + 1, 1);
    assert!(says_for(&world, world.webview, not_made, M::ActivateDocument).is_err());

    // A page that the constellation closed may still be named for a while (the process has not
    // heard), and is not another's.
    world.record.release_pipeline(world.page);
    assert_eq!(says(&world, M::PipelineExited), Ok(()));

    // A worker's global names its page's pipeline and no web view (the placeholder): the page is
    // all that counts. It is not a way to say another process's page.
    assert_eq!(
        says_for(
            &world,
            servo_base::id::TEST_WEBVIEW_ID,
            world.page,
            M::ActivateDocument
        ),
        Ok(())
    );
    assert!(
        says_for(
            &world,
            servo_base::id::TEST_WEBVIEW_ID,
            world.foreign_page,
            M::ActivateDocument
        )
        .is_err()
    );

    // The logger's messages are for no page.
    assert_eq!(
        says_for(
            &world,
            servo_base::id::TEST_WEBVIEW_ID,
            servo_base::id::TEST_PIPELINE_ID,
            M::LogEntry(
                None,
                None,
                servo_constellation_traits::LogEntry::Panic("a".into(), "b".into())
            ),
        ),
        Ok(())
    );
}

#[test]
fn check_14_a_page_that_a_message_gives_as_the_senders_own_is_the_senders() {
    // `constellation::own_pipeline`, `own_webview`, `load_data`.
    let world = world();
    let foreign = world.foreign_page;
    let (sender, _receiver) = channel().expect("a channel");

    assert_eq!(
        says(&world, M::TitleChanged(world.page, "own".into())),
        Ok(())
    );
    assert!(says(&world, M::TitleChanged(foreign, "not own".into())).is_err());

    let load = |creator| load_of(other(), creator);
    let behaviour = || NavigationHistoryBehavior::Push;
    assert_eq!(
        says(
            &world,
            M::LoadUrl(load(Some(world.page)), behaviour(), Default::default())
        ),
        Ok(())
    );
    assert!(
        says(
            &world,
            M::LoadUrl(load(Some(foreign)), behaviour(), Default::default())
        )
        .is_err(),
        "a navigation made in the name of another process's page"
    );

    let traverse = |webview| {
        M::TraverseHistory(SessionHistoryTraversalRequest::new(
            webview,
            TraversalDirection::Back(1),
            HistoryTraversalSource::Script,
        ))
    };
    assert_eq!(says(&world, traverse(world.webview)), Ok(()));
    assert!(says(&world, traverse(world.foreign_webview)).is_err());

    let post = |source, from: &ServoUrl| M::PostMessage {
        target: BrowsingContextId::from(world.webview),
        source,
        target_origin: None,
        source_origin: origin(from),
        data: Default::default(),
    };
    assert_eq!(says(&world, post(world.page, &own())), Ok(()));
    assert!(
        says(&world, post(foreign, &own())).is_err(),
        "a message in the name of another page"
    );
    assert!(
        says(&world, post(world.page, &other())).is_err(),
        "a message that says it comes from another site's origin"
    );

    // A message that the process forwards to a service worker: from its own page, in the name of
    // an origin of a site that it holds, for a scope of one.
    let forward = |page, from: &ServoUrl, scope: ServoUrl| {
        M::ForwardDOMMessage(
            servo_constellation_traits::DOMMessage {
                origin: origin(from),
                pipeline_id: page,
                data: Default::default(),
            },
            scope,
        )
    };
    assert_eq!(says(&world, forward(world.page, &own(), own())), Ok(()));
    assert!(says(&world, forward(foreign, &own(), own())).is_err());
    assert!(says(&world, forward(world.page, &other(), own())).is_err());
    assert!(says(&world, forward(world.page, &own(), other())).is_err());

    let auxiliary = |opener, webview| {
        M::CreateAuxiliaryWebView(
            servo_constellation_traits::AuxiliaryWebViewCreationRequest {
                load_data: load_of(other(), Some(opener)),
                opener_webview_id: webview,
                opener_pipeline_id: opener,
                response_sender: sender.clone(),
            },
        )
    };
    assert_eq!(says(&world, auxiliary(world.page, world.webview)), Ok(()));
    assert!(says(&world, auxiliary(foreign, world.webview)).is_err());
    assert!(says(&world, auxiliary(world.page, world.foreign_webview)).is_err());
}

#[test]
fn check_14_an_iframe_is_made_by_its_parent_with_numbers_of_the_processs_own() {
    // `constellation::iframe`.
    let world = world();
    let new_page = PipelineId::new();
    let new_context = BrowsingContextId::new();
    let blank = || url("about:blank");

    let made = |parent, webview, page, bc, at| {
        M::ScriptNewIFrame(iframe_load(parent, webview, page, bc, at))
    };
    assert_eq!(
        says(
            &world,
            made(world.page, world.webview, new_page, new_context, blank())
        ),
        Ok(())
    );
    // The parent is another process's page; the iframe is said to be in another window.
    assert!(
        says(
            &world,
            made(
                world.foreign_page,
                world.webview,
                new_page,
                new_context,
                blank()
            )
        )
        .is_err()
    );
    assert!(
        says(
            &world,
            made(
                world.page,
                world.foreign_webview,
                new_page,
                new_context,
                blank()
            )
        )
        .is_err()
    );
    // The page or the browsing context that is made is the constellation's or another process's
    // number: a process that names one of those would put a page in its place.
    assert!(
        says(
            &world,
            made(
                world.page,
                world.webview,
                world.foreign_page,
                new_context,
                blank()
            )
        )
        .is_err()
    );
    assert!(
        says(
            &world,
            made(world.page, world.webview, new_page, context(1, 77), blank())
        )
        .is_err()
    );
    // A new iframe is `about:blank`: the address of a page that it made is not for it to choose.
    assert!(
        says(
            &world,
            made(world.page, world.webview, new_page, new_context, other())
        )
        .is_err()
    );

    // An iframe that is loaded into: its browsing context is an old one (the constellation's
    // check), and the new page's number is the process's own.
    let loaded = |page| {
        M::ScriptLoadedURLInIFrame(iframe_load(
            world.page,
            world.webview,
            page,
            context(1, 77),
            other(),
        ))
    };
    assert_eq!(says(&world, loaded(PipelineId::new())), Ok(()));
    assert!(says(&world, loaded(world.foreign_page)).is_err());
}

#[test]
fn check_15_an_address_or_an_origin_that_a_message_names_is_of_a_site_the_process_holds() {
    // `constellation::address_of_a_held_site`, `origin_of_a_held_site`.
    let world = world();
    let state = HistoryStateId::new();
    let routers = servo_base::id::BroadcastChannelRouterId::new();

    for (name, same, foreign) in [
        (
            "PushHistoryState",
            M::PushHistoryState(state, own()),
            M::PushHistoryState(state, other()),
        ),
        (
            "ReplaceHistoryState",
            M::ReplaceHistoryState(state, own()),
            M::ReplaceHistoryState(state, other()),
        ),
        (
            "NavigatedToFragment",
            M::NavigatedToFragment(own(), NavigationHistoryBehavior::Push),
            M::NavigatedToFragment(other(), NavigationHistoryBehavior::Push),
        ),
        (
            "NewBroadcastChannelNameInRouter",
            M::NewBroadcastChannelNameInRouter(routers, "x".into(), origin(&own())),
            M::NewBroadcastChannelNameInRouter(routers, "x".into(), origin(&other())),
        ),
        (
            "RemoveBroadcastChannelRouter",
            M::RemoveBroadcastChannelRouter(routers, origin(&own())),
            M::RemoveBroadcastChannelRouter(routers, origin(&other())),
        ),
    ] {
        assert_eq!(says(&world, same), Ok(()), "{name} for its own site");
        assert!(says(&world, foreign).is_err(), "{name} for another site");
    }
}

#[test]
fn check_16_the_final_address_of_a_page_is_not_the_processs_to_say() {
    // `constellation::check`, the arm of `SetFinalUrl` (F10); `ProcessRecord::may_be_final_url_of`.
    let world = world();

    // The address that the constellation put the page at (a fragment is not part of what the
    // network fetches).
    assert_eq!(says(&world, M::SetFinalUrl(own())), Ok(()));
    assert_eq!(
        says(
            &world,
            M::SetFinalUrl(url("http://www.own.example/page.html#top"))
        ),
        Ok(())
    );

    // An address that the process chose is not believed, though it is the address of a site that
    // the process holds, and though the same process holds the page whose address it is.
    let elsewhere = url("http://www.own.example/another.html");
    assert!(says(&world, M::SetFinalUrl(elsewhere.clone())).is_err());
    assert!(says(&world, M::SetFinalUrl(other())).is_err());

    // The network's answer to the page's navigation names it: after that it is believed, for
    // that page.
    world
        .record
        .hold_answer_for_pipeline(world.page, &elsewhere);
    assert_eq!(says(&world, M::SetFinalUrl(elsewhere.clone())), Ok(()));
    let second = pipeline(1, 2);
    world.record.hold_pipeline(second, world.webview, &own());
    assert!(
        says_for(&world, world.webview, second, M::SetFinalUrl(elsewhere)).is_err(),
        "the answer to one page's navigation is not the answer to another's"
    );
    // A page that the constellation did not put in the process has no final address of its own to
    // say, though the process made the number.
    let made = PipelineId::new();
    assert!(says_for(&world, world.webview, made, M::SetFinalUrl(own())).is_err());
}

/// The first process in front of the network: a navigation of the page that the network answers
/// with `final_url` (which is where `ProcessRecord::hold_answer_for_pipeline` is called from).
fn the_network_answers_a_navigation_of(world: &World, pipeline: PipelineId, final_url: ServoUrl) {
    let (answered, _received) = std::sync::mpsc::channel::<net_traits::FetchResponseMsg>();
    let callback = servo_base::generic_channel::GenericCallback::new(move |message| {
        if let Ok(message) = message {
            let _ = answered.send(message);
        }
    })
    .expect("a callback");
    let message = net_traits::CoreResourceMsg::Fetch(
        net_traits::request::RequestBuilder::new(
            Some(world.webview),
            net_traits::blob_url_store::UrlWithBlobClaim::for_url(own()).expect("not a blob"),
            net_traits::request::Referrer::NoReferrer,
        )
        .origin(origin(&own()))
        .mode(net_traits::request::RequestMode::Navigate)
        .pipeline_id(Some(pipeline)),
        net_traits::FetchChannels::ResponseMsg(callback),
    );
    let passed = preck_broker::resource::rule(&world.record, message).expect("passed on");
    let net_traits::CoreResourceMsg::Fetch(_, net_traits::FetchChannels::ResponseMsg(network)) =
        passed
    else {
        panic!("a navigation is passed on as it is");
    };
    let id = net_traits::request::RequestId::default();
    network
        .send(net_traits::FetchResponseMsg::ProcessResponse(
            id,
            Ok(net_traits::FetchMetadata::Unfiltered(
                net_traits::Metadata::default(final_url.clone()),
            )),
        ))
        .expect("the first process is listening");
    // The answer is passed on by a router thread of the first process: wait for it to be noted.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
    while !world.record.may_be_final_url_of(pipeline, &final_url) &&
        std::time::Instant::now() < deadline
    {
        thread::sleep(std::time::Duration::from_millis(20));
    }
}

#[test]
fn check_16_the_networks_answer_to_a_navigation_is_where_a_page_was_redirected() {
    // `resource::note_answer` and `ProcessRecord::hold_answer_for_pipeline`.
    let world = world();
    let elsewhere = url("http://www.own.example/another.html");
    assert!(says(&world, M::SetFinalUrl(elsewhere.clone())).is_err());
    the_network_answers_a_navigation_of(&world, world.page, elsewhere.clone());
    assert_eq!(says(&world, M::SetFinalUrl(elsewhere)), Ok(()));
}

#[test]
fn check_16_an_answer_to_a_navigation_of_another_page_is_not_this_pages() {
    let world = world();
    let second = pipeline(1, 2);
    world.record.hold_pipeline(second, world.webview, &own());
    let elsewhere = url("http://www.own.example/another.html");
    the_network_answers_a_navigation_of(&world, second, elsewhere.clone());
    assert_eq!(
        says_for(
            &world,
            world.webview,
            second,
            M::SetFinalUrl(elsewhere.clone())
        ),
        Ok(())
    );
    assert!(says(&world, M::SetFinalUrl(elsewhere)).is_err());
}

/// What the constellation says of its pages, for [`constellation::check_named`].
struct Known {
    pipelines_in_group: HashSet<PipelineId>,
    contexts_in_group: HashSet<BrowsingContextId>,
    iframes_of_the_process: HashSet<BrowsingContextId>,
    top_level: bool,
}

impl Pages for Known {
    fn pipeline_in_group(&self, _: PipelineId, pipeline: PipelineId) -> Option<bool> {
        Some(self.pipelines_in_group.contains(&pipeline))
    }
    fn browsing_context_in_group(&self, _: PipelineId, context: BrowsingContextId) -> Option<bool> {
        Some(self.contexts_in_group.contains(&context))
    }
    fn iframe_in_process_of(&self, _: PipelineId, context: BrowsingContextId) -> Option<bool> {
        Some(self.iframes_of_the_process.contains(&context))
    }
    fn is_top_level_page(&self, _: PipelineId) -> Option<bool> {
        Some(self.top_level)
    }
}

/// What the constellation knows of nothing: every page has closed.
struct Closed;

impl Pages for Closed {
    fn pipeline_in_group(&self, _: PipelineId, _: PipelineId) -> Option<bool> {
        None
    }
    fn browsing_context_in_group(&self, _: PipelineId, _: BrowsingContextId) -> Option<bool> {
        None
    }
    fn iframe_in_process_of(&self, _: PipelineId, _: BrowsingContextId) -> Option<bool> {
        None
    }
    fn is_top_level_page(&self, _: PipelineId) -> Option<bool> {
        None
    }
}

#[test]
fn check_17_a_page_that_a_message_names_of_another_process_is_one_of_the_browsing_context_group() {
    // `constellation::named` and `constellation::check_named`.
    let world = world();
    let (info_sender, _info_receiver) =
        channel::<Option<(BrowsingContextId, Option<PipelineId>)>>().expect("a channel");
    let (count_sender, _count_receiver) = channel::<usize>().expect("a channel");
    let (top_sender, _top_receiver) = channel::<Option<WebViewId>>().expect("a channel");
    let (active_sender, _active_receiver) = channel::<bool>().expect("a channel");

    let in_group_page = pipeline(1, 10);
    let in_group_context = context(1, 10);
    let outside_page = pipeline(1, 20);
    let outside_context = context(1, 20);
    let known = Known {
        pipelines_in_group: HashSet::from([in_group_page, world.page]),
        contexts_in_group: HashSet::from([in_group_context]),
        iframes_of_the_process: HashSet::from([in_group_context]),
        top_level: false,
    };
    let message = |content| (world.webview, world.page, content);

    // A page named by a pipeline.
    for (name, inside, outside) in [
        (
            "GetBrowsingContextInfo",
            M::GetBrowsingContextInfo(in_group_page, info_sender.clone()),
            M::GetBrowsingContextInfo(outside_page, info_sender.clone()),
        ),
        (
            "IsCurrentlyFullyActive",
            M::IsCurrentlyFullyActive(in_group_page, active_sender.clone()),
            M::IsCurrentlyFullyActive(outside_page, active_sender.clone()),
        ),
        (
            "ForwardKeyboardScroll",
            M::ForwardKeyboardScroll(in_group_page, KeyboardScroll::Down),
            M::ForwardKeyboardScroll(outside_page, KeyboardScroll::Down),
        ),
    ] {
        assert!(
            constellation::check_named(&known, &message(inside)).is_ok(),
            "{name}"
        );
        assert!(
            constellation::check_named(&known, &message(outside)).is_err(),
            "{name}"
        );
    }

    // A page named by a browsing context.
    for (name, inside, outside) in [
        (
            "GetTopForBrowsingContext",
            M::GetTopForBrowsingContext(in_group_context, top_sender.clone()),
            M::GetTopForBrowsingContext(outside_context, top_sender.clone()),
        ),
        (
            "GetChildBrowsingContextCount",
            M::GetChildBrowsingContextCount(in_group_context, count_sender.clone()),
            M::GetChildBrowsingContextCount(outside_context, count_sender.clone()),
        ),
        (
            "PostMessage",
            M::PostMessage {
                target: in_group_context,
                source: world.page,
                target_origin: None,
                source_origin: origin(&own()),
                data: Default::default(),
            },
            M::PostMessage {
                target: outside_context,
                source: world.page,
                target_origin: None,
                source_origin: origin(&own()),
                data: Default::default(),
            },
        ),
    ] {
        assert!(
            constellation::check_named(&known, &message(inside)).is_ok(),
            "{name}"
        );
        assert!(
            constellation::check_named(&known, &message(outside)).is_err(),
            "{name}"
        );
    }

    // An iframe is one that a page of the sender's process embeds.
    let (removed_sender, _removed_receiver) = channel::<Vec<PipelineId>>().expect("a channel");
    assert!(
        constellation::check_named(
            &known,
            &message(M::RemoveIFrame(in_group_context, removed_sender.clone()))
        )
        .is_ok()
    );
    assert!(
        constellation::check_named(
            &known,
            &message(M::RemoveIFrame(outside_context, removed_sender))
        )
        .is_err(),
        "an iframe that another process's page embeds"
    );

    // An iframe that is loaded into: its old page is in the group.
    let mut load = iframe_load(
        world.page,
        world.webview,
        PipelineId::new(),
        in_group_context,
        other(),
    );
    load.old_pipeline_id = Some(outside_page);
    assert!(
        constellation::check_named(&known, &message(M::ScriptLoadedURLInIFrame(load))).is_err(),
        "an old page of another window"
    );

    // Only the top-level page closes its web view.
    assert!(
        constellation::check_named(&known, &message(M::DiscardTopLevelBrowsingContext)).is_err()
    );
    let top = Known {
        top_level: true,
        ..known
    };
    assert!(constellation::check_named(&top, &message(M::DiscardTopLevelBrowsingContext)).is_ok());

    // A page that has closed is not another's: the message has no effect, as before.
    assert!(
        constellation::check_named(
            &Closed,
            &message(M::GetBrowsingContextInfo(outside_page, info_sender))
        )
        .is_ok()
    );

    // And what the table lists as naming nothing names nothing.
    assert!(constellation::named(&M::PipelineExited).is_empty());
    assert_eq!(
        constellation::named(&M::GetDocumentOrigin(
            outside_page,
            channel().expect("a channel").0
        )),
        vec![Named::Pipeline(outside_page)]
    );
}

#[test]
fn a_refused_query_is_answered_and_not_waited_for() {
    // `constellation::rule`, `answer_refusal`.
    let world = world();
    let (sender, receiver) =
        channel::<Option<(BrowsingContextId, Option<PipelineId>)>>().expect("a channel");
    let passed = constellation::rule(
        &world.record,
        (
            world.foreign_webview,
            world.foreign_page,
            M::GetBrowsingContextInfo(world.page, sender),
        ),
    );
    assert!(passed.is_none());
    assert_eq!(receiver.recv().expect("an answer"), None);
    assert_eq!(world.record.refused(), 1);
}

#[test]
fn check_13_a_page_asks_about_its_parent_in_another_process_as_one_of_its_own() {
    // `constellation::rule` (`about_a_page_of_another_process`): the page of an iframe of another
    // site asks about its parent, in another process, and speaks for the parent in one. The
    // message is passed on as one of the process's own page of the same web view, so that the
    // constellation looks for the parent in that page's browsing context group; and a web view
    // that the process holds no page of does not get this.
    let world = world();
    let parent = world.foreign_page;
    let asked = |webview: WebViewId, sender: PipelineId, named: PipelineId| {
        let (reply, _) = channel().expect("a channel");
        constellation::rule(&world.record, (webview, sender, M::GetBrowsingContextInfo(named, reply)))
    };
    let (_, sender, _) = asked(world.webview, parent, parent).expect("passed on");
    assert_eq!(sender, world.page, "it is sent for the page of the process");
    // Only a query is made one, and only for a web view that the process holds.
    assert!(asked(world.foreign_webview, parent, parent).is_none());
    assert!(asked(world.webview, parent, pipeline(1, 501)).is_none());
}

fn painting(world: &World, message: PaintMessage) -> Result<(), String> {
    paint::check(&world.record, &message)
        .map_err(|refused| format!("{}: {}", refused.message, refused.reason))
}

#[test]
fn check_18_a_painting_message_names_only_the_pages_of_the_process() {
    // `paint::check`.
    let world = world();
    let own_painter = PainterId::from(world.webview);
    let foreign_painter = PainterId::from(world.foreign_webview);
    let epoch = Epoch(1);
    let made = PipelineId::new();
    let numbered = |pipeline: PipelineId| WebRenderPipelineId::from(pipeline);

    // A web view and a pipeline.
    assert_eq!(
        painting(
            &world,
            PaintMessage::UpdateEpoch {
                webview_id: world.webview,
                pipeline_id: world.page,
                epoch
            }
        ),
        Ok(())
    );
    assert_eq!(
        painting(
            &world,
            PaintMessage::UpdateEpoch {
                webview_id: world.webview,
                pipeline_id: made,
                epoch
            }
        ),
        Ok(()),
        "an iframe that the process made"
    );
    assert!(
        painting(
            &world,
            PaintMessage::UpdateEpoch {
                webview_id: world.webview,
                pipeline_id: world.foreign_page,
                epoch
            }
        )
        .is_err(),
        "the page of another process"
    );
    assert!(
        painting(
            &world,
            PaintMessage::UpdateEpoch {
                webview_id: world.foreign_webview,
                pipeline_id: world.page,
                epoch
            }
        )
        .is_err(),
        "another window"
    );
    assert_eq!(
        painting(
            &world,
            PaintMessage::SendInitialTransaction(world.webview, numbered(world.page))
        ),
        Ok(())
    );
    assert!(
        painting(
            &world,
            PaintMessage::SendInitialTransaction(world.webview, numbered(world.foreign_page))
        )
        .is_err()
    );
    assert!(
        painting(
            &world,
            PaintMessage::SendInitialTransaction(world.webview, WebRenderPipelineId(0, 0))
        )
        .is_err(),
        "a number that no page has, and that cannot be one (it must not panic)"
    );
    assert_eq!(
        painting(
            &world,
            PaintMessage::GenerateImageKeysForPipeline(world.webview, world.page)
        ),
        Ok(())
    );
    assert!(
        painting(
            &world,
            PaintMessage::GenerateImageKeysForPipeline(world.foreign_webview, world.page)
        )
        .is_err()
    );

    // A web view, and nothing else of it.
    let delta = webrender_api::units::LayoutVector2D::zero();
    assert_eq!(
        painting(&world, PaintMessage::ScrollViewportByDelta(world.webview, delta)),
        Ok(())
    );
    assert!(
        painting(
            &world,
            PaintMessage::ScrollViewportByDelta(world.foreign_webview, delta)
        )
        .is_err()
    );

    // A painter.
    assert_eq!(
        painting(&world, PaintMessage::GenerateFrame(vec![own_painter])),
        Ok(())
    );
    assert!(
        painting(
            &world,
            PaintMessage::GenerateFrame(vec![own_painter, foreign_painter])
        )
        .is_err()
    );
    assert!(
        painting(
            &world,
            PaintMessage::UpdateImages(foreign_painter, Default::default())
        )
        .is_err()
    );
    assert_eq!(
        painting(
            &world,
            PaintMessage::UpdateImages(own_painter, Default::default())
        ),
        Ok(())
    );

    // What only the first process sends.
    assert!(
        painting(
            &world,
            PaintMessage::SetThrottled(world.webview, world.page, true)
        )
        .is_err()
    );
    assert!(
        painting(
            &world,
            PaintMessage::ChangeRunningAnimationsState(
                world.webview,
                world.page,
                AnimationState::NoAnimationsPresent
            )
        )
        .is_err()
    );
}
