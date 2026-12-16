// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Dictionaries on Boa (issue 14 of `docs/design/boa-swap/milestone-3.md`).
//!
//! The dictionaries `TestBaseOptions` and `TestOptions` of the test set, and their conversions both ways, are the
//! generated ones: the crate compiles them with the set. The interface that takes and gives them is written by
//! hand, in the text that the Boa back end writes for it (the golden `TestDictionariesBinding.rs`), with `D::X`
//! written `X`.
//!
//! ```webidl
//! dictionary TestBaseOptions {
//!   boolean enabled = true;
//!   DOMString name = "";
//! };
//! dictionary TestOptions : TestBaseOptions {
//!   required long count;
//!   double ratio = 0.5;
//!   TestBaseOptions nested;
//!   any extra;
//!   TestDirection direction = "rtl";
//! };
//! interface TestDictionaries {
//!   TestOptions getOptions();
//!   undefined setOptions(TestOptions options);
//! };
//! ```
//!
//! Every test runs on a thread of its own that ends in order and fails if a DOM object is still alive, with or
//! without `gc-stress`.

#![allow(
    non_snake_case,
    unused_variables,
    clippy::let_unit_value,
    clippy::needless_return
)]

use dom_struct::dom_struct;
use js::conversions::{ConversionResult, FromJSValConvertible, ToJSValConvertible};
use js::dom::interface::{
    Attributes, Context, Function, JsResult, JsValue, Member, prototype_object,
};
use js::dom::{set_world_prototype, wrap_object};
use js::error::throw_type_error;
use js::interop::object_to_pointer;
use js::jsapi::Heap;
use script_bindings::cell::DomRefCell;
use script_bindings::codegen::GenericBindings::TestDictionariesBinding::{
    TestBaseOptions, TestOptions,
};
use script_bindings::root::MaybeUnreflectedDom;
use script_bindings::trace::RootedTraceableBox;
use script_bindings::utils::generic_method;

use crate::harness::Page;
use crate::{ID, Reflector, with_page};

// --- The interface -------------------------------------------------------------------------------

/// The DOM struct, which keeps the last dictionary that it was given (a copy: the argument is borrowed), in a
/// field that the collector traces: the `any` member is a `Heap<JSVal>` that only the trace of the field reports.
#[dom_struct]
struct TestDictionaries {
    reflector_: Reflector,
    #[ignore_malloc_size_of = "a test struct"]
    options: DomRefCell<Option<TestOptions>>,
}

script_bindings::bridge!(unsafe TestDictionaries);

fn copy_base(base: &TestBaseOptions) -> TestBaseOptions {
    TestBaseOptions {
        enabled: base.enabled,
        name: base.name.clone(),
    }
}

fn copy(options: &TestOptions) -> TestOptions {
    TestOptions {
        parent: copy_base(&options.parent),
        count: options.count,
        direction: options.direction,
        extra: Heap::boxed(options.extra.get()),
        nested: options.nested.as_ref().map(copy_base),
        ratio: options.ratio,
    }
}

/// What the `…Methods` trait is.
impl TestDictionaries {
    fn GetOptions(&self) -> RootedTraceableBox<TestOptions> {
        RootedTraceableBox::new(copy(
            self.options
                .borrow()
                .as_ref()
                .expect("options were set before they are read"),
        ))
    }

    fn SetOptions(&self, options: &TestOptions) {
        *self.options.borrow_mut() = Some(copy(options));
    }
}

// --- The native functions: the text that the generator writes ---------------------------------

fn getOptions(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_method::<TestDictionaries>(this, args, context, 0, |cx, this, args, rval| {
        let argc = args.argc();
        let result: RootedTraceableBox<TestOptions> = this.GetOptions();

        (result).to_jsval(cx, rval);
        return true;
    })
}

fn setOptions(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_method::<TestDictionaries>(this, args, context, 1, |cx, this, args, rval| {
        let argc = args.argc();
        if argc < 1 {
            throw_type_error(
                cx,
                c"Not enough arguments to \"TestDictionaries.setOptions\".",
            );
            return false;
        }
        let arg0: RootedTraceableBox<TestOptions> =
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
        let result: () = this.SetOptions(&arg0);

        (result).to_jsval(cx, rval);
        return true;
    })
}

const MEMBERS: &[Member] = &[
    Member {
        name: "getOptions",
        length: 0,
        function: Function::Method(getOptions),
        attributes: Attributes::OPERATION,
        condition: None,
    },
    Member {
        name: "setOptions",
        length: 1,
        function: Function::Method(setOptions),
        attributes: Attributes::OPERATION,
        condition: None,
    },
];

