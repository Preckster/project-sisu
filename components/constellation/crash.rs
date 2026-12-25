// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The loads around a crashed page: that of the crash page, and that of a reload of it.

use content_security_policy::sandboxing_directive::SandboxingFlagSet;
use servo_constellation_traits::LoadData;

/// The load of a page that shows that the page of `old_load_data` crashed.
pub(crate) fn crash_load_data(
    old_load_data: &LoadData,
    reason: &str,
    backtrace: &Option<String>,
) -> LoadData {
    LoadData {
        crash: Some(
            backtrace
                .as_ref()
                .map(|backtrace| format!("{reason}\n{backtrace}"))
                .unwrap_or_else(|| reason.to_owned()),
        ),
        // Its own script may run, so that its button can reload. Nothing that the crashed
        // page wrote is in it as markup.
        creation_sandboxing_flag_set: SandboxingFlagSet::all() -
            SandboxingFlagSet::SANDBOXED_SCRIPTS_BROWSING_CONTEXT_FLAG,
        before_crash: Some(Box::new(old_load_data.for_reload_after_crash())),
        // An initial `about:blank` is not parsed, and the crash page has to be.
        is_initial_about_blank: false,
        // The page shown for a crash is the answer to no form.
        method: Default::default(),
        // What the crashed page's load carried is not sent to the crash page's process.
        js_eval_result: None,
        data: None,
        // What a form sent is not for the crash page's process either.
        form_post: None,
        resubmission_notice: false,
        ..old_load_data.clone()
    }
}

/// The load by which the history brings back the page of `load_data`, whose process is gone. The
/// answer to a form keeps the form, by which the person is asked before it is sent (issue #926).
pub(crate) fn load_from_history(mut load_data: LoadData) -> LoadData {
    // A crash page stands for the page that crashed.
    if let Some(before_crash) = load_data.before_crash.take() {
        return *before_crash;
    }
    let mut load_data = load_data.for_loading_again();
    load_data.js_eval_result = None;
    load_data.is_initial_about_blank = false;
    load_data
}

/// The load that a reload of the crash page makes. `before_crash` is the one that was kept,
/// `asking` the one that the crash page, or the embedder for it, asked for.
pub(crate) fn restored_after_crash(before_crash: &LoadData, asking: &LoadData) -> LoadData {
    let mut load_data = before_crash.clone();
    // Whether a person asked is a matter of this load, not of the one that is kept.
    load_data.has_transient_activation = asking.has_transient_activation;
    load_data
}

#[cfg(test)]
mod tests {
    use ipc_channel::ipc;
    use net_traits::request::{BodySource, RequestBody};
    use servo_base::generic_channel::GenericSharedMemory;
    use servo_constellation_traits::FormPost;
    use servo_url::ServoUrl;

    use super::*;

    fn load() -> LoadData {
        let url = ServoUrl::parse("https://example.org/").expect("a URL");
        LoadData::new_for_new_unrelated_webview(url)
    }

    fn answer_to_a_form() -> LoadData {
        let mut page = load();
        page.method = "POST".parse().expect("a method");
        page.form_post = Some(FormPost {
            url: page.url.clone(),
            body: GenericSharedMemory::from_bytes(b"item=book"),
        });
        page
    }

    #[test]
    fn test_the_crash_page_is_not_given_the_form() {
        let mut page = answer_to_a_form();
        page.resubmission_notice = true;
        let crash_page = crash_load_data(&page, "reason", &None);
        assert!(!crash_page.is_unsafe_to_repeat());
        assert!(crash_page.form_post.is_none());
        assert!(!crash_page.resubmission_notice);
    }

    #[test]
    fn test_the_history_asks_before_a_lost_answer_is_loaded() {
        let again = load_from_history(answer_to_a_form());
        assert!(again.is_unsafe_to_repeat());
        assert!(again.form_post.is_some());
    }

    #[test]
    fn test_the_history_brings_back_the_page_that_crashed() {
        let mut page = load();
        page.is_initial_about_blank = true;
        page.js_eval_result = Some("made by a javascript: URL".to_owned());
        let again = load_from_history(page.clone());
        assert!(!again.is_initial_about_blank);
        assert!(again.js_eval_result.is_none());

        let crash_page = crash_load_data(&page, "reason", &None);
        assert!(load_from_history(crash_page).crash.is_none());
    }

    #[test]
    fn test_the_kept_load_is_a_reload_and_not_of_an_initial_blank() {
        let mut page = load();
        page.is_initial_about_blank = true;
        let kept = page.for_reload_after_crash();
        assert!(kept.reload_navigation);
        assert!(!kept.is_initial_about_blank);
    }

    #[test]
    fn test_a_reload_keeps_whether_a_person_asked_it() {
        for asked_by_a_person in [false, true] {
            let mut before_crash = load();
            before_crash.has_transient_activation = !asked_by_a_person;
            let mut asking = load();
            asking.has_transient_activation = asked_by_a_person;
            let restored = restored_after_crash(&before_crash, &asking);
            assert_eq!(restored.has_transient_activation, asked_by_a_person);
        }
    }

    #[test]
    fn test_the_crash_page_is_not_given_what_the_load_carried() {
        let (sender, _receiver) = ipc::channel().expect("a channel");
        let mut page = load();
        page.data = Some(RequestBody::new(sender, BodySource::Null, None));
        page.js_eval_result = Some("made by a javascript: URL".to_owned());
        let crash_page = crash_load_data(&page, "reason", &None);
        assert!(crash_page.data.is_none());
        assert!(crash_page.js_eval_result.is_none());
        assert_eq!(crash_page.crash.as_deref(), Some("reason"));
    }
}
