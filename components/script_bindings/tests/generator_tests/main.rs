// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Tests of generated glue, in a build of `script_bindings` made with the small set of WebIDL files
//! (issue 7 of `docs/design/boa-swap/milestone-3.md`, decision D8, b).
//!
//! The crate is built with the feature `generator-tests`: `build.rs` then reads `codegen/tests/webidls/` (the
//! set of the generator's own tests, issue 2) and `tests/webidls/` (the 13 interfaces that the crate's own code
//! names, and what they need) with `tests/Bindings.conf`, and not the 589 files of `webidls/`. Run it with
//!
//! ```text
//! cargo test -p servo-script-bindings --no-default-features --features boa,generator-tests
//! cargo test -p servo-script-bindings --no-default-features --features boa,generator-tests,gc-stress
//! cargo test -p servo-script-bindings --features generator-tests
//! ```
//!
//! The first line is Boa, the second is Boa with a collection at every allocation, and the third is
//! SpiderMonkey (the crate's default). `harness.rs` starts a runtime, runs script in it and ends the thread in
//! order, under either engine; each later issue of the milestone adds its tests to this file.

#![cfg(feature = "generator-tests")]

mod harness;

// The test `DomTypes`: DOM structs written with `#[dom_struct]`, the traits that `DomTypes` asks of them, and the
// generated `DomTypeHolder` over them. Under SpiderMonkey only for now: on Boa a `#[dom_struct]` needs
// `Reflector::get_jsobject` and `MutDomObject for Reflector`, which `script_bindings` has on Boa when its memory
// files do (issue 6, #300). The marker is the one that `docs/design/boa-swap/measure/stub_count.py` counts, and
// issue 6 removes it with the `cfg`s below it.
// not yet ported: issue 6
#[cfg(feature = "spidermonkey")]
#[macro_use]
extern crate jstraceable_derive;
#[cfg(feature = "spidermonkey")]
#[macro_use]
extern crate malloc_size_of_derive;

#[cfg(feature = "spidermonkey")]
mod dom;
#[cfg(feature = "spidermonkey")]
mod helpers;
#[cfg(feature = "spidermonkey")]
mod methods;

// What the generated text and `#[dom_struct]` take from the root of the crate that they are in, as `script`'s
// `lib.rs` gives them.
#[cfg(feature = "spidermonkey")]
pub(crate) use dom::bindings::codegen::DomTypeHolder::DomTypeHolder;
#[cfg(feature = "spidermonkey")]
pub(crate) use js::gc::Traceable as JSTraceable;
#[cfg(feature = "spidermonkey")]
pub(crate) use script_bindings::DomTypes;
#[cfg(feature = "spidermonkey")]
pub(crate) use script_bindings::inheritance::HasParent;
#[cfg(feature = "spidermonkey")]
pub(crate) use script_bindings::reflector::{DomObject, MutDomObject, Reflector};

use harness::with_page;
use script_bindings::codegen::PrototypeList::ID;

/// The harness, with no glue: the crate has been built with the set (the interfaces that the crate's own code
/// names are in the generated list of prototypes), a runtime starts, a global exists, script runs in it and
/// an error that script throws is seen by script.
#[test]
fn the_harness_starts_a_runtime_with_a_global_and_runs_script_without_any_glue() {
    // The crate was built with the set: each of the 13 interfaces that its own code names has a prototype id, and
    // so has `Document`, which `callback.rs` reaches through the type of `Window::Document`.
    let names = <ID as strum::VariantNames>::VARIANTS;
    for interface in [
        "Document",
        "GlobalScope",
        "Promise",
        "WindowProxy",
        "Window",
        "NodeList",
        "Location",
        "HTMLOptionsCollection",
        "HTMLFormControlsCollection",
        "HTMLCollection",
        "FileList",
        "EventTarget",
        "Element",
        "DOMTokenList",
    ] {
        assert!(
            names.contains(&interface),
            "the test build has no interface {interface}"
        );
    }
    // And not the 589 files of the browser: `HTMLElement` is not in the set.
    assert!(!names.contains(&"HTMLElement"));

    with_page(|page| {
        page.check("return typeof globalThis === 'object' && globalThis === this;");
        assert_eq!(page.eval_number("1 + 2"), 3.0);
        page.check("return [1, 2, 3].map(n => n * 2).join() === '2,4,6';");
        // A global has the language's own objects, and none of the interfaces yet: there is no glue.
        page.check("return typeof Object === 'function' && typeof Promise === 'function';");
        page.check("return typeof EventTarget === 'undefined' && typeof Window === 'undefined';");
        assert!(page.throws("TypeError", "null.x;"));
        assert!(!page.throws("TypeError", "1 + 1;"));
        // The page is usable after an error.
        assert_eq!(page.eval_number("6 * 7"), 42.0);
    });
}

/// The test `DomTypes` has a type, written with `#[dom_struct]`, for each of the 13 interfaces that the crate's own
/// code names. That `DomTypeHolder` is a `DomTypes` at all is checked by the compiler, which is the point of the
/// build: every bound of every associated type is met, and the generated traits (`…Methods`, `IDLInterface`,
/// `Castable`) are implementable by a type that is not Servo's.
#[cfg(feature = "spidermonkey")]
#[test]
fn the_test_dom_types_has_a_dom_struct_for_each_interface_that_the_crate_names() {
    fn is_named<T>(suffix: &str) {
        let name = std::any::type_name::<T>();
        assert!(name.ends_with(suffix), "{name} does not end with {suffix}");
    }
    is_named::<<DomTypeHolder as DomTypes>::GlobalScope>("globalscope::GlobalScope");
    is_named::<<DomTypeHolder as DomTypes>::Promise>("promise::Promise");
    is_named::<<DomTypeHolder as DomTypes>::WindowProxy>("windowproxy::WindowProxy");
    is_named::<<DomTypeHolder as DomTypes>::Window>("window::Window");
    is_named::<<DomTypeHolder as DomTypes>::NodeList>("nodelist::NodeList");
    is_named::<<DomTypeHolder as DomTypes>::Location>("location::Location");
    is_named::<<DomTypeHolder as DomTypes>::HTMLOptionsCollection>(
        "htmloptionscollection::HTMLOptionsCollection",
    );
    is_named::<<DomTypeHolder as DomTypes>::HTMLFormControlsCollection>(
        "htmlformcontrolscollection::HTMLFormControlsCollection",
    );
    is_named::<<DomTypeHolder as DomTypes>::HTMLCollection>("htmlcollection::HTMLCollection");
    is_named::<<DomTypeHolder as DomTypes>::FileList>("filelist::FileList");
    is_named::<<DomTypeHolder as DomTypes>::EventTarget>("eventtarget::EventTarget");
    is_named::<<DomTypeHolder as DomTypes>::Element>("element::Element");
    is_named::<<DomTypeHolder as DomTypes>::DOMTokenList>("domtokenlist::DOMTokenList");
}
