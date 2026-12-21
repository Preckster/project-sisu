// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Buffer sources on Boa (issue 19 of `docs/design/boa-swap/milestone-3.md`).
//!
//! `buffer_source.rs` is the file of SpiderMonkey's build, over `js::typedarray` (`preck/js/src/boa/typedarray.rs`).
//! The interface that takes and gives buffer sources is written by hand, in the text that the Boa back end writes
//! for it (the golden `TestBuffersBinding.rs`), with `D::X` written `X`, and the conversion of an argument that is
//! written out nine times in the generated text is the macro `argument!` here, which expands to that text.
//!
//! ```webidl
//! interface TestBuffers {
//!   ArrayBuffer take(ArrayBuffer buffer);
//!   undefined fill(ArrayBufferView view);
//!   Uint8Array bytes(Uint8Array source);
//!   unsigned long byteLength(ArrayBufferView view);
//!   [Throws] ArrayBuffer transfer(ArrayBuffer buffer);
//!   undefined keep(ArrayBufferView view);
//!   (ArrayBufferView or ArrayBuffer) kept();
//!   (ArrayBufferView or ArrayBuffer) describe((ArrayBufferView or ArrayBuffer) data);
//!   readonly attribute Float32Array samples;
//! };
//! dictionary TestBufferOptions {
//!   ArrayBuffer buffer;
//!   ArrayBufferView view;
//!   Float32Array samples;
//! };
//! ```
//!
//! The rules for a borrow, written in `preck/js/src/boa/buffers.rs` and in
//! `docs/design/boa-swap/script-bindings-buffer-sources.md`, are tested here and in `preck-js-check`:
//!
//! - a slice of the bytes lives as long as a `&NoGC` (`fill`, `byteLength`), so no script runs while it is used:
//!   `preck-js-check`'s `borrow_rules` has the programs that must not compile;
//! - a buffer that script detached has no bytes (`take`, `byteLength`, `fill`, `transfer`), and a view that a
//!   resize left out of bounds has none either;
//! - what a method keeps (`keep`) is a `Heap` that the collector traces, and is freed with the object;
//! - a member of a dictionary that is a buffer source is held as the `Heap…` form of its type, so that a dictionary
//!   that a DOM object keeps (`options`) keeps the buffers alive across collections (milestone 4, issue 2).
//!
//! Every test runs on a thread of its own that ends in order and fails if a DOM object is still alive, with or
//! without `gc-stress`.

#![allow(
    non_snake_case,
    unused_variables,
    clippy::let_unit_value,
    clippy::needless_return
)]

use std::ptr;

use dom_struct::dom_struct;
use js::context::{JSContext, NoGC};
use js::conversions::{ConversionResult, FromJSValConvertible, ToJSValConvertible};
use js::dom::interface::{
    Attributes, Context, Function, JsResult, JsValue, Member, NativeFn, prototype_object,
};
use js::dom::{set_world_prototype, wrap_object};
use js::error::throw_type_error;
use js::interop::object_to_pointer;
use js::jsapi::JSObject;
use js::rust::CustomAutoRooterGuard;
use js::typedarray::{
    ArrayBufferU8, Float32, HeapArrayBuffer, HeapArrayBufferView, HeapFloat32Array, HeapUint8Array,
    Uint8,
};
use js::{auto_root, rooted, typedarray};
use script_bindings::buffer_source::{HeapBufferSource, create_buffer_source};
use script_bindings::cell::DomRefCell;
use script_bindings::codegen::GenericBindings::TestBuffersBinding::TestBufferOptions;
use script_bindings::codegen::GenericUnionTypes::ArrayBufferViewOrArrayBuffer;
use script_bindings::error::{Error, Fallible};
use script_bindings::root::MaybeUnreflectedDom;
use script_bindings::trace::RootedTraceableBox;
use script_bindings::utils::{generic_getter, generic_method};

use crate::arguments::throw_dom_exception;
use crate::harness::Page;
use crate::{ID, Reflector, with_page};

// --- The interface -------------------------------------------------------------------------------

