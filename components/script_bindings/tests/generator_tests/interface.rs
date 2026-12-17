// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The first interface on Boa: native functions for the attributes and the operations of an interface, a table of
//! its members, and the prototype object that `js::dom::interface` makes from the table (issue 9 of
//! `docs/design/boa-swap/milestone-3.md`, decision D5).
//!
//! The interface is written by hand, in the text that the binding generator writes for each member (the goldens
//! under `codegen/tests/golden/boa/` are the record of that text, and the build of the whole crate on Boa compiles
//! it for the 589 files): a struct with `#[dom_struct]` that has the identity of the test build's
//! `TestMemberExtras`, a native function for each getter, setter and operation that goes through
//! `generic_getter`, `generic_setter` and `generic_method` of `boa/utils.rs`, and a table of `Member`s in the order
//! of SpiderMonkey's tables (the operations, then the attributes).
//!
//! ```webidl
//! interface TestMemberExtras {
//!   unrestricted double add(unrestricted double a, unrestricted double b);
//!   DOMString shout(DOMString text);
//!   TestMemberExtras? partnerOr(TestMemberExtras? other);
//!   USVString usvEcho(USVString text);
//!   ByteString byteEcho(ByteString bytes);
//!   DOMString emptyOnNull([LegacyNullToEmptyString] DOMString text);
//!   readonly attribute unsigned long id;
//!   attribute unrestricted double number;
//!   attribute boolean flag;
//!   attribute DOMString label;
//!   attribute TestMemberExtras? partner;
//! };
//! ```
//!
//! Every test runs on a thread of its own that ends in order and fails if a DOM object is still alive, with or
//! without `gc-stress`.

#![allow(non_snake_case, unused_variables, clippy::let_unit_value)]

use std::panic::{AssertUnwindSafe, catch_unwind};

use dom_struct::dom_struct;
use js::conversions::{ConversionResult, FromJSValConvertible, ToJSValConvertible};
use js::dom::interface::{
    Attributes, Context, Function, JsResult, JsValue, Member, prototype_object,
};
use js::dom::{set_world_prototype, wrap_object};
use js::error::throw_type_error;
use js::interop::object_to_pointer;
use script_bindings::cell::DomRefCell;
use script_bindings::conversions::{StringificationBehavior, root_from_handlevalue};
use script_bindings::dom::MutNullableDom;
use script_bindings::domstring::DOMString;
use script_bindings::root::{DomRoot, MaybeUnreflectedDom};
use script_bindings::str::{ByteString, USVString};
use script_bindings::utils::{generic_getter, generic_method, generic_setter};

use crate::harness::Page;
use crate::{ID, Reflector, with_page};

// --- The interface -------------------------------------------------------------------------------

/// The DOM struct: what `script` writes for an interface, with the state that the members read and write. It has
/// the identity of the test build's `TestMemberExtras`, which is what the generated `ConcreteInheritTypes.rs`
/// writes for the interface of that name (a struct of this file is a different type with the same prototype id).
#[dom_struct]
struct TestMemberExtras {
    reflector_: Reflector,
    id: u32,
    number: DomRefCell<f64>,
    flag: DomRefCell<bool>,
    label: DomRefCell<String>,
    partner: MutNullableDom<TestMemberExtras>,
}

script_bindings::bridge!(unsafe TestMemberExtras);

impl TestMemberExtras {
    fn new(id: u32) -> DomRoot<TestMemberExtras> {
        MaybeUnreflectedDom::from_box(Box::new(TestMemberExtras {
            reflector_: Reflector::new(),
            id,
            number: DomRefCell::new(0.0),
            flag: DomRefCell::new(false),
            label: DomRefCell::new(String::new()),
            partner: MutNullableDom::new(None),
        }))
        .into_root()
    }
}

/// What the `…Methods` trait of the generated bindings is: the methods that the native functions call.
impl TestMemberExtras {
    fn Add(&self, a: f64, b: f64) -> f64 {
        a + b
    }

    fn Shout(&self, text: DOMString) -> DOMString {
        DOMString::from(text.to_string().to_uppercase())
    }

