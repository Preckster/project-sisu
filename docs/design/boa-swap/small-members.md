<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Boa: the small members

- **Issue:** [#307](https://github.com/Preckster/project-sisu/issues/307), issue 13 of [milestone 3](milestone-3.md)
- **Where:** `components/script_bindings/codegen/boa.py` (`CGBoaMembers`, `CGBoaCreateInterfaceObjects` and their helpers), `preck/js/src/boa/dom/interface.rs` (the section "The small members"), `components/script_bindings/boa/{interface,utils}.rs`, the test build `tests/generator_tests/small_members.rs`

Step a of the plan for the members that need no machinery of their own: [`[PutForwards]`](https://webidl.spec.whatwg.org/#PutForwards), `[Replaceable]`, `[LegacyLenientSetter]`, `[LegacyLenientThis]`, stringifiers, the default `toJSON`, `[Unscopable]`, `[LegacyWindowAlias]`, `[LegacyNoInterfaceObject]`, and static attributes and operations. Each is the generated text of SpiderMonkey's class of the same job, with the engine's calls replaced by the library's.

## What is written for each

| Member | SpiderMonkey | Boa |
|---|---|---|
| `[PutForwards=x] attribute T a` | `CGSpecializedForwardingSetter`: get `a`, then `JS_SetProperty(.., "x", value)` | the setter is `js::dom::interface::forward_put(cx, this, "a", "x", args.get(0))`: reads `a` of the wrapper (a `TypeError`, `Value.a is not an object.`, if it is not an object) and does `[[Set]]` of `x` on it, strict |
| `[Replaceable]` | `CGSpecializedReplaceableSetter`: `JS_DefineProperty` on the object | `replace_property`: a data property of the wrapper (writable, enumerable, configurable) with the value; the accessor of the prototype shows again after `delete` |
| `[LegacyLenientSetter]` | a setter that does nothing | the setter is `|cx, this, args| true`; the value is not converted |
| `[LegacyLenientThis]` | `generic_lenient_getter`, `generic_lenient_setter` | the same names in `boa/utils.rs` over `unwrap_this_leniently`: another `this` answers `undefined` and does nothing |
| stringifier | `toString`, the last method of `MethodDefiner`'s table; its entry point is `__stringifier` | the same: the entry point is the getter of the attribute (or the operation), and `toString` is the last operation of the table, before the attributes |
| `[Default] toJSON()` | `CGDefaultToJSONMethod` and `CGCollectJSONAttributesMethod` | `toJSON` makes `{}` (`json_object`), collects the attributes of each ancestor that has the default `toJSON`, **the oldest first**, then the interface's own; each is defined with `define_json_attribute` (enumerable, writable, configurable) if `json_attribute_exposed` says its conditions hold |
| `[Unscopable]` | `create_unscopable_object` in `create_interface_prototype_object` | `define_unscopables(cx, &objects, &[names])` after `create_interface`, which returns the `InterfaceObjects` for it: an object with no prototype, each name `true`; the property is not writable and not enumerable, and configurable |
| `[LegacyWindowAlias=A]` | `define_on_global_object` when `is_exposed_in(global, WINDOW)` | `define_legacy_window_aliases(cx, global, &objects, &["A"])` inside the same test, so a realm that is not a window has neither the interface nor the alias; the alias is the interface object itself |
| `[LegacyNoInterfaceObject]` | no `DefineDOMInterface`; `has_interface_object: false` | the same; this was written by issue 10, and the note that waited for issue 13 is gone |
| `static` operation or attribute | `generic_static_*` over the callee's `JSJitInfo` | `generic_static_method`, `generic_static_getter`, `generic_static_setter` and `generic_static_promise_method` (a rejection for an exception) of `boa/utils.rs`; `CreateInterfaceObjects` passes `static_members: BindingTables::<D>::STATIC_MEMBERS`, operations then attributes; the global they are given is `D::GlobalScope::from_current_realm` of the current realm |
| `[Cached]`, `[StoreInSlot]` | the getter reads a reserved slot first | written as ordinary attributes. Boa's getter has no slot (only an observable array does), so each read calls the Rust method. No file of the 589 has one (two in `Notification.webidl` are commented out); the test set has one (`TestSequences.names`). A real one that returns an object will need the slot |

## `[Serializable]` and `[Transferable]` need no glue

The two markers are a trait of the interface's struct (`MarkedAsSerializableInIdl`, `MarkedAsTransferableInIdl`), written into the concrete bindings by `CGStructuredCloneMarker`, which is the half of the generator that does not depend on the engine. 20 files have it (15 `[Serializable]` and 6 `[Transferable]`, and one of them has both). Boa's output of the 20 concrete files is the same text as SpiderMonkey's for the impl, and the Boa file of the interface in `Bindings/` has no word of it. `SmallMemberTests.test_the_serializable_and_transferable_markers_need_no_glue_and_are_written_by_the_shared_half` checks both.

The golden to show is `ConcreteBindings/DOMRectBinding.rs` of the real set, which is not a golden file (the small set has no such interface, because the marker's `assert_serializable` needs the embedder's own `serializable` module, which the test build does not have):

```rust
impl script_bindings::structuredclone::MarkedAsSerializableInIdl for DOMRect {
    #[allow(path_statements)]
    fn assert_serializable() {
        crate::dom::bindings::serializable::assert_serializable::<Self>;
    }
}
```

## What the numbers are

The real set (589 files), counted by `measure/stub_count.py`: **523 → 464**. The stubs stay 255. The notes `// boa: not yet written` fall from 226 to 168, all 58 that said `(issue 13)`; the library's `// not yet ported` from 42 to 41 (the marker above SpiderMonkey's `generic_static_promise_method`, which said that the static members of Boa waited; its Boa twin in `boa/utils.rs` is what the generated static operations that return a promise call now). `Document`, `HTMLDocument` and `XMLDocument` have their holder of unforgeable members now that the forwarding setter of `location` is written. The SpiderMonkey digest is unchanged.

## What the tests check

The generator (`SmallMemberTests` in `test_boa.py`): the text of each kind above, the order of the members of the tables, that `toJSON` of a descendant collects its ancestors' attributes first and in the order that SpiderMonkey's `JS_DefineProperty` calls have, that no file of the real set waits for issue 13.

The build (`tests/generator_tests/small_members.rs`): the glue of seven interfaces written by hand in the text that the generator writes, and script that checks the property that each makes: the forwarding setter writes through to the other object, and is a `TypeError` when the attribute it forwards through holds null; the replaceable attribute is replaced on one wrapper alone and comes back with `delete`; the lenient setter ignores the value in strict code; the lenient `this` gives `undefined` for `{}`; `String(object)` is the stringifier's answer; `JSON.stringify` has the attributes in order, ancestors first; `Symbol.unscopables` has the names (an `[Unscopable]` attribute and operation, in member order) and `with` does not see them; the alias is on the global, and not on a global that is not a window; an interface without an interface object has its prototype and no name on the global; the static members are properties of the interface object, not of its prototype. A static operation that returns a promise (`generic_static_promise_method`) is run in `tests/generator_tests/promises.rs`: a failure of its body or of an argument is a rejected promise, never an exception.
