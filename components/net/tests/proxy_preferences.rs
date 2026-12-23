// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The proxy configuration is one reading of the three preferences (issue #701).

use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use net::door::{ProxyConfig, Route};
use servo_config::prefs;

/// Another thread changes the address and the exceptions together, again and again. Every
/// configuration that is read has the address and the exception of the same change.
#[test]
fn test_proxy_configuration_is_of_one_change() {
    static DONE: AtomicBool = AtomicBool::new(false);

    let set = |name: &str| {
        let mut preferences = prefs::get().clone();
        preferences.network_proxy_mode = "manual".into();
        preferences.network_proxy_url = format!("{name}.proxy.invalid:1");
        preferences.network_proxy_bypass = format!("{name}.bypass.invalid");
        prefs::set(preferences);
    };
    set("a");
    let writer = thread::spawn(move || {
        while !DONE.load(Ordering::Relaxed) {
            set("b");
            set("a");
        }
    });

    let mut seen = [0; 2];
    let mut mixed = None;
    for _ in 0..20_000 {
        let config = ProxyConfig::from_preferences();
        let Route::Proxy(address) = config.route(false, "example.org") else {
            panic!("no proxy in the mode `manual`: {config:?}");
        };
        let (name, index) = if address.uri.host() == Some("a.proxy.invalid") {
            ("a", 0)
        } else {
            ("b", 1)
        };
        seen[index] += 1;
        if *config.route(false, &format!("{name}.bypass.invalid")) != Route::Direct {
            mixed = Some(config);
            break;
        }
    }
    DONE.store(true, Ordering::Relaxed);
    writer.join().unwrap();

    assert!(mixed.is_none(), "parts of two changes: {mixed:?}");
    assert!(
        seen[0] > 0 && seen[1] > 0,
        "the writer never came in between: {seen:?}"
    );
}