    fn PartnerOr(&self, other: Option<&TestMemberExtras>) -> Option<DomRoot<TestMemberExtras>> {
        self.partner.get().or_else(|| other.map(DomRoot::from_ref))
    }

    fn UsvEcho(&self, text: USVString) -> USVString {
        text
    }

    fn ByteEcho(&self, bytes: ByteString) -> ByteString {
        bytes
    }

    fn EmptyOnNull(&self, text: DOMString) -> DOMString {
        text
    }

    fn Explode(&self) {
        panic!("the method panicked");
    }

    fn Id(&self) -> u32 {
        self.id
    }

    fn Number(&self) -> f64 {
        *self.number.borrow()
    }

    fn SetNumber(&self, value: f64) {
        *self.number.borrow_mut() = value;
    }

    fn Flag(&self) -> bool {
        *self.flag.borrow()
    }

    fn SetFlag(&self, value: bool) {
        *self.flag.borrow_mut() = value;
    }

    fn Label(&self) -> DOMString {
        DOMString::from(self.label.borrow().clone())
    }

    fn SetLabel(&self, value: DOMString) {
        *self.label.borrow_mut() = value.to_string();
    }

    fn GetPartner(&self) -> Option<DomRoot<TestMemberExtras>> {
        self.partner.get()
    }

    fn SetPartner(&self, value: Option<&TestMemberExtras>) {
        self.partner.set(value);
    }
}

// --- The native functions: the text that the generator writes ---------------------------------

/// The signature of every entry point that the generator writes (`NativeFunctionPointer`), with the names of the
/// parameters given at the use, so that the body is the generated text.
macro_rules! entry_point {
    ($name:ident, |$this:ident, $args:ident, $context:ident| $body:block) => {
        fn $name($this: &JsValue, $args: &[JsValue], $context: &mut Context) -> JsResult<JsValue> {
            $body
        }
    };
}

entry_point!(add, |this, args, context| {
    generic_method::<TestMemberExtras>(this, args, context, 2, |cx, this, args, rval| {
        let argc = args.argc();
        if argc < 2 {
            throw_type_error(cx, c"Not enough arguments to \"TestMemberExtras.add\".");
            return false;
        }
        let arg0: f64 = match FromJSValConvertible::from_jsval(cx, args.get(0), ()) {
            Ok(ConversionResult::Success(value)) => value,
            Ok(ConversionResult::Failure(error)) => {
                throw_type_error(cx, error.as_ref());
                return false;
            },
            _ => return false,
        };
        let arg1: f64 = match FromJSValConvertible::from_jsval(cx, args.get(1), ()) {
            Ok(ConversionResult::Success(value)) => value,
            Ok(ConversionResult::Failure(error)) => {
                throw_type_error(cx, error.as_ref());
                return false;
            },
            _ => return false,
        };
        let result: f64 = this.Add(arg0, arg1);

        (result).to_jsval(cx, rval);
        true
    })
});

entry_point!(shout, |this, args, context| {
    generic_method::<TestMemberExtras>(this, args, context, 1, |cx, this, args, rval| {
        let argc = args.argc();
        if argc < 1 {
            throw_type_error(cx, c"Not enough arguments to \"TestMemberExtras.shout\".");
            return false;
        }
        let arg0: DOMString = match FromJSValConvertible::from_jsval(
            cx,
            args.get(0),
            StringificationBehavior::Default,
        ) {
            Ok(ConversionResult::Success(value)) => value,
            Ok(ConversionResult::Failure(error)) => {
                throw_type_error(cx, error.as_ref());
                return false;
            },
            _ => return false,
        };
        let result: DOMString = this.Shout(arg0);

        (result).to_jsval(cx, rval);
        true
    })
});

entry_point!(partnerOr, |this, args, context| {
    generic_method::<TestMemberExtras>(this, args, context, 1, |cx, this, args, rval| {
        let argc = args.argc();
        if argc < 1 {
            throw_type_error(
                cx,
                c"Not enough arguments to \"TestMemberExtras.partnerOr\".",
            );
            return false;
        }
        let arg0: Option<DomRoot<TestMemberExtras>> = if args.get(0).get().is_object() {
            Some(match root_from_handlevalue(cx, args.get(0)) {
                Ok(val) => val,
                Err(()) => {
                    throw_type_error(cx, c"value does not implement interface TestMemberExtras.");
                    return false;
                },
            })
        } else if args.get(0).get().is_null_or_undefined() {
            None
        } else {
            throw_type_error(cx, c"Value is not an object.");
            return false;
        };
        let result: Option<DomRoot<TestMemberExtras>> = this.PartnerOr(arg0.as_deref());

        (result).to_jsval(cx, rval);
        true
    })
});

