// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a content process may say to the profilers, to the hang monitor's receiver and to the
//! constellation's namespace counter (check 27, F8 of `docs/design/process-broker.md`).
//!
//! Each of these is a channel that every content process was given a copy of, and that the first
//! process read without asking who sent. Each rule has no wildcard arm.
//!
//! * **The memory profiler** ([`check_memory`]). `Exit` stops the profiler for everybody; `Report`
//!   asks for the report of the whole browser; `RegisterReporter` with a name that is taken
//!   **panics the profiler's thread**, which ends all memory reporting; and `UnregisterReporter`
//!   takes any reporter away by its name. A process may register the reporters that a content
//!   process makes (by the names that it makes them with, each once) and unregister those.
//! * **The time profiler** ([`check_time`]). `Exit`, `Print` and `Get` are the first process's own.
//!   `Time` and `BlockedLayoutQuery` pass: they are what a content process sends it, and the
//!   profiler exists only when the browser is started to profile.
//! * **The hang monitor** ([`check_hang`]). The constellation writes each alert to its log. An alert
//!   names a script event loop, and a process may speak only for its own; and not more than
//!   [`MOST_HANG_ALERTS`] a minute.
//! * **The namespace request** ([`check_namespace`]). The constellation gives a number from a
//!   counter of 32 bits to each request. A process may have [`MOST_NAMESPACES`].
//!
//! [`MOST_HANG_ALERTS`]: crate::record::MOST_HANG_ALERTS
//! [`MOST_NAMESPACES`]: crate::record::MOST_NAMESPACES

use std::collections::HashSet;
use std::sync::{Arc, LazyLock, Mutex, PoisonError};
use std::time::Duration;

use background_hang_monitor_api::{HangAlert, MonitoredComponentId, MonitoredComponentType};
use profile_traits::{mem, time};
use servo_base::id::PipelineNamespaceRequest;

use crate::Refused;
use crate::record::ProcessRecord;

pub const MEMORY_PROFILER: &str = "memory-profiler";
pub const TIME_PROFILER: &str = "time-profiler";
pub const HANG_MONITOR: &str = "hang-monitor";
pub const NAMESPACE: &str = "namespace";

/// **Check 27, what is not a content process's to send.**
fn first_process_only(message: &'static str) -> Result<(), Refused> {
    Err(Refused::new(
        message,
        "only the first process sends this message".to_owned(),
    ))
}

// ---------------------------------------------------------------------------------------------
// The memory profiler.

/// The names that the gates have let a process register, for all the processes of the first
/// process. A name of the memory profiler must be unique, and the profiler panics at a second
/// registration of one: so a name that one process holds is refused to every other, here, before
/// the profiler sees it. A name is let go when the process that registered it unregisters it.
static REPORTER_NAMES: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);

fn reporter_names() -> std::sync::MutexGuard<'static, HashSet<String>> {
    REPORTER_NAMES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// How long the gate waits for the constellation to tell the record the process's number, when the
/// process registers its system reporter before the constellation has returned from starting it.
const PROCESS_ID_WAIT: Duration = Duration::from_secs(10);

/// Let go of a reporter name that a process held, when the constellation has collected the process
/// and taken the reporter out of the profiler itself (`system-content-<number>`): the name is the
/// number that the system gave the process, and the system gives it again to a later process.
/// Call it after the profiler was told, so that a registration of the name that follows reaches
/// the profiler after the removal.
pub fn release_reporter_name(name: &str) {
    reporter_names().remove(name);
}

/// The longest name of a reporter that a process may register.
const LONGEST_REPORTER_NAME: usize = 128;

/// Whether `rest` is what follows the prefix of a name that a content process makes: not empty,
/// not long, and made of the characters that the engine's own names are made of.
fn plain(rest: &str) -> bool {
    !rest.is_empty() &&
        rest.len() <= LONGEST_REPORTER_NAME &&
        rest.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '(' | ')'))
}