// --- The page ------------------------------------------------------------------------------------

/// The page with an object of the interface as `dicts`.
fn with_the_interface(test: impl FnOnce(&mut Page<'_>) + Send + 'static) {
    with_page(|page| {
        let global = page.global_object();
        let (object, pointer) = page.in_the_realm(|realm| {
            let prototype = prototype_object(realm, &global, None, MEMBERS);
            set_world_prototype(realm, ID::TestDictionaries as u16, &prototype);
            let object = MaybeUnreflectedDom::from_box(Box::new(TestDictionaries {
                reflector_: Reflector::new(),
                options: DomRefCell::new(None),
            }))
            .into_root();
            let wrapper = wrap_object(&*object, realm);
            let pointer = object_to_pointer(realm, &wrapper);
            (object, pointer)
        });
        page.define_object("dicts", pointer);
        drop(object);
        test(page);
    });
}

// --- From script ---------------------------------------------------------------------------------

#[test]
fn the_members_are_read_ancestors_first_and_then_by_name() {
    with_the_interface(|page| {
        // Each member is read once, with `Get` (it may be a getter), in the order of WebIDL: the inherited
        // dictionary's members first, each dictionary's by name; a nested dictionary is read where its member is.
        page.check(
            "const read = [];
            const reading = (name, value) => ({ get() { read.push(name); return value; }, enumerable: true });
            const nested = Object.defineProperties({}, {
                name: reading('nested.name', 'inner'), enabled: reading('nested.enabled', false),
            });
            dicts.setOptions(Object.defineProperties({}, {
                ratio: reading('ratio', 2), nested: reading('nested', nested), name: reading('name', 'n'),
                extra: reading('extra', 1), enabled: reading('enabled', false), count: reading('count', 4),
                direction: reading('direction', 'ltr'),
            }));
            return read.join() ===
                'enabled,name,count,direction,extra,nested,nested.enabled,nested.name,ratio';",
        );
        // An inherited property is a member too.
        page.check(
            "dicts.setOptions(Object.create({ count: 9, name: 'inherited' }));
            const options = dicts.getOptions();
            return options.count === 9 && options.name === 'inherited';",
        );
    });
}

#[test]
fn a_missing_member_has_its_default_and_a_missing_required_member_is_a_type_error() {
    with_the_interface(|page| {
        page.check(
            "dicts.setOptions({ count: 1 });
            const options = dicts.getOptions();
            return options.count === 1 && options.enabled === true && options.name === '' &&
                options.ratio === 0.5 && options.direction === 'rtl' && options.extra === undefined &&
                !('nested' in options);",
        );
        // `undefined` given for a member is the same as the member missing.
        page.check(
            "dicts.setOptions({ count: 2, enabled: undefined, ratio: undefined, direction: undefined });
            const options = dicts.getOptions();
            return options.enabled === true && options.ratio === 0.5 && options.direction === 'rtl';",
        );
        for value in [
            "{}",
            "{ count: undefined }",
            "undefined",
            "null",
            "{ enabled: false }",
        ] {
            page.check(&format!(
                "try {{ dicts.setOptions({value}); }} catch (e) {{
                    return e instanceof TypeError && e.message === 'Missing required member \"count\".';
                }}
                return false;"
            ));
        }
        // The dictionary that the object kept is the last one that converted.
        page.check("return dicts.getOptions().count === 2;");
        // Too few arguments.
        page.check(
            "try { dicts.setOptions(); } catch (e) {
                return e instanceof TypeError && e.message === 'Not enough arguments to \"TestDictionaries.setOptions\".';
            }
            return false;",
        );
    });
}

#[test]
fn a_value_that_is_not_a_dictionary_or_a_member_that_does_not_convert_is_a_type_error() {
    with_the_interface(|page| {
        for value in ["5", "'text'", "true", "{ count: 1, nested: 5 }"] {
            page.check(&format!(
                "try {{ dicts.setOptions({value}); }} catch (e) {{
                    return e instanceof TypeError && e.message === 'Value is not an object.';
                }}
                return false;"
            ));
        }
        // A `double` member is restricted: not a finite number is a `TypeError`.
        assert!(page.throws("TypeError", "dicts.setOptions({ count: 1, ratio: NaN });"));
        // An enum member that is not one of the enum's values.
        page.check(
            "try { dicts.setOptions({ count: 1, direction: 'up' }); } catch (e) {
                return e instanceof TypeError &&
                    e.message === \"'up' is not a valid enum value for enumeration 'TestDirection'.\";
            }
            return false;",
        );
        // A getter that throws stops the conversion, and its exception is what script sees.
        page.check(
            "const read = [];
            try {
                dicts.setOptions({ get count() { read.push('count'); throw new RangeError('no count'); },
                    get name() { read.push('name'); return 'n'; } });
            } catch (e) {
                return e instanceof RangeError && e.message === 'no count' && read.join() === 'name,count';
            }
            return false;",
        );
    });
}