entry_point!(usvEcho, |this, args, context| {
    generic_method::<TestMemberExtras>(this, args, context, 1, |cx, this, args, rval| {
        let argc = args.argc();
        if argc < 1 {
            throw_type_error(cx, c"Not enough arguments to \"TestMemberExtras.usvEcho\".");
            return false;
        }
        let arg0: USVString = match FromJSValConvertible::from_jsval(cx, args.get(0), ()) {
            Ok(ConversionResult::Success(value)) => value,
            Ok(ConversionResult::Failure(error)) => {
                throw_type_error(cx, error.as_ref());
                return false;
            },
            _ => return false,
        };
        let result: USVString = this.UsvEcho(arg0);

        (result).to_jsval(cx, rval);
        true
    })
});

entry_point!(byteEcho, |this, args, context| {
    generic_method::<TestMemberExtras>(this, args, context, 1, |cx, this, args, rval| {
        let argc = args.argc();
        if argc < 1 {
            throw_type_error(
                cx,
                c"Not enough arguments to \"TestMemberExtras.byteEcho\".",
            );
            return false;
        }
        let arg0: ByteString = match FromJSValConvertible::from_jsval(cx, args.get(0), ()) {
            Ok(ConversionResult::Success(value)) => value,
            Ok(ConversionResult::Failure(error)) => {
                throw_type_error(cx, error.as_ref());
                return false;
            },
            _ => return false,
        };
        let result: ByteString = this.ByteEcho(arg0);

        (result).to_jsval(cx, rval);
        true
    })
});

entry_point!(emptyOnNull, |this, args, context| {
    generic_method::<TestMemberExtras>(this, args, context, 1, |cx, this, args, rval| {
        let argc = args.argc();
        if argc < 1 {
            throw_type_error(
                cx,
                c"Not enough arguments to \"TestMemberExtras.emptyOnNull\".",
            );
            return false;
        }
        let arg0: DOMString =
            match FromJSValConvertible::from_jsval(cx, args.get(0), StringificationBehavior::Empty)
            {
                Ok(ConversionResult::Success(value)) => value,
                Ok(ConversionResult::Failure(error)) => {
                    throw_type_error(cx, error.as_ref());
                    return false;
                },
                _ => return false,
            };
        let result: DOMString = this.EmptyOnNull(arg0);

        (result).to_jsval(cx, rval);
        true
    })
});

entry_point!(explode, |this, args, context| {
    generic_method::<TestMemberExtras>(this, args, context, 0, |cx, this, _args, rval| {
        let result: () = this.Explode();

        (result).to_jsval(cx, rval);
        true
    })
});

entry_point!(note, |this, args, context| {
    generic_method::<TestMemberExtras>(this, args, context, 0, |cx, _this, _args, rval| {
        NOTES.with(|notes| notes.set(notes.get() + 1));
        ().to_jsval(cx, rval);
        true
    })
});

