// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// The four structs of the test set that have an iterable, maplike or setlike declaration, on Boa (issue 21 of
// `docs/design/boa-swap/milestone-3.md`): `Headers` (a pair iterable), `TestMaplike`, `TestSetOfNames` and
// `DOMTokenList` (a value iterable on an interface with an indexed getter). Under SpiderMonkey they are structs
// with nothing in them (`structs.rs`); here each holds what its tests iterate over, in a plain `Vec` (the order
// is the order that entries were added, as an `IndexMap` and an `IndexSet` keep it), and has the impls that the
// generated glue calls: the `…Methods` trait of its interface, and `Iterable`, `Maplike` or `Setlike`.
//
// Included by `dom_boa.rs`, in the module `dom`, after `structs.rs`.

/// `Headers`: a list of pairs of bytes, which is what `iterable<ByteString, ByteString>` iterates over.
pub(crate) mod headers {
    use dom_struct::dom_struct;
    use js::context::JSContext;
    use js::rust::HandleObject;
    use script_bindings::cell::DomRefCell;
    use script_bindings::iterable::Iterable;
    use script_bindings::root::DomRoot;
    use script_bindings::str::ByteString;

    use super::types::*;
    use crate::Reflector;
    use crate::dom::bindings::codegen::GenericBindings::HeadersBinding::Headers_Binding::HeadersMethods;
    use crate::DomTypeHolder;

    #[dom_struct]
    pub(crate) struct Headers {
        reflector_: Reflector,
        entries: DomRefCell<Vec<(String, String)>>,
    }

    impl Headers {
        /// An empty list, for a test that needs an object of this interface.
        #[allow(dead_code)]
        pub(crate) fn for_a_test() -> Headers {
            Headers {
                reflector_: Reflector::new(),
                entries: DomRefCell::new(Vec::new()),
            }
        }

        /// Adds a pair at the end.
        #[allow(dead_code)]
        pub(crate) fn append(&self, name: &str, value: &str) {
            self.entries
                .borrow_mut()
                .push((name.to_owned(), value.to_owned()));
        }

        /// Takes the first pair away.
        #[allow(dead_code)]
        pub(crate) fn remove_first(&self) {
            self.entries.borrow_mut().remove(0);
        }
    }

    impl HeadersMethods<DomTypeHolder> for Headers {
        /// Nothing in the tests makes a `Headers` in script: they are made by Rust (`for_a_test`).
        fn Constructor(
            _cx: &mut JSContext,
            _global: &GlobalScope,
            _proto: Option<HandleObject>,
        ) -> DomRoot<Headers> {
            crate::helpers::unused()
        }
    }

    impl Iterable for Headers {
        type Key = ByteString;
        type Value = ByteString;

        fn get_iterable_length(&self, _cx: &mut JSContext) -> u32 {
            self.entries.borrow().len() as u32
        }

        fn get_value_at_index(&self, _cx: &mut JSContext, index: u32) -> ByteString {
            ByteString::new(self.entries.borrow()[index as usize].1.clone().into_bytes())
        }

        fn get_key_at_index(&self, _cx: &mut JSContext, index: u32) -> ByteString {
            ByteString::new(self.entries.borrow()[index as usize].0.clone().into_bytes())
        }
    }
}

/// `TestMaplike`: `maplike<DOMString, long>`, in the order that keys were first set.
pub(crate) mod testmaplike {
    use dom_struct::dom_struct;
    use js::context::JSContext;
    use script_bindings::cell::DomRefCell;
    use script_bindings::like::Maplike;
    use script_bindings::str::DOMString;

    use super::types::*;
    use crate::Reflector;
    use crate::DomTypeHolder;
    use crate::dom::bindings::codegen::GenericBindings::TestMaplikeBinding::TestMaplike_Binding::TestMaplikeMethods;

    #[dom_struct]
    pub(crate) struct TestMaplike {
        reflector_: Reflector,
        entries: DomRefCell<Vec<(String, i32)>>,
    }

    impl TestMaplike {
        /// An empty map, for a test that needs an object of this interface.
        #[allow(dead_code)]
        pub(crate) fn for_a_test() -> TestMaplike {
            TestMaplike {
                reflector_: Reflector::new(),
                entries: DomRefCell::new(Vec::new()),
            }
        }
    }

    impl TestMaplikeMethods<DomTypeHolder> for TestMaplike {
        fn Size(&self) -> u32 {
            self.entries.borrow().len() as u32
        }
    }

    impl Maplike for TestMaplike {
        type Key = DOMString;
        type Value = i32;

        fn get_index(&self, _cx: &mut JSContext, index: u32) -> Option<(DOMString, i32)> {
            self.entries
                .borrow()
                .get(index as usize)
                .map(|(key, value)| (DOMString::from(key.clone()), *value))
        }

        fn get(&self, _cx: &mut JSContext, key: DOMString) -> Option<i32> {
            let key = key.to_string();
            self.entries
                .borrow()
                .iter()
                .find(|(name, _)| *name == key)
                .map(|(_, value)| *value)
        }

        fn size(&self, _cx: &mut JSContext) -> u32 {
            self.entries.borrow().len() as u32
        }

