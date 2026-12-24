// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a load from a page's process may say about sending a form again (issue #926,
//! `docs/design/form-resubmission.md`).

use servo_constellation_traits::{LoadData, ScriptToConstellationMessage};

/// That a page is the notice about a form is for the first process alone to say. The form that
/// is kept to be sent again is the one of this very load: its address is the one that the
/// embedder is asked about. A frame never sends a form again, so it keeps none.
pub(crate) fn take_nothing_on_trust(message: &mut ScriptToConstellationMessage) {
    match message {
        ScriptToConstellationMessage::LoadUrl(load_data, ..) => {
            load_data.resubmission_notice = false;
            let may_keep = load_data.is_unsafe_to_repeat() &&
                matches!(load_data.url.scheme(), "http" | "https");
            if !may_keep {
                load_data.form_post = None;
            } else if let Some(form_post) = load_data.form_post.as_mut() {
                form_post.url = load_data.url.clone();
            }
        },
        ScriptToConstellationMessage::ScriptLoadedURLInIFrame(load_info) |
        ScriptToConstellationMessage::ScriptNewIFrame(load_info) => {
            forget(&mut load_info.load_data)
        },
        ScriptToConstellationMessage::CreateAuxiliaryWebView(request) => {
            forget(&mut request.load_data)
        },
        _ => {},
    }
}

fn forget(load_data: &mut LoadData) {
    load_data.resubmission_notice = false;
    load_data.form_post = None;
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use content_security_policy::sandboxing_directive::SandboxingFlagSet;
    use ipc_channel::ipc;
    use net_traits::request::{BodySource, RequestBody};
    use servo_base::generic_channel::GenericSharedMemory;
    use servo_constellation_traits::{
        FormPost, LoadData, NavigationHistoryBehavior, ScriptToConstellationMessage,
        TargetSnapshotParams,
    };
    use servo_url::ServoUrl;

    use super::*;

    fn url(address: &str) -> ServoUrl {
        ServoUrl::parse(address).unwrap()
    }

    /// What `take_nothing_on_trust` leaves of a load that says it is the notice, with a form for
    /// another address than its own.
    fn left_of(address: &str, method: &str) -> LoadData {
        let mut load_data = LoadData::new_for_new_unrelated_webview(url(address));
        load_data.method = method.parse().unwrap();
        load_data.resubmission_notice = true;
        load_data.creation_sandboxing_flag_set = SandboxingFlagSet::empty();
        load_data.form_post = Some(FormPost {
            url: url("https://other.example/pay"),
            body: GenericSharedMemory::from_bytes(b"amount=1"),
        });
        let mut message = ScriptToConstellationMessage::LoadUrl(
            load_data,
            NavigationHistoryBehavior::Push,
            TargetSnapshotParams::default(),
        );
        take_nothing_on_trust(&mut message);
        match message {
            ScriptToConstellationMessage::LoadUrl(load_data, ..) => load_data,
            _ => unreachable!(),
        }
    }

    #[test]
    fn a_page_cannot_say_that_it_is_the_notice_nor_name_the_forms_address() {
        let left = left_of("https://site.example/answer", "POST");
        assert!(!left.resubmission_notice);
        assert_eq!(left.form_post.unwrap().url, left.url);
    }

    #[test]
    fn only_a_post_over_http_keeps_a_form() {
        assert!(left_of("https://site.example/", "GET").form_post.is_none());
        assert!(left_of("javascript:void(0)", "POST").form_post.is_none());
    }

    /// A load with a body, its type and a header of its own, as the history loads it again.
    fn loaded_again(method: &str) -> LoadData {
        let mut load_data = left_of("https://site.example/answer", method);
        let (sender, _receiver) = ipc::channel().unwrap();
        load_data.data = Some(RequestBody::new(sender, BodySource::Object, Some(8)));
        load_data
            .headers
            .insert("content-type", "text/plain".parse().unwrap());
        load_data.headers.insert("x-first", "1".parse().unwrap());
        load_data.for_loading_again()
    }

    #[test]
    fn a_page_is_loaded_again_with_a_plain_get() {
        for method in ["GET", "HEAD"] {
            let again = loaded_again(method);
            assert_eq!(again.method.as_str(), "GET");
            assert!(again.data.is_none());
            assert!(again.headers.is_empty());
        }
    }

    #[test]
    fn the_answer_to_a_form_keeps_what_the_notice_needs() {
        let again = loaded_again("POST");
        assert_eq!(again.method.as_str(), "POST");
        assert!(again.form_post.is_some());
        assert!(again.data.is_none());
        assert_eq!(again.headers.len(), 1);
        assert_eq!(again.headers["content-type"], "text/plain");
    }

    #[test]
    fn a_crash_keeps_a_form_only_for_the_notice() {
        let mut answer = left_of("https://site.example/answer", "POST");
        let reload = answer.for_reload_after_crash();
        assert_eq!(reload.method.as_str(), "GET");
        assert!(reload.form_post.is_none());

        answer.turn_into_resubmission_notice();
        let reload = answer.for_reload_after_crash();
        assert!(reload.shows_resubmission_notice());
        assert_eq!(reload.method.as_str(), "POST");
        assert!(reload.form_post.is_some());
    }
}
