<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Constructors on Boa: `new X()`, `new.target`, subclasses, factory functions and HTML constructors

Issue 11 of [milestone 3](milestone-3.md) (step a, constructors). Issue 10 ([`interface-objects.md`](interface-objects.md)) made the interface object of each interface in a realm; this is what that object does when script calls it with `new`.

## How Boa calls a native constructor

Boa passes `new.target` as the `this` of a native function that is called with `new`, and `undefined` as the `this` of one that is called without it (`native_function_construct` and `native_function_call` in `Preckster/boa`). So the entry point of a constructor is a native function that treats its `this` as `new.target`. `js::dom::interface::create_interface` makes the interface object a constructor when the interface has one (`InterfaceInit.constructor`), and an interface without one throws `TypeError` (issue 10).

The case that is easy to get wrong is a call that names a `this`: `Foo.call({})`. `native_function_call` gives a native function that is a constructor `undefined` as its `this` whatever the caller wrote, so `this` is an object exactly when the function was constructed, and `generic_constructor` throws `TypeError: Foo constructor: 'new' is required` for the rest (`Foo()`, `Foo.call({})`, `Foo.apply(undefined, [])`), as SpiderMonkey's `throw_constructor_without_new` does.

## What is written

| What | Written as |
| --- | --- |
| the entry point of a constructor (`constructor()`) | `fn _constructor<D>(this, args, context)` in `<Name>_Binding`, as SpiderMonkey's `_constructor` hook is named: `generic_constructor` of `boa/utils.rs` checks `new` and gets the arguments, then `call_default_constructor` finds the prototype and calls the interface's `Constructor` with it |
| the arguments | as for a method (`BoaMethodCall`): `Not enough arguments to "X.constructor"` as a `TypeError`, the choice of the signature of an overloaded constructor, optional, default and variadic arguments, each argument converted with the same text, the call's `Fallible` error through `DomHelpers::throw_dom_exception` as SpiderMonkey's |
| `proto` | `Some(desired_proto)`, a `HandleObject`: `new.target.prototype` if it is an object, and the world's prototype of the interface if it is not (`get_desired_proto` in `boa/interface.rs`; `prototype_of_new_target` in `js::dom::interface` is the read, which a getter or a proxy trap can make throw: the exception is left pending and the constructor returns `false`) |
| `[HTMLConstructor]` | `fn _constructor<D>` that calls `<D as DomHelpers<D>>::call_html_constructor::<D::X>(cx, new_target, &global, proto_id, CreateInterfaceObjects::<D>, rval)`. The trait method (`interfaces.rs`) has a Boa signature next to SpiderMonkey's: `new_target` is a value (there is no `CallArgs`), and the result is written to `rval` |
| `[LegacyFactoryFunction]` | `fn _constructor_<Name>` and a row of `BindingTables::<D>::FACTORY_FUNCTIONS`; `create_interface` defines each on the global, by its own name (writable, configurable, not enumerable), with `prototype` set to the interface's prototype object (not writable, not configurable), so `new Image().constructor` is `HTMLImageElement` |
| the wrapper | `js::dom::wrap_with_proto`, `wrap_object_with_proto`, `reflect_dom_object_with_proto` and `MaybeUnreflectedDom::reflect_in_with_proto` take the prototype to make the wrapper with, and `None` is the world's, as `wrap` has it. A wrapper that exists is returned as it is: its prototype was decided when it was made |

A constructor whose arguments need something that a later issue writes (dictionaries: 14; sequences, `any`, unions: 15; callbacks: 17; buffer sources: 19) is not written, and its interface says which issue it waits for in a `// boa: not yet written: constructors (issue N)` note; its interface object throws `TypeError` when it is called, as for an interface without a constructor. Optional, default and variadic arguments and overloads are written since issue 12, with the same text as for an operation (`BoaMethodCall`, which `CGBoaConstructor` calls with `Some(desired_proto)` and the global as the arguments that come first): so `Audio`, `Image` and `Option`, the three `[LegacyFactoryFunction]`s, which all have optional arguments, are written, and the generator's own small set has a factory function with a required and an optional argument, which is what the golden and the tests have.

## `call_default_constructor`

SpiderMonkey's (`constructor.rs`, 216 lines, 7 of 15 names missing on Boa) has two functions of which Boa needs one: `call_default_constructor`, in `boa/constructor.rs`. It is the same as SpiderMonkey's less the `is_constructing` check (`generic_constructor` has done it), the arguments as a `CallArgs` (the entry point has them already) and `get_desired_proto` (which reads `new.target.prototype`). It is generic over the type of the global rather than `D`: it only passes the global on to the closure, and a test build that has no `DomTypes` on Boa can run it. The other functions of that file are what `interface.rs` of this directory (issue 10) and `namespace.rs` already are.

## What the test double stands for, and what is left for milestone 4

The test build has no `DomTypes` on Boa before issue 21, so the glue of the test interfaces is written by hand in the text of the generator (`tests/generator_tests/constructors.rs`) and calls `generic_constructor` and `call_default_constructor` of the library. What the glue calls on the embedder is written as plain functions there:

- `Constructor`, which makes the object with `reflect_dom_object_with_proto`;
- `throw_dom_exception`, which knows `Error::Type` only; the real one, which makes a `DOMException` through the interface that `D` names, is issue 12's `error.rs` and `script`;
- the custom element registry: a list of the constructors that a test has defined, which `call_html_constructor` asks for `new.target`.

The test double of `call_html_constructor` does as much of <https://html.spec.whatwg.org/multipage/#html-element-constructors> as the generated glue needs to be tested: a `new.target` that is not defined is a `TypeError`, one that is gives a new element with `new.target.prototype`. **What is left for milestone 4:** the real registry (`CustomElementRegistry`, the definition's local name and namespace, the element's state and custom element reactions), the check that the interface's local name is the definition's, upgrading an element that already exists, and `is_value`. None of those is in script_bindings, and none changes the glue.

## The tests

`tests/generator_tests/constructors.rs`, in issue 7's build, under `gc-stress` as well:

- `new EventTarget()` has `EventTarget.prototype`, is an instance and has a constructor of its own each time;
- a call without `new` (`EventTarget()`, `.call({})`, `.apply(undefined, [])`, the factory function, an HTML constructor) throws `TypeError` with the message of SpiderMonkey's; an interface without a constructor still does;
- `class A extends EventTarget {}`: `new A()` has `A.prototype`, two levels, a subclass with a constructor of its own that calls `super()`, and a subclass of an interface that has no constructor throws;
- `Reflect.construct` with a `new.target` of its own (its `prototype` decides) and with one whose `prototype` is not an object (the world's prototype);
- a `new.target` whose `prototype` read throws (a proxy trap): the script gets the exception and no object is made;
- the wrapper of an object made by a subclass is the same object across a collection, and `wrap` gives it again with `A.prototype`;
- the legacy factory function: a constructor on the global with the interface's prototype, the attributes of the property, `name` and `length` (the number of required arguments), a subclass of it, too few arguments, and the optional argument (left out, `undefined`, given, one too many, and an error made from it);
- a constructor that fails (`Fallible`): the error is thrown and no object is made, and the next call works;
- `[HTMLConstructor]`: the interface's own constructor and a class that is not defined throw `TypeError`; a defined one gives an element with its own prototype, which is an `Element`, a `Node` and an `EventTarget`.

Commands:

```sh
cargo test -p servo-script-bindings --no-default-features --features boa,generator-tests
cargo test -p servo-script-bindings --no-default-features --features boa,generator-tests,gc-stress
```