#[dom_struct]
struct TestBuffers {
    reflector_: Reflector,
    /// The view that `keep` was given last, in a `Heap` that the collector traces.
    #[ignore_malloc_size_of = "a test struct"]
    kept: DomRefCell<Option<HeapArrayBufferView>>,
    /// What `samples` gives.
    #[ignore_malloc_size_of = "a test struct"]
    samples: DomRefCell<Option<HeapFloat32Array>>,
    /// The dictionary that a test of the dictionary's buffers keeps: a field that the collector traces, and the
    /// only thing that refers to the buffers once script has let go of them.
    #[ignore_malloc_size_of = "a test struct"]
    options: DomRefCell<Option<TestBufferOptions>>,
}

script_bindings::bridge!(unsafe TestBuffers);

/// A new object of the typed array that `object` is a rooted slot of, and what `Heap…` is made of it.
fn new_buffer<T: typedarray::TypedArrayElement + typedarray::TypedArrayElementCreator + 'static>(
    cx: &mut JSContext,
    data: &[T::Element],
) -> *mut JSObject {
    rooted!(&in(cx) let mut object = ptr::null_mut::<JSObject>());
    create_buffer_source::<T>(cx, data, object.handle_mut()).expect("an array was made");
    object.get()
}

/// What the `…Methods` trait is.
impl TestBuffers {
    /// A copy of the bytes, in the reverse order, in a new buffer; a buffer that is detached has none.
    fn Take(
        &self,
        cx: &mut JSContext,
        buffer: CustomAutoRooterGuard<typedarray::ArrayBuffer>,
    ) -> RootedTraceableBox<HeapArrayBuffer> {
        let mut bytes = buffer.to_vec().unwrap_or_default();
        bytes.reverse();
        let object = new_buffer::<ArrayBufferU8>(cx, &bytes);
        RootedTraceableBox::new(HeapArrayBuffer::from(object).expect("an ArrayBuffer"))
    }

    /// Writes 1, 2, 3, … to the bytes that the view looks at, through a slice that lives as long as the `&NoGC`.
    fn Fill(&self, cx: &NoGC, mut view: CustomAutoRooterGuard<typedarray::ArrayBufferView>) {
        if let Some(bytes) = view.as_mut_slice_safe(cx) {
            for (index, byte) in bytes.iter_mut().enumerate() {
                *byte = index as u8 + 1;
            }
        }
    }

    /// A copy of the bytes, each one more than it was (and 255 and 0), in a new array.
    fn Bytes(
        &self,
        cx: &mut JSContext,
        source: CustomAutoRooterGuard<typedarray::Uint8Array>,
    ) -> RootedTraceableBox<HeapUint8Array> {
        let bytes: Vec<u8> = source
            .to_vec()
            .unwrap_or_default()
            .iter()
            .map(|byte| byte.wrapping_add(1))
            .collect();
        let object = new_buffer::<Uint8>(cx, &bytes);
        RootedTraceableBox::new(HeapUint8Array::from(object).expect("a Uint8Array"))
    }

    /// How many bytes the view looks at, through a slice that lives as long as the `&NoGC`.
    fn ByteLength(
        &self,
        cx: &NoGC,
        view: CustomAutoRooterGuard<typedarray::ArrayBufferView>,
    ) -> u32 {
        view.as_slice_safe(cx).map_or(0, |bytes| bytes.len() as u32)
    }

    /// Detaches the buffer and gives its bytes to a new one, as the steps of `TransferArrayBuffer` of the Streams
    /// standard do (`HeapBufferSource::transfer_array_buffer`).
    fn Transfer(
        &self,
        cx: &mut JSContext,
        buffer: CustomAutoRooterGuard<typedarray::ArrayBuffer>,
    ) -> Fallible<RootedTraceableBox<HeapArrayBuffer>> {
        // SAFETY: the guard roots the object for the call.
        rooted!(&in(cx) let object = unsafe { *buffer.underlying_object() });
        let source = HeapBufferSource::<ArrayBufferU8>::new(object.handle());
        if !source.can_transfer_array_buffer(cx) {
            return Err(Error::Type(c"can't transfer the buffer".to_owned()));
        }
        let moved = source.transfer_array_buffer(cx)?;
        let array = moved.get_typed_array().map_err(|()| Error::JSFailed)?;
        // SAFETY: `moved` roots the object.
        let raw = unsafe { array.underlying_object() }.get();
        Ok(RootedTraceableBox::new(
            HeapArrayBuffer::from(raw).expect("an ArrayBuffer"),
        ))
    }

