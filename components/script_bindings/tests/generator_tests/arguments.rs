// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Errors, overloads, optional arguments and enums on Boa (issue 12 of `docs/design/boa-swap/milestone-3.md`).
//!
//! Three interfaces of the test set, written by hand in the text that the Boa back end writes for them (the
//! goldens `codegen/tests/golden/boa/Bindings/TestArgumentsBinding.rs`, `TestOverloadsBinding.rs` and
//! `TestEnumsBinding.rs` are the record of that text): each entry point is the generated one with `D::X` written
//! `X`, and with the two lines of a `[Throws]` member that name `D` (`D::GlobalScope::from_current_realm` and
//! `<D as DomHelpers<D>>::throw_dom_exception`) written as the call of [`throw_dom_exception`], which is what the
//! test build's `DomHelpers` does (the test build has no `DomTypes` on Boa before issue 21). The enum
//! `TestDirection` and its conversions are the generated ones: the crate compiles them with the set.
//!
//! ```webidl
//! interface TestArguments {
//!   [Throws] undefined fail(DOMString kind);            // with `cx` (`Bindings.conf`)
//!   [Throws] attribute long limit;
//!   long sum(long first, long... rest);
//!   DOMString greet(optional DOMString name);
//!   long scale(long value, optional long factor = 2, optional boolean negate = false);
//!   octet clamped([Clamp] octet value);
//!   long enforced([EnforceRange] long value);
//! };
//! interface TestOverloads {
//!   undefined send();
//!   undefined send(Node node);
//!   undefined send(DOMString data, optional boolean flag = false);
//!   undefined send(long width, long height);
//! };
//! enum TestDirection { "ltr", "rtl", "auto" };
//! interface TestEnums {
//!   attribute TestDirection direction;
//!   TestDirection resolve(optional TestDirection hint = "auto");
//! };
//! ```
//!
//! Every test runs on a thread of its own that ends in order and fails if a DOM object is still alive, with or
//! without `gc-stress`.

#![allow(
    non_snake_case,
    unused_variables,
    clippy::let_unit_value,
    clippy::needless_return,
    clippy::unnecessary_cast
)]

use std::cell::RefCell;
use std::cmp;
use std::ffi::CString;

use dom_struct::dom_struct;
use js::context::JSContext;
use js::conversions::{
    ConversionBehavior, ConversionResult, FromJSValConvertible, ToJSValConvertible,
};
use js::dom::interface::{
    Attributes, Context, Function, JsResult, JsValue, Member, NativeFn, prototype_object,
};
use js::dom::{ContextAccess, set_world_prototype, wrap_object};
use js::error::throw_type_error;
use js::interop::object_to_pointer;
use js::jsapi::ExceptionStackBehavior;
use js::jsval::{ObjectValue, UndefinedValue};
use js::rooted;
use js::rust::MutableHandleValue;
use script_bindings::cell::DomRefCell;
use script_bindings::codegen::GenericBindings::TestEnumsBinding::TestDirection;
use script_bindings::conversions::{StringificationBehavior, root_from_handlevalue};
use script_bindings::domstring::DOMString;
use script_bindings::error::{Error, ErrorResult, Fallible, throw_error};
use script_bindings::js::{JS_SetPendingException, JS_SetProperty};
use script_bindings::root::{DomRoot, MaybeUnreflectedDom};
use script_bindings::utils::{generic_getter, generic_method, generic_setter};

use crate::dom::types::{Element, Node};
use crate::harness::Page;
use crate::{ID, Reflector, with_page};

// --- What the test build's `DomHelpers::throw_dom_exception` does -----------------------------------------------

/// The test build's `DomHelpers::throw_dom_exception`: `script_bindings::error::throw_error` with a
/// `DOMException` of its own (an object with the `name` and the `message` of the error), as `script` gives it its
/// `DOMException`. The global is not needed for that object, so it is not asked for. `promises.rs` uses it too.
pub(crate) fn throw_dom_exception(cx: &mut JSContext, error: Error) {
    throw_error(cx, error, test_dom_exception);
}

