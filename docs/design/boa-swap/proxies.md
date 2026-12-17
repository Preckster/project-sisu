<!-- Copyright (c) Preck.Dev

     This Source Code Form is subject to the terms of the Mozilla Public
     License, v. 2.0. If a copy of the MPL was not distributed with this
     file, You can obtain one at https://mozilla.org/MPL/2.0/. -->

# Indexed and named properties on Boa, and what a read costs

- **Status:** done with issue 20 of [milestone 3](milestone-3.md) (#314), and the observable arrays in [their own document](observable-arrays.md)
- **Date:** 16 December 2026
- **Builds on:** [the wrappers](dom-wrappers.md) (#141), [unforgeable members](unforgeable-members.md) (#310, issue 16), [errors and overloads](milestone-3.md) (#306, issue 12)

An interface with a `getter`, `setter` or `deleter` that has an unsigned long or a DOMString for its first argument gives its objects *indexed* or *named properties*: `list[0]`, `storage.key`, `delete storage.key`. WebIDL calls such an object a *legacy platform object* (<https://webidl.spec.whatwg.org/#legacy-platform-object>), and its internal methods are the standard's, not ordinary ones. SpiderMonkey makes each of them a proxy with a handler of its own. The 589 files have 36 such interfaces (`NodeList`, `HTMLCollection`, `HTMLOptionsCollection`, `DOMTokenList`, `Storage`, `DOMStringMap`, `CSSStyleProperties`, `Document` and its two descendants, and so on); with `Location`, which is cross-origin and waits for 6e, they are the 37 descriptors that the generator calls proxies.

## 1. What was written

| SpiderMonkey (`codegen.py`, `proxyhandler.rs`) | Boa |
| --- | --- |
| `CGDOMJSProxyHandler_get`, `_getOwnPropertyDescriptor`, `_hasOwn`, `_defineProperty`, `_delete`, `_ownPropertyKeys`, `_getOwnEnumerablePropertyKeys` and `_className`: a class of its own for each trap, and for each interface a `DOMProxyHandler` struct with `static` data | `BoaProxy` in `codegen/boa.py`, which writes for each interface the operations as functions (`proxy_indexed_getter`, `proxy_indexed_setter`, `proxy_named_getter`, `proxy_named_setter`, `proxy_named_deleter`, `proxy_length`, `proxy_supported_names`), the table `BindingTables::<D>::PROXY` that holds them and the two extended attributes, and the eight traps (`proxy_get` and the rest, three lines each) that call `js::dom::proxy` with it |
| the body of the getter, setter and deleter, written inline in each trap with SpiderMonkey's `jsid`, `RawMutableHandleValue` and `ObjectOpResult` | the same classes (`CGPerSignatureCall`, `CGProxyIndexedGetter` and so on) write the call and the conversions, and `generic_proxy_getter`, `generic_proxy_setter`, `generic_proxy_deleter`, `generic_proxy_length` and `generic_proxy_names` (`boa/proxyhandler.rs`) unwrap the target, make the `JSContext` and run the body under `wrap_panic` |
| `proxyhandler.rs`: `DOMProxyHandler`, `JSProxyHandlerOwnPropertyKeys`, `get_prototype_if_ordinary`, `ensure_expando_object` and the rest | `js::dom::proxy` (`preck/js/src/boa/dom/proxy.rs`): the algorithm of the standard once, over the table. The table of the traps and what is not matched is at the head of `boa/proxyhandler.rs` |
| `CreateInterfaceObjects`'s `RegisterProxyHandlers`: a handler for each interface, process-wide, `static` | `create_proxy_handler`, the last call of `CreateInterfaceObjects`: a handler object for the interface **in that realm**, kept in the world (`js::dom::set_world_proxy_handler`). `RegisterProxyHandlers` is an empty function that says so |
| `Wrap` makes an object of the proxy class with the handler | `js::dom::wrap` (`wrapper_in`) makes the ordinary wrapper first, with the unforgeable members of issue 16, and then, if the world has a handler for the interface, a `Proxy` around it. The proxy is what `wrap` returns, what the reflector points at and what script sees |
| `UnwrapProxy`, `GetProxyReservedSlot`: the DOM object is in a reserved slot of the proxy | `js::dom::unwrap_dom` and `wrapper_world`, `wrapper_realm` see through the proxy to the wrapper that holds the DOM object (`js::dom::proxy::proxy_target`), with no trap and no context |
| the expando object, in a reserved slot, that holds what script puts on the proxy | none: **the proxy's target is the wrapper**, and what script sets is a property of it |
| `DOMProxyShadowsResult`, `DOMProxyShadows` | not needed (section 4) |

## 2. The design, and why

**The target is the ordinary wrapper.** `Proxy::create` of Boa wants a target and a handler. The target of a DOM proxy is the wrapper that every other interface already has: the DOM object in its native data, the properties of `[LegacyUnforgeable]` members as its own properties (issue 16), and the realm's prototype object as its prototype. Script puts expando properties on it (`list.foo = 1` makes `foo` on the target) and the traps look there last. That is SpiderMonkey's expando object without a second object and without a reserved slot, and it is why `Document`, `HTMLDocument` and `XMLDocument`, which are proxies and have unforgeable members, needed nothing more than issue 16 and this issue together.

**One handler for each interface in each realm, not one for each object.** `JsProxyBuilder` makes a handler object and one function object for each trap it is given every time `build` is called. A page with 10,000 elements that have been asked for their `classList` would pay for 10,000 handlers. `create_proxy_handler` makes the handler and its eight functions once, when the realm defines the interface, and `wrap` passes the same handler to every `Proxy` of the interface (`Proxy` is the intrinsic constructor with the target and the handler). The functions and `Reflect.get`, `Reflect.set`, `Reflect.defineProperty` and `Reflect.deleteProperty` (what the traps hand a property to when it is not one of the interface's) are taken when the world's first handler is made, before script runs, so that script cannot change what they are.

**The traps are generated glue and the algorithm is library.** The generator writes eight traps, three lines each, and the table. What WebIDL says for [[GetOwnProperty]], [[Set]], [[DefineOwnProperty]], [[Delete]], [[OwnPropertyKeys]], [[Get]], [[HasProperty]] and [[PreventExtensions]] of a legacy platform object is in `js::dom::proxy`, once, tested once (`preck/js/tests/dom_proxies.rs`), and the generated text only says which operations the interface has.

**The eight traps are not the eight that the issue listed.** The issue named `get_prototype_of`; a legacy platform object's [[GetPrototypeOf]] is the ordinary one, so the proxy needs no trap for it (Boa asks the target). [[PreventExtensions]], which the standard defines to return false, needs one. So the eight are `get`, `set`, `has`, `get_own_property_descriptor`, `define_property`, `delete_property`, `own_keys` and `prevent_extensions`.

**Key order is the standard's:** the indices of the indexed getter in ascending order (`0..length`), then the supported names that are visible (a name that the object's own properties already have is not listed twice, and `[LegacyUnenumerableNamedProperties]` hides the names from `Object.keys`, `for...in` and `JSON.stringify` but not from `Object.getOwnPropertyNames`), then the target's own properties in their order.

**`[LegacyOverrideBuiltIns]`:** a supported name hides a property of the prototype chain (`names.item` is the name and not the method) only for interfaces that have the attribute; for the others the chain wins. The object's own properties win in both cases (the standard's "named property visibility algorithm"). Where an interface has no named setter a supported name cannot be redefined: `Object.defineProperty` for it throws a `TypeError`, as the standard has it.

**Boa's invariants.** Boa checks every trap against the invariants of ECMAScript (a trap that reports a property as not configurable that the target does not have as not configurable, or an own key twice, is a `TypeError`). The properties that WebIDL gives these objects are all configurable and the target is extensible, so the traps can report them without the target having them. The two places where an invariant bites are `Object.defineProperty(list, 0, { value: x, configurable: false })` on an interface with an indexed setter (WebIDL calls the setter; Boa refuses a trap that makes a property non-configurable that the target does not have), and `Object.preventExtensions(list)`, which WebIDL refuses by returning false. A descriptor that does not say `configurable: false` is fine. No test meets a `TypeError` that is Boa's: `a_long_script_over_every_trap_meets_no_invariant` runs `get`, `set`, `has`, `Reflect.*`, `Object.keys`, `values`, `entries`, `getOwnPropertyNames`, `JSON.stringify`, `for...in`, `Object.assign` and spread, `isFrozen` and `isSealed` over every key of four interfaces, and a single uncaught `TypeError` fails it.

## 3. `unwrap_dom` sees through the proxy

A method called on the proxy (`list.item(0)`) has the proxy as its `this`, and the proxy has no native data. `wrap` therefore gives the proxy one own property that no script can name or list, keyed by a symbol that the library made, whose value is the target. `proxy_target` reads it through `JsObject::borrow().properties()`, which does not run a trap, so `unwrap_dom::<T>(object)` is the same function with the same cost for a proxy as for a plain wrapper plus one property lookup, and `wrapper_world`, `wrapper_realm` and the generated entry points (`generic_method`, `generic_getter`) work unchanged. A method called on the *target* has the same effect (it is the wrapper), and one called on the proxy of another interface is `T`'s own `TypeError`. These are tested by `a_method_called_on_the_proxy_finds_its_object` and `the_wrappers_of_one_interface_share_nothing_that_script_puts_on_them_and_survive_collection`.

## 4. `DOMProxyShadowsResult`

SpiderMonkey's `DOMProxyShadows` hook is a hint to its JIT: whether the proxy shadows a property of its prototype, so that a `get` can skip the trap when it does not. It is a performance feature of one engine's compilers and a different engine has no use for it; Boa has no compiler to tell. The question it answers (does the object itself have this property, before the prototype chain is asked?) is asked by the code as it runs: `named_property_visible` is the whole of it. **It is not needed**, and `proxyhandler.rs` says so in its table of what is not matched.

## 5. The cost of a read

`measure/proxy_reads.rs` (an example of `preck-js`; run it with `cargo run --release -p preck-js --no-default-features --features boa --example proxy_reads`, which is not a step of any workflow, so it has no row in [`docs/checks.md`](../../checks.md)) reads `o[i & 7]` a million times from a script loop, in the realm of a page, for a list that has an indexed getter through the library's proxy and for the same eight strings in a plain array and in an ordinary object, with the cost of the loop itself taken away. Median of five runs, release build, in the team's build container:

| subject | ns for each read, net | against a plain array |
| --- | --- | --- |
| `plain[i & 7]` (an array) | 56.5 | 1.0 |
| `object[i & 7]` (an ordinary object with eight keys) | 78.5 | 1.4 |
| `list[i & 7]`, the proxy with an indexed getter | 337.6 | **6.0** |
| `list[8 + (i & 7)]`, an index that the getter does not support, so the prototype chain is asked | 529.1 | 9.4 |
| `list.mark`, an expando property of the proxy | 508.6 | 9.0 |

**A read through the proxy costs 6.0 times a read of a plain array and 4.3 times a read of an ordinary object; 50 was the threshold.** The threshold is not passed by a factor of eight, so **`host-objects` stays where it is.** Most of the 337.6 ns is the trap's own work (a native function call, `Reflect`-free path for an index, `unwrap_dom`, the conversion of the result) and a miss or an expando read adds the `Reflect.get` hand-over to the target (170 to 190 ns). What this does not measure is the cost of what the getter itself does for a real interface (a layout query for `NodeList`, say) and the cost of memory: a proxy is one more object for each wrapper, plus one property. The memory figure for the 36 interfaces' wrappers is not measured here; the number of such wrappers in a page is small compared with the number of `Element`s, which are not proxies.

## 6. How it is tested

- **`preck/js/tests/dom_proxies.rs`** (22 tests, Boa, with and without `gc-stress`): four model interfaces (an indexed getter and setter, a named getter, setter and deleter, both kinds with `[LegacyUnenumerableNamedProperties]` and no setters, and `[LegacyOverrideBuiltIns]`) over `js::dom::proxy` with traps written by a macro as the generator writes them. Reading, key order, `in`, `hasOwnProperty`, own property descriptors, setting, deleting, `defineProperty`, expando properties, prototype-chain shadowing, strict mode, the invariants, a method and a getter called on the proxy, collections that keep the objects alive, and a long script over every trap. Each test runs on a thread of its own and ends with no wrapper alive.
- **`components/script_bindings/tests/generator_tests/proxies.rs`** (5 tests, Boa, with and without `gc-stress`): `TestIndexed` and `TestNamed`, written by hand in the text that the generator writes over `generic_proxy_*` of `boa/proxyhandler.rs`: the five functions, the table, the eight traps and `create_proxy_handler`, in a page of the test build.
- **`codegen/tests/test_boa.py` `ProxyTests`** (9 tests) and the goldens of `TestIndexed`, `TestNamed` and `TestOverride`: the generated text itself, and that the 36 proxies of the real set have it and `Location` says `6e`.

## 7. What was left

- **The observable arrays** (`observablearray.rs`, 666 lines; the one `adoptedStyleSheets` attribute of the `DocumentOrShadowRoot` mixin, which `Document` and `ShadowRoot` both have) went to a pull request of their own, as issue 20's size rule says, because this one was over 2,000 lines. They are in [observable-arrays.md](observable-arrays.md).
- **`Location`** is cross-origin and keeps its note `6e`; so do `Window` and `DissimilarOriginWindow`.