std::thread_local! {
    /// How many times the script called `note()`: what shows that a `catch` or a `finally` ran.
    static NOTES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

entry_point!(get_id, |this, args, context| {
    generic_getter::<TestMemberExtras>(this, args, context, |cx, this, rval| {
        let result: u32 = this.Id();

        (result).to_jsval(cx, rval);
        true
    })
});

entry_point!(get_number, |this, args, context| {
    generic_getter::<TestMemberExtras>(this, args, context, |cx, this, rval| {
        let result: f64 = this.Number();

        (result).to_jsval(cx, rval);
        true
    })
});

entry_point!(set_number, |this, args, context| {
    generic_setter::<TestMemberExtras>(this, args, context, |cx, this, args| {
        let arg0: f64 = match FromJSValConvertible::from_jsval(cx, args.get(0), ()) {
            Ok(ConversionResult::Success(value)) => value,
            Ok(ConversionResult::Failure(error)) => {
                throw_type_error(cx, error.as_ref());
                return false;
            },
            _ => return false,
        };
        let result: () = this.SetNumber(arg0);

        true
    })
});

entry_point!(get_flag, |this, args, context| {
    generic_getter::<TestMemberExtras>(this, args, context, |cx, this, rval| {
        let result: bool = this.Flag();

        (result).to_jsval(cx, rval);
        true
    })
});

entry_point!(set_flag, |this, args, context| {
    generic_setter::<TestMemberExtras>(this, args, context, |cx, this, args| {
        let arg0: bool = match FromJSValConvertible::from_jsval(cx, args.get(0), ()) {
            Ok(ConversionResult::Success(value)) => value,
            Ok(ConversionResult::Failure(error)) => {
                throw_type_error(cx, error.as_ref());
                return false;
            },
            _ => return false,
        };
        let result: () = this.SetFlag(arg0);

        true
    })
});

entry_point!(get_label, |this, args, context| {
    generic_getter::<TestMemberExtras>(this, args, context, |cx, this, rval| {
        let result: DOMString = this.Label();

        (result).to_jsval(cx, rval);
        true
    })
});

entry_point!(set_label, |this, args, context| {
    generic_setter::<TestMemberExtras>(this, args, context, |cx, this, args| {
        let arg0: DOMString = match FromJSValConvertible::from_jsval(
            cx,
            args.get(0),
            StringificationBehavior::Default,
        ) {
            Ok(ConversionResult::Success(value)) => value,
            Ok(ConversionResult::Failure(error)) => {
                throw_type_error(cx, error.as_ref());
                return false;
            },
            _ => return false,
        };
        let result: () = this.SetLabel(arg0);

        true
    })
});

entry_point!(get_partner, |this, args, context| {
    generic_getter::<TestMemberExtras>(this, args, context, |cx, this, rval| {
        let result: Option<DomRoot<TestMemberExtras>> = this.GetPartner();

        (result).to_jsval(cx, rval);
        true
    })
});

entry_point!(set_partner, |this, args, context| {
    generic_setter::<TestMemberExtras>(this, args, context, |cx, this, args| {
        let arg0: Option<DomRoot<TestMemberExtras>> = if args.get(0).get().is_object() {
            Some(match root_from_handlevalue(cx, args.get(0)) {
                Ok(val) => val,
                Err(()) => {
                    throw_type_error(cx, c"value does not implement interface TestMemberExtras.");
                    return false;
                },
            })
        } else if args.get(0).get().is_null_or_undefined() {
            None
        } else {
            throw_type_error(cx, c"Value is not an object.");
            return false;
        };
        let result: () = this.SetPartner(arg0.as_deref());

        true
    })
});

const fn operation(
    name: &'static str,
    length: u32,
    function: js::dom::interface::NativeFn,
) -> Member {
    Member {
        name,
        length,
        function: Function::Method(function),
        attributes: Attributes::OPERATION,
        condition: None,
    }
}

const fn attribute(
    name: &'static str,
    getter: js::dom::interface::NativeFn,
    setter: Option<js::dom::interface::NativeFn>,
) -> Member {
    Member {
        name,
        length: 0,
        function: Function::Accessor { getter, setter },
        attributes: Attributes::ATTRIBUTE,
        condition: None,
    }
}

/// The table, in the order of SpiderMonkey's: the operations, then the attributes.
const MEMBERS: &[Member] = &[
    operation("add", 2, add),
    operation("shout", 1, shout),
    operation("partnerOr", 1, partnerOr),
    operation("usvEcho", 1, usvEcho),
    operation("byteEcho", 1, byteEcho),
    operation("emptyOnNull", 1, emptyOnNull),
    attribute("id", get_id, None),
    attribute("number", get_number, Some(set_number)),
    attribute("flag", get_flag, Some(set_flag)),
    attribute("label", get_label, Some(set_label)),
    attribute("partner", get_partner, Some(set_partner)),
];

// --- The page ------------------------------------------------------------------------------------

/// Makes the prototype object of the interface from `members` in the page's world, a wrapper of a new object of
/// the interface as `global.object` and one of another as `global.other`, and the prototype as `global.proto`.
fn page_with_the_interface(page: &mut Page<'_>, members: &[Member]) {
    // The objects stay alive here (the prototype by the world's table, the others by their roots) until each is
    // a property of the global.
    let global = page.global_object();
    let (first, second, objects) = page.in_the_realm(|realm| {
        let prototype = prototype_object(realm, &global, None, members);
        set_world_prototype(realm, ID::TestMemberExtras as u16, &prototype);
        let first = TestMemberExtras::new(1);
        let second = TestMemberExtras::new(2);
        let first_wrapper = wrap_object(&*first, realm);
        let second_wrapper = wrap_object(&*second, realm);
        let objects = [
            ("proto", object_to_pointer(realm, &prototype)),
            ("object", object_to_pointer(realm, &first_wrapper)),
            ("other", object_to_pointer(realm, &second_wrapper)),
        ];
        (first, second, objects)
    });
    for (name, object) in objects {
        page.define_object(name, object);
    }
    drop((first, second));
}

fn with_the_interface(test: impl FnOnce(&mut Page<'_>) + Send + 'static) {
    with_page(|page| {
        page_with_the_interface(page, MEMBERS);
        test(page);
    });
}

#[test]
fn the_table_makes_the_properties_in_the_order_of_the_table() {
    with_the_interface(|page| {
        page.check(
            "return Object.getOwnPropertyNames(proto).join() ===
                'add,shout,partnerOr,usvEcho,byteEcho,emptyOnNull,id,number,flag,label,partner';",
        );
        // Each is an own property of the prototype object, not of the instances.
        page.check(
            "return Object.getOwnPropertyNames(object).length === 0 &&
                Object.getPrototypeOf(object) === proto && Object.getPrototypeOf(other) === proto;",
        );
    });
}

#[test]
fn the_properties_have_the_descriptors_of_webidl() {
    with_the_interface(|page| {
        // An operation: a writable, enumerable, configurable data property whose function has the name of the
        // operation and the number of its required arguments as its length.
        page.check(
            "for (const [name, length] of [['add', 2], ['shout', 1], ['partnerOr', 1], ['usvEcho', 1],
                ['byteEcho', 1], ['emptyOnNull', 1]]) {
                const d = Object.getOwnPropertyDescriptor(proto, name);
                if (!(d.writable && d.enumerable && d.configurable && typeof d.value === 'function')) return false;
                if (d.value.name !== name || d.value.length !== length) return false;
            }
            return true;",
        );
        // An attribute: an enumerable, configurable accessor whose getter is `get x` of length 0 and whose setter,
        // if there is one, is `set x` of length 1. A readonly attribute has no setter.
        page.check(
            "for (const name of ['id', 'number', 'flag', 'label', 'partner']) {
                const d = Object.getOwnPropertyDescriptor(proto, name);
                if (!(d.enumerable && d.configurable && 'get' in d)) return false;
                if (d.get.name !== 'get ' + name || d.get.length !== 0) return false;
                if (name === 'id') {
                    if (d.set !== undefined) return false;
                } else if (d.set.name !== 'set ' + name || d.set.length !== 1) {
                    return false;
                }
            }
            return true;",
        );
    });
}

