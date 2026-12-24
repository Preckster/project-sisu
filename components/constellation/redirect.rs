// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The load of a page that a redirect led to another site (issue #941). The process that was given
//! the page is not told of the redirect: the constellation starts the page again in the process of
//! the other site, which follows it.

use http::header::{
    AUTHORIZATION, CONTENT_ENCODING, CONTENT_LANGUAGE, CONTENT_LENGTH, CONTENT_LOCATION,
    CONTENT_TYPE,
};
use http::{Method, StatusCode};
use net_traits::response::PendingRedirect;
use servo_constellation_traits::LoadData;

/// The load of the page after `redirect`, for a page that was loaded with `load`: `None` for a
/// redirect that leads nowhere.
///
/// The new process is given what the request that follows the redirect carries and no more, so
/// what the redirect takes away is taken away here, as
/// <https://fetch.spec.whatwg.org/#concept-http-redirect-fetch> does: a body that is not sent again
/// is not the other site's to read.
pub(crate) fn redirected_load(load: &LoadData, redirect: &PendingRedirect) -> Option<LoadData> {
    let Some(Ok(location)) = &redirect.response.location_url else {
        return None;
    };
    let mut load = load.clone();
    load.url = location.clone();
    let becomes_get = match StatusCode::from_u16(redirect.response.status_code) {
        Ok(StatusCode::MOVED_PERMANENTLY | StatusCode::FOUND) => load.method == Method::POST,
        Ok(StatusCode::SEE_OTHER) => load.method != Method::GET && load.method != Method::HEAD,
        _ => false,
    };
    if becomes_get {
        load.method = Method::GET;
        load.data = None;
        for name in [
            CONTENT_ENCODING,
            CONTENT_LANGUAGE,
            CONTENT_LENGTH,
            CONTENT_LOCATION,
            CONTENT_TYPE,
        ] {
            load.headers.remove(name);
        }
    }
    // Another site is another origin.
    load.headers.remove(AUTHORIZATION);
    Some(load)
}

#[cfg(test)]
mod tests {
    use http::HeaderValue;
    use net_traits::ReferrerPolicy;
    use net_traits::request::create_request_body_with_content;
    use net_traits::response::ResponseInit;
    use servo_url::ServoUrl;

    use super::*;

    fn address(url: &str) -> ServoUrl {
        ServoUrl::parse(url).expect("a test address")
    }

    fn redirect(status: u16) -> PendingRedirect {
        PendingRedirect {
            response: ResponseInit {
                url: address("https://first.example/"),
                headers: Default::default(),
                status_code: status,
                referrer: None,
                location_url: Some(Ok(address("https://second.example/next"))),
            },
            referrer_policy: ReferrerPolicy::EmptyString,
            url_list: vec![address("https://first.example/")],
        }
    }

    fn post(method: Method) -> LoadData {
        let mut load = LoadData::new_for_new_unrelated_webview(address("https://first.example/"));
        load.method = method;
        load.data = Some(create_request_body_with_content("a=1".to_owned()));
        for name in [CONTENT_TYPE, AUTHORIZATION] {
            load.headers.insert(name, HeaderValue::from_static("x"));
        }
        load
    }

    #[test]
    fn a_redirected_post_keeps_its_method_only_for_307_and_308() {
        for (status, method, after) in [
            (301, Method::POST, Method::GET),
            (302, Method::POST, Method::GET),
            (303, Method::POST, Method::GET),
            (303, Method::PUT, Method::GET),
            (302, Method::PUT, Method::PUT),
            (307, Method::POST, Method::POST),
            (308, Method::POST, Method::POST),
        ] {
            let load = redirected_load(&post(method.clone()), &redirect(status)).unwrap();
            assert_eq!(load.method, after, "{status} {method}");
            assert_eq!(
                load.headers.contains_key(CONTENT_TYPE),
                after == method,
                "{status} {method}"
            );
            assert_eq!(load.data.is_some(), after == method, "{status} {method}");
            assert!(!load.headers.contains_key(AUTHORIZATION));
            assert_eq!(load.url, address("https://second.example/next"));
        }
    }

    #[test]
    fn a_redirect_without_an_address_loads_nothing() {
        let mut nowhere = redirect(302);
        nowhere.response.location_url = None;
        assert!(redirected_load(&post(Method::GET), &nowhere).is_none());
    }
}
