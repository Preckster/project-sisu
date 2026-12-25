// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The `keepalive` requests that wait for a turn are sent when the fetch thread ends (#1509).
//! Its own program: it puts the whole process into multiprocess mode, and ends its fetch thread.

use std::time::Duration;

use net_traits::blob_url_store::UrlWithBlobClaim;
use net_traits::request::{Referrer, RequestBuilder, RequestId};
use net_traits::{CoreResourceMsg, FetchThread, MOST_FETCHES_AT_ONCE, fetch_async};
use servo_base::generic_channel;
use servo_config::opts::{Opts, initialize_options};
use servo_url::ServoUrl;

const WAIT: Duration = Duration::from_secs(10);

#[test]
fn waiting_keep_alive_requests_are_sent_when_the_thread_ends() {
    initialize_options(Opts {
        multiprocess: true,
        ..Default::default()
    });
    let (network, port) = generic_channel::channel::<CoreResourceMsg>().expect("a channel");
    let fetch = |keep_alive: bool| -> RequestId {
        let url = ServoUrl::parse("http://own.example/").expect("an address");
        let request = RequestBuilder::new(
            None,
            UrlWithBlobClaim::for_url(url).expect("not a blob address"),
            Referrer::NoReferrer,
        )
        .keep_alive(keep_alive);
        let id = request.id;
        fetch_async(&network, request, None, Box::new(|_| {}));
        id
    };
    let sent = || match port.try_recv_timeout(WAIT) {
        Ok(CoreResourceMsg::Fetch(builder, _)) => builder.id,
        _ => panic!("a request was not sent"),
    };

    for _ in 0..MOST_FETCHES_AT_ONCE {
        fetch(false);
        sent();
    }
    let first = fetch(true);
    fetch(false);
    let second = fetch(true);
    assert!(
        port.try_recv_timeout(Duration::from_millis(200)).is_err(),
        "they have to wait for a turn"
    );

    // This returns when the thread has ended, so all that it sends has been sent.
    FetchThread::exit();
    assert_eq!(sent(), first);
    assert_eq!(sent(), second);
    assert!(
        port.try_recv_timeout(Duration::from_millis(200)).is_err(),
        "a request without `keepalive` was sent"
    );
}