#[test]
fn a_dictionary_is_written_as_an_object_with_its_members() {
    with_the_interface(|page| {
        page.check(
            "dicts.setOptions({ count: 3, enabled: false, name: 'outer', ratio: 1.5, direction: 'ltr',
                nested: { name: 'inner' }, extra: 'anything' });
            const options = dicts.getOptions();
            return Object.getPrototypeOf(options) === Object.prototype &&
                Object.keys(options).join() === 'enabled,name,count,direction,extra,nested,ratio' &&
                options.count === 3 && options.enabled === false && options.name === 'outer' &&
                options.ratio === 1.5 && options.direction === 'ltr' && options.extra === 'anything' &&
                options.nested.name === 'inner' && options.nested.enabled === true &&
                Object.keys(options.nested).join() === 'enabled,name' &&
                dicts.getOptions() !== options;",
        );
        // The properties are plain data properties: writable, enumerable, configurable.
        page.check(
            "const d = Object.getOwnPropertyDescriptor(dicts.getOptions(), 'count');
            return d.writable && d.enumerable && d.configurable && d.value === 3;",
        );
    });
}

#[test]
fn a_member_of_type_any_is_kept_alive_by_the_dictionary_and_traced_with_it() {
    with_the_interface(|page| {
        // The same object comes back, through the dictionary that the DOM object keeps, across collections
        // (under `gc-stress` there is one at every allocation of the conversions).
        page.check(
            "const extra = { tag: 'kept' };
            dicts.setOptions({ count: 1, extra, nested: { name: 'x'.repeat(100) } });
            globalThis.kept = extra;
            return true;",
        );
        page.check("const extra = dicts.getOptions().extra; return extra === kept && extra.tag === 'kept';");
        // The object is kept by the dictionary alone: script drops its own reference.
        page.check("delete globalThis.kept; return true;");
        page.check(
            "for (let i = 0; i < 1000; i++) { ({ garbage: [i] }); }
            return dicts.getOptions().extra.tag === 'kept';",
        );
        // A cycle through the `any` member: the DOM object keeps its own wrapper through the dictionary. The
        // thread ends with no DOM object alive only if the collector reports the member (an unreported `Heap` is
        // a root, and would keep the cycle for ever).
        page.check("dicts.setOptions({ count: 1, extra: dicts }); return dicts.getOptions().extra === dicts;");
    });
}

#[test]
fn a_dictionary_kept_by_a_dom_object_that_is_freed_frees_what_it_holds() {
    with_page(|page| {
        let global = page.global_object();
        // A second object of the interface, kept only by script, holds a dictionary whose `any` member holds the
        // first object: when script lets go of the second, both go (the thread's end counts them).
        let (objects, pointers) = page.in_the_realm(|realm| {
            let prototype = prototype_object(realm, &global, None, MEMBERS);
            set_world_prototype(realm, ID::TestDictionaries as u16, &prototype);
            let objects = [
                MaybeUnreflectedDom::from_box(Box::new(TestDictionaries {
                    reflector_: Reflector::new(),
                    options: DomRefCell::new(None),
                }))
                .into_root(),
                MaybeUnreflectedDom::from_box(Box::new(TestDictionaries {
                    reflector_: Reflector::new(),
                    options: DomRefCell::new(None),
                }))
                .into_root(),
            ];
            let wrappers = [
                wrap_object(&*objects[0], realm),
                wrap_object(&*objects[1], realm),
            ];
            let pointers = [
                object_to_pointer(realm, &wrappers[0]),
                object_to_pointer(realm, &wrappers[1]),
            ];
            (objects, pointers)
        });
        page.define_object("first", pointers[0]);
        page.define_object("second", pointers[1]);
        drop(objects);
        page.check(
            "second.setOptions({ count: 2, extra: first });
            first.setOptions({ count: 1, extra: { name: 'leaf' } });
            return second.getOptions().extra.getOptions().extra.name === 'leaf';",
        );
        page.check("delete globalThis.first; delete globalThis.second; return true;");
    });
}