fn test_dom_exception(cx: &mut JSContext, error: Error, mut rval: MutableHandleValue) {
    let (name, message) = match error {
        Error::NotFound(message) => ("NotFoundError", message),
        Error::InvalidState(message) => ("InvalidStateError", message),
        Error::Syntax(message) => ("SyntaxError", message),
        error => unreachable!("the test makes no {error:?}"),
    };
    let global = cx.boa_context().global_object();
    let made = prototype_object(cx, &global, None, &[]);
    rooted!(&in(cx) let object = object_to_pointer(cx, &made));
    for (key, value) in [
        (c"name", name.to_owned()),
        (c"message", message.unwrap_or_default()),
    ] {
        rooted!(&in(cx) let mut text = UndefinedValue());
        value.to_jsval(cx, text.handle_mut());
        assert!(JS_SetProperty(cx, object.handle(), key, text.handle()));
    }
    rval.set(ObjectValue(object.get()));
}

// --- The interfaces ------------------------------------------------------------------------------

#[dom_struct]
struct TestArguments {
    reflector_: Reflector,
    limit: DomRefCell<i32>,
}

script_bindings::bridge!(unsafe TestArguments);

#[dom_struct]
struct TestOverloads {
    reflector_: Reflector,
}

script_bindings::bridge!(unsafe TestOverloads);

#[dom_struct]
struct TestEnums {
    reflector_: Reflector,
    direction: DomRefCell<String>,
}

script_bindings::bridge!(unsafe TestEnums);

/// What the `…Methods` traits are: the methods that the native functions call.
impl TestArguments {
    fn Fail(&self, cx: &mut JSContext, kind: DOMString) -> Fallible<()> {
        match &*kind.to_string() {
            "type" => Err(Error::Type(c"a type error".to_owned())),
            "range" => Err(Error::Range(c"a range error".to_owned())),
            "notfound" => Err(Error::NotFound(Some("nothing here".to_owned()))),
            "syntax" => Err(Error::Syntax(Some("a syntax error".to_owned()))),
            // An exception that is pending already: what a method that ran script which threw returns.
            "pending" => {
                rooted!(&in(cx) let mut thrown = UndefinedValue());
                "pending before the method returned".to_jsval(cx, thrown.handle_mut());
                JS_SetPendingException(cx, thrown.handle(), ExceptionStackBehavior::Capture);
                Err(Error::JSFailed)
            },
            _ => Ok(()),
        }
    }

    fn GetLimit(&self) -> Fallible<i32> {
        match *self.limit.borrow() {
            0 => Err(Error::InvalidState(Some("no limit yet".to_owned()))),
            limit => Ok(limit),
        }
    }

    fn SetLimit(&self, value: i32) -> ErrorResult {
        if value < 0 {
            return Err(Error::Range(
                CString::new(format!("{value} is negative")).expect("no nul"),
            ));
        }
        *self.limit.borrow_mut() = value;
        Ok(())
    }

    fn Sum(&self, first: i32, rest: Vec<i32>) -> i32 {
        first + rest.iter().sum::<i32>()
    }

    fn Greet(&self, name: Option<DOMString>) -> DOMString {
        match name {
            Some(name) => DOMString::from(format!("hello, {name}")),
            None => DOMString::from("hello, stranger"),
        }
    }

    fn Scale(&self, value: i32, factor: i32, negate: bool) -> i32 {
        if negate {
            -value * factor
        } else {
            value * factor
        }
    }

    fn Clamped(&self, value: u8) -> u8 {
        value
    }

    fn Enforced(&self, value: i32) -> i32 {
        value
    }
}

