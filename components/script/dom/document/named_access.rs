// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `document` has `[LegacyOverrideBuiltIns]`: an element's name hides a member of the document. So that compiled code
//! can still cache the members (issue #1147), the document remembers which names it was asked about while no element
//! had them, and invalidates the caches when an element gets one of them.

use js::context::JSContext;
use js::jsapi::JSObject;
use js::rust::HandleId;
use rustc_hash::FxHashSet;
use script_bindings::cell::DomRefCell;
use script_bindings::conversions::{jsid_to_string, native_from_object};
use script_bindings::proxyhandler::ExpandoAndGeneration;
use style::Atom;

use crate::dom::document::Document;

#[derive(Default, JSTraceable, MallocSizeOf)]
#[cfg_attr(crown, crown::unrooted_must_root_lint::must_root)]
pub(crate) struct NamedAccessCache {
    /// What the private slot of the document's proxy points at once compiled code has asked.
    expando_and_generation: ExpandoAndGeneration,
    /// Names that no element had when compiled code asked.
    #[no_trace]
    cached: DomRefCell<FxHashSet<Atom>>,
}

impl NamedAccessCache {
    /// An element of the document has a new `id` or `name`.
    pub(crate) fn name_added(&self, name: &Atom) {
        if self.cached.borrow_mut().remove(name) {
            self.expando_and_generation.invalidate();
        }
    }
}

/// The [`script_bindings::proxyhandler::DocumentShadowCheck`].
///
/// # Safety
/// `object` must be the proxy of a `Document`.
#[expect(unsafe_code)]
pub(crate) unsafe fn document_shadow_check(
    cx: &mut JSContext,
    object: *mut JSObject,
    id: HandleId,
) -> Option<*const ExpandoAndGeneration> {
    // SAFETY: the caller's promise.
    let document = unsafe { &*native_from_object::<Document>(cx, object).ok()? };
    let cache = document.named_access();
    // A symbol is never the name of an element.
    if let Some(name) = jsid_to_string(cx, id) {
        let name = Atom::from(name);
        // Any element counts, also one that its name does not expose: the traps decide that.
        if document.has_element_with_id_or_name(&name) {
            return None;
        }
        cache.cached.borrow_mut().insert(name);
    }
    Some(&cache.expando_and_generation)
}
