// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Iterable, maplike and setlike declarations on Boa (issue 21 of `docs/design/boa-swap/milestone-3.md`, step h),
//! run through the glue that the generator writes: `with_window_page` makes the page's global with the generated
//! `Wrap` of `Window`, which defines every interface of the set from the generated `InterfaceObjectMap`, and the
//! objects of the four interfaces that iterate (`iterable_dom.rs`) are made by the generated `Wrap` of each and
//! given to script by name. Nothing here is written by hand in the text of the generator, so a change to what
//! `CGBoaMembers`, `CGIterableMethodGenerator`'s Boa version or `CGBoaCreateInterfaceObjects` write for these
//! interfaces fails a test.
//!
//! - `Headers` is `iterable<ByteString, ByteString>`, a pair iterable: `entries`, `keys`, `values` and `forEach`
//!   are the interface's own, `[Symbol.iterator]` is `entries` (the same function object), and its iterator is
//!   the interface `HeadersIterator`, whose prototype object has `next` and `%IteratorPrototype%` as its prototype;
//! - `TestMaplike` is `maplike<DOMString, long>` and `TestSetOfNames` is `setlike<DOMString>`: the methods of the
//!   declaration (`get`, `set`, `has`, `delete`, `clear`, `add`) and `size` as well, and their iterators are
//!   `TestMaplikeMaplike` and `TestSetOfNamesSetlike`;
//! - `DOMTokenList` is `iterable<DOMString?>` on an interface with an indexed getter (a value iterable, which has
//!   no iterator interface): `[Symbol.iterator]`, `keys`, `values`, `entries` and `forEach` are the functions of
//!   `Array.prototype`.
//!
//! The iterator walks the entries by index, as the SpiderMonkey build of this crate does (`Iterable`'s
//! `get_value_at_index`): an entry that is added while it iterates is seen, and one that is removed before the
//! iterator has reached it is not; removing an entry **behind** the iterator makes it skip the next one, which an
//! ECMAScript `Map` iterator does not (a test says so).
//!
//! Every test runs on a thread of its own that ends in order and fails if a DOM object is still alive, with or
//! without `gc-stress`.

use js::dom::wrap_object;
use js::interop::object_to_pointer;
use script_bindings::codegen::Globals::Globals;
use script_bindings::reflector::{DomObject, DomObjectWrap, reflect_dom_object};
use script_bindings::root::DomRoot;

use crate::DomTypeHolder;
use crate::dom::bindings::codegen::GenericBindings::HeadersBinding::Headers_Binding::DefineDOMInterface as HeadersDefineDOMInterface;
use crate::dom::bindings::codegen::GenericBindings::TestMaplikeBinding::TestMaplike_Binding::DefineDOMInterface as MaplikeDefineDOMInterface;
use crate::dom::bindings::codegen::GenericBindings::TestSetOfNamesBinding::TestSetOfNames_Binding::DefineDOMInterface as SetlikeDefineDOMInterface;
use crate::dom::types::{DOMTokenList, Headers, TestMaplike, TestSetOfNames, Window};
use crate::harness::{Page, with_window_page};

/// Makes the object as its interface's generated `Wrap` does, in the global of the page, and gives script the
/// wrapper by `name`. The root is the test's to keep: the object is alive as long as it is.
fn publish<T>(page: &mut Page, window: &Window, name: &str, object: T) -> DomRoot<T>
where
    T: DomObject + DomObjectWrap<DomTypeHolder>,
{
    let root = reflect_dom_object::<DomTypeHolder, T, Window>(page.cx(), Box::new(object), window);
    page.define_object(name, root.reflector().get_jsobject().get());
    root
}

/// `Headers` with three pairs, as `headers`.
fn headers(page: &mut Page, window: &Window) -> DomRoot<Headers> {
    let object = Headers::for_a_test();
    object.append("a", "1");
    object.append("b", "2");
    object.append("c", "3");
    publish(page, window, "headers", object)
}

/// `TestMaplike` with `a` as 1, `b` as 2 and `c` as 3, as `map`.
fn map(page: &mut Page, window: &Window) -> DomRoot<TestMaplike> {
    let root = publish(page, window, "map", TestMaplike::for_a_test());
    page.check("map.set('a', 1); map.set('b', 2); map.set('c', 3); return map.size === 3;");
    root
}

