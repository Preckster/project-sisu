/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Machinery to conditionally expose things.

use js::context::JSContext;
use js::realm::CurrentRealm;
use js::rust::HandleObject;
use servo_config::prefs::get;

use crate::DomTypes;
use crate::codegen::Globals::Globals;
use crate::interface::is_exposed_in;
use crate::interfaces::GlobalScopeHelpers;

/// Whether an interface with exposure set `globals` is exposed in the global `global`. SpiderMonkey reads the
/// `global` of the class of the global object; Boa reads what the current realm's world was told that it is, and
/// needs the context for that (`boa/interface.rs`, issue 10 of `docs/design/boa-swap/milestone-3.md`).
#[cfg(feature = "spidermonkey")]
fn exposed_in(_cx: &mut JSContext, global: HandleObject, globals: Globals) -> bool {
    is_exposed_in(global, globals)
}

#[cfg(not(feature = "spidermonkey"))]
fn exposed_in(cx: &mut JSContext, global: HandleObject, globals: Globals) -> bool {
    is_exposed_in(cx, global, globals)
}

/// A container with a list of conditions.
pub struct Guard<T: Clone + Copy> {
    conditions: &'static [Condition],
    value: T,
}

impl<T: Clone + Copy> Guard<T> {
    /// Construct a new guarded value.
    pub const fn new(conditions: &'static [Condition], value: T) -> Self {
        Guard { conditions, value }
    }

    /// Expose the value if the conditions are satisfied.
    ///
    /// The passed handle is the object on which the value may be exposed.
    pub fn expose<D: DomTypes>(
        &self,
        cx: &mut JSContext,
        obj: HandleObject,
        global: HandleObject,
    ) -> Option<T> {
        self.expose_with(cx, obj, global, is_secure_context::<D>)
    }

    /// [`Guard::expose`] with the answer to `Condition::SecureContext()` given as a function. `expose` gives the
    /// one that asks `D::GlobalScope`; a test build that has no `DomTypes` of its own gives another.
    pub fn expose_with(
        &self,
        cx: &mut JSContext,
        obj: HandleObject,
        global: HandleObject,
        secure_context: fn(&mut JSContext) -> bool,
    ) -> Option<T> {
        let mut exposed_on_global = false;
        let conditions_satisfied = self.conditions.iter().all(|c| match c {
            Condition::Satisfied => {
                exposed_on_global = true;
                true
            },
            // If there are multiple Exposed conditions, we just need one of them to be true
            Condition::Exposed(globals) => {
                exposed_on_global |= exposed_in(cx, global, *globals);
                true
            },
            _ => c.is_satisfied_with(cx, obj, global, secure_context),
        });

        if conditions_satisfied && exposed_on_global {
            Some(self.value)
        } else {
            None
        }
    }
}

/// A condition to expose things.
#[derive(Clone, Copy)]
pub enum Condition {
    /// The condition is satisfied if the function returns true.
    Func(fn(&mut JSContext, HandleObject) -> bool),
    /// The condition is satisfied if the preference is set.
    Pref(&'static str),
    // The condition is satisfied if the interface is exposed in the global.
    Exposed(Globals),
    SecureContext(),
    /// The condition is always satisfied.
    Satisfied,
}

pub(crate) fn is_secure_context<D: DomTypes>(cx: &mut JSContext) -> bool {
    let mut realm = CurrentRealm::assert(cx);
    D::GlobalScope::from_current_realm(&mut realm).is_secure_context()
}

impl Condition {
    pub fn is_satisfied<D: DomTypes>(
        &self,
        cx: &mut JSContext,
        obj: HandleObject,
        global: HandleObject,
    ) -> bool {
        self.is_satisfied_with(cx, obj, global, is_secure_context::<D>)
    }

    /// [`Condition::is_satisfied`] with the answer to `SecureContext()` given as a function.
    pub fn is_satisfied_with(
        &self,
        cx: &mut JSContext,
        obj: HandleObject,
        global: HandleObject,
        secure_context: fn(&mut JSContext) -> bool,
    ) -> bool {
        match *self {
            Condition::Pref(name) => get().get_value(name).try_into().unwrap_or(false),
            Condition::Func(f) => f(cx, obj),
            Condition::Exposed(globals) => exposed_in(cx, global, globals),
            Condition::SecureContext() => secure_context(cx),
            Condition::Satisfied => true,
        }
    }
}
