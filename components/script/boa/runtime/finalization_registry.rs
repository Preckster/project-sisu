// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The callbacks of `FinalizationRegistry` on Boa (issue #705): each registry that has something to clean up gets a
//! task in the event loop of its page.
//!
//! The collector runs in the middle of an allocation, where nothing can be queued, so the engine only marks the
//! registry (`js::jobs`). The microtask checkpoint, which follows every task and every script, asks for the marked
//! ones. SpiderMonkey's build gives the engine no function for this
//! (`SetHostCleanupFinalizationRegistryCallback`), so there a page's callbacks never run.

use js::context::JSContext;
use js::jobs::{cleanup_callback, run_cleanup, take_ready_cleanups};
use script_bindings::settings_stack::run_a_script;

use crate::DomTypeHolder;
use crate::dom::bindings::error::report_pending_exception;
use crate::dom::bindings::refcounted::Trusted;
use crate::dom::globalscope::GlobalScope;
use crate::realms::enter_auto_realm;

/// <https://html.spec.whatwg.org/multipage/#hostenqueuefinalizationregistrycleanupjob>, for each registry that the
/// collector has marked since the last call.
#[expect(unsafe_code)]
pub(crate) fn queue_registry_cleanups(cx: &mut JSContext) {
    for (id, global) in take_ready_cleanups(cx) {
        // Step 1. Let global be finalizationRegistry.[[Realm]]'s global object.
        // SAFETY: the slot is a root of the global object, and lives to the end of this iteration.
        let global = unsafe { GlobalScope::from_object(global.get()) };
        // Step 2. Queue a global task on the JavaScript engine task source given global to perform the following
        // steps. (Servo has no such source; the task is cancelled with the others when the page goes.)
        let trusted = Trusted::new(&*global);
        global.task_manager().dom_manipulation_task_source().queue(
            task!(clean_up_finalization_registry: move |cx| {
                clean_up(cx, &trusted.root(), id);
            }),
        );
    }
}

#[expect(unsafe_code)]
fn clean_up(cx: &mut JSContext, global: &GlobalScope, id: u64) {
    let Some(callback) = cleanup_callback(cx, id) else {
        return;
    };
    // Step 2.1. Let entry be finalizationRegistry.[[CleanupCallback]].[[Callback]].[[Realm]]'s environment settings
    // object.
    // SAFETY: the slot is a root of the function, and lives to the end of this function.
    let entry = unsafe { GlobalScope::from_object(callback.get()) };
    // Step 2.2. Check if we can run script with entry. If this returns "do not run", then return.
    if !entry.can_run_script() {
        return;
    }
    // Steps 2.3 and 2.5. Prepare to run script with entry, and clean up after running it.
    let mut realm = enter_auto_realm(cx, &*entry);
    let cx = &mut realm.current_realm();
    run_a_script::<DomTypeHolder, _, _>(cx, &entry, |cx| {
        // Step 2.4. Let result be the result of performing CleanupFinalizationRegistry(finalizationRegistry).
        if !run_cleanup(cx, id) {
            // Step 2.6. If result is an abrupt completion, then report an exception given by result.[[Value]] for
            // global.
            let mut realm = enter_auto_realm(cx, global);
            report_pending_exception(&mut realm.current_realm());
        }
    });
}
