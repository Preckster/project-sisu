// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

// The DOM structs of the test build and the names that the generated files take from `crate::dom::types`: the
// part of the miniature of `script`'s `dom/` that is the same for both engines, included by `dom.rs` (SpiderMonkey)
// and `dom_boa.rs` (Boa).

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
    pub(crate) use super::testarguments::TestArguments;
    pub(crate) use super::testattributeextras::TestAttributeExtras;
    pub(crate) use super::testborrowedstrings::TestBorrowedStrings;
    pub(crate) use super::testbuffers::TestBuffers;
    pub(crate) use super::testcallbacks::TestCallbacks;
    pub(crate) use super::testdictionaries::TestDictionaries;
    pub(crate) use super::testenums::TestEnums;
    pub(crate) use super::testforward::TestForward;
    pub(crate) use super::testindexed::TestIndexed;
    pub(crate) use super::testjson::TestJson;
    pub(crate) use super::testjsonchild::TestJsonChild;
    pub(crate) use super::testlegacyalias::TestLegacyAlias;
    pub(crate) use super::testmaplike::TestMaplike;
    pub(crate) use super::testmemberextras::TestMemberExtras;
    pub(crate) use super::testnamed::TestNamed;
    pub(crate) use super::testnointerfaceobject::TestNoInterfaceObject;
    pub(crate) use super::testobservablearray::TestObservableArray;
    pub(crate) use super::testoverloads::TestOverloads;
    pub(crate) use super::testoverride::TestOverride;
    pub(crate) use super::testpromises::TestPromises;
    pub(crate) use super::testsequences::TestSequences;
    pub(crate) use super::testsetofnames::TestSetOfNames;
    pub(crate) use super::testunforgeable::TestUnforgeable;
    pub(crate) use super::testunions::TestUnions;
    pub(crate) use super::testworkerglobalscope::TestWorkerGlobalScope;
    pub(crate) use super::uievent::UIEvent;
    pub(crate) use super::url::URL;
    pub(crate) use super::window::Window;
    pub(crate) use super::windowproxy::WindowProxy;
}

/// The namespace `console` is a plain struct, as it is in `script`: a namespace has no prototype object, so it has no
/// prototype id and no reflector.
pub(crate) mod console {
    #[allow(dead_code)]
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
        #[allow(clippy::upper_case_acronyms)]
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
        #[allow(clippy::upper_case_acronyms)]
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
    element::Element: Node,
    event::Event,
    eventtarget::EventTarget,
    filelist::FileList,
    globalscope::GlobalScope: EventTarget,
    htmlcollection::HTMLCollection,
    htmlformcontrolscollection::HTMLFormControlsCollection: HTMLCollection,
    htmloptionscollection::HTMLOptionsCollection: HTMLCollection,
    location::Location,
    node::Node: EventTarget,
    nodelist::NodeList,
    promise::Promise,
    storage::Storage,
    testarguments::TestArguments,
    testattributeextras::TestAttributeExtras,
    testborrowedstrings::TestBorrowedStrings,
    testbuffers::TestBuffers,
    testcallbacks::TestCallbacks,
    testdictionaries::TestDictionaries,
    testenums::TestEnums,
    testforward::TestForward,
    testindexed::TestIndexed,
    testjson::TestJson,
    testjsonchild::TestJsonChild: TestJson,
    testlegacyalias::TestLegacyAlias,
    testmemberextras::TestMemberExtras,
    testnamed::TestNamed,
    testnointerfaceobject::TestNoInterfaceObject,
    testobservablearray::TestObservableArray,
    testoverloads::TestOverloads,
    testoverride::TestOverride,
    testpromises::TestPromises,
    testsequences::TestSequences,
    testunforgeable::TestUnforgeable,
    testunions::TestUnions,
    testworkerglobalscope::TestWorkerGlobalScope,
    uievent::UIEvent: Event,
    url::URL,
    window::Window: GlobalScope,
    windowproxy::WindowProxy,
}

// The four interfaces that have an iterable, maplike or setlike declaration, with a struct that does nothing under
// SpiderMonkey; on Boa they hold what their tests iterate over (`iterable_dom.rs`, issue 21).
#[cfg(feature = "spidermonkey")]
interfaces! {
    domtokenlist::DOMTokenList,
    headers::Headers,
    testmaplike::TestMaplike,
    testsetofnames::TestSetOfNames,
}
