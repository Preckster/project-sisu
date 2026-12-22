// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The `WindowProxy` of a window (issue 6 of `docs/design/boa-swap/milestone-4.md`).
//!
//! On Boa the `WindowProxy` is, for now, a plain object that the window's realm was made with as its `this` (`Window`'s
//! global is made with `create_global_object`, which asks for it when the global is a window's), pointed at the
//! window's global object, and made the page world's wrapper of the `WindowProxy` DOM object by `script`'s
//! `WindowProxy::new`. What `WindowProxy::new` does with the stand-in, in the order that it does it, is
//! [`make_window_proxy`]; `script` itself does not build as a whole on Boa before issue 14 of the milestone, so the
//! test set's `WindowProxy` (a `#[dom_struct]` with the traits that `DomTypes` asks of it, written by the generator
//! here and by hand in `windowproxy.rs`) takes the real one's place.
//!
//! - **A window has its own.** The proxy is the `this` of the window's realm, points at the window's global object,
//!   and a second window has another, which points at the second window.
//! - **Navigation replaces the `Window`**, and the proxy keeps its identity.
//! - **A realm that is not a window's has none**: the global of a worker is its own `this`, as Boa has it.
//!
//! Nothing here is a trap: the object has none, and no script runs before milestone 5.

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::ptr::NonNull;

use js::context::JSContext;
use js::dom::{
    DomObject, DomRoot, MaybeUnreflectedDom, PAGE_WORLD, existing_wrapper, new_window_proxy_object,
    set_window_proxy_target, window_proxy_object, window_proxy_target,
};
use js::jsapi::JSObject;
use js::realm::AutoRealm;
use js::rooted;

use crate::dom::types::{TestWorkerGlobalScope, Window, WindowProxy};
use crate::globals::worker;
use crate::harness::{Page, new_window_in, with_page, with_window_page_in};

/// The global object of a window, as a pointer: what the window's wrapper is in the page world.
fn global_of(window: &Window) -> NonNull<JSObject> {
    existing_wrapper(window, PAGE_WORLD).expect("a window is its global's wrapper")
}

/// What `WindowProxy::new` of `script` does on Boa: the realm of the window is entered, the object that the realm
/// was made with as its `this` is taken, and it is made the wrapper of a new browsing context, which is a DOM
/// object in the collector.
fn make_window_proxy(cx: &mut JSContext, window: &Window) -> DomRoot<WindowProxy> {
    let window_jsobject = window.reflector().get_jsobject();
    let mut realm = AutoRealm::new_from_handle(cx, window_jsobject);
    let js_proxy = window_proxy_object(&mut realm);
    assert!(!js_proxy.is_null());
    let proxy = MaybeUnreflectedDom::from_box(Box::new(WindowProxy::for_a_test())).into_root();
    // SAFETY: the object was made by the stand-in, and the browsing context has no wrapper yet.
    unsafe {
        proxy.reflector().init_reflector::<WindowProxy>(js_proxy);
    }
    proxy
}

/// The global object that the window proxy `proxy` points at, as a pointer, null if it points at none.
fn target_of(proxy: &WindowProxy) -> *mut JSObject {
    window_proxy_target(proxy.reflector().get_jsobject())
}

/// `this` of the global code of the realm of `global`, as the script of a page sees it.
fn this_in(page: &mut Page, global: NonNull<JSObject>) -> *mut JSObject {
    rooted!(&in(page.cx()) let rooted_global = global.as_ptr());
    let mut other = Page::in_global(page.cx(), rooted_global.handle());
    other.eval_object("this")
}

/// The message of the panic of `f`.
fn panic_message(f: impl FnOnce()) -> String {
    let payload = catch_unwind(AssertUnwindSafe(f)).expect_err("it did not panic");
    payload
        .downcast_ref::<String>()
        .cloned()
        .or_else(|| payload.downcast_ref::<&str>().map(|s| (*s).to_owned()))
        .expect("the panic has a message")
}