#[test]
fn a_getter_or_a_method_on_the_wrong_this_is_a_type_error() {
    with_the_interface(|page| {
        // Another kind of object, a primitive, `undefined` and `null`, and an object of the interface whose
        // prototype is another: none of them is a `TestMemberExtras`.
        for this in [
            "{}",
            "5",
            "undefined",
            "null",
            "'text'",
            "proto",
            "Object.create(object)",
        ] {
            for member in ["id", "number", "flag", "label", "partner"] {
                assert!(
                    page.throws(
                        "TypeError",
                        &format!(
                            "Object.getOwnPropertyDescriptor(proto, '{member}').get.call({this});"
                        )
                    ),
                    "the getter of {member} on {this}"
                );
            }
            for member in ["number", "flag", "label", "partner"] {
                assert!(
                    page.throws(
                        "TypeError",
                        &format!(
                            "Object.getOwnPropertyDescriptor(proto, '{member}').set.call({this}, null);"
                        )
                    ),
                    "the setter of {member} on {this}"
                );
            }
            for method in [
                "add",
                "shout",
                "partnerOr",
                "usvEcho",
                "byteEcho",
                "emptyOnNull",
            ] {
                assert!(
                    page.throws("TypeError", &format!("proto.{method}.call({this}, 1, 2);")),
                    "{method} on {this}"
                );
            }
        }
        // The check is the same as `generic_getter` makes: an object that is one passes, and says its own.
        page.check(
            "return proto.add.call(object, 1, 2) === 3 && object.id === 1 && other.id === 2;",
        );
    });
}

