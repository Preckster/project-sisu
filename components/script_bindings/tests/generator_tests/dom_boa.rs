// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `dom.rs` on Boa, as far as it goes: the DOM structs of the test build (`structs.rs`, the same text as
//! `dom.rs` has) and the one generated file that does not need the glue of an interface, `ConcreteInheritTypes.rs`
//! (issue 8 of `docs/design/boa-swap/milestone-3.md`): the identity of each interface (`IDLInterface`, the
//! traits of `js::dom` and `Inherits`) and `Castable` and `DerivedFrom`.
//!
//! `DomTypeHolder`, `ConcreteBindings/` (which import each interface's `Wrap`, issue 9), `InterfaceObjectMap.rs`
//! and `UnionTypes.rs` are not here: `dom.rs` is the miniature that has them, under SpiderMonkey, and issue 21
//! (the last of what they need) makes this file that one.

#![allow(non_snake_case, unused_imports)]

/// What `crate::dom::bindings` has in `script`: the paths that `ConcreteInheritTypes.rs` uses.
pub(crate) mod bindings {
    pub(crate) mod conversions {
        pub(crate) use script_bindings::conversions::*;
    }

    pub(crate) mod inheritance {
        pub(crate) use script_bindings::codegen::InheritTypes::*;
        pub(crate) use script_bindings::inheritance::{Castable, HasParent};
    }

    /// The generated file: what `script` includes in `dom/bindings/mod.rs`, from the output directory of this
    /// crate's own build script (`build.rs` with the feature `generator-tests`).
    #[allow(missing_docs, non_snake_case, unused, unsafe_code)]
    pub(crate) mod codegen {
        pub(crate) mod ConcreteInheritTypes {
            include!(concat!(env!("OUT_DIR"), "/ConcreteInheritTypes.rs"));
        }
        pub(crate) use script_bindings::codegen::PrototypeList;
    }
}

// The DOM structs and `crate::dom::types`, which are the same on both engines.
include!("structs.rs");
