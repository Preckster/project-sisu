// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use std::sync::Arc;

use preck_broker::{ProcessRecord, constellation};
use servo_base::generic_channel::GenericCallback;
use servo_base::id::{PipelineId, WebViewId};
use servo_constellation_traits::{
    Job, JobType, ScriptToConstellationMessage, ServiceWorkerAlgorithm,
};
use servo_url::ServoUrl;

/// `page` of `webview` registers a service worker, and the gate passes it on.
pub fn register_a_service_worker(
    record: &Arc<ProcessRecord>,
    webview: WebViewId,
    page: PipelineId,
) {
    let address = ServoUrl::parse("http://www.own.example/page.html").expect("an address");
    let job = Job::create_job(
        JobType::Register,
        address.clone(),
        address.clone(),
        GenericCallback::new(|_| {}).expect("a callback"),
        address.clone(),
        None,
        address.origin(),
    );
    let register = ScriptToConstellationMessage::ServiceWorkerAlgorithm(
        ServiceWorkerAlgorithm::StartRegister(job),
    );
    assert!(constellation::rule(record, (webview, page, register)).is_some());
}
