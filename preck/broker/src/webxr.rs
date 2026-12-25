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
//! * **stop the main thread with a reply it never reads.** Each request carries a callback that
//!   the process wrote, and the registry answers into it **on the main thread** with a blocking
//!   send. A process that keeps the receiving end, never reads it and fills the socket itself,
//!   then asks once: the main thread waits for it as long as the process lives (round 1 of the
//!   second review of slice 6). The same holds for the callback of `devicechange`, which the
//!   main thread sends into on every device change;
//! * **start a session for a window that is not its own**: `SessionInit` names the painter that
//!   the session draws into; or start an immersive session with no act of the person (the page's
//!   script checks that, but a process that had been taken over does not run the page's script);
//! * **keep a thread and descriptors of the first process for good**: a session that the
//!   registry grants is a thread of its own and a channel, which ends only when it is told to
//!   quit. An inline session needs no device, no preference and no act (`Paint` registers
//!   `InlineDiscovery` in every build), so a process could ask for 60 a minute and the sessions
//!   outlived the process;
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
//! early). **The main thread never holds anything of the process's to send into**: a request
//! that has a reply goes on with a reply of the gate's own, and a thread of the gate (at most
//! [`MOST_PENDING_REPLIES`](crate::MOST_PENDING_REPLIES) at once, together with the other gates'
//! replies) forwards the answer to the process, so that a process that does not read stops
//! only that thread. A callback for `devicechange` goes on as a callback that marks the page, and
//! one thread of the gate for the process sends the marks to the process's callbacks (a mark that
//! the process has not read is one mark: a change is the same news twice). The gate keeps a
//! [`Quitter`] for each session it granted and ends the sessions that the process still has when
//! the process ends, and removes the callbacks that it still had. The rule has no wildcard arm.

use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, mpsc};
use std::thread;
use std::time::{Duration, Instant};

use profile_traits::generic_callback::GenericCallback as ProfileCallback;
use serde::{Deserialize, Serialize};
use servo_base::generic_channel::{GenericCallback, SendError};
use servo_base::id::PipelineId;
use webxr_api::{Error, Quitter, Registry, RegistryMsg, SessionMode};

use crate::Refused;
use crate::budget::DESCRIPTORS_OF_A_CHANNEL;
use crate::gate::{failed, gate_direct_inner};
use crate::gpu::PendingReply;
use crate::record::{ProcessRecord, WRITE_WINDOW};

pub const CHANNEL: &str = "webxr";

/// How many requests for a session, or whether one is supported, a process may make in
/// [`REQUEST_WINDOW`] (check 38). A page asks once when it starts and once when the person
/// presses a button; each request is work for the first process's main thread, and for a real
/// device the start of a session.
pub const MOST_REQUESTS: usize = 60;

/// The time in which a process may make [`MOST_REQUESTS`].
pub const REQUEST_WINDOW: Duration = Duration::from_secs(60);

/// How many callbacks for `devicechange` a process may have at once (check 38): one for each page
/// that has a `navigator.xr`, which the registry keeps until the page is closed. **Each is a
/// descriptor of the first process** (the registry holds a sender into the gate), so the number is
/// as small as the pages of one process need and no more, as for the reporters of check 31
/// ([`MOST_REPORTERS`](crate::MOST_REPORTERS)).
pub const MOST_CALLBACKS: usize = 64;

/// How many mock devices a process may make (check 38, only where the test API is on). The
/// registry keeps each one for good.
pub const MOST_MOCK_DEVICES: usize = 256;

/// How many sessions a process may have at once (check 38), counting the ones that the registry
/// is making. **Each is a thread of the first process and a channel** (about three
/// descriptors) until the session ends; a page needs one or two.
pub const MOST_SESSIONS: usize = 4;

/// How many features a request may name, in each list, and how long a feature's name may be. The
/// specification has a few dozen names, none longer than 32 bytes.
pub const MOST_FEATURES: usize = 64;
pub const LONGEST_FEATURE: usize = 128;