/// `TestSetOfNames` with `a`, `b` and `c`, as `set`.
fn set(page: &mut Page, window: &Window) -> DomRoot<TestSetOfNames> {
    let root = publish(page, window, "set", TestSetOfNames::for_a_test());
    page.check("set.add('a'); set.add('b'); set.add('c'); return set.size === 3;");
    root
}

/// `DOMTokenList` of `a`, `b` and `c`, as `list`.
fn list(page: &mut Page, window: &Window) -> DomRoot<DOMTokenList> {
    publish(page, window, "list", DOMTokenList::of(&["a", "b", "c"]))
}

// --- A pair iterable: Headers --------------------------------------------------------------------------------

#[test]
fn a_pair_iterable_is_iterated_by_for_of_by_spread_and_by_its_three_iterators() {
    with_window_page(|page, window| {
        let _headers = headers(page, window);
        page.check(
            "const seen = [];
             for (const [name, value] of headers) seen.push(name + '=' + value);
             return seen.join() === 'a=1,b=2,c=3';",
        );
        page.check("return [...headers].map(pair => pair.join('=')).join() === 'a=1,b=2,c=3';");
        page.check("return [...headers.keys()].join() === 'a,b,c';");
        page.check("return [...headers.values()].join() === '1,2,3';");
        page.check(
            "return [...headers.entries()].map(pair => pair.join('=')).join() === 'a=1,b=2,c=3';",
        );
        // An entry of `entries` is a new array of two items, each time.
        page.check(
            "const first = headers.entries().next().value;
             return Array.isArray(first) && first.length === 2 && first !== headers.entries().next().value;",
        );
    });
}

#[test]
fn the_default_iterator_of_a_pair_iterable_is_its_entries_method() {
    with_window_page(|page, window| {
        let _headers = headers(page, window);
        // `[Symbol.iterator]` is the same function object as `entries`, not a copy, and not enumerable, as
        // WebIDL says; the four operations are enumerable.
        page.check("return Headers.prototype[Symbol.iterator] === Headers.prototype.entries;");
        page.check(
            "const own = Object.getOwnPropertyDescriptor(Headers.prototype, Symbol.iterator);
             return own.enumerable === false && own.writable === true && own.configurable === true;",
        );
        page.check(
            "return ['entries', 'keys', 'values', 'forEach'].every(
                 name => Object.getOwnPropertyDescriptor(Headers.prototype, name).enumerable === true);",
        );
        page.check(
            "return Headers.prototype.entries.length === 0 && Headers.prototype.keys.length === 0 &&
                 Headers.prototype.values.length === 0 && Headers.prototype.forEach.length === 1 &&
                 Headers.prototype.forEach.name === 'forEach';",
        );
    });
}

#[test]
fn an_iterator_follows_the_protocol_and_stays_at_its_end() {
    with_window_page(|page, window| {
        let _headers = headers(page, window);
        page.check(
            "const it = headers.entries();
             const first = it.next();
             if (first.done !== false || first.value.join() !== 'a,1') return false;
             it.next();
             const third = it.next();
             if (third.done !== false || third.value.join() !== 'c,3') return false;
             const end = it.next();
             const again = it.next();
             return end.done === true && end.value === undefined && again.done === true &&
                 again.value === undefined && 'value' in end && 'done' in end;",
        );
        // A key iterator ends in the same way, and `value` is the key.
        page.check(
            "const it = headers.keys();
             it.next(); it.next(); it.next();
             const end = it.next();
             return end.done === true && end.value === undefined;",
        );
        // An iterator is iterable: its `[Symbol.iterator]` (the one of `%IteratorPrototype%`) gives itself.
        page.check("const it = headers.values(); return it[Symbol.iterator]() === it;");
        // A second iterator is its own: it starts from the first entry.
        page.check(
            "const one = headers.keys(), two = headers.keys();
             one.next(); one.next();
             return two.next().value === 'a' && one.next().value === 'c';",
        );
    });
}

