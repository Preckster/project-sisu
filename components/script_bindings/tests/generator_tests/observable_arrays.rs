// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Observable arrays on Boa (issue 20 of `docs/design/boa-swap/milestone-3.md`): the attributes of
//! `TestObservableArray` (`codegen/tests/webidls/`), `names` with `DOMString` items and `targets` with
//! `EventTarget` items, as script sees them.
//!
//! ```webidl
//! interface TestObservableArray {
//!   attribute ObservableArray<DOMString> names;
//!   attribute ObservableArray<EventTarget> targets;
//! };
//! ```
//!
//! As in `proxies.rs` the generated glue is written by hand **in the text that the generator writes**
//! (`BoaObservableArrays` and `CGBoaGetter`/`CGBoaSetter` in `codegen/boa.py`, which the golden
//! `TestObservableArrayBinding.rs` under `codegen/tests/golden/boa/` records and the build of the 589 files
//! compiles), less the `<D>` and the `throw_dom_exception` that the test build writes as a function: the getter and
//! the setter over `generic_observable_getter` and `generic_observable_setter` of `observablearray.rs`, the two
//! algorithms of each attribute over `generic_observable_set` and `generic_observable_delete`, and the table. What
//! these tests run is the library's own (`js::dom::observable_array`) and the crate's `observablearray.rs`; the
//! algorithm of the array, with the standard's cases, is tested in `preck/js/tests/dom_observable_arrays.rs`.
//!
//! The struct keeps a log of what its `OnSet…` and `OnDelete…` were told, which is how the tests see the order of
//! the steps. Every test runs on a thread of its own that ends in order and fails if a DOM object is still alive,
//! with or without `gc-stress`.

#![allow(
    non_snake_case,
    unused_variables,
    clippy::let_unit_value,
    clippy::needless_return
)]

use dom_struct::dom_struct;
use js::context::JSContext;
use js::conversions::{ConversionResult, FromJSValConvertible, ToJSValConvertible};
use js::dom::interface::{
    Attributes, Context, Function, JsObject, JsResult, JsValue, Member, prototype_object,
};
use js::dom::testing::collect;
use js::dom::{set_world_prototype, wrap_object};
use js::error::throw_type_error;
use js::interop::object_to_pointer;
use js::jsval::UndefinedValue;
use js::rooted;
use js::rust::HandleValue;
use script_bindings::cell::DomRefCell;
use script_bindings::conversions::{StringificationBehavior, root_from_handlevalue};
use script_bindings::domstring::DOMString;
use script_bindings::error::{Error, ErrorResult};
use script_bindings::root::{DomRoot, MaybeUnreflectedDom};
use script_bindings::utils::generic_method;

use crate::arguments::throw_dom_exception;
use crate::dom::types::EventTarget;
use crate::harness::Page;
use crate::{ID, Reflector, with_page};

// --- The interface -------------------------------------------------------------------------------

/// The DOM struct, with a log of what the steps of its attributes were told.
#[dom_struct]
struct TestObservableArray {
    reflector_: Reflector,
    #[ignore_malloc_size_of = "a test struct"]
    log: DomRefCell<Vec<String>>,
}

script_bindings::bridge!(unsafe TestObservableArray);

/// What the `…Methods` trait is: the steps of the two attributes. A value `refuse` is refused with an
/// `InvalidStateError`, as a step of the browser's refuses a style sheet that it cannot adopt.
impl TestObservableArray {
    fn OnSetNames(&self, _cx: &mut JSContext, value: DOMString, index: u32) -> ErrorResult {
        if value.str() == "refuse" {
            return Err(Error::InvalidState(Some("refused".to_owned())));
        }
        self.log
            .borrow_mut()
            .push(format!("names set {index} {}", &*value.str()));
        Ok(())
    }

    fn OnDeleteNames(&self, _cx: &mut JSContext, value: DOMString, index: u32) -> ErrorResult {
        self.log
            .borrow_mut()
            .push(format!("names delete {index} {}", &*value.str()));
        Ok(())
    }

    fn OnSetTargets(
        &self,
        _cx: &mut JSContext,
        _value: DomRoot<EventTarget>,
        index: u32,
    ) -> ErrorResult {
        self.log.borrow_mut().push(format!("targets set {index}"));
        Ok(())
    }

    fn OnDeleteTargets(
        &self,
        _cx: &mut JSContext,
        _value: DomRoot<EventTarget>,
        index: u32,
    ) -> ErrorResult {
        self.log
            .borrow_mut()
            .push(format!("targets delete {index}"));
        Ok(())
    }
}

