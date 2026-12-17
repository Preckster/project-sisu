// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! `trace.rs` on Boa: what the file has that the collector of Boa needs written another way (milestone 3,
//! issue 6 of `docs/design/boa-swap/milestone-3.md`). The rest of `trace.rs` is the file that SpiderMonkey
//! has, and `trace.rs` includes this one in its place of two impls under `--features boa`.
//!
//! | `trace.rs` (SpiderMonkey) | On Boa |
//! | --- | --- |
//! | `trace_reflector`, `trace_object` | None. They report a reflector's object to SpiderMonkey's tracer. Boa's collector calls the `Trace` of each object, and a `Reflector` reports its wrappers there (`js::dom::Reflector`) |
//! | `CustomTraceable` | The same trait, in `trace.rs`, with the three methods of Boa's `Trace` where SpiderMonkey has one (`js::custom_trace!` writes them) |
//! | The `CustomTraceable` impls for `TreeBuilder` and `XmlTokenizer` | The two impls below |
//! | `Utf8CodeUnits`, `Utf16CodeUnits` | The impls of `trace.rs`, written with `mark_custom`, which a foreign type needs on Boa (`dom-structs.md`, section 1) |
//! | `RootedTraceableBox`, `NoTrace`, `TraceableSmallVec`, the other `CustomTraceable` impls | `trace.rs`, as they are |
//!
//! # `TreeBuilder` and `XmlTokenizer`
//!
//! html5ever reports the handles that a tree builder holds through a `Tracer` whose `trace_handle` takes
//! `&self`, so the function that marks a handle has to be a `Fn`. On SpiderMonkey `mark` is one. On Boa it is
//! a closure that holds the collector's tracer in `trace` (an `FnMut`: the tracer is `&mut`), and a function
//! in the other two methods of `Trace` (`dom-structs.md`, section 4: "found by the first build"). The
//! impls below put the closure in a `RefCell`, so that `trace_handle(&self)` can call it; nothing else
//! uses the cell, and its borrow ends with the call.

use std::cell::RefCell;
use std::marker::PhantomData;

use html5ever::interface::{Tracer as HtmlTracer, TreeSink};
use html5ever::tree_builder::TreeBuilder;
use xml5ever::interface::TreeSink as XmlTreeSink;
use xml5ever::tokenizer::XmlTokenizer;
use xml5ever::tree_builder::{Tracer as XmlTracer, XmlTreeBuilder};

use crate::JSTraceable;
use crate::trace::CustomTraceable;

#[expect(unsafe_code)]
unsafe impl<Handle: JSTraceable + Clone, Sink: TreeSink<Handle = Handle> + JSTraceable>
    CustomTraceable for TreeBuilder<Handle, Sink>
{
    js::custom_trace!(this, mark, mark_custom: CustomTraceable, {
        // html5ever calls this for every handle that the tree builder holds.
        struct Tracer<'a, Handle, M>(&'a RefCell<M>, PhantomData<Handle>);

        impl<Handle: JSTraceable, M: FnMut(&dyn JSTraceable)> HtmlTracer for Tracer<'_, Handle, M> {
            type Handle = Handle;
            fn trace_handle(&self, node: &Handle) {
                (self.0.borrow_mut())(node);
            }
        }

        {
            let handles = RefCell::new(|node: &dyn JSTraceable| mark(node));
            this.trace_handles(&Tracer::<Handle, _>(&handles, PhantomData));
        }
        mark(&this.sink);
    });
}

#[expect(unsafe_code)]
unsafe impl<Handle: JSTraceable + Clone, Sink: JSTraceable + XmlTreeSink<Handle = Handle>>
    CustomTraceable for XmlTokenizer<XmlTreeBuilder<Handle, Sink>>
{
    js::custom_trace!(this, mark, mark_custom: CustomTraceable, {
        // html5ever calls this for every handle that the tree builder holds.
        struct Tracer<'a, Handle, M>(&'a RefCell<M>, PhantomData<Handle>);

        impl<Handle: JSTraceable, M: FnMut(&dyn JSTraceable)> XmlTracer for Tracer<'_, Handle, M> {
            type Handle = Handle;
            fn trace_handle(&self, node: &Handle) {
                (self.0.borrow_mut())(node);
            }
        }

        let tree_builder = &this.sink;
        {
            let handles = RefCell::new(|node: &dyn JSTraceable| mark(node));
            tree_builder.trace_handles(&Tracer::<Handle, _>(&handles, PhantomData));
        }
        mark(&tree_builder.sink);
    });
}