#[test]
fn a_result_of_each_type() {
    with_the_interface(|page| {
        // A number, from two number arguments: the converters of the arguments are the shared ones.
        assert_eq!(page.eval_number("object.add(1.5, 2)"), 3.5);
        page.check("return object.add('4', true) === 5 && Number.isNaN(object.add(undefined, 1));");
        // An unsigned long.
        assert_eq!(page.eval_number("other.id"), 2.0);
        // A boolean.
        page.check("return object.flag === false;");
        // A string, from a string argument and from one that is converted.
        page.check("return object.shout('quiet') === 'QUIET' && object.shout(12) === '12' && object.label === '';");
        // A string with a character that is not Latin-1, and one with a lone surrogate (U+FFFD in the Rust string).
        page.check("return object.shout('žluťoučký') === 'ŽLUŤOUČKÝ' && object.shout('a\\ud800') === 'A\\ufffd';");
        // An interface, nullable: `null`, and the object that the wrapper stands for.
        page.check("return object.partner === null;");
        page.check("return object.partnerOr(other) === other && object.partnerOr(null) === null;");
    });
}

#[test]
fn the_string_types_other_than_domstring_convert_as_webidl_says() {
    with_the_interface(|page| {
        // `USVString`: a string as it is, a lone surrogate (either half) as U+FFFD, a pair kept whole, and any
        // other value converted as `ToString` does.
        page.check(
            "return object.usvEcho('žluťoučký') === 'žluťoučký' && object.usvEcho('') === '' &&
                object.usvEcho('a\\ud800b') === 'a\\ufffdb' && object.usvEcho('a\\udc00b') === 'a\\ufffdb' &&
                object.usvEcho('\\ud83d\\ude00') === '\\ud83d\\ude00' && object.usvEcho(12) === '12' &&
                object.usvEcho(null) === 'null';",
        );
        assert!(page.throws("TypeError", "object.usvEcho(Symbol('s'));"));

        // `ByteString`, both ways: a byte above 0x7F goes in as the code unit of that value and comes out as the
        // same byte, and 0xFF is the last that is allowed.
        page.check(
            "return object.byteEcho('\\xe9') === '\\xe9' && object.byteEcho('\\xe9').charCodeAt(0) === 0xe9 &&
                object.byteEcho('\\xff') === '\\xff' && object.byteEcho('\\x00\\x7f\\x80') === '\\x00\\x7f\\x80' &&
                object.byteEcho('') === '' && object.byteEcho(12) === '12';",
        );
        // A code unit above 0xFF is not a byte, and neither is a lone surrogate: a `TypeError` with the message
        // that SpiderMonkey's converter has, and no result.
        for source in [
            "'\\u0100'",
            "'ab\\u20ac'",
            "'\\ud800'",
            "'\\udc00'",
            "'\\ud83d\\ude00'",
        ] {
            assert!(
                page.throws("TypeError", &format!("object.byteEcho({source});")),
                "byteEcho({source})"
            );
            page.check(&format!(
                "try {{ object.byteEcho({source}); }} catch (error) {{
                    return error instanceof TypeError && error.message === 'Invalid ByteString';
                }}
                return false;"
            ));
        }
        assert!(page.throws("TypeError", "object.byteEcho(Symbol('s'));"));

        // `[LegacyNullToEmptyString]` (`StringificationBehavior::Empty`): `null` is the empty string, and only
        // `null`; the default converts it as `ToString` does.
        page.check(
            "return object.emptyOnNull(null) === '' && object.emptyOnNull(undefined) === 'undefined' &&
                object.emptyOnNull('text') === 'text' && object.emptyOnNull(0) === '0' &&
                object.emptyOnNull(false) === 'false';",
        );
        page.check("return object.shout(null) === 'NULL' && object.label === '';");
        assert!(page.throws("TypeError", "object.emptyOnNull(Symbol('s'));"));
    });
}