#[test]
fn the_prototype_of_an_iterator_is_the_interfaces_own_whose_prototype_is_the_iterator_prototype() {
    with_window_page(|page, window| {
        let _headers = headers(page, window);
        page.check(
            "const iteratorPrototype = Object.getPrototypeOf(Object.getPrototypeOf([][Symbol.iterator]()));
             const it = headers.entries();
             const proto = Object.getPrototypeOf(it);
             return Object.getPrototypeOf(proto) === iteratorPrototype && proto !== iteratorPrototype;",
        );
        // The three iterators of an object, and the iterators of two objects, have the one prototype object.
        page.check(
            "const proto = Object.getPrototypeOf(headers.entries());
             return Object.getPrototypeOf(headers.keys()) === proto && Object.getPrototypeOf(headers.values()) === proto;",
        );
        // Its class string is the interface's name and ` Iterator`, which `Object.prototype.toString` says.
        page.check(
            "return Object.prototype.toString.call(headers.entries()) === '[object Headers Iterator]' &&
                 Object.getPrototypeOf(headers.entries())[Symbol.toStringTag] === 'Headers Iterator';",
        );
        // Its only own string-keyed property is `next`: there is no interface object (no `constructor`), and no
        // name on the global.
        page.check(
            "const proto = Object.getPrototypeOf(headers.entries());
             const next = Object.getOwnPropertyDescriptor(proto, 'next');
             return Object.getOwnPropertyNames(proto).join() === 'next' && next.enumerable === true &&
                 next.writable === true && next.configurable === true && proto.next.length === 0 &&
                 proto.next.name === 'next';",
        );
        page.check(
            "return typeof HeadersIterator === 'undefined' && typeof TestMaplikeMaplike === 'undefined';",
        );
        // `next` on something that is not an iterator of this interface is a `TypeError`: an ordinary object, an
        // iterator of another interface, and the prototype object itself.
        let next = "Object.getPrototypeOf(headers.entries()).next";
        assert!(page.throws("TypeError", &format!("{next}.call({{}});")));
        assert!(page.throws("TypeError", &format!("{next}.call(undefined);")));
        assert!(page.throws(
            "TypeError",
            &format!("{next}.call(Object.getPrototypeOf(headers.entries()));")
        ));
        assert!(page.throws("TypeError", &format!("{next}.call([][Symbol.iterator]());")));
    });
}

#[test]
fn the_iterator_prototype_is_the_realms_even_if_the_array_iterator_prototype_was_changed() {
    // `%ArrayIteratorPrototype%.[[Prototype]]` is script's to change; `%IteratorPrototype%` (`Iterator.prototype`)
    // is the realm's. A page that has changed the first before the realm's first iterator is wrapped must neither
    // crash the page nor decide what the iterator prototype is.
    for change in [
        "null",
        "{ fake: 1 }",
        "Object.create(null)",
        "Object.getPrototypeOf(Object.getPrototypeOf(Object.getPrototypeOf([][Symbol.iterator]())))",
    ] {
        with_window_page(move |page, window| {
            let _headers = headers(page, window);
            page.check(&format!(
                "Object.setPrototypeOf(Object.getPrototypeOf([][Symbol.iterator]()), {change}); return true;"
            ));
            // The first iterator of the realm is made after the change.
            page.check(
                "const proto = Object.getPrototypeOf(headers.entries());
                 return Object.getPrototypeOf(proto) === Iterator.prototype && proto !== Iterator.prototype;",
            );
            // It is an iterator that works, and the interface's other iterators have the same prototype.
            page.check("return [...headers.keys()].join() === 'a,b,c';");
            page.check(
                "return Object.getPrototypeOf(headers.values()) === Object.getPrototypeOf(headers.entries()) &&
                     headers.values()[Symbol.iterator] === Iterator.prototype[Symbol.iterator];",
            );
        });
    }
}

#[test]
fn for_each_gives_the_object_of_the_world_that_it_was_called_in_as_the_third_argument() {
    with_window_page(|page, window| {
        let first = headers(page, window);
        // The same DOM object in a second world: its wrapper there is another object, with the prototype object of
        // that world, and `forEach` called from there must give the function that one.
        page.in_another_world(1, u32::from(Globals::WINDOW.bits()), |second| {
            let global = second.global_handle();
            second.in_the_realm(|realm| HeadersDefineDOMInterface::<DomTypeHolder>(realm, global));
            let wrapper = second.in_the_realm(|realm| {
                let wrapper = wrap_object(&*first, realm);
                object_to_pointer(realm, &wrapper)
            });
            second.define_object("headers", wrapper);
            second.check(
                "const calls = [];
                 headers.forEach(function (value, key, object) {
                     calls.push([key + value, object === headers,
                         Object.getPrototypeOf(object) === Headers.prototype].join(':'));
                 });
                 return calls.join('|') === 'a1:true:true|b2:true:true|c3:true:true';",
            );
        });
        // The first world is as it was: its own wrapper, with its own prototype object.
        page.check(
            "const calls = [];
             headers.forEach((value, key, object) => calls.push(object === headers));
             return calls.join() === 'true,true,true';",
        );
    });
}