#[test]
fn a_windows_proxy_is_the_this_of_its_realm_and_points_at_the_window() {
    with_window_page_in(|page, window, _| {
        let global = global_of(window);
        // Before a `WindowProxy` is made, the realm's `this` is an object of its own that already points at the
        // window; it is not the global object, which is what Boa gives a realm that the host asks nothing of.
        let this = page.eval_object("this");
        assert_ne!(this, global.as_ptr(), "the realm's this is not its global");
        page.check("return this !== globalThis && typeof this === 'object';");
        // `globalThis` is still the window's global object, with its prototype and its own `globalThis`: Boa
        // defines it from `this`, and the realm defines it again.
        page.check(
            "return Object.getPrototypeOf(globalThis) === Window.prototype
                 && Object.getOwnPropertyDescriptor(globalThis, 'globalThis').value === globalThis;",
        );
        assert_eq!(
            page.eval_object("globalThis"),
            global.as_ptr(),
            "globalThis is the window's global object"
        );

        let proxy = make_window_proxy(page.cx(), window);
        let js_proxy = proxy.reflector().get_jsobject();

        // The proxy is that object, and it is the page world's wrapper of the browsing context.
        assert_eq!(js_proxy.get(), this);
        assert_ne!(js_proxy.get(), global.as_ptr());
        assert_eq!(
            existing_wrapper(&*proxy, PAGE_WORLD).map(NonNull::as_ptr),
            Some(this)
        );
        // Its `Window` is reachable from it.
        assert_eq!(target_of(&proxy), global.as_ptr());
        // And nothing else that the window made is the proxy: the window's own wrapper is its global object.
        assert_eq!(window.reflector().get_jsobject().get(), global.as_ptr());
    });
}

#[test]
fn a_second_window_gets_a_proxy_of_its_own() {
    with_window_page_in(|page, first, origin| {
        // Same origin, and so the same world: the proxies are two objects all the same.
        let second = new_window_in(page.cx(), origin);
        let first_global = global_of(first);
        let second_global = global_of(&second);
        assert_ne!(first_global, second_global);

        let first_proxy = make_window_proxy(page.cx(), first);
        let second_proxy = make_window_proxy(page.cx(), &second);
        let first_object = first_proxy.reflector().get_jsobject().get();
        let second_object = second_proxy.reflector().get_jsobject().get();
        assert_ne!(first_object, second_object, "one proxy for each window");

        assert_eq!(target_of(&first_proxy), first_global.as_ptr());
        assert_eq!(target_of(&second_proxy), second_global.as_ptr());

        // Each is the `this` of its own window's realm.
        assert_eq!(this_in(page, first_global), first_object);
        assert_eq!(this_in(page, second_global), second_object);
    });
}

#[test]
fn navigation_replaces_the_window_that_the_proxy_points_at_and_the_proxy_stays() {
    with_window_page_in(|page, first, origin| {
        let second = new_window_in(page.cx(), origin);
        let first_global = global_of(first);
        let second_global = global_of(&second);
        let proxy = make_window_proxy(page.cx(), first);
        let before = proxy.reflector().get_jsobject().get();
        assert_eq!(target_of(&proxy), first_global.as_ptr());

        // The browsing context gets its next `Window` (`WindowProxy::set_window`): it is the same proxy object, and
        // it points at the new window.
        rooted!(&in(page.cx()) let new_target = second_global.as_ptr());
        set_window_proxy_target(proxy.reflector().get_jsobject(), new_target.handle());
        assert_eq!(proxy.reflector().get_jsobject().get(), before);
        assert_eq!(target_of(&proxy), second_global.as_ptr());

        // And back: the old window is not kept as a second target.
        rooted!(&in(page.cx()) let old_target = first_global.as_ptr());
        set_window_proxy_target(proxy.reflector().get_jsobject(), old_target.handle());
        assert_eq!(proxy.reflector().get_jsobject().get(), before);
        assert_eq!(target_of(&proxy), first_global.as_ptr());
    });
}