std::thread_local! {
    /// The overloads of `send` that were called, with their arguments.
    static SENT: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

fn sent(call: String) {
    SENT.with(|sent| sent.borrow_mut().push(call));
}

/// The calls of `send` since the last time this was asked.
fn take_sent() -> Vec<String> {
    SENT.with(|sent| std::mem::take(&mut *sent.borrow_mut()))
}

impl TestOverloads {
    fn Send(&self) {
        sent("send()".to_owned());
    }

    fn Send_(&self, node: &Node) {
        let id = script_bindings::reflector::DomObject::reflector(node).proto_id();
        sent(format!("send(Node of id {id})"));
    }

    fn Send__(&self, data: DOMString, flag: bool) {
        sent(format!("send({:?}, {flag})", data.to_string()));
    }

    // `CGMethodCall` never calls it (see `an_overload_is_chosen_by_the_number_of_arguments_and_then_by_their_types`).
    #[allow(dead_code)]
    fn Send___(&self, width: i32, height: i32) {
        sent(format!("send({width}, {height})"));
    }
}

impl TestEnums {
    fn Direction(&self) -> TestDirection {
        self.direction
            .borrow()
            .parse()
            .expect("a value of the enum")
    }

    fn SetDirection(&self, value: TestDirection) {
        *self.direction.borrow_mut() = value.as_str().to_owned();
    }

    fn Resolve(&self, hint: TestDirection) -> TestDirection {
        match hint {
            TestDirection::Auto => self.Direction(),
            hint => hint,
        }
    }
}

// --- The native functions: the text that the generator writes ---------------------------------

fn fail(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_method::<TestArguments>(this, args, context, 1, |cx, this, args, rval| {
        let argc = args.argc();
        if argc < 1 {
            throw_type_error(cx, c"Not enough arguments to \"TestArguments.fail\".");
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
            _ => {
                return false;
            },
        };
        let result: Result<(), Error> = this.Fail(cx, arg0);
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

fn sum(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_method::<TestArguments>(this, args, context, args.len(), |cx, this, args, rval| {
        let argc = args.argc();
        if argc < 1 {
            throw_type_error(cx, c"Not enough arguments to \"TestArguments.sum\".");
            return false;
        }
        let arg0: i32 =
            match FromJSValConvertible::from_jsval(cx, args.get(0), ConversionBehavior::Default) {
                Ok(ConversionResult::Success(value)) => value,
                Ok(ConversionResult::Failure(error)) => {
                    throw_type_error(cx, error.as_ref());
                    return false;
                },
                _ => {
                    return false;
                },
            };

        let mut arg1 = vec![];
        if argc > 1 {
            arg1.reserve(argc as usize - 1);
            for variadicArg in 1..argc {
                let slot: i32 = match FromJSValConvertible::from_jsval(
                    cx,
                    args.get(variadicArg),
                    ConversionBehavior::Default,
                ) {
                    Ok(ConversionResult::Success(value)) => value,
                    Ok(ConversionResult::Failure(error)) => {
                        throw_type_error(cx, error.as_ref());
                        return false;
                    },
                    _ => {
                        return false;
                    },
                };
                arg1.push(slot);
            }
        }
        let result: i32 = this.Sum(arg0, arg1);

        (result).to_jsval(cx, rval);
        return true;
    })
}

fn greet(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_method::<TestArguments>(this, args, context, 1, |cx, this, args, rval| {
        let argc = args.argc();
        let arg0: Option<DOMString> = if args.get(0).is_undefined() {
            None
        } else {
            Some(
                match FromJSValConvertible::from_jsval(
                    cx,
                    args.get(0),
                    StringificationBehavior::Default,
                ) {
                    Ok(ConversionResult::Success(value)) => value,
                    Ok(ConversionResult::Failure(error)) => {
                        throw_type_error(cx, error.as_ref());
                        return false;
                    },
                    _ => {
                        return false;
                    },
                },
            )
        };
        let result: DOMString = this.Greet(arg0);

        (result).to_jsval(cx, rval);
        return true;
    })
}

fn scale(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_method::<TestArguments>(this, args, context, 3, |cx, this, args, rval| {
        let argc = args.argc();
        if argc < 1 {
            throw_type_error(cx, c"Not enough arguments to \"TestArguments.scale\".");
            return false;
        }
        let arg0: i32 =
            match FromJSValConvertible::from_jsval(cx, args.get(0), ConversionBehavior::Default) {
                Ok(ConversionResult::Success(value)) => value,
                Ok(ConversionResult::Failure(error)) => {
                    throw_type_error(cx, error.as_ref());
                    return false;
                },
                _ => {
                    return false;
                },
            };
        let arg1: i32 = if args.get(1).is_undefined() {
            2
        } else {
            match FromJSValConvertible::from_jsval(cx, args.get(1), ConversionBehavior::Default) {
                Ok(ConversionResult::Success(value)) => value,
                Ok(ConversionResult::Failure(error)) => {
                    throw_type_error(cx, error.as_ref());
                    return false;
                },
                _ => {
                    return false;
                },
            }
        };
        let arg2: bool = if args.get(2).is_undefined() {
            false
        } else {
            match FromJSValConvertible::from_jsval(cx, args.get(2), ()) {
                Ok(ConversionResult::Success(value)) => value,
                Ok(ConversionResult::Failure(error)) => {
                    throw_type_error(cx, error.as_ref());
                    return false;
                },
                _ => {
                    return false;
                },
            }
        };
        let result: i32 = this.Scale(arg0, arg1, arg2);

        (result).to_jsval(cx, rval);
        return true;
    })
}

fn clamped(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_method::<TestArguments>(this, args, context, 1, |cx, this, args, rval| {
        let argc = args.argc();
        if argc < 1 {
            throw_type_error(cx, c"Not enough arguments to \"TestArguments.clamped\".");
            return false;
        }
        let arg0: u8 =
            match FromJSValConvertible::from_jsval(cx, args.get(0), ConversionBehavior::Clamp) {
                Ok(ConversionResult::Success(value)) => value,
                Ok(ConversionResult::Failure(error)) => {
                    throw_type_error(cx, error.as_ref());
                    return false;
                },
                _ => {
                    return false;
                },
            };
        let result: u8 = this.Clamped(arg0);

        (result).to_jsval(cx, rval);
        return true;
    })
}

fn enforced(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_method::<TestArguments>(this, args, context, 1, |cx, this, args, rval| {
        let argc = args.argc();
        if argc < 1 {
            throw_type_error(cx, c"Not enough arguments to \"TestArguments.enforced\".");
            return false;
        }
        let arg0: i32 = match FromJSValConvertible::from_jsval(
            cx,
            args.get(0),
            ConversionBehavior::EnforceRange,
        ) {
            Ok(ConversionResult::Success(value)) => value,
            Ok(ConversionResult::Failure(error)) => {
                throw_type_error(cx, error.as_ref());
                return false;
            },
            _ => {
                return false;
            },
        };
        let result: i32 = this.Enforced(arg0);

        (result).to_jsval(cx, rval);
        return true;
    })
}

fn get_limit(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_getter::<TestArguments>(this, args, context, |cx, this, rval| {
        let result: Result<i32, Error> = this.GetLimit();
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

fn set_limit(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_setter::<TestArguments>(this, args, context, |cx, this, args| {
        let arg0: i32 =
            match FromJSValConvertible::from_jsval(cx, args.get(0), ConversionBehavior::Default) {
                Ok(ConversionResult::Success(value)) => value,
                Ok(ConversionResult::Failure(error)) => {
                    throw_type_error(cx, error.as_ref());
                    return false;
                },
                _ => {
                    return false;
                },
            };
        let result: Result<(), Error> = this.SetLimit(arg0);
        let result = match result {
            Ok(result) => result,
            Err(e) => {
                throw_dom_exception(cx, e);
                return false;
            },
        };

        true
    })
}

fn send(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_method::<TestOverloads>(this, args, context, 2, |cx, this, args, rval| {
        let argc = args.argc();
        let argcount = cmp::min(argc, 2);
        match argcount {
            0 => {
                let result: () = this.Send();

                (result).to_jsval(cx, rval);
                return true;
            },
            1 => {
                '_block: {
                    if args.get(0).get().is_object() {
                        let arg0: DomRoot<Node> = match root_from_handlevalue(cx, args.get(0)) {
                            Ok(val) => val,
                            Err(()) => {
                                break '_block;
                            },
                        };
                        let result: () = this.Send_(&arg0);

                        (result).to_jsval(cx, rval);
                        return true;
                    }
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
                    _ => {
                        return false;
                    },
                };
                let arg1: bool = if args.get(1).is_undefined() {
                    false
                } else {
                    match FromJSValConvertible::from_jsval(cx, args.get(1), ()) {
                        Ok(ConversionResult::Success(value)) => value,
                        Ok(ConversionResult::Failure(error)) => {
                            throw_type_error(cx, error.as_ref());
                            return false;
                        },
                        _ => {
                            return false;
                        },
                    }
                };
                let result: () = this.Send__(arg0, arg1);

                (result).to_jsval(cx, rval);
                return true;
            },
            2 => {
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
                    _ => {
                        return false;
                    },
                };
                let arg1: bool = if args.get(1).is_undefined() {
                    false
                } else {
                    match FromJSValConvertible::from_jsval(cx, args.get(1), ()) {
                        Ok(ConversionResult::Success(value)) => value,
                        Ok(ConversionResult::Failure(error)) => {
                            throw_type_error(cx, error.as_ref());
                            return false;
                        },
                        _ => {
                            return false;
                        },
                    }
                };
                let result: () = this.Send__(arg0, arg1);

                (result).to_jsval(cx, rval);
                return true;
            },
            _ => {
                throw_type_error(cx, c"Not enough arguments to \"TestOverloads.send\".");
                return false;
            },
        }
    })
}

fn get_direction(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_getter::<TestEnums>(this, args, context, |cx, this, rval| {
        let result: TestDirection = this.Direction();

        (result).to_jsval(cx, rval);
        return true;
    })
}

fn set_direction(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_setter::<TestEnums>(this, args, context, |cx, this, args| {
        let arg0: TestDirection = match FromJSValConvertible::from_jsval(cx, args.get(0), ()) {
            Ok(ConversionResult::Success(value)) => value,
            Ok(ConversionResult::Failure(error)) => {
                return true;
            },
            _ => {
                return false;
            },
        };
        let result: () = this.SetDirection(arg0);

        true
    })
}

fn resolve(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_method::<TestEnums>(this, args, context, 1, |cx, this, args, rval| {
        let argc = args.argc();
        let arg0: TestDirection = if args.get(0).is_undefined() {
            TestDirection::Auto
        } else {
            match FromJSValConvertible::from_jsval(cx, args.get(0), ()) {
                Ok(ConversionResult::Success(value)) => value,
                Ok(ConversionResult::Failure(error)) => {
                    throw_type_error(cx, error.as_ref());
                    return false;
                },
                _ => {
                    return false;
                },
            }
        };
        let result: TestDirection = this.Resolve(arg0);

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

const fn attribute(name: &'static str, getter: NativeFn, setter: Option<NativeFn>) -> Member {
    Member {
        name,
        length: 0,
        function: Function::Accessor { getter, setter },
        attributes: Attributes::ATTRIBUTE,
        condition: None,
    }
}

/// The tables, as the generator writes them: the operations, then the attributes. The lengths are the numbers of
/// required arguments (`methodLength`): an optional or a variadic argument is not counted, and an overloaded
/// operation has the least of its signatures.
const ARGUMENTS: &[Member] = &[
    operation("fail", 1, fail),
    operation("sum", 1, sum),
    operation("greet", 0, greet),
    operation("scale", 1, scale),
    operation("clamped", 1, clamped),
    operation("enforced", 1, enforced),
    attribute("limit", get_limit, Some(set_limit)),
];

const OVERLOADS: &[Member] = &[operation("send", 0, send)];

const ENUMS: &[Member] = &[
    operation("resolve", 0, resolve),
    attribute("direction", get_direction, Some(set_direction)),
];

// --- The page ------------------------------------------------------------------------------------

/// The page with an object of each interface (`args`, `overloads`, `enums`), a `Node` (`node`), an `Element`
/// (`element`, which is a `Node` too) and the prototype of each interface (`argumentsProto`, `overloadsProto`,
/// `enumsProto`).
fn with_the_interfaces(test: impl FnOnce(&mut Page<'_>) + Send + 'static) {
    with_page(|page| {
        let global = page.global_object();
        let (roots, objects) = page.in_the_realm(|realm| {
            let mut prototypes = vec![];
            for (id, members) in [
                (ID::TestArguments, ARGUMENTS),
                (ID::TestOverloads, OVERLOADS),
                (ID::TestEnums, ENUMS),
                (ID::Node, &[][..]),
                (ID::Element, &[][..]),
            ] {
                let prototype = prototype_object(realm, &global, None, members);
                set_world_prototype(realm, id as u16, &prototype);
                prototypes.push(prototype);
            }
            let arguments = MaybeUnreflectedDom::from_box(Box::new(TestArguments {
                reflector_: Reflector::new(),
                limit: DomRefCell::new(0),
            }))
            .into_root();
            let overloads = MaybeUnreflectedDom::from_box(Box::new(TestOverloads {
                reflector_: Reflector::new(),
            }))
            .into_root();
            let enums = MaybeUnreflectedDom::from_box(Box::new(TestEnums {
                reflector_: Reflector::new(),
                direction: DomRefCell::new("ltr".to_owned()),
            }))
            .into_root();
            let node = MaybeUnreflectedDom::from_box(Box::new(Node::for_a_test())).into_root();
            let element =
                MaybeUnreflectedDom::from_box(Box::new(Element::for_a_test())).into_root();
            let wrappers = [
                wrap_object(&*arguments, realm),
                wrap_object(&*overloads, realm),
                wrap_object(&*enums, realm),
                wrap_object(&*node, realm),
                wrap_object(&*element, realm),
            ];
            let names = [
                "args",
                "overloads",
                "enums",
                "node",
                "element",
                "argumentsProto",
                "overloadsProto",
                "enumsProto",
            ];
            let objects: Vec<_> = names
                .into_iter()
                .zip(wrappers.iter().chain(&prototypes[..3]))
                .map(|(name, object)| (name, object_to_pointer(realm, object)))
                .collect();
            ((arguments, overloads, enums, node, element), objects)
        });
        for (name, object) in objects {
            page.define_object(name, object);
        }
        drop(roots);
        test(page);
    });
}

// --- Errors --------------------------------------------------------------------------------------

#[test]
fn an_error_of_a_throws_member_is_the_exception_that_webidl_names() {
    with_the_interfaces(|page| {
        // `Error::Type` and `Error::Range` are the language's own errors, with the message.
        page.check(
            "try { args.fail('type'); } catch (e) {
                return e instanceof TypeError && e.message === 'a type error';
            }
            return false;",
        );
        page.check(
            "try { args.fail('range'); } catch (e) {
                return e instanceof RangeError && e.message === 'a range error';
            }
            return false;",
        );
        // Any other error is a `DOMException`, which the embedder makes (`DomHelpers::throw_dom_exception`):
        // the error's name and its message.
        page.check(
            "try { args.fail('notfound'); } catch (e) {
                return e.name === 'NotFoundError' && e.message === 'nothing here';
            }
            return false;",
        );
        page.check(
            "try { args.fail('syntax'); } catch (e) {
                return e.name === 'SyntaxError' && e.message === 'a syntax error';
            }
            return false;",
        );
        // `Error::JSFailed`: the exception that the method left pending is the one that script sees, as it is.
        page.check(
            "try { args.fail('pending'); } catch (e) {
                return e === 'pending before the method returned';
            }
            return false;",
        );
        // No error is no exception, and an error leaves nothing behind for the next call.
        page.check("return args.fail('none') === undefined;");
        // `finally` runs and the statement after the call does not, as for any exception.
        page.check(
            "let after = false, last = false;
            try { args.fail('type'); after = true; } catch (e) {} finally { last = true; }
            return !after && last;",
        );
    });
}

#[test]
fn a_getter_or_a_setter_that_throws_throws_and_writes_nothing() {
    with_the_interfaces(|page| {
        page.check(
            "try { args.limit; } catch (e) {
                return e.name === 'InvalidStateError' && e.message === 'no limit yet';
            }
            return false;",
        );
        page.check("args.limit = 5; return args.limit === 5;");
        page.check(
            "try { args.limit = -1; } catch (e) {
                return e instanceof RangeError && e.message === '-1 is negative' && args.limit === 5;
            }
            return false;",
        );
        // A conversion that fails before the setter is called throws too.
        assert!(page.throws("TypeError", "args.limit = Symbol('s');"));
        page.check("return args.limit === 5;");
    });
}

#[test]
fn too_few_arguments_is_a_type_error_that_names_the_member() {
    with_the_interfaces(|page| {
        for (call, member) in [
            ("args.fail()", "TestArguments.fail"),
            ("args.sum()", "TestArguments.sum"),
            ("args.scale()", "TestArguments.scale"),
            ("args.clamped()", "TestArguments.clamped"),
            ("args.enforced()", "TestArguments.enforced"),
        ] {
            page.check(&format!(
                "try {{ {call}; }} catch (e) {{
                    return e instanceof TypeError && e.message === 'Not enough arguments to \"{member}\".';
                }}
                return false;"
            ));
        }
        // `undefined` given is an argument: only the number counts.
        page.check("return args.sum(undefined) === 0;");
        // The length of each function is the number of its required arguments.
        page.check(
            "const lengths = { fail: 1, sum: 1, greet: 0, scale: 1, clamped: 1, enforced: 1 };
            return Object.entries(lengths).every(([name, length]) => argumentsProto[name].length === length) &&
                overloadsProto.send.length === 0 && enumsProto.resolve.length === 0;",
        );
    });
}

