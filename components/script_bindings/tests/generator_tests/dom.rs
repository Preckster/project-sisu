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


// The DOM structs and `crate::dom::types`, which are the same on both engines.
include!("structs.rs");
