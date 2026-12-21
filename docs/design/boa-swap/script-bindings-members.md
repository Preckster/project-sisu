<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# The members of an interface on Boa: native functions, the member table and the panic rule

Issue 9 of [milestone 3](milestone-3.md) (step a, the first interface: attributes and operations; decision D5). It is the first generated glue that runs: the shape of the trial's `page.rs`, written by the binding generator instead of by hand. This page says what the Boa back end writes for each member, where the library under it lives, what a Rust panic does at the boundary, and what is left for the later issues.

## What is written

For each interface that is not a global, a namespace, a callback interface or an iterator interface, `codegen/boa.py` (`CGBoaMembers`) writes in `Bindings/<Name>Binding.rs`, inside `<Name>_Binding`:

| What | Written as |
| --- | --- |
| a getter | `fn get_<name><D: DomTypes>(this, args, context) -> JsResult<JsValue>`, which is `generic_getter::<D::Name>(this, args, context, \|cx, this, rval\| { … })` |
| a setter | `fn set_<name><D>`, `generic_setter::<D::Name>`: the one argument is converted into a slot that something roots, then the setter of the `…Methods` trait is called |
| an operation | `fn <name><D>`, `generic_method::<D::Name>(…, <number of arguments>, \|cx, this, args, rval\| { … })`: `argc` is checked against the required arguments, each argument is converted with the shared converters (`FromJSValConvertible`, `root_from_handlevalue`), the method is called, and its result is converted with `ToJSValConvertible` |
| the table | `BindingTables::<D>::MEMBERS: &[js::dom::interface::Member]`: `name`, `length`, `function` (`Method`, or `Accessor { getter, setter }`), `attributes` and `condition`, in the order of SpiderMonkey's tables (`MethodDefiner`, then `AttrDefiner`: the operations of the interface in order, then its attributes; an alias of an attribute is another row) |
| `Wrap` | `Wrap::<D>(cx, scope, given_proto, object)`: `crate::utils::wrap_dom_object_with_prototype` (or `wrap_dom_rc_with_prototype` for a weak-referenceable interface): it asks the interface's generated `GetProtoObject` first, as SpiderMonkey's `Wrap` does (a realm has no prototype object for an interface with no interface object, or whose `ConstructorEnabled` said no), then `reflect_dom_object` of `js::dom` with the global's page world |

Types written: booleans, numbers, `DOMString`, `USVString`, `ByteString` and interfaces of the DOM, each also as `Option`, as an argument and as a result (and `undefined` as a result). A member whose signature has anything else is **not** written, and the interface says so in one note, which names the last issue the members wait for: `// boa: not yet written: entry points and member tables of the members that need <what> (issue N)`. Members that wait for different issues are listed together; an interface that has none of them has no note.

`type_id()` of each top interface is written too (`ConcreteInheritTypes.rs`): the prototype id of the reflector selects the nested `TypeId` that SpiderMonkey reads from the `DOMClass` of the object's class.

## The library

- **`js::dom::interface`** (`preck/js/src/boa/dom/interface.rs`): `Member`, `Function`, `Attributes`, `prototype_object(cx, parent, members)` and `define_members`, which build an ordinary object with a `FunctionObjectBuilder` for each function and a property descriptor for each member (`get x` of length 0 and `set x` of length 1 for an attribute; the operation's own name and its number of required arguments for an operation; enumerable and configurable). It knows nothing of `Globals`, of preferences or of the secure context: a `condition` is a function pointer that is given the context, and what it checks is `guard.rs`'s (issue 10, [`interface-objects.md`](interface-objects.md)). `native_call` makes the `JSContext` of a native function (`js::context::in_native_function`, issue 3), and `Arguments` holds the arguments in slots that something roots.
- **`components/script_bindings/boa/utils.rs`**: `generic_getter`, `generic_setter` and `generic_method`, written fresh over `js::dom::interface`; `utils.rs` includes it under `--features boa` in place of SpiderMonkey's, whose markers are gone. `this` is unwrapped by prototype id (`unwrap_dom_value`: the wrapper's id against the range of the interface's descendants), and a `this` that is not one throws `TypeError` (`throw_invalid_this`).
- **`conversions.rs` and `domstring.rs`**: the conversions of `DOMString`, `USVString` and `ByteString` from a value, `ByteString` to a value, `DOMString::from_js_string`/`from_raw_js_string`, and `root_from_handlevalue`, over the stand-in's names for `mozjs`'s functions. The `DOMString` of Boa holds a Rust string: a Latin-1 string of the engine is not kept in place yet.
- **Names added to the stand-in**, each at its `mozjs` path and tested in `preck-js-check` (`tests/string_names.rs`, on both engines): `js::rust::ToString`, `js::conversions::jsstr_to_string`, `js::panic::{wrap_panic, maybe_resume_unwind}`.

## What a Rust panic does at this boundary

A panic in a method of a DOM struct must not unwind into the engine. `native_call` runs the body under `js::panic::wrap_panic`, which catches the panic and keeps its payload on the thread, as `mozjs::panic` does; the native function then returns Boa's `PanicError`. That is an engine error: **script cannot catch it**, so no `catch` and no `finally` runs and the statements after the call do not, and the script stops. `js::evaluate_script` then resumes the panic (`maybe_resume_unwind`) on the Rust side of the call, with the payload it had. This is what SpiderMonkey's glue does (it returns `false` with no exception pending, and `evaluate_script` resumes), so the code above it sees the same thing on both engines. A thread that panicked in script is not in a state to run more script; the test that covers this (`tests/generator_tests/interface.rs`, `a_panic_in_a_method_stops_the_script_and_resumes_on_the_rust_side`) checks the payload that comes out, that neither the `catch`, the `finally` nor the next statement ran, and that the next script on the thread still runs and the thread ends in order.

## Not written here

Constructors (issue 11), errors, optional arguments, overloads and enums (issue 12, written since: [its page](script-bindings-errors.md)), static members, stringifiers, `toJSON` and the small extended attributes (issue 13, written since: [its page](small-members.md)), dictionaries (14), sequences, `any`, `object` and unions (15, written since: [its page](script-bindings-sequences.md)), unforgeable members (16), callbacks (17), promises (18, written since: [its page](script-bindings-promises.md)), buffer sources (19), proxies and observable arrays (20), iterables, maplike and setlike (21), and globals and namespaces (22). The interface object and the prototype object of an interface, and the conditions on a member, are written by issue 10 ([`interface-objects.md`](interface-objects.md)); the tests of this page make the prototype object of a hand-written interface from a table of the same shape.
