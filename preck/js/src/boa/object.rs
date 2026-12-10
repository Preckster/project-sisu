// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What `*mut JSObject` and `*mut JSString` are on Boa.
//!
//! Boa 0.22 gives an embedder no way to turn a `JsObject` into a bare pointer and back (the
//! functions are private; decision record 0003 names the topic `raw-handles` for them). So each
//! pointer here points at a box of our own, allocated in Boa's collector with `Gc`, which holds
//! the `JsObject` or `JsString`. A pointer is that box's address and, like a SpiderMonkey
//! pointer, does not keep anything alive. A rooting slot does, by holding a counted `Gc` to the
//! box (see `gc`), and the box holds the object.
//!
//! Two pointers to one object must be equal, as on SpiderMonkey, and Boa does not promise one
//! box per object. So boxes are found again through a table, per thread, that holds them weakly.

use std::cell::RefCell;
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::ffi::c_void;
use std::hash::{Hash, Hasher};
use std::mem::ManuallyDrop;
use std::ptr::NonNull;

use boa_engine::JsString;
use boa_engine::object::JsObject;
use boa_engine::prelude::JsData;
use boa_engine::realm::Realm;
use boa_gc::{Finalize, Gc, Trace, WeakGc};

use super::jsapi::{JSClass, JSObject, JSString};

/// What a `*mut JSObject` points at.
#[derive(Trace, Finalize)]
pub(crate) struct ObjBox {
    pub(crate) obj: JsObject,
    /// The realm the object was made in or first met in. Boa cannot say which realm an object
    /// belongs to, and SpiderMonkey can; see the pull request's list of differences.
    pub(crate) realm: Realm,
}

/// What a `*mut JSString` points at.
#[derive(Trace, Finalize)]
pub(crate) struct StrBox {
    pub(crate) string: JsString,
}

/// The data of an object made with `JS_NewObject`: its class, so that the class's finalizer can
/// be called when Boa frees the object.
#[derive(Trace, JsData)]
pub(crate) struct ClassData {
    #[unsafe_ignore_trace]
    class: *const JSClass,
}

impl ClassData {
    pub(crate) fn new(class: *const JSClass) -> ClassData {
        ClassData { class }
    }
}

impl Finalize for ClassData {
    fn finalize(&self) {
        // SAFETY: a class outlives the objects made with it, as on SpiderMonkey, and is only
        // read here.
        let finalize = unsafe {
            self.class
                .as_ref()
                .and_then(|class| class.cOps.as_ref())
                .and_then(|ops| ops.finalize)
        };
        if let Some(finalize) = finalize {
            // Boa has no object to hand over at this point: the box that pointers point at may
            // be gone already (see the list of differences).
            // SAFETY: a finalizer of a class is written to be called by the engine.
            unsafe { finalize(std::ptr::null_mut(), std::ptr::null_mut()) };
        }
    }
}

thread_local! {
    static OBJECT_BOXES: RefCell<HashMap<u64, Vec<WeakGc<ObjBox>>>> = RefCell::new(HashMap::new());
}

/// Forgets the table. Called when a runtime ends, before the thread's other state goes.
pub(crate) fn clear_object_boxes() {
    OBJECT_BOXES.with(|boxes| boxes.borrow_mut().clear());
}

fn hash_of(obj: &JsObject) -> u64 {
    let mut hasher = DefaultHasher::new();
    obj.hash(&mut hasher);
    hasher.finish()
}

/// The box for `obj`, made if there is none. `realm` is the realm to record for a new box.
pub(crate) fn object_box(obj: &JsObject, realm: &Realm) -> Gc<ObjBox> {
    OBJECT_BOXES.with(|boxes| {
        let mut boxes = boxes.borrow_mut();
        let bucket = boxes.entry(hash_of(obj)).or_default();
        let mut found = None;
        bucket.retain(|weak| match weak.upgrade() {
            Some(existing) => {
                if JsObject::equals(&existing.obj, obj) {
                    found = Some(existing);
                }
                true
            },
            None => false,
        });
        if let Some(existing) = found {
            return existing;
        }
        let created = Gc::new(ObjBox {
            obj: obj.clone(),
            realm: realm.clone(),
        });
        bucket.push(WeakGc::new(&created));
        created
    })
}

/// The pointer for a box. It does not keep the box alive: the count that `Gc::into_raw` would
/// leave behind is taken off again at once.
pub(crate) fn object_to_raw(object: &Gc<ObjBox>) -> *mut JSObject {
    let raw = Gc::into_raw(object.clone());
    // SAFETY: `raw` came from `Gc::into_raw` just above; this gives back its count.
    drop(unsafe { Gc::from_raw(raw) });
    raw.as_ptr().cast::<c_void>().cast()
}

/// A counted handle to the box that `object` points at.
///
/// # Safety
/// `object` must point to a live box made by `object_to_raw`.
pub(crate) unsafe fn object_from_raw(object: NonNull<JSObject>) -> Gc<ObjBox> {
    // SAFETY: the caller promises that the box is alive. `ManuallyDrop` keeps the borrowed
    // handle from giving back a count that it never took.
    let borrowed = ManuallyDrop::new(unsafe { Gc::<ObjBox>::from_raw(object.cast()) });
    Gc::clone(&borrowed)
}

/// A box for a new string.
pub(crate) fn string_box(string: JsString) -> Gc<StrBox> {
    Gc::new(StrBox { string })
}

/// The pointer for a string box. See [`object_to_raw`].
pub(crate) fn string_to_raw(string: &Gc<StrBox>) -> *mut JSString {
    let raw = Gc::into_raw(string.clone());
    // SAFETY: `raw` came from `Gc::into_raw` just above; this gives back its count.
    drop(unsafe { Gc::from_raw(raw) });
    raw.as_ptr().cast::<c_void>().cast()
}

/// A counted handle to the box that `string` points at.
///
/// # Safety
/// `string` must point to a live box made by `string_to_raw`.
pub(crate) unsafe fn string_from_raw(string: NonNull<JSString>) -> Gc<StrBox> {
    // SAFETY: as for `object_from_raw`.
    let borrowed = ManuallyDrop::new(unsafe { Gc::<StrBox>::from_raw(string.cast()) });
    Gc::clone(&borrowed)
}