#[test]
fn set_of_a_maplike_and_add_of_a_setlike_give_the_object_of_the_world_that_they_were_called_in() {
    with_window_page(|page, window| {
        let first_map = map(page, window);
        let first_set = set(page, window);
        page.in_another_world(1, u32::from(Globals::WINDOW.bits()), |second| {
            let global = second.global_handle();
            second.in_the_realm(|realm| {
                MaplikeDefineDOMInterface::<DomTypeHolder>(realm, global);
                SetlikeDefineDOMInterface::<DomTypeHolder>(realm, global);
            });
            let (map_wrapper, set_wrapper) = second.in_the_realm(|realm| {
                let map_wrapper = wrap_object(&*first_map, realm);
                let set_wrapper = wrap_object(&*first_set, realm);
                (
                    object_to_pointer(realm, &map_wrapper),
                    object_to_pointer(realm, &set_wrapper),
                )
            });
            second.define_object("map", map_wrapper);
            second.define_object("set", set_wrapper);
            second.check("return map.set('d', 4) === map && Object.getPrototypeOf(map.set('e', 5)) === TestMaplike.prototype;");
            second.check("return set.add('d') === set && Object.getPrototypeOf(set.add('e')) === TestSetOfNames.prototype;");
        });
        // In the first world they are the first world's wrappers, as they were.
        page.check("return map.set('f', 6) === map && set.add('f') === set;");
    });
}

#[test]
fn for_each_calls_the_function_with_this_the_value_the_key_and_the_object() {
    with_window_page(|page, window| {
        let _headers = headers(page, window);
        page.check(
            "const calls = [];
             const thisArg = { tag: 'me' };
             const result = headers.forEach(function (value, key, object) {
                 calls.push([this === thisArg, value, key, object === headers, arguments.length].join(':'));
             }, thisArg);
             return result === undefined &&
                 calls.join('|') === 'true:1:a:true:3|true:2:b:true:3|true:3:c:true:3';",
        );
        // With no `thisArg`, `this` is `undefined` for a function in strict mode.
        page.check(
            "let seen = 0;
             headers.forEach(function () { 'use strict'; if (this === undefined) seen++; });
             return seen === 3;",
        );
        // An arrow function has the `this` that it was made with.
        page.check("let n = 0; headers.forEach(() => { n++; }); return n === 3;");
        assert!(page.throws("TypeError", "headers.forEach();"));
        assert!(page.throws("TypeError", "headers.forEach(1);"));
        assert!(page.throws("TypeError", "headers.forEach({});"));
        // The generated text says so itself, and not the call of something that cannot be called.
        page.check(
            "try { headers.forEach({}); return false; } catch (error) {
                 return error instanceof TypeError
                     && error.message === 'Argument 1 of Headers.forEach is not callable.';
             }",
        );
        assert!(page.throws("TypeError", "headers.forEach(null);"));
        assert!(page.throws("TypeError", "Headers.prototype.forEach.call({}, () => {});"));
    });
}

#[test]
fn an_exception_of_the_function_of_for_each_is_thrown_and_stops_the_loop() {
    with_window_page(|page, window| {
        let _headers = headers(page, window);
        page.check(
            "let calls = 0;
             try {
                 headers.forEach(() => { calls++; throw new RangeError('stop'); });
             } catch (error) {
                 return error instanceof RangeError && error.message === 'stop' && calls === 1;
             }
             return false;",
        );
        // The page is usable after it: the iteration state is not kept in the interface.
        page.check("return [...headers.keys()].join() === 'a,b,c';");
    });
}