#[test]
fn an_attribute_written_is_read_back() {
    with_the_interface(|page| {
        page.check(
            "object.number = 4.25;
            object.flag = true;
            object.label = 'written';
            object.partner = other;
            return object.number === 4.25 && object.flag === true && object.label === 'written' &&
                object.partner === other && other.number === 0 && other.flag === false && other.label === '';",
        );
        // Conversions on the way in: a number from a string, a boolean from any value, a string from a number.
        page.check(
            "object.number = '7';
            object.flag = 'yes';
            object.label = 12;
            object.partner = undefined;
            return object.number === 7 && object.flag === true && object.label === '12' && object.partner === null;",
        );
        // A setter has no result, and the assignment's own value is the right-hand side.
        page.check("return (object.number = 1) === 1;");
        // The two objects are two: the attribute is on each of them.
        page.check("object.partner = other; other.partner = object; return object.partner.partner === object;");
        page.check("object.partner = null; other.partner = null; return true;");
    });
}

#[test]
fn what_cannot_be_converted_is_a_type_error_and_nothing_is_written() {
    with_the_interface(|page| {
        // Too few arguments (SpiderMonkey's text: `Not enough arguments to "TestMemberExtras.add".`).
        assert!(page.throws("TypeError", "object.add(1);"));
        assert!(page.throws("TypeError", "object.shout();"));
        page.check(
            "try { object.add(1); } catch (error) {
                return error.message === 'Not enough arguments to \"TestMemberExtras.add\".';
            }
            return false;",
        );
        // An object that is not of the interface, and a value that is not an object.
        assert!(page.throws("TypeError", "object.partner = {};"));
        assert!(page.throws("TypeError", "object.partner = 5;"));
        assert!(page.throws("TypeError", "object.partnerOr('text');"));
        assert!(page.throws("TypeError", "object.partnerOr(proto);"));
        // A symbol has no string, and so no `DOMString`; the setter did not write.
        assert!(page.throws("TypeError", "object.label = Symbol('s');"));
        assert!(page.throws("TypeError", "object.shout(Symbol('s'));"));
        page.check("return object.partner === null && object.label === '';");
        // Converting an argument runs script, which can throw anything: it is what script sees.
        page.check(
            "try { object.label = { toString() { throw new RangeError('from toString'); } }; }
            catch (error) { return error instanceof RangeError && error.message === 'from toString'; }
            return false;",
        );
    });
}

#[test]
fn a_panic_in_a_method_stops_the_script_and_resumes_on_the_rust_side() {
    with_page(|page| {
        let mut members = MEMBERS.to_vec();
        members.push(operation("explode", 0, explode));
        members.push(operation("note", 0, note));
        page_with_the_interface(page, &members);
        // An operation with no result gives `undefined`.
        page.check("return object.note() === undefined;");
        NOTES.with(|notes| notes.set(0));

        // The panic does not unwind into the engine, and script cannot catch it: neither the `catch` nor the
        // `finally` runs, and the statements after the call do not.
        let outcome = catch_unwind(AssertUnwindSafe(|| {
            page.eval_number(
                "try { object.explode(); object.note(); } catch (error) { object.note(); } finally { object.note(); }
                object.note(); 1",
            )
        }));
        let payload = outcome.expect_err("the panic comes out of evaluate_script");
        let message = payload
            .downcast_ref::<&str>()
            .map(|message| (*message).to_owned())
            .or_else(|| payload.downcast_ref::<String>().cloned())
            .expect("a message");
        assert_eq!(message, "the method panicked");
        assert_eq!(
            NOTES.with(std::cell::Cell::get),
            0,
            "script ran after the panic"
        );
        // Nothing is left pending on the thread: the next script runs, and sees the objects as they were.
        assert_eq!(page.eval_number("object.add(2, 3)"), 5.0);
    });
}