/// What of the first process's preferences the rule reads, as the first process has them (the
/// process's own copy of a preference counts for nothing here).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Prefs {
    /// `dom_webxr_test`: the WebXR test API is on, and a mock device may be made.
    pub test_api: bool,
    /// `dom_webxr_unsafe_assume_user_intent`: an immersive session needs no act of the person.
    pub assume_user_intent: bool,
}

impl Prefs {
    /// The preferences of the first process now.
    pub fn now() -> Prefs {
        Prefs {
            test_api: servo_config::pref!(dom_webxr_test),
            assume_user_intent: servo_config::pref!(dom_webxr_unsafe_assume_user_intent),
        }
    }
}

/// What the gate of one process remembers.
#[derive(Default)]
pub struct State {
    /// When the process made its last requests, within [`REQUEST_WINDOW`].
    asked: VecDeque<Instant>,
    /// The pages that the process has a callback for in the registry.
    callbacks: HashSet<PipelineId>,
    /// How many mock devices the registry made for the process.
    mock_devices: usize,
    /// The sessions that the registry granted the process.
    sessions: Vec<Quitter>,
    /// How many sessions the process has asked for and the registry has not answered.
    sessions_pending: usize,
    /// The process has ended: a session that is granted now is ended at once.
    ended: bool,
}

impl State {
    /// How many sessions the process has now or is waiting for: a session that has ended is not
    /// counted (the process ends one itself, on a channel that the gate does not read).
    fn sessions_held(&self) -> usize {
        let running = self.sessions.iter().filter(|session| session.is_running());
        running.count() + self.sessions_pending
    }
}

/// What the process's callbacks for `devicechange` are sent from: marks, and one thread that
/// sends them on.
#[derive(Default)]
struct Changes {
    state: Mutex<ChangeState>,
    news: Condvar,
}

#[derive(Default)]
struct ChangeState {
    /// The process's callback for each page.
    targets: HashMap<PipelineId, GenericCallback<()>>,
    /// The pages whose device changed since the thread last sent.
    changed: HashSet<PipelineId>,
    /// The thread has been started.
    started: bool,
    /// The process has ended.
    closed: bool,
}

impl Changes {
    fn state(&self) -> MutexGuard<'_, ChangeState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The main thread says that the device of `pipeline`'s callback changed. It does not wait
    /// for anything.
    fn mark(&self, pipeline: PipelineId) {
        let mut state = self.state();
        if state.targets.contains_key(&pipeline) {
            state.changed.insert(pipeline);
            self.news.notify_one();
        }
    }

    /// Send the process's callback for `pipeline` the marks of the main thread, from a thread of
    /// the gate. Starts the thread for the first callback.
    fn add(
        self: &Arc<Self>,
        pipeline: PipelineId,
        callback: GenericCallback<()>,
    ) -> Result<(), String> {
        let mut state = self.state();
        if !state.started {
            let changes = Arc::clone(self);
            thread::Builder::new()
                .name("Gate:webxr-changes".to_owned())
                .spawn(move || changes.run())
                .map_err(|error| error.to_string())?;
            state.started = true;
        }
        state.targets.insert(pipeline, callback);
        Ok(())
    }

    fn remove(&self, pipeline: PipelineId) {
        let mut state = self.state();
        state.targets.remove(&pipeline);
        state.changed.remove(&pipeline);
    }

    /// The process has ended: the thread ends.
    fn close(&self) {
        let mut state = self.state();
        state.closed = true;
        state.targets.clear();
        self.news.notify_one();
    }

    /// The thread: wait for a mark, and send it into the process's callback. A send that waits
    /// for a process that does not read waits here, and only here.
    fn run(&self) {
        loop {
            let callbacks: Vec<GenericCallback<()>> = {
                let mut state = self.state();
                while state.changed.is_empty() && !state.closed {
                    state = self
                        .news
                        .wait(state)
                        .unwrap_or_else(PoisonError::into_inner);
                }
                if state.closed {
                    return;
                }
                let pages: Vec<PipelineId> = state.changed.drain().collect();
                pages
                    .iter()
                    .filter_map(|page| state.targets.get(page).cloned())
                    .collect()
            };
            for callback in callbacks {
                let _ = callback.send(());
            }
        }
    }
}