// --- Optional, default and variadic arguments ------------------------------------------------------

#[test]
fn an_optional_argument_is_none_when_it_is_missing_or_undefined() {
    with_the_interfaces(|page| {
        page.check(
            "return args.greet() === 'hello, stranger' && args.greet(undefined) === 'hello, stranger' &&
                args.greet('Ann') === 'hello, Ann' && args.greet(null) === 'hello, null' &&
                args.greet(5) === 'hello, 5';",
        );
    });
}

#[test]
fn a_default_value_is_used_when_the_argument_is_missing_or_undefined() {
    with_the_interfaces(|page| {
        page.check(
            "return args.scale(3) === 6 && args.scale(3, undefined) === 6 && args.scale(3, 4) === 12 &&
                args.scale(3, undefined, true) === -6 && args.scale(3, 4, true) === -12 &&
                args.scale(3, 4, 0) === 12 && args.scale(3, 0) === 0;",
        );
    });
}

#[test]
fn a_variadic_argument_takes_every_argument_after_the_others() {
    with_the_interfaces(|page| {
        page.check(
            "return args.sum(1) === 1 && args.sum(1, 2) === 3 && args.sum(1, 2, 3, 4, 5) === 15 &&
                args.sum(1, '2', 3.7, true) === 7 && args.sum(...Array(50).fill(2)) === 100;",
        );
        // Each one is converted, in order: the first that fails stops the call.
        page.check(
            "const seen = [];
            const value = (n) => ({ valueOf() { seen.push(n); if (n === 3) throw new RangeError('three'); return n; } });
            try { args.sum(value(1), value(2), value(3), value(4)); } catch (e) {
                return e instanceof RangeError && seen.join() === '1,2,3';
            }
            return false;",
        );
        assert!(page.throws("TypeError", "args.sum(1, Symbol('s'));"));
    });
}