    /// Keeps the view in a field.
    fn Keep(&self, view: CustomAutoRooterGuard<typedarray::ArrayBufferView>) {
        // SAFETY: the guard roots the object for the call.
        let object = unsafe { *view.underlying_object() };
        *self.kept.borrow_mut() = Some(HeapArrayBufferView::from(object).expect("a view"));
    }

    /// The view that `keep` was given, as the first member of the union.
    fn Kept(&self) -> ArrayBufferViewOrArrayBuffer {
        let kept = self.kept.borrow();
        // SAFETY: the field holds the object.
        let object = unsafe { kept.as_ref().expect("keep was called").underlying_object() }.get();
        ArrayBufferViewOrArrayBuffer::ArrayBufferView(RootedTraceableBox::new(
            HeapArrayBufferView::from(object).expect("a view"),
        ))
    }

    /// What it is given.
    fn Describe(&self, data: ArrayBufferViewOrArrayBuffer) -> ArrayBufferViewOrArrayBuffer {
        data
    }

    /// The `Float32Array` that the page made for the object.
    fn Samples(&self) -> RootedTraceableBox<HeapFloat32Array> {
        let samples = self.samples.borrow();
        // SAFETY: the field holds the object.
        let object = unsafe {
            samples
                .as_ref()
                .expect("the page made samples")
                .underlying_object()
        }
        .get();
        RootedTraceableBox::new(HeapFloat32Array::from(object).expect("a Float32Array"))
    }
}

// --- The native functions: the text that the generator writes ---------------------------------

/// The conversion of the argument at `$index` to the buffer source `$ty`, and its rooting for the call: the text
/// that the generator writes for each argument (written out in the golden).
macro_rules! argument {
    ($cx:ident, $args:ident, $arg:ident, $index:expr, $ty:ident) => {
        let $arg: typedarray::$ty = if $args.get($index).get().is_object() {
            match typedarray::$ty::from($args.get($index).get().to_object()) {
                Ok(val) => val,
                Err(()) => {
                    throw_type_error($cx, c"value is not a typed array.");
                    return false;
                },
            }
        } else {
            throw_type_error($cx, c"Value is not an object.");
            return false;
        };
        auto_root!(&in($cx) let $arg = $arg);
    };
}

fn take(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_method::<TestBuffers>(this, args, context, 1, |cx, this, args, rval| {
        let argc = args.argc();
        if argc < 1 {
            throw_type_error(cx, c"Not enough arguments to \"TestBuffers.take\".");
            return false;
        }
        argument!(cx, args, arg0, 0, ArrayBuffer);
        let result: RootedTraceableBox<HeapArrayBuffer> = this.Take(cx, arg0);

        (result).to_jsval(cx, rval);
        return true;
    })
}

fn fill(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_method::<TestBuffers>(this, args, context, 1, |cx, this, args, rval| {
        let argc = args.argc();
        if argc < 1 {
            throw_type_error(cx, c"Not enough arguments to \"TestBuffers.fill\".");
            return false;
        }
        argument!(cx, args, arg0, 0, ArrayBufferView);
        let result: () = this.Fill(cx, arg0);

        (result).to_jsval(cx, rval);
        return true;
    })
}

fn bytes(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_method::<TestBuffers>(this, args, context, 1, |cx, this, args, rval| {
        let argc = args.argc();
        if argc < 1 {
            throw_type_error(cx, c"Not enough arguments to \"TestBuffers.bytes\".");
            return false;
        }
        argument!(cx, args, arg0, 0, Uint8Array);
        let result: RootedTraceableBox<HeapUint8Array> = this.Bytes(cx, arg0);

        (result).to_jsval(cx, rval);
        return true;
    })
}

