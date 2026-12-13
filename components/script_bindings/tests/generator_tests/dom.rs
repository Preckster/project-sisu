// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A miniature of `components/script/dom/`, which is what the generator's concrete output (`ConcreteBindings/`,
//! `DomTypeHolder.rs`, `ConcreteInheritTypes.rs`, `UnionTypes.rs`, `InterfaceObjectMap.rs`) is written for: its
//! paths are `crate::dom::bindings::…`, `crate::dom::types::*` and `crate::dom::<interface>::<Interface>`, and
//! this file makes them. The DOM structs are the test structs of issue 7: each is written with `#[dom_struct]`, as
//! `script`'s are, has no field but its parent (or a `Reflector`) and does nothing. The trait impls that give them
//! behaviour are in `methods.rs` and `helpers.rs`.
//!
//! The interfaces are the ones of the set: the generator's own small files (`codegen/tests/webidls/`) and the 13
//! that the crate names (`tests/webidls/`). When the set gains an interface, `DomTypeHolder` (generated) asks for
//! a type of the next name here, and the build says which.

#![allow(non_snake_case, unused_imports)]

/// What `crate::dom::bindings` has in `script`: the paths that the generated text uses, over `script_bindings`.
pub(crate) mod bindings {
    pub(crate) mod import {
        pub(crate) mod base {
            pub(crate) use std::ptr;
            pub(crate) use std::rc::Rc;

            pub(crate) use js::context::JSContext;
            #[allow(unused_imports)]
            pub(crate) use js::realm::CurrentRealm;
            pub(crate) use js::rust::{HandleObject, MutableHandleObject};
        }

        pub(crate) mod module {
            pub(crate) use script_bindings::codegen::PrototypeList;
            pub(crate) use script_bindings::conversions::IDLInterface;
            pub(crate) use script_bindings::reflector::{
                DomObjectIteratorWrap, DomObjectWrap, Reflector, WeakReferenceableDomObjectWrap,
            };
            pub(crate) use script_bindings::utils::DOMClass;

            pub(crate) use super::base::*;
            pub(crate) use crate::dom::bindings::iterable::IterableIterator;
            pub(crate) use crate::dom::bindings::root::{Dom, Root};
            pub(crate) use crate::dom::bindings::weakref::WeakReferenceable;
        }
    }

    pub(crate) mod conversions {
        pub(crate) use script_bindings::conversions::*;
    }

    pub(crate) mod inheritance {
        pub(crate) use script_bindings::codegen::InheritTypes::*;
        pub(crate) use script_bindings::inheritance::{Castable, HasParent};
    }

    pub(crate) mod iterable {
        pub(crate) use script_bindings::iterable::*;
    }

    pub(crate) mod root {
        pub(crate) use script_bindings::dom::*;
        pub(crate) use script_bindings::root::*;
    }

    pub(crate) mod weakref {
        pub(crate) use script_bindings::weakref::*;
    }

    /// The generated files: what `script` includes in `dom/bindings/mod.rs`, from the output directory of this
    /// crate's own build script (`build.rs` with the feature `generator-tests`).
    #[allow(missing_docs, non_snake_case)]
    #[allow(unused)]
    pub(crate) mod codegen {
        pub(crate) mod DomTypeHolder {
            include!(concat!(env!("OUT_DIR"), "/DomTypeHolder.rs"));
        }
        pub(crate) use script_bindings::codegen::GenericBindings;
        #[allow(dead_code)]
        #[allow(non_camel_case_types)]
        #[allow(clippy::upper_case_acronyms)]
        pub(crate) mod Bindings {
            include!(concat!(env!("OUT_DIR"), "/ConcreteBindings/mod.rs"));
        }
        pub(crate) mod InterfaceObjectMap {
            include!(concat!(env!("OUT_DIR"), "/InterfaceObjectMap.rs"));
        }
        pub(crate) mod ConcreteInheritTypes {
            include!(concat!(env!("OUT_DIR"), "/ConcreteInheritTypes.rs"));
        }
        pub(crate) use script_bindings::codegen::{PrototypeList, RegisterBindings};
        #[allow(dead_code)]
        pub(crate) mod UnionTypes {
            include!(concat!(env!("OUT_DIR"), "/UnionTypes.rs"));
        }
    }
}