// --- [Clamp] and [EnforceRange] --------------------------------------------------------------------

#[test]
fn clamp_rounds_to_the_nearest_and_holds_the_value_in_the_range() {
    with_the_interfaces(|page| {
        for (argument, result) in [
            ("300", 255.0),
            ("-5", 0.0),
            ("1.5", 2.0),
            ("2.5", 2.0),
            ("3.5", 4.0),
            ("254.5", 254.0),
            ("NaN", 0.0),
            ("Infinity", 255.0),
            ("-Infinity", 0.0),
            ("'7'", 7.0),
        ] {
            assert_eq!(
                page.eval_number(&format!("args.clamped({argument})")),
                result,
                "clamped({argument})"
            );
        }
    });
}

#[test]
fn enforce_range_truncates_and_throws_outside_the_range() {
    with_the_interfaces(|page| {
        page.check(
            "return args.enforced(5.9) === 5 && args.enforced(-5.9) === -5 &&
                args.enforced(2147483647) === 2147483647 && args.enforced(-2147483648) === -2147483648;",
        );
        for argument in [
            "2147483648",
            "-2147483649",
            "Infinity",
            "-Infinity",
            "NaN",
            "'x'",
        ] {
            assert!(
                page.throws("TypeError", &format!("args.enforced({argument});")),
                "enforced({argument})"
            );
        }
        // Without the attribute, the value wraps (`long` of `sum`).
        assert_eq!(page.eval_number("args.sum(2147483648)"), -2147483648.0);
    });
}