/// The state of one process's gate, shared by the gate's rule, the threads that forward the
/// answers, and the end of the gate's thread.
#[derive(Clone, Default)]
pub struct Shared {
    state: Arc<Mutex<State>>,
    changes: Arc<Changes>,
}

impl Shared {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The pages that the process has a callback for, as the registry has it.
    pub fn callbacks(&self) -> Vec<PipelineId> {
        let mut pages: Vec<PipelineId> = self.state().callbacks.iter().copied().collect();
        pages.sort();
        pages
    }

    /// How many sessions the process has now, or is waiting for.
    pub fn sessions(&self) -> usize {
        self.state().sessions_held()
    }

    /// The registry has answered a request for a session: `granted` is the session, if there is
    /// one. A session of a process that has ended is ended now.
    fn session_answered(&self, granted: Option<Quitter>) {
        let mut state = self.state();
        state.sessions_pending = state.sessions_pending.saturating_sub(1);
        if let Some(quitter) = granted {
            if state.ended {
                quitter.quit();
            } else {
                state.sessions.push(quitter);
            }
        }
    }

    /// The process has ended: what it still had is let go of. Returns what the registry still
    /// holds for it: its callbacks, and its sessions.
    fn end(&self) -> (Vec<PipelineId>, Vec<Quitter>) {
        let mut state = self.state();
        state.ended = true;
        let mut pages: Vec<PipelineId> = state.callbacks.drain().collect();
        pages.sort();
        let sessions = std::mem::take(&mut state.sessions);
        self.changes.close();
        (pages, sessions)
    }
}

fn refused(message: &'static str, reason: String) -> Result<(), Refused> {
    Err(Refused::new(message, reason))
}

/// As [`refused`], for what a page's script asks too much of (check 50).
fn too_much(message: &'static str, reason: String) -> Result<(), Refused> {
    Err(Refused::asked_by_a_page(message, reason))
}

