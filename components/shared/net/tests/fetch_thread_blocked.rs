// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A request that a thread stands still for waits for its turn like any other (#532), and the
//! first process's word that it has passed a request on stays in the fetch thread.
//! Its own program: it puts the whole process into multiprocess mode.

use std::time::Duration;

use crossbeam_channel::unbounded;
use net_traits::blob_url_store::UrlWithBlobClaim;
use net_traits::request::{Referrer, RequestBuilder};
use net_traits::{
    CoreResourceMsg, FetchChannels, FetchResponseMsg, MOST_FETCHES_AHEAD, MOST_FETCHES_AT_ONCE,
    ResourceFetchTiming, ResourceTimingType, fetch_async, send_blocking_fetch,
};
use servo_base::generic_channel;
use servo_config::opts::{Opts, initialize_options};
use servo_url::ServoUrl;

const WAIT: Duration = Duration::from_secs(10);

fn request() -> RequestBuilder {
    let url = ServoUrl::parse("http://own.example/").expect("an address");
    RequestBuilder::new(
        None,
        UrlWithBlobClaim::for_url(url).expect("not a blob address"),
        Referrer::NoReferrer,
    )
}

#[test]
fn a_thread_that_stands_still_waits_for_its_turn() {
    initialize_options(Opts {
        multiprocess: true,
        ..Default::default()
    });
    let (network, port) = generic_channel::channel::<CoreResourceMsg>().expect("a channel");
    let (answers, answered) = unbounded();
    let fetch = |request: RequestBuilder| {
        let answers = answers.clone();
        fetch_async(
            &network,
            request,
            None,
            Box::new(move |message| {
                let _ = answers.send(message);
            }),
        );
    };
    for _ in 0..MOST_FETCHES_AT_ONCE {
        fetch(request());
    }
    for _ in 0..MOST_FETCHES_AHEAD {
        fetch(request().synchronous(true));
    }
    let next = || {
        port.try_recv_timeout(WAIT)
            .unwrap_or_else(|_| panic!("a request was not sent"))
    };
    let sent: Vec<CoreResourceMsg> = (0..MOST_FETCHES_AT_ONCE + MOST_FETCHES_AHEAD)
        .map(|_| next())
        .collect();

    let blocked = request();
    let blocked_id = blocked.id;
    let (done, turn_is_over) = unbounded::<()>();
    let to_network = network.clone();
    let thread = std::thread::spawn(move || {
        let held = send_blocking_fetch(&to_network, blocked).expect("the network is there");
        let _ = turn_is_over.recv();
        drop(held);
    });
    assert!(port.try_recv_timeout(Duration::from_secs(1)).is_err());

    let CoreResourceMsg::Fetch(builder, FetchChannels::ResponseMsg(callback)) = &sent[0] else {
        panic!("not a fetch");
    };
    assert!(builder.wants_acceptance);
    callback
        .send(FetchResponseMsg::Accepted(builder.id))
        .expect("the fetch thread takes it");
    callback
        .send(FetchResponseMsg::ProcessResponseEOF(
            builder.id,
            Ok(()),
            ResourceFetchTiming::new(ResourceTimingType::Resource),
        ))
        .expect("the fetch thread takes it");
    // The first that the caller hears of is the end.
    assert!(matches!(
        answered.recv_timeout(WAIT),
        Ok(FetchResponseMsg::ProcessResponseEOF(..))
    ));
    // The end gave the thread its turn.
    let CoreResourceMsg::Fetch(passed, _) = next() else {
        panic!("not a fetch");
    };
    assert_eq!(passed.id, blocked_id);
    assert!(!passed.wants_acceptance);

    // It holds the turn until it is done.
    fetch(request().synchronous(true));
    assert!(port.try_recv_timeout(Duration::from_secs(1)).is_err());
    done.send(()).expect("the thread waits");
    next();
    thread.join().expect("the thread ends");
}