// --- Overloads -----------------------------------------------------------------------------------

/// Calls `overloads.<call>` and returns the overloads of `send` that it called.
#[track_caller]
fn sends(page: &mut Page<'_>, call: &str) -> Vec<String> {
    page.check(&format!("return overloads.{call} === undefined;"));
    take_sent()
}

#[test]
fn an_overload_is_chosen_by_the_number_of_arguments_and_then_by_their_types() {
    with_the_interfaces(|page| {
        // By the number of arguments: none, one, two; more than the most are not looked at.
        assert_eq!(sends(page, "send()"), ["send()"]);
        assert_eq!(sends(page, "send('a')"), ["send(\"a\", false)"]);
        assert_eq!(sends(page, "send('a', true)"), ["send(\"a\", true)"]);
        assert_eq!(
            sends(page, "send('a', true, 'more')"),
            ["send(\"a\", true)"]
        );
        // One argument: an object that is a `Node` (or of an interface that derives from it) takes the `Node`
        // signature; any other value, an object that is not a `Node` too, is converted for the next one.
        let node = format!("send(Node of id {})", ID::Node as u16);
        let element = format!("send(Node of id {})", ID::Element as u16);
        assert_eq!(sends(page, "send(node)"), [node.as_str()]);
        assert_eq!(sends(page, "send(element)"), [element.as_str()]);
        assert_eq!(
            sends(page, "send({})"),
            ["send(\"[object Object]\", false)"]
        );
        assert_eq!(
            sends(page, "send(overloads)"),
            ["send(\"[object Object]\", false)"]
        );
        assert_eq!(
            sends(page, "send(undefined)"),
            ["send(\"undefined\", false)"]
        );
        assert_eq!(sends(page, "send(null)"), ["send(\"null\", false)"]);
        assert_eq!(sends(page, "send(5)"), ["send(\"5\", false)"]);
        // Two arguments: `(DOMString, boolean)` and `(long, long)` are told apart by the first, and
        // `CGMethodCall` tries a string before a number, so a number goes to the string's signature too. That
        // is SpiderMonkey's glue (the same text); WebIDL's algorithm would call `send(long, long)` for numbers.
        assert_eq!(sends(page, "send(1, 2)"), ["send(\"1\", true)"]);
        assert_eq!(
            sends(page, "send(node, 0)"),
            ["send(\"[object Object]\", false)"]
        );
        // A conversion that fails in the chosen signature throws; nothing is called.
        assert!(page.throws("TypeError", "overloads.send(Symbol('s'));"));
        assert!(take_sent().is_empty());
    });
}

