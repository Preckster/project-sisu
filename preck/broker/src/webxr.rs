// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a content process may say to the WebXR registry of the first process (check 38, F41 of
//! `docs/design/process-broker.md`).
//!
//! The registry lives on the first process's main thread (the one that draws the window). A page's
//! `navigator.xr` sends it five kinds of request through a sender that every process held a copy
//! of ([`webxr_api::Registry`]). WebXR is on by default (`dom_webxr_enabled`). A content process
//! that had been taken over could:
//!
//! * **fill the main thread's queue.** The registry reads every request that has arrived each
//!   time the main thread runs painting's updates (`Paint::perform_updates`), the same thread
//!   that draws the window: a flood of requests stops the window;
//! * **start a session for a window that is not its own**: `SessionInit` names the painter that
//!   the session draws into;
//! * **make a mock device** (`SimulateDeviceConnection`), which is the test API's way to make a
//!   device that every page then sees, and each one is kept for good;
//! * **replace or remove another page's callback** for `devicechange`
//!   (`SetDeviceChangeCallback` and `RemoveDeviceChangeCallbacks` name a pipeline, and the
//!   registry takes the pipeline as the process wrote it), or make the registry keep as many
//!   callbacks as it liked.
//!
//! Now the process's registry ends in a gate of its own ([`admit`]). The gate passes a request on
//! only if [`check`] allows it, and then wakes the main thread, which the process's own registry
//! no longer does (a wake that came before the gate had passed the request on would be too
//! early). When the process ends the gate removes the callbacks that it still had. The rule has no
//! wildcard arm.

use std::collections::{HashSet, VecDeque};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use servo_base::id::PipelineId;
use webxr_api::{Error, Registry, RegistryMsg};

use crate::Refused;
use crate::gate::gate_direct_notify;
use crate::record::ProcessRecord;

pub const CHANNEL: &str = "webxr";

/// How many requests for a session, or whether one is supported, a process may make in
/// [`REQUEST_WINDOW`] (check 38). A page asks once when it starts and once when the person
/// presses a button; each request is work for the first process's main thread, and for a real
/// device the start of a session.
pub const MOST_REQUESTS: usize = 60;

/// The time in which a process may make [`MOST_REQUESTS`].
pub const REQUEST_WINDOW: Duration = Duration::from_secs(60);

/// How many callbacks for `devicechange` a process may have at once (check 38): one for each page
/// that has a `navigator.xr`, which the registry keeps until the page is closed.
pub const MOST_CALLBACKS: usize = 1024;

/// How many mock devices a process may make (check 38, only where the test API is on). The
/// registry keeps each one for good.
pub const MOST_MOCK_DEVICES: usize = 256;

/// How many features a request may name, in each list, and how long a feature's name may be. The
/// specification has a few dozen names, none longer than 32 bytes.
pub const MOST_FEATURES: usize = 64;
pub const LONGEST_FEATURE: usize = 128;

/// What the gate of one process remembers.
#[derive(Default)]
pub struct State {
    /// When the process made its last requests, within [`REQUEST_WINDOW`].
    asked: VecDeque<Instant>,
    /// The pages that the process has a callback for in the registry.
    callbacks: HashSet<PipelineId>,
    /// How many mock devices the registry made for the process.
    mock_devices: usize,
}

/// The state of one process's gate, shared by the gate's rule and the end of its thread.
#[derive(Clone, Default)]
pub struct Shared(Arc<Mutex<State>>);

impl Shared {
    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The pages that the process has a callback for, as the registry has it.
    pub fn callbacks(&self) -> Vec<PipelineId> {
        let mut pages: Vec<PipelineId> = self.state().callbacks.iter().copied().collect();
        pages.sort();
        pages
    }
}

fn refused(message: &'static str, reason: String) -> Result<(), Refused> {
    Err(Refused::new(message, reason))
}

/// Whether the names of the features of a request are the kind that the specification has.
fn features_are_sane(message: &'static str, lists: &[&Vec<String>]) -> Result<(), Refused> {
    for list in lists {
        if list.len() > MOST_FEATURES || list.iter().any(|feature| feature.len() > LONGEST_FEATURE)
        {
            return refused(
                message,
                format!(
                    "it named more than {MOST_FEATURES} features, or one of more than {LONGEST_FEATURE} bytes"
                ),
            );
        }
    }
    Ok(())
}

/// Whether the process may make another request that costs the first process's main thread
/// something, and if it may, count it.
fn count_request(message: &'static str, state: &mut State, now: Instant) -> Result<(), Refused> {
    while state
        .asked
        .front()
        .is_some_and(|when| now.duration_since(*when) >= REQUEST_WINDOW)
    {
        state.asked.pop_front();
    }
    if state.asked.len() >= MOST_REQUESTS {
        return refused(
            message,
            format!(
                "it made {MOST_REQUESTS} requests for a session in the last {} seconds",
                REQUEST_WINDOW.as_secs()
            ),
        );
    }
    state.asked.push_back(now);
    Ok(())
}