fn byteLength(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_method::<TestBuffers>(this, args, context, 1, |cx, this, args, rval| {
        let argc = args.argc();
        if argc < 1 {
            throw_type_error(cx, c"Not enough arguments to \"TestBuffers.byteLength\".");
            return false;
        }
        argument!(cx, args, arg0, 0, ArrayBufferView);
        let result: u32 = this.ByteLength(cx, arg0);

        (result).to_jsval(cx, rval);
        return true;
    })
}

fn transfer(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_method::<TestBuffers>(this, args, context, 1, |cx, this, args, rval| {
        let argc = args.argc();
        if argc < 1 {
            throw_type_error(cx, c"Not enough arguments to \"TestBuffers.transfer\".");
            return false;
        }
        argument!(cx, args, arg0, 0, ArrayBuffer);
        let result: Result<RootedTraceableBox<HeapArrayBuffer>, Error> = this.Transfer(cx, arg0);
        let result = match result {
            Ok(result) => result,
            Err(e) => {
                throw_dom_exception(cx, e);
                return false;
            },
        };

        (result).to_jsval(cx, rval);
        return true;
    })
}

fn keep(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_method::<TestBuffers>(this, args, context, 1, |cx, this, args, rval| {
        let argc = args.argc();
        if argc < 1 {
            throw_type_error(cx, c"Not enough arguments to \"TestBuffers.keep\".");
            return false;
        }
        argument!(cx, args, arg0, 0, ArrayBufferView);
        let result: () = this.Keep(arg0);

        (result).to_jsval(cx, rval);
        return true;
    })
}

fn kept(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_method::<TestBuffers>(this, args, context, 0, |cx, this, args, rval| {
        let argc = args.argc();
        let result: ArrayBufferViewOrArrayBuffer = this.Kept();

        (result).to_jsval(cx, rval);
        return true;
    })
}

fn describe(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_method::<TestBuffers>(this, args, context, 1, |cx, this, args, rval| {
        let argc = args.argc();
        if argc < 1 {
            throw_type_error(cx, c"Not enough arguments to \"TestBuffers.describe\".");
            return false;
        }
        let arg0: ArrayBufferViewOrArrayBuffer =
            match FromJSValConvertible::from_jsval(cx, args.get(0), ()) {
                Ok(ConversionResult::Success(value)) => value,
                Ok(ConversionResult::Failure(error)) => {
                    throw_type_error(cx, error.as_ref());
                    return false;
                },
                _ => {
                    return false;
                },
            };
        let result: ArrayBufferViewOrArrayBuffer = this.Describe(arg0);

        (result).to_jsval(cx, rval);
        return true;
    })
}

fn get_samples(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_getter::<TestBuffers>(this, args, context, |cx, this, rval| {
        let result: RootedTraceableBox<HeapFloat32Array> = this.Samples();

        (result).to_jsval(cx, rval);
        return true;
    })
}

const fn operation(name: &'static str, length: u32, function: NativeFn) -> Member {
    Member {
        name,
        length,
        function: Function::Method(function),
        attributes: Attributes::OPERATION,
        condition: None,
    }
}

const MEMBERS: &[Member] = &[
    operation("take", 1, take),
    operation("fill", 1, fill),
    operation("bytes", 1, bytes),
    operation("byteLength", 1, byteLength),
    operation("transfer", 1, transfer),
    operation("keep", 1, keep),
    operation("kept", 0, kept),
    operation("describe", 1, describe),
    Member {
        name: "samples",
        length: 0,
        function: Function::Accessor {
            getter: get_samples,
            setter: None,
        },
        attributes: Attributes::ATTRIBUTE,
        condition: None,
    },
];

// --- The page ------------------------------------------------------------------------------------