#[test]
fn the_proxy_of_a_window_elsewhere_is_empty_and_is_in_that_windows_realm() {
    with_window_page_in(|page, first, origin| {
        let second = new_window_in(page.cx(), origin);
        let first_global = global_of(first);
        let second_global = global_of(&second);
        rooted!(&in(page.cx()) let target = second_global.as_ptr());
        rooted!(&in(page.cx()) let proxy = new_window_proxy_object(target.handle()));
        assert_eq!(window_proxy_target(proxy.handle()), second_global.as_ptr());

        // Its realm is that of the window it points at, not the one that is current or was when it was made.
        {
            let mut realm = AutoRealm::new(page.cx(), NonNull::new(proxy.get()).unwrap());
            assert_eq!(realm.global().get(), second_global.as_ptr());
        }

        // Script of another window finds nothing on it, not even what every object inherits.
        rooted!(&in(page.cx()) let first_object = first_global.as_ptr());
        {
            let mut outer = Page::in_global(page.cx(), first_object.handle());
            outer.define_object("remote", proxy.get());
            outer.check(
                "return Object.getPrototypeOf(remote) === null && Reflect.ownKeys(remote).length === 0
                     && !('document' in remote) && !('toString' in remote);",
            );
        }

        // The browsing context navigates to a page of this thread: the same object points at it.
        rooted!(&in(page.cx()) let next = first_global.as_ptr());
        set_window_proxy_target(proxy.handle(), next.handle());
        let mut realm = AutoRealm::new(page.cx(), NonNull::new(proxy.get()).unwrap());
        assert_eq!(realm.global().get(), first_global.as_ptr());
    });
}

#[test]
fn only_a_window_proxy_has_a_target_and_only_a_windows_realm_has_a_proxy() {
    with_window_page_in(|page, window, _| {
        let global = global_of(window);
        // The global object and a plain object are not window proxies: they point at nothing.
        let plain = page.eval_object("({})");
        rooted!(&in(page.cx()) let rooted_plain = plain);
        assert!(window_proxy_target(rooted_plain.handle()).is_null());
        assert!(window_proxy_target(window.reflector().get_jsobject()).is_null());
        // A plain object cannot be given a target either.
        let message = panic_message(|| {
            set_window_proxy_target(rooted_plain.handle(), window.reflector().get_jsobject());
        });
        assert!(message.contains("not a window proxy's"), "{message}");

        // A realm has one object for a proxy, and one `WindowProxy` takes it.
        let _proxy = make_window_proxy(page.cx(), window);
        let message = panic_message(|| {
            let mut realm = AutoRealm::new(page.cx(), global);
            window_proxy_object(&mut realm);
        });
        assert!(
            message.contains("taken the realm's this already"),
            "{message}"
        );
    });
}

#[test]
fn the_global_of_a_realm_that_is_not_a_window_is_its_own_this() {
    with_page(|page| {
        // The runtime's own realm, and a worker's global: Boa's default, no object for a proxy.
        page.check("return this === globalThis;");
        let message = panic_message(|| {
            page.in_the_realm(|realm| {
                window_proxy_object(realm);
            });
        });
        assert!(
            message.contains("not that of a window's global"),
            "{message}"
        );

        let origin = servo_url::MutableOrigin::new(servo_url::ImmutableOrigin::new_opaque());
        let worker = worker::Wrap(
            page.cx(),
            &origin,
            Box::new(TestWorkerGlobalScope::for_a_test()),
        );
        let global =
            existing_wrapper(&*worker, PAGE_WORLD).expect("a worker is its global's wrapper");
        assert_eq!(this_in(page, global), global.as_ptr());
        let message = panic_message(|| {
            let mut realm = AutoRealm::new(page.cx(), global);
            window_proxy_object(&mut realm);
        });
        assert!(
            message.contains("not that of a window's global"),
            "{message}"
        );
    });
}
