// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A request that the first process has said it passed on keeps its turn, however long the
//! network then says nothing (#532).
//! Its own program: it puts the whole process into multiprocess mode, and shortens the time for
//! which a request without any answer counts.

use std::time::Duration;

use crossbeam_channel::unbounded;
use net_traits::blob_url_store::UrlWithBlobClaim;
use net_traits::request::{Referrer, RequestBuilder};
use net_traits::turns::shorten_the_wait_for_a_test;
use net_traits::{
    CoreResourceMsg, FetchChannels, FetchResponseMsg, MOST_FETCHES_AT_ONCE, fetch_async,
};
use servo_base::generic_channel;
use servo_config::opts::{Opts, initialize_options};
use servo_url::ServoUrl;

const WAIT: Duration = Duration::from_secs(10);
/// Long enough for the answers below to arrive first, also on a busy machine.
const WAIT_FOR_AN_ANSWER: Duration = Duration::from_secs(3);

#[test]
fn a_request_that_was_passed_on_keeps_its_turn() {
    initialize_options(Opts {
        multiprocess: true,
        ..Default::default()
    });
    shorten_the_wait_for_a_test(WAIT_FOR_AN_ANSWER);
    let (network, port) = generic_channel::channel::<CoreResourceMsg>().expect("a channel");
    let (answers, answered) = unbounded();
    // Two more than may be under way: they wait.
    let mut ids = Vec::new();
    for _ in 0..MOST_FETCHES_AT_ONCE + 2 {
        let url = ServoUrl::parse("http://own.example/").expect("an address");
        let request = RequestBuilder::new(
            None,
            UrlWithBlobClaim::for_url(url).expect("not a blob address"),
            Referrer::NoReferrer,
        );
        ids.push(request.id);
        let answers = answers.clone();
        fetch_async(
            &network,
            request,
            None,
            Box::new(move |message| {
                let _ = answers.send(message);
            }),
        );
    }
    let sent: Vec<CoreResourceMsg> = (0..MOST_FETCHES_AT_ONCE)
        .map(|_| {
            port.try_recv_timeout(WAIT)
                .unwrap_or_else(|_| panic!("a request was not sent"))
        })
        .collect();

    // All but the last of them are passed on.
    for message in &sent[..MOST_FETCHES_AT_ONCE - 1] {
        let CoreResourceMsg::Fetch(builder, FetchChannels::ResponseMsg(callback)) = message else {
            panic!("not a fetch");
        };
        callback
            .send(FetchResponseMsg::Accepted(builder.id))
            .expect("the fetch thread takes it");
    }

    // The one of which nothing was heard stops counting, and the first that waits takes its turn.
    let Ok(CoreResourceMsg::Fetch(passed, _)) =
        port.try_recv_timeout(WAIT)
    else {
        panic!("the request without any answer still counts");
    };
    assert_eq!(passed.id, ids[MOST_FETCHES_AT_ONCE]);
    // The others still count.
    assert!(port.try_recv_timeout(Duration::from_secs(1)).is_err());
    // The word that a request was passed on is not for its caller.
    assert!(answered.try_recv().is_err());
    drop(sent);
}