// --- Enums ---------------------------------------------------------------------------------------

#[test]
fn an_enum_is_its_string_both_ways() {
    with_the_interfaces(|page| {
        page.check("return enums.direction === 'ltr';");
        page.check("enums.direction = 'rtl'; return enums.direction === 'rtl';");
        // A value that is converted to a member's string is that member.
        page.check(
            "enums.direction = { toString() { return 'auto'; } }; const read = enums.direction;
            enums.direction = 'rtl'; return read === 'auto';",
        );
        // The default of the optional argument, `undefined`, and a member.
        page.check(
            "return enums.resolve() === 'rtl' && enums.resolve(undefined) === 'rtl' &&
                enums.resolve('ltr') === 'ltr' && enums.resolve('auto') === 'rtl';",
        );
    });
}

#[test]
fn a_value_that_is_not_a_member_is_a_type_error_and_a_setter_ignores_it() {
    with_the_interfaces(|page| {
        // As an argument: a `TypeError` that names the value and the enum.
        for (argument, text) in [("'LTR'", "LTR"), ("''", ""), ("5", "5"), ("null", "null")] {
            page.check(&format!(
                "try {{ enums.resolve({argument}); }} catch (e) {{
                    return e instanceof TypeError &&
                        e.message === \"'{text}' is not a valid enum value for enumeration 'TestDirection'.\";
                }}
                return false;"
            ));
        }
        // A conversion to a string that throws is what script sees; a symbol has no string.
        page.check(
            "try { enums.resolve({ toString() { throw new RangeError('no'); } }); } catch (e) {
                return e instanceof RangeError && e.message === 'no';
            }
            return false;",
        );
        assert!(page.throws("TypeError", "enums.resolve(Symbol('s'));"));
        // As the value of an attribute: WebIDL ignores it, and the attribute keeps its value.
        page.check("enums.direction = 'ltr'; enums.direction = 'sideways'; return enums.direction === 'ltr';");
        assert!(page.throws("TypeError", "enums.direction = Symbol('s');"));
        page.check("return enums.direction === 'ltr';");
    });
}