/// **Check 27, the name of a reporter.** A content process makes these reporters, by these names,
/// and no other (`components/servo/servo.rs`, `script_thread.rs` and the worker globals):
///
/// * `system-content-<its process number>`: the number that the system gave **this** process,
///   which the constellation told the record when it started it (no other number, and none while
///   the record has not got it);
/// * `script-reporter-<its script event loop>`, which is the one the first process started it
///   for (so that it cannot be the name of another process's script thread);
/// * `dedicated-worker-reporter-<the worker>`, `shared-worker-reporter-<the worker>` and
///   `service-worker-reporter-<number>`, each one for a worker that the process runs.
///
/// A name that is not of these (`system-main`, `paint`, `canvas`, `system-fonts`, the net's, the
/// storage's) is the first process's.
fn name_may_be_made_by(record: &ProcessRecord, name: &str) -> Result<(), String> {
    if let Some(rest) = name.strip_prefix("system-content-") {
        if rest.is_empty() || rest.len() > 10 || !rest.bytes().all(|b| b.is_ascii_digit()) {
            return Err(format!("{name:?} is not a number after `system-content-`"));
        }
        // The number is the process's own, as the system gave it: a process that registered
        // the name of a process that is not started yet would take it from that process, whose
        // own registration would then be refused.
        return match record.wait_for_process_id(PROCESS_ID_WAIT) {
            Some(own) if rest == own.to_string() => Ok(()),
            Some(own) => Err(format!(
                "{name:?} is not the system reporter of the process, which is number {own}"
            )),
            None => Err(format!(
                "{name:?}: the first process does not know the process's number"
            )),
        };
    }
    if let Some(rest) = name.strip_prefix("script-reporter-") {
        return match record.event_loop() {
            Some(own) if rest == format!("{own:?}") => Ok(()),
            Some(own) => Err(format!("{name:?} is not the reporter of {own:?}, its own")),
            None => Err(format!(
                "{name:?}: it runs no script thread that it was started for"
            )),
        };
    }
    for prefix in [
        "dedicated-worker-reporter-",
        "shared-worker-reporter-",
        "service-worker-reporter-",
    ] {
        if let Some(rest) = name.strip_prefix(prefix) {
            return if plain(rest) {
                Ok(())
            } else {
                Err(format!("{name:?} is not a name that a worker is given"))
            };
        }
    }
    Err(format!(
        "{name:?} is not a name that a content process makes"
    ))
}

/// What the rule would do with `message`, with nothing used up: [`memory_rule`] is what passes it
/// on. A name stays taken after the process that registered it is lost, because its reporter
/// stays in the profiler, until the constellation takes `system-content-…` out when it collects
/// the process and lets the name go ([`release_reporter_name`]).
pub fn check_memory(record: &ProcessRecord, message: &mem::ProfilerMsg) -> Result<(), Refused> {
    match message {
        mem::ProfilerMsg::RegisterReporter(name, _) => {
            name_may_be_made_by(record, name)
                .map_err(|reason| Refused::new("RegisterReporter", reason))?;
            if reporter_names().contains(name) {
                return Err(Refused::new(
                    "RegisterReporter",
                    format!("{name:?} is registered already, and the profiler panics at a second"),
                ));
            }
            Ok(())
        },
        mem::ProfilerMsg::UnregisterReporter(name) => {
            if record.holds_reporter(name) {
                return Ok(());
            }
            Err(Refused::new(
                "UnregisterReporter",
                format!("{name:?} is not a reporter that it registered"),
            ))
        },
        mem::ProfilerMsg::Exit => first_process_only("Exit"),
        mem::ProfilerMsg::Report(_) => first_process_only("Report"),
    }
}

pub fn memory_rule(
    record: &Arc<ProcessRecord>,
    message: mem::ProfilerMsg,
) -> Option<mem::ProfilerMsg> {
    let refused = match check_memory(record, &message) {
        Ok(()) => match &message {
            mem::ProfilerMsg::RegisterReporter(name, _) => {
                // Take the name in one step with the look at it: two processes that register the
                // same name at once must not both pass.
                if !reporter_names().insert(name.clone()) {
                    Some(Refused::new(
                        "RegisterReporter",
                        format!(
                            "{name:?} is registered already, and the profiler panics at a second"
                        ),
                    ))
                } else if let Err(reason) = record.add_reporter(name) {
                    reporter_names().remove(name);
                    Some(Refused::new("RegisterReporter", reason))
                } else {
                    None
                }
            },
            mem::ProfilerMsg::UnregisterReporter(name) => {
                if record.take_reporter(name) {
                    reporter_names().remove(name);
                }
                None
            },
            mem::ProfilerMsg::Exit | mem::ProfilerMsg::Report(_) => None,
        },
        Err(refused) => Some(refused),
    };
    match refused {
        None => Some(message),
        Some(refused) => {
            record.refuse(MEMORY_PROFILER, refused.message, refused.reason);
            None
        },
    }
}