/// **Check 38, the decision.** What the rule would do with `message` for the process that
/// `record` stands for, and the change to `state` if it passes. `test_api` says whether the
/// first process has the WebXR test API on (`dom_webxr_test`).
pub fn check(
    record: &ProcessRecord,
    state: &mut State,
    test_api: bool,
    now: Instant,
    message: &RegistryMsg,
) -> Result<(), Refused> {
    match message {
        RegistryMsg::SupportsSession(_, _) => count_request("SupportsSession", state, now),
        RegistryMsg::RequestSession(_, init, _) => {
            if !record.holds_painter(init.painter_id) {
                return refused(
                    "RequestSession",
                    format!(
                        "it asked for a session that draws into the window of the painter {:?}, of which it holds no page",
                        init.painter_id
                    ),
                );
            }
            features_are_sane(
                "RequestSession",
                &[&init.required_features, &init.optional_features],
            )?;
            count_request("RequestSession", state, now)
        },
        RegistryMsg::SimulateDeviceConnection(init, _) => {
            if !test_api {
                return refused(
                    "SimulateDeviceConnection",
                    "it made a mock device, and the WebXR test API is off".to_owned(),
                );
            }
            features_are_sane("SimulateDeviceConnection", &[&init.supported_features])?;
            if state.mock_devices >= MOST_MOCK_DEVICES {
                return refused(
                    "SimulateDeviceConnection",
                    format!("it has made {MOST_MOCK_DEVICES} mock devices already"),
                );
            }
            state.mock_devices += 1;
            Ok(())
        },
        RegistryMsg::SetDeviceChangeCallback(pipeline, _) => {
            if !record.holds_pipeline(*pipeline) {
                return refused(
                    "SetDeviceChangeCallback",
                    format!(
                        "it named the page {pipeline}, which the first process did not put in it"
                    ),
                );
            }
            if state.callbacks.contains(pipeline) {
                return refused(
                    "SetDeviceChangeCallback",
                    format!("it has a callback for the page {pipeline} already"),
                );
            }
            if state.callbacks.len() >= MOST_CALLBACKS {
                return refused(
                    "SetDeviceChangeCallback",
                    format!("it has {MOST_CALLBACKS} callbacks already"),
                );
            }
            state.callbacks.insert(*pipeline);
            Ok(())
        },
        RegistryMsg::RemoveDeviceChangeCallbacks(pipeline) => {
            // A page sends this when it is closed, whether or not it ever had a callback.
            if !record.holds_pipeline(*pipeline) {
                return refused(
                    "RemoveDeviceChangeCallbacks",
                    format!(
                        "it named the page {pipeline}, which the first process did not put in it"
                    ),
                );
            }
            state.callbacks.remove(pipeline);
            Ok(())
        },
    }
}

/// What the process is told when a request for a session, or whether one is supported, or a mock
/// device, is not passed on: that no device matches. The page's promise is then rejected, as it
/// is when there is no device, and does not wait for ever.
fn answer_refusal(message: RegistryMsg) {
    match message {
        RegistryMsg::SupportsSession(_, dest) => {
            let _ = dest.send(Err(Error::NoMatchingDevice));
        },
        RegistryMsg::RequestSession(_, _, dest) => {
            let _ = dest.send(Err(Error::NoMatchingDevice));
        },
        RegistryMsg::SimulateDeviceConnection(_, dest) => {
            let _ = dest.send(Err(Error::NoMatchingDevice));
        },
        RegistryMsg::SetDeviceChangeCallback(..) | RegistryMsg::RemoveDeviceChangeCallbacks(_) => {
        },
    }
}

/// **Check 38, the rule of the gate**: the request goes on if [`check`] allows it. A refusal is
/// kept on the record and answered as above.
pub fn rule(
    record: &Arc<ProcessRecord>,
    shared: &Shared,
    test_api: bool,
    message: RegistryMsg,
) -> Option<RegistryMsg> {
    let decision = check(
        record,
        &mut shared.state(),
        test_api,
        Instant::now(),
        &message,
    );
    match decision {
        Ok(()) => Some(message),
        Err(refused) => {
            record.refuse(CHANNEL, refused.message, refused.reason);
            answer_refusal(message);
            None
        },
    }
}

/// The process's own registry: what a content process is given in place of `registry`, the first
/// process's. The test API is on as the preference says it is.
pub fn admit(record: &Arc<ProcessRecord>, registry: &Registry) -> Registry {
    admit_with_test_api(record, registry, || servo_config::pref!(dom_webxr_test))
}

/// As [`admit`], with `test_api` saying whether a mock device may be made.
pub fn admit_with_test_api<F>(
    record: &Arc<ProcessRecord>,
    registry: &Registry,
    test_api: F,
) -> Registry
where
    F: Fn() -> bool + Send + 'static,
{
    let shared = Shared::default();
    let for_rule = shared.clone();
    let for_finish = shared;
    let wake = registry.clone();
    let wake_at_the_end = registry.clone();
    let gate = gate_direct_notify(
        record,
        CHANNEL,
        registry.sender(),
        move |record, message| rule(record, &for_rule, test_api(), message),
        move |_, target| {
            // The process is gone: the callbacks that it still had are removed, as the pages
            // would have done as they closed.
            for pipeline in for_finish.callbacks() {
                let _ = target.send(RegistryMsg::RemoveDeviceChangeCallbacks(pipeline));
            }
            wake_at_the_end.wake();
        },
        move || wake.wake(),
    );
    Registry::for_process(gate)
}