/// The page with an object of the interface as `bufs`, whose `samples` is `Float32Array [0.5, 1.5, 2.5]`.
fn with_the_interface(test: impl FnOnce(&mut Page<'_>) + Send + 'static) {
    in_the_page_with_the_object(false, |page, _| test(page));
}

/// The same page, with the root of the object kept for the test, which is given the object: for a test that reads
/// a field in Rust (the dictionary that a test keeps, `options`).
fn with_the_object(test: impl FnOnce(&mut Page<'_>, &TestBuffers) + Send + 'static) {
    in_the_page_with_the_object(true, |page, object| {
        test(page, object.expect("the root was kept"));
    });
}

/// Starts the page and makes the object. `keep_root` is whether the test is given the object, and then the root is
/// dropped when the test ends and not before it.
fn in_the_page_with_the_object(
    keep_root: bool,
    test: impl FnOnce(&mut Page<'_>, Option<&TestBuffers>) + Send + 'static,
) {
    with_page(move |page| {
        let global = page.global_object();
        let (root, objects) = page.in_the_realm(|realm| {
            let prototype = prototype_object(realm, &global, None, MEMBERS);
            set_world_prototype(realm, ID::TestBuffers as u16, &prototype);
            let samples = new_buffer::<Float32>(realm, &[0.5, 1.5, 2.5]);
            let object = MaybeUnreflectedDom::from_box(Box::new(TestBuffers {
                reflector_: Reflector::new(),
                kept: DomRefCell::new(None),
                samples: DomRefCell::new(Some(
                    HeapFloat32Array::from(samples).expect("a Float32Array"),
                )),
                options: DomRefCell::new(None),
            }))
            .into_root();
            let wrapper = wrap_object(&*object, realm);
            let objects = [("bufs", object_to_pointer(realm, &wrapper))];
            (object, objects)
        });
        for (name, object) in objects {
            page.define_object(name, object);
        }
        let root = if keep_root {
            Some(root)
        } else {
            drop(root);
            None
        };
        test(page, root.as_deref());
    });
}

/// Whether `code` throws a `TypeError` with `message`.
#[track_caller]
fn type_error(page: &mut Page<'_>, message: &str, code: &str) {
    page.check(&format!(
        "try {{ {code}; }} catch (e) {{
            return e instanceof TypeError && e.message === {message:?};
        }}
        return false;"
    ));
}

// --- Arguments -----------------------------------------------------------------------------------

#[test]
fn a_buffer_is_read_and_a_new_one_is_made_in_the_realm() {
    with_the_interface(|page| {
        page.check(
            "const source = new Uint8Array([1, 2, 3, 250]).buffer;
            const copy = bufs.take(source);
            return copy instanceof ArrayBuffer && copy !== source && copy.byteLength === 4 &&
                new Uint8Array(copy).join() === '250,3,2,1' && new Uint8Array(source).join() === '1,2,3,250' &&
                bufs.take(source) !== copy && bufs.take(new ArrayBuffer(0)).byteLength === 0;",
        );
        // A view is not an array buffer, and a buffer is not a view that has bytes of one kind.
        for value in [
            "new Uint8Array(2)",
            "new DataView(new ArrayBuffer(2))",
            "{}",
            "[]",
            "new SharedArrayBuffer(2)",
        ] {
            type_error(
                page,
                "value is not a typed array.",
                &format!("bufs.take({value})"),
            );
        }
        for value in ["5", "'text'", "null", "undefined", "true"] {
            type_error(
                page,
                "Value is not an object.",
                &format!("bufs.take({value})"),
            );
        }
        type_error(
            page,
            "Not enough arguments to \"TestBuffers.take\".",
            "bufs.take()",
        );
    });
}

#[test]
fn a_typed_array_is_only_the_kind_that_the_type_names() {
    with_the_interface(|page| {
        page.check(
            "const source = new Uint8Array([0, 1, 254, 255]);
            const result = bufs.bytes(source);
            return result instanceof Uint8Array && result !== source && result.join() === '1,2,255,0' &&
                source.join() === '0,1,254,255' && bufs.bytes(new Uint8Array(0)).length === 0;",
        );
        // A view of a part of a buffer is its part.
        page.check(
            "const whole = new Uint8Array([10, 20, 30, 40, 50]);
            return bufs.bytes(whole.subarray(1, 4)).join() === '21,31,41' &&
                bufs.bytes(new Uint8Array(whole.buffer, 3)).join() === '41,51';",
        );
        // Every other kind of view, a `DataView` and a buffer are errors.
        for value in [
            "new Uint8ClampedArray(2)",
            "new Int8Array(2)",
            "new Uint16Array(2)",
            "new Float32Array(2)",
            "new DataView(new ArrayBuffer(2))",
            "new ArrayBuffer(2)",
            "new Uint8Array(new SharedArrayBuffer(2))",
        ] {
            type_error(
                page,
                "value is not a typed array.",
                &format!("bufs.bytes({value})"),
            );
        }
    });
}

#[test]
fn a_view_of_any_kind_is_written_through_a_slice_that_a_nogc_bounds() {
    with_the_interface(|page| {
        page.check(
            "const bytes = new Uint8Array(4);
            bufs.fill(bytes);
            const words = new Uint16Array(2);
            bufs.fill(words);
            const data = new DataView(new ArrayBuffer(3));
            bufs.fill(data);
            return bytes.join() === '1,2,3,4' && new Uint8Array(words.buffer).join() === '1,2,3,4' &&
                new Uint8Array(data.buffer).join() === '1,2,3' &&
                bufs.byteLength(bytes) === 4 && bufs.byteLength(words) === 4 && bufs.byteLength(data) === 3;",
        );
        // Only the bytes that the view looks at.
        page.check(
            "const buffer = new Uint8Array(8).buffer;
            const middle = new Uint16Array(buffer, 2, 2);
            bufs.fill(middle);
            return new Uint8Array(buffer).join() === '0,0,1,2,3,4,0,0' && bufs.byteLength(middle) === 4 &&
                bufs.byteLength(new DataView(buffer, 5)) === 3;",
        );
        // The argument is the object that script gave: a buffer that a `SharedArrayBuffer` is under is not a view
        // that is accepted (none of the types is `[AllowShared]`).
        type_error(
            page,
            "value is not a typed array.",
            "bufs.fill(new Uint8Array(new SharedArrayBuffer(4)))",
        );
        type_error(
            page,
            "value is not a typed array.",
            "bufs.byteLength(new ArrayBuffer(4))",
        );
    });
}

// --- Detaching and resizing ----------------------------------------------------------------------

#[test]
fn a_buffer_that_is_detached_has_no_bytes_and_a_view_over_it_is_empty() {
    with_the_interface(|page| {
        page.check(
            "const buffer = new Uint8Array([1, 2, 3, 4]).buffer;
            const view = new Uint8Array(buffer, 1, 2);
            const moved = bufs.transfer(buffer);
            return buffer.byteLength === 0 && view.length === 0 && view.byteLength === 0 &&
                moved instanceof ArrayBuffer && moved !== buffer && new Uint8Array(moved).join() === '1,2,3,4';",
        );
        // A detached buffer is still a buffer, as the argument of a method: no error, no bytes.
        page.check(
            "const buffer = new Uint8Array([1, 2, 3]).buffer;
            const view = new Uint8Array(buffer);
            bufs.transfer(buffer);
            const copy = bufs.take(buffer);
            bufs.fill(view);
            return copy instanceof ArrayBuffer && copy.byteLength === 0 && bufs.byteLength(view) === 0 &&
                bufs.bytes(view).length === 0 && bufs.bytes(new Uint8Array(0)).length === 0;",
        );
        // A buffer is moved once: the second time there is nothing to move, which is the `TypeError` of the
        // method (`can_transfer_array_buffer`), and the buffer that it gave stays as it was.
        page.check(
            "const buffer = new Uint8Array([9, 8]).buffer;
            const moved = bufs.transfer(buffer);
            try { bufs.transfer(buffer); } catch (e) {
                return e instanceof TypeError && new Uint8Array(moved).join() === '9,8' &&
                    new Uint8Array(bufs.transfer(moved)).join() === '9,8' && moved.byteLength === 0;
            }
            return false;",
        );
    });
}

#[test]
fn a_resizable_buffer_is_read_at_the_size_it_has_at_the_call() {
    with_the_interface(|page| {
        // The slice is made at each call from what the buffer is then, so what script did between two calls is
        // seen by the second one: the size of a view that tracks the length of the buffer follows it.
        page.check(
            "const buffer = new ArrayBuffer(4, { maxByteLength: 8 });
            const tracking = new Uint8Array(buffer);
            const fixed = new Uint8Array(buffer, 0, 4);
            const before = bufs.byteLength(tracking);
            buffer.resize(8);
            const grown = bufs.byteLength(tracking);
            bufs.fill(tracking);
            const filled = new Uint8Array(buffer).join();
            buffer.resize(2);
            return before === 4 && grown === 8 && filled === '1,2,3,4,5,6,7,8' &&
                bufs.byteLength(tracking) === 2 && bufs.take(buffer).byteLength === 2;",
        );
        // A view of a fixed length that the buffer was made smaller than has no bytes: it is out of bounds.
        page.check(
            "const buffer = new ArrayBuffer(4, { maxByteLength: 8 });
            const fixed = new Uint8Array(buffer, 0, 4);
            buffer.resize(2);
            const out = bufs.byteLength(fixed);
            bufs.fill(fixed);
            buffer.resize(4);
            return out === 0 && bufs.byteLength(fixed) === 4;",
        );
    });
}

// --- Keeping a buffer ----------------------------------------------------------------------------

#[test]
fn a_view_that_a_method_keeps_is_alive_across_collections_and_is_the_same_object() {
    with_the_interface(|page| {
        page.check(
            "globalThis.original = new Uint8Array([4, 5, 6]);
            bufs.keep(original);
            return bufs.kept() === original;",
        );
        // Script lets go of it: the field alone holds it, with its bytes, across collections.
        page.check(
            "delete globalThis.original;
            for (let i = 0; i < 2000; i++) { ({ garbage: [i, new Uint8Array(4)] }); }
            const back = bufs.kept();
            return back instanceof Uint8Array && back.join() === '4,5,6';",
        );
        // A second `keep` replaces the first, and what was kept is not kept any longer (the field is a `Heap`).
        page.check(
            "bufs.keep(new DataView(new ArrayBuffer(2)));
            for (let i = 0; i < 2000; i++) { ({ garbage: [i, new Uint8Array(4)] }); }
            const back = bufs.kept();
            return back instanceof DataView && back.byteLength === 2;",
        );
    });
}

#[test]
fn a_buffer_source_is_made_and_kept_by_a_getter() {
    with_the_interface(|page| {
        page.check(
            "const samples = bufs.samples;
            for (let i = 0; i < 2000; i++) { ({ garbage: [i, new Float32Array(2)] }); }
            return samples instanceof Float32Array && samples.join() === '0.5,1.5,2.5' &&
                bufs.samples === samples && bufs.samples.length === 3;",
        );
        // A view over a buffer that is written to by script is the same bytes.
        page.check(
            "const samples = bufs.samples;
            samples[1] = 7;
            return bufs.samples[1] === 7;",
        );
    });
}

// --- Unions with a buffer source -----------------------------------------------------------------

#[test]
fn a_union_of_a_view_and_a_buffer_gives_back_what_it_was_given() {
    with_the_interface(|page| {
        page.check(
            "const view = new Uint8Array([1, 2]);
            const data = new DataView(new ArrayBuffer(2));
            const buffer = new ArrayBuffer(3);
            return bufs.describe(view) === view && bufs.describe(data) === data && bufs.describe(buffer) === buffer;",
        );
        // A union that has no string takes only a buffer source: `TryConvertToArrayBuffer*` are the rules.
        for value in [
            "'text'",
            "5",
            "{}",
            "[1, 2]",
            "new SharedArrayBuffer(2)",
            "null",
        ] {
            assert!(
                page.throws("TypeError", &format!("bufs.describe({value});")),
                "{value}"
            );
        }
        type_error(
            page,
            "argument could not be converted to any of: ArrayBufferView, ArrayBuffer",
            "bufs.describe({})",
        );
        // What the union kept is alive after script let go of it.
        page.check(
            "const back = bufs.describe(new Uint8Array([3, 4]));
            for (let i = 0; i < 2000; i++) { ({ garbage: [i, new Uint8Array(4)] }); }
            return back.join() === '3,4';",
        );
    });
}

// --- Buffer sources as members of a dictionary ---------------------------------------------------

/// Converts the value of `code` with the generated conversion of `TestBufferOptions`, and keeps the dictionary in
/// the field of `object` that the collector traces, as a method that keeps a dictionary does: the dictionary is
/// moved out of its `RootedTraceableBox`, which roots it for the call and is dropped here.
#[track_caller]
fn keep_options(page: &mut Page<'_>, object: &TestBuffers, code: &str) {
    let mut options = page.with_value(code, |cx, value| {
        let options: RootedTraceableBox<TestBufferOptions> =
            match FromJSValConvertible::from_jsval(cx, value, ()) {
                Ok(ConversionResult::Success(options)) => options,
                _ => panic!("the value did not convert:\n{code}"),
            };
        options
    });
    *object.options.borrow_mut() = Some(std::mem::take(&mut *options));
}

#[test]
fn a_buffer_member_of_a_dictionary_is_kept_alive_by_the_dictionary() {
    with_the_object(|page, object| {
        keep_options(
            page,
            object,
            "({ buffer: new Uint8Array([1, 2, 3, 4]).buffer, view: new Uint8Array([5, 6, 7]),
                samples: new Float32Array([0.5, 1.5]) })",
        );
        // Script has let go of the buffers: the field alone holds them, across collections (under `gc-stress` there
        // is one at every allocation).
        page.check(
            "for (let i = 0; i < 2000; i++) { ({ garbage: [i, new Uint8Array(4), new ArrayBuffer(8)] }); }
            return true;",
        );
        // Read through the dictionary, in Rust: a member is the `Heap…` form of its type.
        {
            let options = object.options.borrow();
            let options = options.as_ref().expect("the dictionary was kept");
            assert_eq!(
                options.buffer.as_ref().expect("buffer").to_vec(),
                Some(vec![1, 2, 3, 4])
            );
            assert_eq!(
                options.view.as_ref().expect("view").to_vec(),
                Some(vec![5, 6, 7])
            );
            assert_eq!(
                options.samples.as_ref().expect("samples").to_vec(),
                Some(vec![0.5, 1.5])
            );
        }
        // And written as an object, with the same buffers, for script to see.
        page.define_value("kept", |cx, rval| {
            object
                .options
                .borrow()
                .as_ref()
                .expect("the dictionary was kept")
                .to_jsval(cx, rval);
        });
        page.check(
            "return kept.buffer instanceof ArrayBuffer && new Uint8Array(kept.buffer).join() === '1,2,3,4' &&
                kept.view instanceof Uint8Array && kept.view.join() === '5,6,7' &&
                kept.samples instanceof Float32Array && kept.samples.join() === '0.5,1.5';",
        );
        // A buffer that script writes to after the dictionary was made is the buffer that the dictionary holds.
        page.check("kept.buffer; new Uint8Array(kept.buffer)[0] = 9; return true;");
        assert_eq!(
            object
                .options
                .borrow()
                .as_ref()
                .and_then(|options| options.buffer.as_ref().and_then(|buffer| buffer.to_vec())),
            Some(vec![9, 2, 3, 4])
        );
        page.check("delete globalThis.kept; return true;");
    });
}

#[test]
fn a_member_that_is_missing_is_none_and_the_dictionary_gives_back_an_object_without_it() {
    with_the_object(|page, object| {
        keep_options(page, object, "({ view: new Uint8Array([1]) })");
        {
            let options = object.options.borrow();
            let options = options.as_ref().expect("the dictionary was kept");
            assert!(options.buffer.is_none() && options.samples.is_none());
            assert!(options.view.is_some());
        }
        page.define_value("kept", |cx, rval| {
            object
                .options
                .borrow()
                .as_ref()
                .expect("the dictionary was kept")
                .to_jsval(cx, rval);
        });
        page.check(
            "return Object.keys(kept).join() === 'view' && !('buffer' in kept) && !('samples' in kept);",
        );
        page.check("delete globalThis.kept; return true;");
    });
}