// ---------------------------------------------------------------------------------------------
// The time profiler.

pub fn check_time(_record: &ProcessRecord, message: &time::ProfilerMsg) -> Result<(), Refused> {
    match message {
        // What a content process sends it. It exists only when the browser was started to profile
        // (`--profiler-trace-path`, `-p`), and then it keeps what it is sent.
        time::ProfilerMsg::Time(..) => Ok(()),
        time::ProfilerMsg::BlockedLayoutQuery(_) => Ok(()),
        time::ProfilerMsg::Get(..) => first_process_only("Get"),
        time::ProfilerMsg::Print => first_process_only("Print"),
        time::ProfilerMsg::Exit(_) => first_process_only("Exit"),
    }
}

pub fn time_rule(
    record: &Arc<ProcessRecord>,
    message: time::ProfilerMsg,
) -> Option<time::ProfilerMsg> {
    match check_time(record, &message) {
        Ok(()) => Some(message),
        Err(refused) => {
            record.refuse(TIME_PROFILER, refused.message, refused.reason);
            None
        },
    }
}

// ---------------------------------------------------------------------------------------------
// The hang monitor.

pub fn check_hang(record: &ProcessRecord, alert: &HangAlert) -> Result<(), Refused> {
    let (name, component) = match alert {
        HangAlert::Transient(component, _) => ("Transient", component),
        HangAlert::Permanent(component, ..) => ("Permanent", component),
    };
    let MonitoredComponentId(event_loop, kind) = component;
    match kind {
        MonitoredComponentType::Script => {},
    }
    match record.event_loop() {
        Some(own) if own == *event_loop => Ok(()),
        Some(own) => Err(Refused::new(
            name,
            format!("it reported a hang of {event_loop:?}, and it runs {own:?}"),
        )),
        None => Err(Refused::new(
            name,
            format!("it reported a hang of {event_loop:?}, and it runs no script event loop"),
        )),
    }
}

pub fn hang_rule(record: &Arc<ProcessRecord>, alert: HangAlert) -> Option<HangAlert> {
    let refused = match check_hang(record, &alert) {
        Ok(()) => match record.note_hang_alert() {
            Ok(()) => return Some(alert),
            Err(reason) => Refused::new(
                match alert {
                    HangAlert::Transient(..) => "Transient",
                    HangAlert::Permanent(..) => "Permanent",
                },
                reason,
            ),
        },
        Err(refused) => refused,
    };
    record.refuse(HANG_MONITOR, refused.message, refused.reason);
    None
}

// ---------------------------------------------------------------------------------------------
// The namespace request.

pub fn check_namespace(
    record: &ProcessRecord,
    _request: &PipelineNamespaceRequest,
) -> Result<(), Refused> {
    if record.namespaces_requested() < crate::record::MOST_NAMESPACES {
        return Ok(());
    }
    Err(Refused::new(
        "PipelineNamespaceRequest",
        format!(
            "it was given {} pipeline namespaces already",
            crate::record::MOST_NAMESPACES
        ),
    ))
}

pub fn namespace_rule(
    record: &Arc<ProcessRecord>,
    request: PipelineNamespaceRequest,
) -> Option<PipelineNamespaceRequest> {
    let refused = match check_namespace(record, &request) {
        Ok(()) => {
            record.note_namespace_request();
            return Some(request);
        },
        Err(refused) => refused,
    };
    // The request is dropped, and the reply channel in it with it: what waits for the number
    // sees the channel close.
    record.refuse(NAMESPACE, refused.message, refused.reason);
    None
}