/// Whether the names of the features of a request are the kind that the specification has.
fn features_are_sane(message: &'static str, lists: &[&Vec<String>]) -> Result<(), Refused> {
    for list in lists {
        if list.len() > MOST_FEATURES || list.iter().any(|feature| feature.len() > LONGEST_FEATURE)
        {
            return too_much(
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
/// something: only looked at, [`commit`] counts it.
fn may_request(message: &'static str, state: &State, now: Instant) -> Result<(), Refused> {
    let recent = state
        .asked
        .iter()
        .filter(|when| now.duration_since(**when) < REQUEST_WINDOW)
        .count();
    if recent >= MOST_REQUESTS {
        return too_much(
            message,
            format!(
                "it made {MOST_REQUESTS} requests for a session in the last {} seconds",
                REQUEST_WINDOW.as_secs()
            ),
        );
    }
    Ok(())
}

/// Count a request that [`may_request`] allowed.
fn count_request(state: &mut State, now: Instant) {
    while state
        .asked
        .front()
        .is_some_and(|when| now.duration_since(*when) >= REQUEST_WINDOW)
    {
        state.asked.pop_front();
    }
    state.asked.push_back(now);
}

/// **Check 38, the decision, as a look**: whether the rule would pass `message` on for the
/// process that `record` stands for. It changes nothing: this is what a message that is read
/// after the record is closed is asked ([`crate::gate::Late`]).
fn look(
    record: &ProcessRecord,
    state: &State,
    prefs: Prefs,
    now: Instant,
    message: &RegistryMsg,
) -> Result<(), Refused> {
    match message {
        RegistryMsg::SupportsSession(_, _) => may_request("SupportsSession", state, now),
        RegistryMsg::RequestSession(mode, init, _) => {
            if !record.holds_painter(init.painter_id) {
                return refused(
                    "RequestSession",
                    format!(
                        "it asked for a session that draws into the window of the painter {:?}, of which it holds no page",
                        init.painter_id
                    ),
                );
            }
            match mode {
                // An inline session shows nothing in a window and needs no act.
                SessionMode::Inline => {},
                SessionMode::ImmersiveVR | SessionMode::ImmersiveAR => {
                    if !prefs.assume_user_intent &&
                        !record.activated_in_painter(init.painter_id, WRITE_WINDOW)
                    {
                        return too_much(
                            "RequestSession",
                            format!(
                                "it asked for an immersive session, and the person did not act on a page that the window of the painter {:?} shows now in the last {} seconds",
                                init.painter_id,
                                WRITE_WINDOW.as_secs()
                            ),
                        );
                    }
                },
            }
            features_are_sane(
                "RequestSession",
                &[&init.required_features, &init.optional_features],
            )?;
            let held = state.sessions_held();
            if held >= MOST_SESSIONS {
                return too_much(
                    "RequestSession",
                    format!("it has {held} sessions already, and may have {MOST_SESSIONS}"),
                );
            }
            may_request("RequestSession", state, now)
        },
        RegistryMsg::SimulateDeviceConnection(init, _) => {
            if !prefs.test_api {
                return refused(
                    "SimulateDeviceConnection",
                    "it made a mock device, and the WebXR test API is off".to_owned(),
                );
            }
            features_are_sane("SimulateDeviceConnection", &[&init.supported_features])?;
            if state.mock_devices >= MOST_MOCK_DEVICES {
                return too_much(
                    "SimulateDeviceConnection",
                    format!("it has made {MOST_MOCK_DEVICES} mock devices already"),
                );
            }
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
                return too_much(
                    "SetDeviceChangeCallback",
                    format!("it has {MOST_CALLBACKS} callbacks already"),
                );
            }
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
            Ok(())
        },
    }
}

/// What the gate remembers of a message that [`look`] allowed.
fn commit(state: &mut State, now: Instant, message: &RegistryMsg) {
    match message {
        RegistryMsg::SupportsSession(_, _) => count_request(state, now),
        RegistryMsg::RequestSession(..) => {
            // The sessions that have ended are let go of.
            state.sessions.retain(Quitter::is_running);
            count_request(state, now);
            state.sessions_pending += 1;
        },
        RegistryMsg::SimulateDeviceConnection(..) => state.mock_devices += 1,
        RegistryMsg::SetDeviceChangeCallback(pipeline, _) => {
            state.callbacks.insert(*pipeline);
        },
        RegistryMsg::RemoveDeviceChangeCallbacks(pipeline) => {
            state.callbacks.remove(pipeline);
        },
    }
}

/// **Check 38, the decision.** What the rule would do with `message` for the process that
/// `record` stands for, and the change to `state` if it passes. `prefs` says what the first
/// process's preferences are.
pub fn check(
    record: &ProcessRecord,
    state: &mut State,
    prefs: Prefs,
    now: Instant,
    message: &RegistryMsg,
) -> Result<(), Refused> {
    look(record, state, prefs, now, message)?;
    commit(state, now, message);
    Ok(())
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

/// Why a reply could not be interposed, and the process's callback if it can still be answered.
type NotInterposed<T> = (Refused, Option<ProfileCallback<T>>);

/// Make the registry's answer to a request go to the process through the first process once
/// more: the registry is given a callback of the gate's, which never waits for anything, and a
/// thread of the gate forwards what arrives to `dest`, the process's callback. `done` runs on that
/// thread first, with the answer, or with `None` if the registry dropped the callback without
/// one.
///
/// **Each of these is a thread of the first process** that waits for the answer, counted with the
/// replies of the other gates ([`crate::MOST_PENDING_REPLIES`]). A request past that is refused,
/// and `dest` is given back so that the refusal can be answered.
fn interpose_reply<T, F>(
    record: &Arc<ProcessRecord>,
    message: &'static str,
    dest: ProfileCallback<T>,
    done: F,
) -> Result<ProfileCallback<T>, NotInterposed<T>>
where
    T: for<'de> Deserialize<'de> + Serialize + Send + 'static,
    F: FnOnce(Option<&T>) + Send + 'static,
{
    let pending = match PendingReply::begin(record) {
        Ok(pending) => pending,
        Err(reason) => {
            return Err((
                Refused::asked_by_a_page(
                    message,
                    format!("it asked for something more, and {reason}"),
                ),
                Some(dest),
            ));
        },
    };
    let (answer, answered) = mpsc::channel::<T>();
    let ours = match ProfileCallback::new(move |received: Result<T, SendError>| {
        if let Ok(value) = received {
            let _ = answer.send(value);
        }
    }) {
        Ok(ours) => ours,
        Err(error) => {
            return Err((
                Refused::asked_by_a_page(
                    message,
                    format!("the first process could not make a channel for the answer: {error:?}"),
                ),
                Some(dest),
            ));
        },
    };
    let spawned = thread::Builder::new()
        .name("Gate:webxr-reply".to_owned())
        .spawn(move || {
            // Counted until this thread ends.
            let _pending = pending;
            match answered.recv() {
                Ok(answer) => {
                    done(Some(&answer));
                    let _ = dest.send(answer);
                },
                Err(_) => done(None),
            }
        });
    match spawned {
        Ok(_) => Ok(ours),
        // The system would not give the first process another thread: the request is refused
        // (the process's callback went with the closure, and the page's promise sees it close).
        Err(error) => Err((
            Refused::asked_by_a_page(
                message,
                format!("the first process could not start a thread for the answer: {error}"),
            ),
            None,
        )),
    }
}

/// Why a request that `check` passed was not passed on after all, and the request, if it can
/// still be answered. (Boxed: a request is large.)
type Failed = Box<(Refused, Option<RegistryMsg>)>;

/// A request that `check` passed, with the process's replies replaced by the gate's own. On an
/// error the change that `check` made is undone, and what the request had is given back so that
/// the refusal can be answered.
fn forward(
    record: &Arc<ProcessRecord>,
    shared: &Shared,
    message: RegistryMsg,
) -> Result<RegistryMsg, Failed> {
    match message {
        RegistryMsg::SupportsSession(mode, dest) => {
            match interpose_reply(record, "SupportsSession", dest, |_| {}) {
                Ok(ours) => Ok(RegistryMsg::SupportsSession(mode, ours)),
                Err((refused, dest)) => Err(Box::new((
                    refused,
                    dest.map(|dest| RegistryMsg::SupportsSession(mode, dest)),
                ))),
            }
        },
        RegistryMsg::RequestSession(mode, init, dest) => {
            let for_answer = shared.clone();
            let granted = interpose_reply(record, "RequestSession", dest, move |answer| {
                for_answer.session_answered(match answer {
                    Some(Ok(session)) => Some(session.quitter()),
                    _ => None,
                });
            });
            match granted {
                Ok(ours) => Ok(RegistryMsg::RequestSession(mode, init, ours)),
                Err((refused, dest)) => {
                    shared.session_answered(None);
                    Err(Box::new((
                        refused,
                        dest.map(|dest| RegistryMsg::RequestSession(mode, init, dest)),
                    )))
                },
            }
        },
        RegistryMsg::SimulateDeviceConnection(init, dest) => {
            match interpose_reply(record, "SimulateDeviceConnection", dest, |_| {}) {
                Ok(ours) => Ok(RegistryMsg::SimulateDeviceConnection(init, ours)),
                Err((refused, dest)) => {
                    let mut state = shared.state();
                    state.mock_devices = state.mock_devices.saturating_sub(1);
                    drop(state);
                    Err(Box::new((
                        refused,
                        dest.map(|dest| RegistryMsg::SimulateDeviceConnection(init, dest)),
                    )))
                },
            }
        },
        RegistryMsg::SetDeviceChangeCallback(pipeline, callback) => {
            let changes = Arc::clone(&shared.changes);
            let for_main = Arc::clone(&changes);
            let undo = |reason: String| {
                shared.state().callbacks.remove(&pipeline);
                Err(Box::new((
                    Refused::asked_by_a_page("SetDeviceChangeCallback", reason),
                    None::<RegistryMsg>,
                )))
            };
            // The callback is a channel of the first process, as long as the registry holds it.
            let held = match record.answers().hold_descriptors(DESCRIPTORS_OF_A_CHANNEL) {
                Ok(held) => held,
                Err(why) => return undo(why),
            };
            let ours = match GenericCallback::new(move |_: Result<(), SendError>| {
                let _held = &held;
                for_main.mark(pipeline)
            }) {
                Ok(ours) => ours,
                Err(error) => {
                    return undo(format!(
                        "the first process could not make a channel for it: {error:?}"
                    ));
                },
            };
            match changes.add(pipeline, callback) {
                Ok(()) => Ok(RegistryMsg::SetDeviceChangeCallback(pipeline, ours)),
                Err(error) => undo(format!(
                    "the first process could not start a thread for it: {error}"
                )),
            }
        },
        RegistryMsg::RemoveDeviceChangeCallbacks(pipeline) => {
            shared.changes.remove(pipeline);
            Ok(RegistryMsg::RemoveDeviceChangeCallbacks(pipeline))
        },
    }
}

/// **Check 38, the rule of the gate**: the request goes on if [`check`] allows it, with replies
/// of the gate's own ([`forward`]). A refusal is kept on the record and answered as above.
pub fn rule(
    record: &Arc<ProcessRecord>,
    shared: &Shared,
    prefs: Prefs,
    message: RegistryMsg,
) -> Option<RegistryMsg> {
    let decision = check(record, &mut shared.state(), prefs, Instant::now(), &message);
    let (refused, message) = match decision {
        Ok(()) => match forward(record, shared, message) {
            Ok(message) => return Some(message),
            Err(failed) => *failed,
        },
        Err(refused) => (refused, Some(message)),
    };
    record.turn_away(CHANNEL, &refused);
    if let Some(message) = message {
        answer_refusal(message);
    }
    None
}

/// The process's own registry: what a content process is given in place of `registry`, the first
/// process's. The preferences are the first process's as they are when a request arrives.
pub fn admit(record: &Arc<ProcessRecord>, registry: &Registry) -> Registry {
    admit_with(record, registry, Prefs::now)
}

/// As [`admit`], with `test_api` saying whether a mock device may be made (an immersive session
/// needs an act of the person).
pub fn admit_with_test_api<F>(
    record: &Arc<ProcessRecord>,
    registry: &Registry,
    test_api: F,
) -> Registry
where
    F: Fn() -> bool + Send + 'static,
{
    admit_with(record, registry, move || Prefs {
        test_api: test_api(),
        assume_user_intent: false,
    })
}

/// As [`admit`], with `prefs` saying what the first process's preferences are.
pub fn admit_with<F>(record: &Arc<ProcessRecord>, registry: &Registry, prefs: F) -> Registry
where
    F: Fn() -> Prefs + Send + 'static,
{
    admit_observed(record, registry, prefs).0
}

/// As [`admit_with`], and the gate's [`Shared`] state too, for a test that looks at what the gate
/// counts (the sessions, the callbacks).
pub fn admit_observed<F>(
    record: &Arc<ProcessRecord>,
    registry: &Registry,
    prefs: F,
) -> (Registry, Shared)
where
    F: Fn() -> Prefs + Send + 'static,
{
    let shared = Shared::default();
    let prefs = Arc::new(Mutex::new(prefs));
    let prefs_late = Arc::clone(&prefs);
    let prefs = move || (prefs.lock().unwrap_or_else(PoisonError::into_inner))();
    let for_late = shared.clone();
    let for_rule = shared.clone();
    let for_finish = shared.clone();
    let wake = registry.clone();
    let wake_at_the_end = registry.clone();
    let gate = gate_direct_inner(
        record,
        CHANNEL,
        registry.sender(),
        move |record, message| rule(record, &for_rule, prefs(), message),
        move |_, target| {
            // The process is gone: the callbacks that it still had are removed, as the pages
            // would have done as they closed, and its sessions are ended.
            let (pages, sessions) = for_finish.end();
            let removed = !pages.is_empty();
            for pipeline in pages {
                let _ = target.send(RegistryMsg::RemoveDeviceChangeCallbacks(pipeline));
            }
            for session in sessions {
                session.quit();
            }
            // The main thread is woken to read the removals, if there are any.
            if removed {
                wake_at_the_end.wake();
            }
        },
        move || wake.wake(),
        None,
        Some(Box::new(move |record, message| {
            let prefs = (prefs_late.lock().unwrap_or_else(PoisonError::into_inner))();
            look(record, &for_late.state(), prefs, Instant::now(), message).is_ok()
        })),
        None,
    )
    .unwrap_or_else(|why| failed(record, why));
    (Registry::for_process(gate), shared)
}