#[test]
fn a_pair_iterable_that_gets_an_entry_while_an_iterator_is_part_way_shows_it_to_the_iterator() {
    with_window_page(|page, window| {
        let headers = headers(page, window);
        // The iterator reads the length at every step, so a pair that is added after it has started is visited.
        page.check("globalThis.it = headers.keys(); it.next(); return true;");
        headers.append("d", "4");
        page.check("return [...it].join() === 'b,c,d';");
        // And one that is taken away from the front shortens what is left, as the walk is by index.
        page.check("globalThis.it2 = headers.keys(); it2.next(); return true;");
        headers.remove_first();
        page.check("return [...it2].join() === 'c,d';");
    });
}

// --- A maplike: TestMaplike -------------------------------------------------------------------------------------

#[test]
fn a_maplike_has_size_get_set_has_delete_and_clear() {
    with_window_page(|page, window| {
        let _map = publish(page, window, "map", TestMaplike::for_a_test());
        // `get` of a key that the map has not gives `null` (the `Option` that the Rust side answers with, as on
        // SpiderMonkey's build of the crate), which WebIDL's `maplike` would have `undefined`.
        page.check("return map.size === 0 && map.get('a') === null && map.has('a') === false;");
        // `set` returns the map, so that calls chain; a second `set` of a key changes its value, not its place.
        page.check(
            "const chained = map.set('a', 1).set('b', 2).set('c', 3);
             map.set('a', 10);
             return chained === map && map.size === 3 && map.get('a') === 10 && map.get('b') === 2 &&
                 map.has('c') === true && [...map.keys()].join() === 'a,b,c';",
        );
        // `delete` says whether there was a key.
        page.check(
            "return map.delete('b') === true && map.delete('b') === false && map.size === 2;",
        );
        // The value is a `long`: a string that is a number is converted, a fraction is cut.
        page.check("map.set('n', '7'); map.set('f', 2.9); return map.get('n') === 7 && map.get('f') === 2;");
        page.check("return map.clear() === undefined && map.size === 0 && [...map].length === 0;");
        // The members are enumerable operations and an accessor on the prototype object.
        page.check(
            "const names = ['get', 'set', 'has', 'delete', 'clear', 'entries', 'keys', 'values', 'forEach'];
             const size = Object.getOwnPropertyDescriptor(TestMaplike.prototype, 'size');
             return names.every(name => Object.getOwnPropertyDescriptor(TestMaplike.prototype, name).enumerable) &&
                 typeof size.get === 'function' && size.set === undefined;",
        );
        page.check(
            "return TestMaplike.prototype.get.length === 1 && TestMaplike.prototype.set.length === 2 &&
                 TestMaplike.prototype.has.length === 1 && TestMaplike.prototype.delete.length === 1 &&
                 TestMaplike.prototype.clear.length === 0;",
        );
        assert!(page.throws("TypeError", "map.get();"));
        assert!(page.throws("TypeError", "map.set('a');"));
        assert!(page.throws("TypeError", "TestMaplike.prototype.get.call({}, 'a');"));
        assert!(page.throws(
            "TypeError",
            "Object.getOwnPropertyDescriptor(TestMaplike.prototype, 'size').get.call({});"
        ));
    });
}

#[test]
fn a_maplike_is_iterated_in_the_order_that_its_keys_were_first_set() {
    with_window_page(|page, window| {
        let _map = map(page, window);
        page.check("return [...map].map(pair => pair.join('=')).join() === 'a=1,b=2,c=3';");
        page.check(
            "return [...map.keys()].join() === 'a,b,c' && [...map.values()].join() === '1,2,3';",
        );
        page.check(
            "return TestMaplike.prototype[Symbol.iterator] === TestMaplike.prototype.entries;",
        );
        page.check(
            "const calls = [];
             const thisArg = {};
             map.forEach(function (value, key, object) {
                 calls.push([this === thisArg, value, key, object === map].join(':'));
             }, thisArg);
             return calls.join('|') === 'true:1:a:true|true:2:b:true|true:3:c:true';",
        );
        page.check(
            "const it = map.entries();
             return Object.prototype.toString.call(it) === '[object TestMaplike Maplike]' &&
                 Object.getPrototypeOf(it) === Object.getPrototypeOf(map.keys());",
        );
    });
}