// --- The glue of `names` ---------------------------------------------------------------------------

fn get_names(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    script_bindings::observablearray::generic_observable_getter::<TestObservableArray>(
        this,
        context,
        OBSERVABLE_NAMES,
    )
}

fn set_names(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    script_bindings::observablearray::generic_observable_setter::<TestObservableArray>(
        this,
        args,
        context,
        OBSERVABLE_NAMES,
        |cx, this, args, values| {
            let arg0: Vec<DOMString> = match FromJSValConvertible::from_jsval(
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
            rooted!(&in(cx) let mut val = UndefinedValue());
            for i in 0..arg0.len() {
                ((&arg0)[i]).to_jsval(cx, val.handle_mut());
                values.push(js::dom::interface::value_of(val.handle()));
            }
            true
        },
    )
}

fn observable_names_delete_steps(
    cx: &mut JSContext,
    this: &TestObservableArray,
    value: HandleValue,
    index: u32,
) -> bool {
    let decl: DOMString =
        match FromJSValConvertible::from_jsval(cx, value, StringificationBehavior::Default) {
            Ok(ConversionResult::Success(value)) => value,
            Ok(ConversionResult::Failure(error)) => {
                throw_type_error(cx, error.as_ref());
                debug_assert!(
                    false,
                    "ObservableArray backing list element had the wrong type"
                );
                return false;
            },
            _ => {
                debug_assert!(
                    false,
                    "ObservableArray backing list element had the wrong type"
                );
                return false;
            },
        };
    if let Err(e) = this.OnDeleteNames(cx, decl, index) {
        throw_dom_exception(cx, e);
        return false;
    }
    true
}

fn observable_names_delete(
    context: &mut Context,
    owner: &JsObject,
    value: &JsValue,
    index: u32,
) -> JsResult<()> {
    script_bindings::observablearray::generic_observable_delete::<TestObservableArray>(
        context,
        owner,
        value,
        |cx, this, value| observable_names_delete_steps(cx, this, value, index),
    )
}

fn observable_names_set(
    context: &mut Context,
    owner: &JsObject,
    value: &JsValue,
    index: u32,
    replaced: Option<&JsValue>,
) -> JsResult<JsValue> {
    script_bindings::observablearray::generic_observable_set::<TestObservableArray>(
        context,
        owner,
        value,
        replaced,
        |cx, this, value, replaced, mut stored| {
            let decl: DOMString =
                match FromJSValConvertible::from_jsval(cx, value, StringificationBehavior::Default)
                {
                    Ok(ConversionResult::Success(value)) => value,
                    Ok(ConversionResult::Failure(error)) => {
                        throw_type_error(cx, error.as_ref());
                        return false;
                    },
                    _ => {
                        return false;
                    },
                };
            if let Some(old) = replaced &&
                !observable_names_delete_steps(cx, this, old, index)
            {
                return false;
            }
            decl.to_jsval(cx, stored.reborrow());
            if let Err(e) = this.OnSetNames(cx, decl, index) {
                throw_dom_exception(cx, e);
                return false;
            }
            true
        },
    )
}

/// `BindingTables::<D>::OBSERVABLE_NAMES`.
const OBSERVABLE_NAMES: &js::dom::observable_array::ObservableArrayOperations =
    &js::dom::observable_array::ObservableArrayOperations {
        prototype_id: ID::TestObservableArray as u16,
        index: 0,
        on_set: observable_names_set,
        on_delete: observable_names_delete,
    };

// --- The glue of `targets` ---------------------------------------------------------------------------

fn get_targets(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    script_bindings::observablearray::generic_observable_getter::<TestObservableArray>(
        this,
        context,
        OBSERVABLE_TARGETS,
    )
}

fn set_targets(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    script_bindings::observablearray::generic_observable_setter::<TestObservableArray>(
        this,
        args,
        context,
        OBSERVABLE_TARGETS,
        |cx, this, args, values| {
            let arg0: Vec<DomRoot<EventTarget>> =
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
            rooted!(&in(cx) let mut val = UndefinedValue());
            for i in 0..arg0.len() {
                ((&arg0)[i]).to_jsval(cx, val.handle_mut());
                values.push(js::dom::interface::value_of(val.handle()));
            }
            true
        },
    )
}

fn observable_targets_delete_steps(
    cx: &mut JSContext,
    this: &TestObservableArray,
    value: HandleValue,
    index: u32,
) -> bool {
    let decl: DomRoot<EventTarget> = if value.get().is_object() {
        match root_from_handlevalue(cx, value) {
            Ok(val) => val,
            Err(()) => {
                throw_type_error(
                    cx,
                    c"Element in ObservableArray backing list does not implement interface EventTarget.",
                );
                debug_assert!(
                    false,
                    "ObservableArray backing list element had the wrong type"
                );
                return false;
            },
        }
    } else {
        throw_type_error(
            cx,
            c"Element in ObservableArray backing list is not an object.",
        );
        debug_assert!(
            false,
            "ObservableArray backing list element had the wrong type"
        );
        return false;
    };
    if let Err(e) = this.OnDeleteTargets(cx, decl, index) {
        throw_dom_exception(cx, e);
        return false;
    }
    true
}

fn observable_targets_delete(
    context: &mut Context,
    owner: &JsObject,
    value: &JsValue,
    index: u32,
) -> JsResult<()> {
    script_bindings::observablearray::generic_observable_delete::<TestObservableArray>(
        context,
        owner,
        value,
        |cx, this, value| observable_targets_delete_steps(cx, this, value, index),
    )
}

fn observable_targets_set(
    context: &mut Context,
    owner: &JsObject,
    value: &JsValue,
    index: u32,
    replaced: Option<&JsValue>,
) -> JsResult<JsValue> {
    script_bindings::observablearray::generic_observable_set::<TestObservableArray>(
        context,
        owner,
        value,
        replaced,
        |cx, this, value, replaced, mut stored| {
            let decl: DomRoot<EventTarget> = if value.get().is_object() {
                match root_from_handlevalue(cx, value) {
                    Ok(val) => val,
                    Err(()) => {
                        throw_type_error(
                            cx,
                            c"Element in ObservableArray backing list does not implement interface EventTarget.",
                        );
                        return false;
                    },
                }
            } else {
                throw_type_error(
                    cx,
                    c"Element in ObservableArray backing list is not an object.",
                );
                return false;
            };
            if let Some(old) = replaced &&
                !observable_targets_delete_steps(cx, this, old, index)
            {
                return false;
            }
            decl.to_jsval(cx, stored.reborrow());
            if let Err(e) = this.OnSetTargets(cx, decl, index) {
                throw_dom_exception(cx, e);
                return false;
            }
            true
        },
    )
}

/// `BindingTables::<D>::OBSERVABLE_TARGETS`.
const OBSERVABLE_TARGETS: &js::dom::observable_array::ObservableArrayOperations =
    &js::dom::observable_array::ObservableArrayOperations {
        prototype_id: ID::TestObservableArray as u16,
        index: 1,
        on_set: observable_targets_set,
        on_delete: observable_targets_delete,
    };

// --- The rest of the prototype object -------------------------------------------------------------

/// `log()`: what the steps were told so far, one line each, joined with `;`. Not WebIDL: the test's own window on
/// the struct.
fn log(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_method::<TestObservableArray>(this, args, context, 0, |cx, this, args, rval| {
        this.log.borrow().join(";").to_jsval(cx, rval);
        true
    })
}

/// `clearLog()`.
fn clear_log(this: &JsValue, args: &[JsValue], context: &mut Context) -> JsResult<JsValue> {
    generic_method::<TestObservableArray>(this, args, context, 0, |cx, this, args, rval| {
        this.log.borrow_mut().clear();
        true
    })
}

const MEMBERS: &[Member] = &[
    Member {
        name: "log",
        length: 0,
        function: Function::Method(log),
        attributes: Attributes::OPERATION,
        condition: None,
    },
    Member {
        name: "clearLog",
        length: 0,
        function: Function::Method(clear_log),
        attributes: Attributes::OPERATION,
        condition: None,
    },
    Member {
        name: "names",
        length: 0,
        function: Function::Accessor {
            getter: get_names,
            setter: Some(set_names),
        },
        attributes: Attributes::ATTRIBUTE,
        condition: None,
    },
    Member {
        name: "targets",
        length: 0,
        function: Function::Accessor {
            getter: get_targets,
            setter: Some(set_targets),
        },
        attributes: Attributes::ATTRIBUTE,
        condition: None,
    },
];

// --- The page ------------------------------------------------------------------------------------

/// The page with two objects of the interface (`o` and `p`) and two `EventTarget`s (`t` and `u`).
fn with_the_interface(test: impl FnOnce(&mut Page<'_>) + Send + 'static) {
    with_page(|page| {
        let global = page.global_object();
        let (roots, objects) = page.in_the_realm(|realm| {
            for (id, members) in [
                (ID::TestObservableArray, MEMBERS),
                (ID::EventTarget, &[][..]),
            ] {
                let prototype = prototype_object(realm, &global, None, members);
                set_world_prototype(realm, id as u16, &prototype);
            }
            let make = || {
                MaybeUnreflectedDom::from_box(Box::new(TestObservableArray {
                    reflector_: Reflector::new(),
                    log: DomRefCell::new(Vec::new()),
                }))
                .into_root()
            };
            let (o, p) = (make(), make());
            let t = MaybeUnreflectedDom::from_box(Box::new(EventTarget::for_a_test())).into_root();
            let u = MaybeUnreflectedDom::from_box(Box::new(EventTarget::for_a_test())).into_root();
            let objects = [
                ("o", wrap_object(&*o, realm)),
                ("p", wrap_object(&*p, realm)),
                ("t", wrap_object(&*t, realm)),
                ("u", wrap_object(&*u, realm)),
            ]
            .map(|(name, wrapper)| (name, object_to_pointer(realm, &wrapper)));
            ((o, p, t, u), objects)
        });
        for (name, object) in objects {
            page.define_object(name, object);
        }
        drop(roots);
        test(page);
    });
}

// --- The tests -----------------------------------------------------------------------------------

#[test]
fn the_attribute_is_an_array_that_is_the_same_object_each_time() {
    with_the_interface(|page| {
        page.check(
            "return Array.isArray(o.names) && Array.isArray(o.targets) && o.names === o.names &&
                o.targets === o.targets && o.names !== o.targets && o.names !== p.names;",
        );
        page.check(
            "return Object.getPrototypeOf(o.names) === Array.prototype && o.names instanceof Array &&
                o.names.length === 0 && Reflect.ownKeys(o).length === 0;",
        );
        // The attribute is an accessor of the prototype object, as any attribute is.
        page.check(
            "const d = Object.getOwnPropertyDescriptor(Object.getPrototypeOf(o), 'names');
            return typeof d.get === 'function' && typeof d.set === 'function' && d.enumerable && d.configurable;",
        );
        assert!(page.throws(
            "TypeError",
            "Object.getOwnPropertyDescriptor(Object.getPrototypeOf(o), 'names').get.call({});"
        ));
        assert!(page.throws(
            "TypeError",
            "Object.getOwnPropertyDescriptor(Object.getPrototypeOf(o), 'names').set.call({}, []);"
        ));
    });
}

#[test]
fn an_item_is_converted_and_the_steps_of_the_interface_run_in_the_order_of_the_standard() {
    with_the_interface(|page| {
        // The item that the list holds is what the conversion made: a number is a string.
        page.check(
            "o.names.push('a', 5, true);
            return o.names.join() === 'a,5,true' && typeof o.names[1] === 'string' &&
                o.log() === 'names set 0 a;names set 1 5;names set 2 true';",
        );
        // A replacement runs the delete steps on the old item first, then the set steps on the new one.
        page.check(
            "o.clearLog(); o.names[0] = 'z';
            return o.names[0] === 'z' && o.log() === 'names delete 0 a;names set 0 z';",
        );
        // Shortening runs the delete steps last item first.
        page.check(
            "o.clearLog(); o.names.length = 1;
            return o.names.join() === 'z' && o.log() === 'names delete 2 true;names delete 1 5';",
        );
        // Deleting the last item, and what Array's methods do with the steps.
        page.check(
            "o.clearLog(); o.names.push('x', 'y'); const popped = o.names.pop(); const shifted = o.names.shift();
            return popped === 'y' && shifted === 'z' && o.names.join() === 'x' &&
                o.log().startsWith('names set 1 x;names set 2 y;names delete 2 y;');",
        );
        // The other object's array is its own.
        page.check("return p.names.length === 0 && p.log() === '';");
    });
}

#[test]
fn a_value_that_does_not_convert_or_that_the_steps_refuse_leaves_the_array_as_it_was() {
    with_the_interface(|page| {
        page.check("o.names.push('a'); o.clearLog(); return o.names.length === 1;");
        // A symbol cannot be a `DOMString`.
        assert!(page.throws("TypeError", "o.names[0] = Symbol('s');"));
        assert!(page.throws("TypeError", "o.names.push(Symbol('s'));"));
        page.check("return o.names.join() === 'a' && o.log() === '';");
        // The conversion comes before the delete steps of the item that goes.
        assert!(page.throws("TypeError", "o.names[0] = Symbol('s');"));
        page.check("return o.log() === '' && o.names[0] === 'a';");
        // A step that fails is the exception that the interface gives (`InvalidStateError`), after the delete steps
        // of the item that it would replace ran; the list is as it was.
        page.check(
            "try { o.names[0] = 'refuse'; return false; }
            catch (e) { return e.name === 'InvalidStateError' && o.names[0] === 'a' &&
                o.log() === 'names delete 0 a'; }",
        );
        page.check(
            "try { o.names.push('refuse'); return false; }
            catch (e) { return e.name === 'InvalidStateError' && o.names.length === 1; }",
        );
    });
}

#[test]
fn assigning_the_attribute_empties_the_array_and_sets_each_item_of_the_sequence_in_the_same_array()
{
    with_the_interface(|page| {
        page.check(
            "const before = o.names; before.push('x', 'y'); o.clearLog();
            o.names = ['p', 'q', 'r'];
            return o.names === before && before.join() === 'p,q,r' &&
                o.log() === 'names delete 1 y;names delete 0 x;names set 0 p;names set 1 q;names set 2 r';",
        );
        // The sequence is read through its iterator, as any sequence is.
        page.check("o.names = new Set(['s', 't']); return o.names.join() === 's,t';");
        page.check("o.names = []; return o.names.length === 0;");
        // A sequence with an item that does not convert is a `TypeError` and changes nothing.
        page.check("o.names = ['k']; return o.names.join() === 'k';");
        assert!(page.throws("TypeError", "o.names = ['a', Symbol('s')];"));
        assert!(page.throws("TypeError", "o.names = 5;"));
        page.check("return o.names.join() === 'k';");
    });
}

#[test]
fn an_item_of_an_interface_type_must_be_that_interface_and_stays_the_same_object() {
    with_the_interface(|page| {
        page.check(
            "o.targets.push(t, u);
            return o.targets.length === 2 && o.targets[0] === t && o.targets[1] === u &&
                o.targets.indexOf(u) === 1 && o.log() === 'targets set 0;targets set 1';",
        );
        page.check(
            "o.clearLog(); o.targets[0] = u;
            return o.targets[0] === u && o.log() === 'targets delete 0;targets set 0';",
        );
        // An object that is not an `EventTarget` and a value that is not an object are the conversion's
        // `TypeError`, and say it is an item of the array.
        for (code, message) in [
            (
                "o.targets.push({});",
                "Element in ObservableArray backing list does not implement interface EventTarget.",
            ),
            (
                "o.targets[0] = 5;",
                "Element in ObservableArray backing list is not an object.",
            ),
        ] {
            page.check(&format!(
                "try {{ {code} return false; }}
                catch (e) {{ return e instanceof TypeError && e.message === {message:?} && o.targets.length === 2; }}"
            ));
        }
        // Assigning a sequence of them: converted as a sequence of `EventTarget`, each set in the array.
        page.check(
            "o.clearLog(); const array = o.targets; o.targets = [u, t];
            return o.targets === array && array[0] === u && array[1] === t &&
                o.log() === 'targets delete 1;targets delete 0;targets set 0;targets set 1';",
        );
        assert!(page.throws("TypeError", "o.targets = [t, {}];"));
    });
}

#[test]
fn the_arrays_and_their_owners_survive_collections_and_go_when_script_lets_go() {
    with_the_interface(|page| {
        page.check(
            "o.names.push('a', 'b'); o.targets.push(t); globalThis.kept = o.names; return true;",
        );
        page.in_the_realm(|realm| {
            for _ in 0..3 {
                collect();
            }
        });
        page.check(
            "return kept === o.names && kept.join() === 'a,b' && o.targets[0] === t &&
                o.log() === 'names set 0 a;names set 1 b;targets set 0';",
        );
        // An array that script keeps keeps its owner: the array still calls the steps of the interface.
        page.check("globalThis.o = null; kept.push('c'); return kept.join() === 'a,b,c';");
        page.in_the_realm(|realm| {
            for _ in 0..3 {
                collect();
            }
        });
        page.check("return kept.length === 3 && kept[2] === 'c';");
    });
}
