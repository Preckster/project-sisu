<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Errors, overloads, optional arguments and enums on Boa

Issue 12 of [milestone 3](milestone-3.md) (step a: what happens when something goes wrong or the arguments vary). It extends what [issue 9](script-bindings-members.md) writes for each member. This page says what the Boa back end writes now, how an error of a DOM method becomes an exception, and what was left as SpiderMonkey's glue has it.

## What is written

| Construct | Written as |
| --- | --- |
| `[Throws]` (a method, a getter or a setter whose `…Methods` method returns `Fallible<T>`) | The text that SpiderMonkey's glue has (`CGCallGenerator`): on `Err(e)`, `<D as DomHelpers<D>>::throw_dom_exception(cx, &D::GlobalScope::from_current_realm(..), e)` and `false`, so that the native function throws what is pending when it returns (`js::dom::interface::native_call`, the mechanism of issue 3) |
| too few arguments | `TypeError` with SpiderMonkey's message, `Not enough arguments to "Interface.member".` |
| optional arguments, default values | `CGArgumentConverter`'s text: `undefined` or a missing argument is `None`, or the default |
| a variadic argument | `CGArgumentConverter`'s text: each argument after the others, converted in order into a `Vec`; the entry point reads all the arguments of the call (`generic_method(.., args.len(), ..)`) |
| overloads | One entry point for the operation, with `CGMethodCall`'s text: the signature is chosen by the number of arguments (`cmp::min(argc, max)`), then by the type of the distinguishing argument (`null`/`undefined`, an object of a non-callback interface, which falls through to the next rule if it does not unwrap, an array-like, any object, then a string or an enum, then a primitive). The `length` of the function is the least number of required arguments of its signatures |
| enums | The `FromJSValConvertible` and `ToJSValConvertible` that `CGEnum` writes, unstubbed: `find_enum_value` of `utils.rs` is on Boa. A value that is not a member is a `TypeError` that names it (`'x' is not a valid enum value for enumeration 'E'.`) in an argument, and is ignored by a setter, as WebIDL says |
| `[Clamp]`, `[EnforceRange]` | `ConversionBehavior::Clamp` and `ConversionBehavior::EnforceRange` of the stand-in, which were there |

`CGMethodCall` makes the call of each signature with the class named `CGPerSignatureCall` of `codegen.py`. Only issue 1 edits `codegen.py` (decision D2), so `BoaMethodCall` points that name at the Boa class (`BoaPerSignatureCall`) while it is made, and puts it back after, also when it fails (`test_boa.py`, `test_the_class_of_a_call_is_put_back_after_an_overload_is_written`).

## An error becomes an exception

The generated text of both engines gives the error to the embedder: `DomHelpers::throw_dom_exception` of `D`, because a `DOMException` is an interface of the embedder (`script`'s `DOMException`). What every embedder does with it, and what does not name the engine, is `script_bindings::error::throw_error(cx, error, dom_exception)`:

- `Error::Type(message)` and `Error::Range(message)` are a `TypeError` and a `RangeError` (`js::error::throw_type_error` and `throw_range_error`);
- `Error::JSFailed` says that an exception is pending already (a method that ran script that threw): it is left as it is, and it must be there;
- every other error is a `DOMException`: `dom_exception` writes it to a rooted value, which is made the pending exception (`JS_SetPendingException`).

It is on both engines. `script`'s `throw_dom_exception` is SpiderMonkey's and is not changed (milestone 4 points it at `throw_error`). The test build's `throw_dom_exception` makes its `DOMException` as an object with the error's `name` and `message`.

## Names added to the stand-in

Each at its `mozjs` path, tested on both engines in `preck-js-check` (`tests/exception_names.rs`): `js::error::throw_range_error`, `js::jsapi::ExceptionStackBehavior`, `js::rust::wrappers2::JS_SetPendingException` and `JS_GetPendingException` ([stand-in-slice-1.md](stand-in-slice-1.md)). `script_bindings::js::JS_SetPendingException` (the safe wrapper) is on both engines now; its marker of issue 18 is gone.

## Where SpiderMonkey's glue is followed and WebIDL is not

The overload algorithm of `CGMethodCall` tries a string or an enum before a number, without a condition. In the test set's `send(DOMString data, optional boolean flag = false)` and `send(long width, long height)`, `send(1, 2)` therefore calls the first, with `"1"`, and the second is never called; WebIDL's algorithm would call the second for numbers. The Boa back end writes `CGMethodCall`'s text, so it does what SpiderMonkey's glue does, and the test says so (`tests/generator_tests/arguments.rs`).

## Tests

`tests/generator_tests/arguments.rs`, in issue 7's build, on a thread of its own that fails if a DOM object is alive at its end, with and without `gc-stress`. Three interfaces of the set, in the text that the back end writes (the goldens of `TestArgumentsBinding.rs`, `TestOverloadsBinding.rs` and `TestEnumsBinding.rs`), and the generated enum `TestDirection` with its conversions:

- `TestArguments` (new in the set): `[Throws]` on an operation (each kind of error, and `JSFailed` with a value already pending), on a getter and on a setter (nothing written); too few arguments; an optional argument; default values; a variadic argument (converted in order, the first failure stops); `[Clamp]` (rounding to even, `NaN`, the infinities) and `[EnforceRange]` (the bounds, `NaN`, the infinities); the `length` of each function.
- `TestOverloads`: each rule that the set holds: by the number of arguments (0, 1, 2, and more than the most), an object that is a `Node` or derives from it, an object that is not and falls through, a primitive, and the string-before-number rule above.
- `TestEnums`: an enum both ways, as an attribute and as an optional argument with its default; a value that is not a member (a `TypeError` with the message, and ignored by the setter); a conversion that throws.
