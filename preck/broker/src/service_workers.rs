// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the first process lets a service worker's manager say to the constellation (issue #1307,
//! `docs/design/process-broker/1307-service-worker-manager.md`).

use std::sync::Arc;

use servo_constellation_traits::ServiceWorkerManagerMsg;
use servo_url::ImmutableOrigin;

use crate::record::ProcessRecord;

/// The channel's name in refusals.
pub const CHANNEL: &str = "service-worker-manager";

/// A manager is a process for one origin, and the origin that its message names is its own word:
/// the constellation tells every page and worker of that origin. So it may name no other.
///
/// No wildcard arm: a new message does not compile here until its rule is written.
pub fn rule(
    record: &Arc<ProcessRecord>,
    of: &ImmutableOrigin,
    message: ServiceWorkerManagerMsg,
) -> Option<ServiceWorkerManagerMsg> {
    let (name, named) = match &message {
        ServiceWorkerManagerMsg::UpdateWorkerState { origin, .. } => ("UpdateWorkerState", origin),
        ServiceWorkerManagerMsg::UpdateFound { origin, .. } => ("UpdateFound", origin),
    };
    if named == of {
        return Some(message);
    }
    record.refuse(
        CHANNEL,
        name,
        "it named an origin that is not the manager's".to_owned(),
    );
    None
}