#[test]
fn a_map_that_is_changed_while_it_is_iterated_gives_what_is_in_it_when_the_iterator_gets_there() {
    with_window_page(|page, window| {
        let _map = map(page, window);
        // An entry that is added during the loop is visited.
        page.check(
            "const seen = [];
             for (const [key] of map) { seen.push(key); if (key === 'a') map.set('d', 4); }
             return seen.join() === 'a,b,c,d';",
        );
        // One that is removed before the iterator reaches it is not.
        page.check(
            "const seen = [];
             for (const [key] of map) { seen.push(key); if (key === 'a') map.delete('b'); }
             return seen.join() === 'a,c,d';",
        );
        // A value that is changed is the new one when the iterator gets there.
        page.check(
            "const seen = [];
             for (const [key, value] of map) { seen.push(key + value); if (key === 'a') map.set('c', 30); }
             return seen.join() === 'a1,c30,d4';",
        );
        // `clear` ends the loop.
        page.check(
            "let n = 0;
             for (const entry of map) { n++; map.clear(); }
             return n === 1 && map.size === 0;",
        );
        // `forEach` asks the size at every step too.
        page.check(
            "map.set('a', 1).set('b', 2);
             const seen = [];
             map.forEach((value, key) => { seen.push(key); if (key === 'a') map.set('z', 26); });
             return seen.join() === 'a,b,z';",
        );
    });
}

#[test]
fn removing_the_entry_that_was_just_visited_skips_the_next_one_as_the_index_based_iterator_does() {
    with_window_page(|page, window| {
        let _map = map(page, window);
        // The iterator keeps an index, as the SpiderMonkey build of the crate does; an ECMAScript `Map` iterator
        // would give `a,b,c` here. The crate's implementation is shared, and the test says what it does.
        page.check(
            "const seen = [];
             for (const [key] of map) { seen.push(key); if (key === 'a') map.delete('a'); }
             return seen.join() === 'a,c';",
        );
    });
}

// --- A setlike: TestSetOfNames ------------------------------------------------------------------------------------

#[test]
fn a_setlike_has_size_add_has_delete_and_clear() {
    with_window_page(|page, window| {
        let _set = publish(page, window, "set", TestSetOfNames::for_a_test());
        page.check("return set.size === 0 && set.has('a') === false;");
        // `add` returns the set, and a name that is in it is not added again.
        page.check(
            "const chained = set.add('a').add('b').add('a');
             return chained === set && set.size === 2 && set.has('a') && set.has('b') && !set.has('c');",
        );
        page.check(
            "return set.delete('a') === true && set.delete('a') === false && set.size === 1;",
        );
        page.check("return set.clear() === undefined && set.size === 0;");
        page.check(
            "return TestSetOfNames.prototype.add.length === 1 && TestSetOfNames.prototype.has.length === 1 &&
                 TestSetOfNames.prototype.delete.length === 1 && TestSetOfNames.prototype.clear.length === 0;",
        );
        // A setlike has no `get` and no `set`.
        page.check(
            "return !('get' in TestSetOfNames.prototype) && !('set' in TestSetOfNames.prototype);",
        );
        assert!(page.throws("TypeError", "set.add();"));
        assert!(page.throws("TypeError", "TestSetOfNames.prototype.add.call({}, 'a');"));
    });
}

#[test]
fn a_setlike_is_iterated_by_its_values_which_are_its_keys() {
    with_window_page(|page, window| {
        let _set = set(page, window);
        page.check("return [...set].join() === 'a,b,c' && [...set.values()].join() === 'a,b,c';");
        page.check("return [...set.keys()].join() === 'a,b,c';");
        // An entry is the pair of the value with itself.
        page.check(
            "return [...set.entries()].map(pair => pair.join('=')).join() === 'a=a,b=b,c=c';",
        );
        // `[Symbol.iterator]` is `values` for a setlike (and `entries` for a maplike).
        page.check(
            "return TestSetOfNames.prototype[Symbol.iterator] === TestSetOfNames.prototype.values;",
        );
        page.check(
            "const calls = [];
             const thisArg = {};
             set.forEach(function (value, key, object) {
                 calls.push([this === thisArg, value, key, object === set].join(':'));
             }, thisArg);
             return calls.join('|') === 'true:a:a:true|true:b:b:true|true:c:c:true';",
        );
        page.check(
            "const seen = [];
             for (const name of set) { seen.push(name); if (name === 'a') set.add('d'); }
             return seen.join() === 'a,b,c,d';",
        );
        page.check(
            "return Object.prototype.toString.call(set.values()) === '[object TestSetOfNames Setlike]';",
        );
    });
}