/// The names that the generated files take from `crate::dom::types`, as `script`'s `dom/types.rs` gives them.
pub(crate) mod types {
    pub(crate) use super::console::Console;
    pub(crate) use super::cssstyleproperties::CSSStyleProperties;
    pub(crate) use super::document::Document;
    pub(crate) use super::domtokenlist::DOMTokenList;
    pub(crate) use super::element::Element;
    pub(crate) use super::event::Event;
    pub(crate) use super::eventtarget::EventTarget;
    pub(crate) use super::filelist::FileList;
    pub(crate) use super::globalscope::GlobalScope;
    pub(crate) use super::headers::Headers;
    pub(crate) use super::htmlcollection::HTMLCollection;
    pub(crate) use super::htmlformcontrolscollection::HTMLFormControlsCollection;
    pub(crate) use super::htmloptionscollection::HTMLOptionsCollection;
    pub(crate) use super::location::Location;
    pub(crate) use super::node::Node;
    pub(crate) use super::nodelist::NodeList;
    pub(crate) use super::promise::Promise;
    pub(crate) use super::storage::Storage;
    pub(crate) use super::testattributeextras::TestAttributeExtras;
    pub(crate) use super::testbuffers::TestBuffers;
    pub(crate) use super::testcallbacks::TestCallbacks;
    pub(crate) use super::testdictionaries::TestDictionaries;
    pub(crate) use super::testenums::TestEnums;
    pub(crate) use super::testlegacyalias::TestLegacyAlias;
    pub(crate) use super::testmaplike::TestMaplike;
    pub(crate) use super::testmemberextras::TestMemberExtras;
    pub(crate) use super::testnointerfaceobject::TestNoInterfaceObject;
    pub(crate) use super::testoverloads::TestOverloads;
    pub(crate) use super::testpromises::TestPromises;
    pub(crate) use super::testsequences::TestSequences;
    pub(crate) use super::testsetofnames::TestSetOfNames;
    pub(crate) use super::testunions::TestUnions;
    pub(crate) use super::url::URL;
    pub(crate) use super::window::Window;
    pub(crate) use super::windowproxy::WindowProxy;
}

/// The namespace `console` is a plain struct, as it is in `script`: a namespace has no prototype object, so it has no
/// prototype id and no reflector.
pub(crate) mod console {
    pub(crate) struct Console;
}

/// Writes the module of an interface, in which the struct is a `#[dom_struct]` whose first field is the parent,
/// or the `Reflector` if there is none (`Interface: Parent` has a parent).
macro_rules! interfaces {
    ($($module:ident :: $name:ident $(: $parent:ident)?),+ $(,)?) => {
        $(
            pub(crate) mod $module {
                #[allow(unused_imports)]
                use super::types::*;
                use crate::Reflector;
                use dom_struct::dom_struct;

                interfaces!(@struct $name $(: $parent)?);
            }
        )+
    };
    (@struct $name:ident) => {
        #[dom_struct]
        pub(crate) struct $name {
            reflector_: Reflector,
        }

        impl $name {
            /// A struct with nothing in it, for a test that needs an object of this interface.
            #[allow(dead_code)]
            pub(crate) fn for_a_test() -> $name {
                $name {
                    reflector_: Reflector::new(),
                }
            }
        }
    };
    (@struct $name:ident : $parent:ident) => {
        #[dom_struct]
        pub(crate) struct $name {
            parent: $parent,
        }

        impl $name {
            /// A struct with nothing in it but its parents, for a test that needs an object of this interface.
            #[allow(dead_code)]
            pub(crate) fn for_a_test() -> $name {
                $name {
                    parent: $parent::for_a_test(),
                }
            }
        }
    };
}

interfaces! {
    cssstyleproperties::CSSStyleProperties,
    document::Document: Node,
    domtokenlist::DOMTokenList,
    element::Element: Node,
    event::Event,
    eventtarget::EventTarget,
    filelist::FileList,
    globalscope::GlobalScope: EventTarget,
    headers::Headers,
    htmlcollection::HTMLCollection,
    htmlformcontrolscollection::HTMLFormControlsCollection: HTMLCollection,
    htmloptionscollection::HTMLOptionsCollection: HTMLCollection,
    location::Location,
    node::Node: EventTarget,
    nodelist::NodeList,
    promise::Promise,
    storage::Storage,
    testattributeextras::TestAttributeExtras,
    testbuffers::TestBuffers,
    testcallbacks::TestCallbacks,
    testdictionaries::TestDictionaries,
    testenums::TestEnums,
    testlegacyalias::TestLegacyAlias,
    testmaplike::TestMaplike,
    testmemberextras::TestMemberExtras,
    testnointerfaceobject::TestNoInterfaceObject,
    testoverloads::TestOverloads,
    testpromises::TestPromises,
    testsequences::TestSequences,
    testsetofnames::TestSetOfNames,
    testunions::TestUnions,
    url::URL,
    window::Window: GlobalScope,
    windowproxy::WindowProxy,
}