        fn set(&self, _cx: &mut JSContext, key: DOMString, value: i32) {
            let key = key.to_string();
            let mut entries = self.entries.borrow_mut();
            match entries.iter_mut().find(|(name, _)| *name == key) {
                Some(entry) => entry.1 = value,
                None => entries.push((key, value)),
            }
        }

        fn has(&self, _cx: &mut JSContext, key: DOMString) -> bool {
            let key = key.to_string();
            self.entries.borrow().iter().any(|(name, _)| *name == key)
        }

        fn clear(&self, _cx: &mut JSContext) {
            self.entries.borrow_mut().clear();
        }

        fn delete(&self, _cx: &mut JSContext, key: DOMString) -> bool {
            let key = key.to_string();
            let mut entries = self.entries.borrow_mut();
            match entries.iter().position(|(name, _)| *name == key) {
                Some(index) => {
                    entries.remove(index);
                    true
                },
                None => false,
            }
        }
    }
}

/// `TestSetOfNames`: `setlike<DOMString>`, in the order that keys were first added.
pub(crate) mod testsetofnames {
    use dom_struct::dom_struct;
    use js::context::JSContext;
    use script_bindings::cell::DomRefCell;
    use script_bindings::like::Setlike;
    use script_bindings::str::DOMString;

    use super::types::*;
    use crate::Reflector;
    use crate::DomTypeHolder;
    use crate::dom::bindings::codegen::GenericBindings::TestSetOfNamesBinding::TestSetOfNames_Binding::TestSetOfNamesMethods;

    #[dom_struct]
    pub(crate) struct TestSetOfNames {
        reflector_: Reflector,
        names: DomRefCell<Vec<String>>,
    }

    impl TestSetOfNames {
        /// An empty set, for a test that needs an object of this interface.
        #[allow(dead_code)]
        pub(crate) fn for_a_test() -> TestSetOfNames {
            TestSetOfNames {
                reflector_: Reflector::new(),
                names: DomRefCell::new(Vec::new()),
            }
        }
    }

    impl TestSetOfNamesMethods<DomTypeHolder> for TestSetOfNames {
        fn Size(&self) -> u32 {
            self.names.borrow().len() as u32
        }
    }

    impl Setlike for TestSetOfNames {
        type Key = DOMString;

        fn get_index(&self, _cx: &mut JSContext, index: u32) -> Option<DOMString> {
            self.names
                .borrow()
                .get(index as usize)
                .map(|name| DOMString::from(name.clone()))
        }

        fn size(&self, _cx: &mut JSContext) -> u32 {
            self.names.borrow().len() as u32
        }

        fn add(&self, _cx: &mut JSContext, key: DOMString) {
            let key = key.to_string();
            let mut names = self.names.borrow_mut();
            if !names.contains(&key) {
                names.push(key);
            }
        }

        fn has(&self, _cx: &mut JSContext, key: DOMString) -> bool {
            self.names.borrow().contains(&key.to_string())
        }

        fn clear(&self, _cx: &mut JSContext) {
            self.names.borrow_mut().clear();
        }

        fn delete(&self, _cx: &mut JSContext, key: DOMString) -> bool {
            let key = key.to_string();
            let mut names = self.names.borrow_mut();
            match names.iter().position(|name| *name == key) {
                Some(index) => {
                    names.remove(index);
                    true
                },
                None => false,
            }
        }
    }
}

/// `DOMTokenList`: a list of tokens with an indexed getter and `iterable<DOMString?>`, which has no iterator
/// interface: `%Array.prototype%`'s `values`, `keys`, `entries` and `forEach` iterate it.
pub(crate) mod domtokenlist {
    use dom_struct::dom_struct;
    use script_bindings::cell::DomRefCell;
    use script_bindings::str::DOMString;

    use super::types::*;
    use crate::Reflector;
    use crate::DomTypeHolder;
    use crate::dom::bindings::codegen::GenericBindings::DOMTokenListBinding::DOMTokenList_Binding::DOMTokenListMethods;

    #[dom_struct]
    pub(crate) struct DOMTokenList {
        reflector_: Reflector,
        tokens: DomRefCell<Vec<String>>,
    }

    impl DOMTokenList {
        /// An empty list, for a test that needs an object of this interface.
        #[allow(dead_code)]
        pub(crate) fn for_a_test() -> DOMTokenList {
            DOMTokenList {
                reflector_: Reflector::new(),
                tokens: DomRefCell::new(Vec::new()),
            }
        }

        /// A list of these tokens.
        #[allow(dead_code)]
        pub(crate) fn of(tokens: &[&str]) -> DOMTokenList {
            DOMTokenList {
                reflector_: Reflector::new(),
                tokens: DomRefCell::new(tokens.iter().map(|token| (*token).to_owned()).collect()),
            }
        }
    }

    impl DOMTokenListMethods<DomTypeHolder> for DOMTokenList {
        fn Length(&self) -> u32 {
            self.tokens.borrow().len() as u32
        }

        fn Item(&self, index: u32) -> Option<DOMString> {
            self.IndexedGetter(index)
        }

        fn Contains(&self, token: DOMString) -> bool {
            self.tokens.borrow().contains(&token.to_string())
        }

        fn IndexedGetter(&self, index: u32) -> Option<DOMString> {
            self.tokens
                .borrow()
                .get(index as usize)
                .map(|token| DOMString::from(token.clone()))
        }
    }
}