// --- A value iterable on an indexed getter: DOMTokenList --------------------------------------------------------

#[test]
fn a_value_iterable_has_the_functions_of_array_prototype() {
    with_window_page(|page, window| {
        let _list = list(page, window);
        // The functions are the very objects that `Array.prototype` has (WebIDL says so; SpiderMonkey's self-hosted
        // clones are not), under their own names, and `[Symbol.iterator]` is `values`.
        page.check(
            "const proto = DOMTokenList.prototype;
             return proto[Symbol.iterator] === Array.prototype.values && proto.values === Array.prototype.values &&
                 proto.keys === Array.prototype.keys && proto.entries === Array.prototype.entries &&
                 proto.forEach === Array.prototype.forEach;",
        );
        page.check(
            "const proto = DOMTokenList.prototype;
             const iterator = Object.getOwnPropertyDescriptor(proto, Symbol.iterator);
             const keys = Object.getOwnPropertyDescriptor(proto, 'keys');
             return iterator.enumerable === false && iterator.writable && iterator.configurable &&
                 keys.enumerable === true && keys.writable && keys.configurable;",
        );
        page.check("return [...list].join() === 'a,b,c' && [...list.values()].join() === 'a,b,c';");
        page.check("return [...list.keys()].join() === '0,1,2';");
        page.check(
            "return [...list.entries()].map(pair => pair.join('=')).join() === '0=a,1=b,2=c';",
        );
        page.check(
            "const seen = [];
             for (const token of list) seen.push(token);
             return seen.join() === 'a,b,c';",
        );
        page.check(
            "const calls = [];
             const thisArg = {};
             list.forEach(function (value, index, object) {
                 calls.push([this === thisArg, value, index, object === list].join(':'));
             }, thisArg);
             return calls.join('|') === 'true:a:0:true|true:b:1:true|true:c:2:true';",
        );
        // The iterator is an Array iterator: this interface has no iterator interface of its own.
        page.check(
            "return Object.prototype.toString.call(list.values()) === '[object Array Iterator]';",
        );
    });
}

// --- The collector -----------------------------------------------------------------------------------------------

#[test]
fn an_iterator_keeps_its_object_alive_and_an_object_that_is_dropped_is_freed_with_its_iterators() {
    with_window_page(|page, window| {
        let map = map(page, window);
        let headers = headers(page, window);
        page.check("globalThis.mapIterator = map.entries(); globalThis.headersIterator = headers.keys(); return true;");
        // Script does not hold the objects, and Rust does not either: the iterators are what holds them.
        page.check("delete globalThis.map; delete globalThis.headers; return true;");
        drop(map);
        drop(headers);
        js::dom::testing::collect();
        page.check(
            "const first = mapIterator.next().value;
             const key = headersIterator.next().value;
             return first.join() === 'a,1' && key === 'a';",
        );
        js::dom::testing::collect();
        page.check("return [...mapIterator].length === 2 && [...headersIterator].length === 2;");
        // An iterator that is dropped by script goes with its object on the next collection.
        page.check(
            "delete globalThis.mapIterator; delete globalThis.headersIterator; return true;",
        );
        js::dom::testing::collect();
    });
}

#[test]
fn for_each_converts_each_value_while_the_collector_runs_and_the_loop_goes_on() {
    with_window_page(|page, window| {
        // Under `gc-stress` the collector runs at every allocation, so the loop's own values (the converted value
        // and key of each call, which it roots) and the strings that the callback makes are collected around.
        let _map = map(page, window);
        page.check(
            "const seen = [];
             map.forEach((value, key) => { seen.push(key + value + String(seen.length)); });
             return seen.join() === 'a10,b21,c32';",
        );
        let _headers = headers(page, window);
        js::dom::testing::collect();
        page.check(
            "const seen = [];
             headers.forEach((value, key) => seen.push(key + value));
             return seen.join() === 'a1,b2,c3';",
        );
    });
}
