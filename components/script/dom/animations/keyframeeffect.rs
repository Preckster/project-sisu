/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::Cell;
use std::ffi::CString;
use std::ops::ControlFlow;
use std::ptr::NonNull;
use std::sync::LazyLock;

use cssparser::Parser;
use dom_struct::dom_struct;
use js::context::JSContext;
use js::conversions::{
    ConversionResult, FromJSValConvertible, ToJSValConvertible, jsstr_to_string,
};
use js::gc::{HandleValue, RootedVec};
use js::jsapi::{Heap, JSITER_OWNONLY, JSObject};
use js::jsval::{ObjectValue, UndefinedValue};
use js::rust::{ForOfIterationFailure, HandleObject, IdVector, for_of};
use rustc_hash::FxHashMap;
use script_bindings::cell::DomRefCell;
use script_bindings::codegen::GenericBindings::AnimationEffectBinding::OptionalEffectTiming;
use script_bindings::codegen::GenericBindings::KeyframeEffectBinding::{
    BaseKeyframe, CompositeOperation, CompositeOperationOrAuto,
};
use script_bindings::codegen::GenericBindings::WindowBinding::WindowMethods;
use script_bindings::codegen::GenericUnionTypes::{
    UnrestrictedDoubleOrKeyframeEffectOptions, UnrestrictedDoubleOrString,
};
use script_bindings::conversions::StringificationBehavior;
use script_bindings::error::{Error, ErrorResult, Fallible};
use script_bindings::inheritance::Castable;
use script_bindings::js::{
    GetPropertyKeys, JS_DefineProperty, JS_GetPropertyById, JS_IdToValue, JS_NewObject,
    PropertyFlags,
};
use script_bindings::num::Finite;
use script_bindings::reflector::reflect_dom_object_with_proto;
use script_bindings::root::DomRoot;
use script_bindings::str::DOMString;
use servo_arc::Arc as ServoArc;
use style::logical_geometry::WritingMode;
use style::parser::{Parse, ParserContext};
use style::properties::animated_properties::AnimationValue;
use style::properties::generated::PropertyDeclaration;
use style::properties::{
    ComputedValues, Importance, LonghandId, NonCustomPropertyId, OwnedPropertyDeclarationId,
    PropertyDeclarationBlock, PropertyId, SourcePropertyDeclaration,
};
use style::shared_lock::StylesheetGuards;
use style::stylesheets::CssRuleType;
use style::values::animated::{Animate, Procedure};
use style::values::computed::TimingFunction;
use style::values::generics::easing::{BeforeFlag, TimingKeyword};
use style::values::specified::TimingFunction as SpecifiedTimingFunction;
use style_traits::{CssWriter, ParsingMode, ToCss};

use crate::css::css::parser_context_for_document;
use crate::dom::Document;
use crate::dom::animation::Animation;
use crate::dom::animationeffect::AnimationEffect;
use crate::dom::animations::timing::Timing;
use crate::dom::bindings::codegen::Bindings::KeyframeEffectBinding::{
    BaseComputedKeyframe, KeyframeEffectMethods,
};
use crate::dom::bindings::root::MutNullableDom;
use crate::dom::element::Element;
use crate::dom::node::Node;
use crate::dom::window::Window;
use crate::layout_dom::ServoDangerousStyleElement;

/// <https://drafts.csswg.org/web-animations-1/#keyframeeffect>
#[dom_struct]
pub(crate) struct KeyframeEffect {
    animationeffect: AnimationEffect,

    /// <https://drafts.csswg.org/web-animations-1/#effect-target-target-element>
    target_element: MutNullableDom<Element>,

    /// <https://drafts.csswg.org/web-animations-1/#effect-target-target-pseudo-selector>
    ///
    /// An effect with a pseudo-element is listed, but gives no values.
    pseudo_element: DomRefCell<Option<DOMString>>,

    composite: Cell<CompositeOperation>,

    /// <https://drafts.csswg.org/web-animations-1/#keyframe>
    keyframes: DomRefCell<Vec<Keyframe>>,

    /// The animation that has this effect.
    animation: MutNullableDom<Animation>,
}

impl KeyframeEffect {
    pub(crate) fn new_inherited(window: &Window) -> Self {
        Self {
            animationeffect: AnimationEffect::new_inherited(window),
            target_element: Default::default(),
            pseudo_element: Default::default(),
            composite: Cell::new(CompositeOperation::Replace),
            keyframes: Default::default(),
            animation: Default::default(),
        }
    }

    pub(crate) fn set_animation(&self, animation: Option<&Animation>) {
        self.animation.set(animation);
    }

    /// The longhands that the keyframes give values to, as `writing_mode` names them.
    pub(crate) fn properties(&self, writing_mode: WritingMode) -> Vec<OwnedPropertyDeclarationId> {
        let mut properties = vec![];
        for keyframe in self.keyframes.borrow().iter() {
            for declaration in &keyframe.declarations {
                for longhand in declaration.block.declarations() {
                    let property = longhand.id().to_physical(writing_mode).to_owned();
                    if !properties.contains(&property) {
                        properties.push(property);
                    }
                }
            }
        }
        properties
    }

    fn new_with_proto(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
    ) -> DomRoot<Self> {
        reflect_dom_object_with_proto(cx, Box::new(Self::new_inherited(window)), window, proto)
    }

    /// The steps of the `KeyframeEffect(target, keyframes, options)` constructor.
    pub(crate) fn create(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        target: Option<&Element>,
        keyframes: *mut JSObject,
        options: UnrestrictedDoubleOrKeyframeEffectOptions,
    ) -> Fallible<DomRoot<KeyframeEffect>> {
        rooted!(&in(cx) let keyframes = keyframes);
        let effect = Self::new_with_proto(cx, window, proto);
        effect.target_element.set(target);

        let mut timing = OptionalEffectTiming::empty();
        match options {
            UnrestrictedDoubleOrKeyframeEffectOptions::UnrestrictedDouble(duration) => {
                timing.duration = Some(UnrestrictedDoubleOrString::UnrestrictedDouble(duration));
            },
            UnrestrictedDoubleOrKeyframeEffectOptions::KeyframeEffectOptions(options) => {
                timing.delay = Some(options.parent.delay);
                timing.endDelay = Some(options.parent.endDelay);
                timing.fill = Some(options.parent.fill);
                timing.iterationStart = Some(options.parent.iterationStart);
                timing.iterations = Some(options.parent.iterations);
                timing.duration = Some(options.parent.duration);
                timing.direction = Some(options.parent.direction);
                timing.easing = Some(options.parent.easing);
                effect.composite.set(options.composite);
                *effect.pseudo_element.borrow_mut() = options.pseudoElement;
            },
        }
        effect
            .upcast::<AnimationEffect>()
            .update_the_timing_properties(&timing)?;

        effect.SetKeyframes(cx, keyframes.get())?;
        Ok(effect)
    }

    /// The effect of a CSS animation or transition. It tells of the target and the timing;
    /// the style system gives the values, so it has no keyframes.
    pub(crate) fn for_css(
        cx: &mut JSContext,
        window: &Window,
        target: Option<&Element>,
        pseudo_element: Option<DOMString>,
    ) -> DomRoot<KeyframeEffect> {
        let effect = Self::new_with_proto(cx, window, None);
        effect.target_element.set(target);
        *effect.pseudo_element.borrow_mut() = pseudo_element;
        effect
    }

    pub(crate) fn timing(&self) -> Timing {
        self.upcast::<AnimationEffect>().timing()
    }

    /// The element that the effect gives values to.
    pub(crate) fn element_target(&self) -> Option<DomRoot<Element>> {
        if self.has_pseudo_element() {
            return None;
        }
        self.target_element.get()
    }

    pub(crate) fn target_node(&self) -> Option<DomRoot<Node>> {
        self.target_element.get().map(DomRoot::upcast)
    }

    pub(crate) fn has_pseudo_element(&self) -> bool {
        self.pseudo_element.borrow().is_some()
    }

    pub(crate) fn changed(&self) {
        if let Some(animation) = self.animation.get() {
            animation.effect_changed();
            return;
        }
        let document = self.upcast::<AnimationEffect>().window().Document();
        document.script_animations().note_effect_change(&document);
    }

    /// Put the values of the keyframes at `progress` on top of `values`. `style` is the style of
    /// the target. `base` holds the values that properties had before they were animated.
    pub(crate) fn sample_keyframes(
        &self,
        progress: f64,
        style: &ServoArc<ComputedValues>,
        base: &mut Vec<(OwnedPropertyDeclarationId, AnimationValue)>,
        values: &mut Vec<(OwnedPropertyDeclarationId, AnimationValue)>,
    ) {
        let window = self.upcast::<AnimationEffect>().window();
        let document = window.Document();
        let keyframes = self.keyframes.borrow();

        struct Point<'a> {
            offset: f64,
            value: AnimationValue,
            easing: &'a TimingFunction,
        }
        let linear = SpecifiedTimingFunction::Keyword(TimingKeyword::Linear)
            .to_computed_value_without_context();
        let mut properties: Vec<(OwnedPropertyDeclarationId, Vec<(usize, AnimationValue)>)> =
            vec![];
        {
            let locks = document.shared_style_locks();
            let author = locks.author.read();
            let ua_or_user = locks.ua_or_user.read();
            let guards = StylesheetGuards {
                author: &author,
                ua_or_user: &ua_or_user,
            };
            let mut layout = window.layout_mut();
            for (index, keyframe) in keyframes.iter().enumerate() {
                let mut block = PropertyDeclarationBlock::new();
                for declaration in &keyframe.declarations {
                    for longhand in declaration.block.declarations() {
                        block.push(longhand.clone(), Importance::Normal);
                    }
                }
                let ids: Vec<_> = block
                    .declarations()
                    .iter()
                    .map(|declaration| declaration.id().to_physical(style.writing_mode).to_owned())
                    .collect();
                let block = ServoArc::new(locks.author.wrap(block));
                let computed = layout
                    .stylist_mut()
                    .compute_for_declarations::<ServoDangerousStyleElement<'_>>(
                        &guards, style, block,
                    );
                for id in ids {
                    let Some(value) =
                        AnimationValue::from_computed_values(id.as_borrowed(), &computed)
                    else {
                        continue;
                    };
                    match properties.iter_mut().find(|(other, _)| *other == id) {
                        Some((_, points)) => points.push((index, value)),
                        None => properties.push((id, vec![(index, value)])),
                    }
                }
            }
        }

        for (property, keyframe_values) in properties {
            let below = values
                .iter()
                .chain(base.iter())
                .find(|(other, _)| *other == property)
                .map(|(_, value)| value.clone());
            let underlying = match below {
                Some(value) => value,
                None => {
                    let Some(value) =
                        AnimationValue::from_computed_values(property.as_borrowed(), style)
                    else {
                        continue;
                    };
                    value
                },
            };
            if !base.iter().any(|(other, _)| *other == property) &&
                !values.iter().any(|(other, _)| *other == property)
            {
                base.push((property.clone(), underlying.clone()));
            }

            let mut points: Vec<Point> = keyframe_values
                .into_iter()
                .map(|(index, value)| {
                    let keyframe = &keyframes[index];
                    let composite = match keyframe.composite {
                        CompositeOperationOrAuto::Replace => CompositeOperation::Replace,
                        CompositeOperationOrAuto::Add => CompositeOperation::Add,
                        CompositeOperationOrAuto::Accumulate => CompositeOperation::Accumulate,
                        CompositeOperationOrAuto::Auto => self.composite.get(),
                    };
                    let value = match composite {
                        CompositeOperation::Replace => value,
                        CompositeOperation::Add => {
                            underlying.animate(&value, Procedure::Add).unwrap_or(value)
                        },
                        CompositeOperation::Accumulate => underlying
                            .animate(&value, Procedure::Accumulate { count: 1 })
                            .unwrap_or(value),
                    };
                    Point {
                        offset: keyframe.computed_offset,
                        value,
                        easing: &keyframe.easing,
                    }
                })
                .collect();
            if points.first().is_none_or(|point| point.offset != 0.) {
                points.insert(
                    0,
                    Point {
                        offset: 0.,
                        value: underlying.clone(),
                        easing: &linear,
                    },
                );
            }
            if points.len() < 2 || points.last().is_none_or(|point| point.offset != 1.) {
                points.push(Point {
                    offset: 1.,
                    value: underlying.clone(),
                    easing: &linear,
                });
            }

            let value = if progress >= 1. && points[points.len() - 2].offset == 1. {
                points[points.len() - 1].value.clone()
            } else {
                let start = points[..points.len() - 1]
                    .iter()
                    .rposition(|point| point.offset <= progress && point.offset < 1.)
                    .unwrap_or(0);
                let (from, to) = (&points[start], &points[start + 1]);
                let distance = to.offset - from.offset;
                let local = if distance > 0. {
                    (progress - from.offset) / distance
                } else {
                    1.
                };
                let local = from
                    .easing
                    .calculate_output(local, BeforeFlag::Unset, 0.001);
                from.value
                    .animate(&to.value, Procedure::Interpolate { progress: local })
                    .unwrap_or_else(|()| {
                        if local < 0.5 {
                            from.value.clone()
                        } else {
                            to.value.clone()
                        }
                    })
            };

            match values.iter_mut().find(|(other, _)| *other == property) {
                Some(entry) => entry.1 = value,
                None => values.push((property, value)),
            }
        }
    }
}

impl KeyframeEffectMethods<crate::DomTypeHolder> for KeyframeEffect {
    /// <https://drafts.csswg.org/web-animations-1/#dom-keyframeeffect-keyframeeffect>
    fn Constructor(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        target: Option<&Element>,
        keyframes: *mut JSObject,
        options: UnrestrictedDoubleOrKeyframeEffectOptions,
    ) -> Fallible<DomRoot<KeyframeEffect>> {
        KeyframeEffect::create(cx, window, proto, target, keyframes, options)
    }

    fn GetTarget(&self) -> Option<DomRoot<Element>> {
        self.target_element.get()
    }

    fn SetTarget(&self, target: Option<&Element>) {
        self.target_element.set(target);
        self.changed();
    }

    fn GetPseudoElement(&self) -> Option<DOMString> {
        self.pseudo_element.borrow().clone()
    }

    fn SetPseudoElement(&self, pseudo_element: Option<DOMString>) {
        *self.pseudo_element.borrow_mut() = pseudo_element;
        self.changed();
    }

    fn Composite(&self) -> CompositeOperation {
        self.composite.get()
    }

    fn SetComposite(&self, composite: CompositeOperation) {
        self.composite.set(composite);
        self.changed();
    }

    /// <https://drafts.csswg.org/web-animations-1/#dom-keyframeeffect-getkeyframes>
    fn GetKeyframes(
        &self,
        cx: &mut JSContext,
        result: &mut RootedVec<'_, Box<Heap<*mut JSObject>>>,
    ) -> Fallible<()> {
        let window = self.upcast::<AnimationEffect>().window();

        // Step 1. Let result be an empty sequence of objects.
        debug_assert!(result.is_empty());

        // Step 2. Let keyframes be the result of applying the procedure compute missing keyframe
        // offsets to the keyframes for this keyframe effect. (They are computed when set.)
        let keyframes = self.keyframes.borrow();

        // Step 3. For each keyframe in keyframes perform the following steps:
        for keyframe in keyframes.iter() {
            // Step 3.1 Initialize a dictionary object, output keyframe, using the following definition:
            // Step 3.2 Set the offset, computedOffset, easing, and composite members of output keyframe
            // to the respective keyframe offset, computed keyframe offset, keyframe-specific easing function,
            // and keyframe-specific composite operation values of keyframe.
            let base_keyframe = BaseComputedKeyframe {
                composite: keyframe.composite,
                offset: keyframe.offset,
                computedOffset: Some(Finite::wrap(keyframe.computed_offset)),
                easing: keyframe.easing.to_css_string().into(),
            };
            rooted!(&in(cx) let mut output_keyframe = JS_NewObject(cx, None));
            base_keyframe.to_jsobject(cx, output_keyframe.handle_mut());

            // Step 3.3 For each animation property-value pair declaration in keyframe, perform the following steps:
            for property_value_pair in &keyframe.declarations {
                debug_assert!(property_value_pair.property_id.is_animatable());

                // Step 3.3.1 Let property name be the result of applying the animation property name to IDL attribute
                // name algorithm to the property name of declaration.
                let mut property_name = String::new();
                let mut writer = CssWriter::new(&mut property_name);
                if property_value_pair.property_id.to_css(&mut writer).is_err() {
                    continue;
                }
                let property_name = animation_property_name_to_idl_attribute_name(&property_name);

                // Step 3.3.2 Let IDL value be the result of serializing the property value of declaration
                // by passing declaration to the algorithm to serialize a CSS value [CSSOM].
                let mut value_string = String::new();
                let is_single_value_value_to_css = {
                    let mut layout = window.layout_mut();
                    property_value_pair.block.single_value_to_css(
                        &property_value_pair.property_id,
                        &mut value_string,
                        None,
                        layout.stylist_mut(),
                    )
                };
                if is_single_value_value_to_css.is_err() {
                    continue;
                }

                // Step 3.3.3 Let value be the result of converting IDL value to an ECMAScript String value.
                rooted!(&in(cx) let mut value = UndefinedValue());
                value_string.to_jsval(cx, value.handle_mut());

                // Step 3.3.4 Call the [[DefineOwnProperty]] internal method on output keyframe with property
                // name property name, Property Descriptor { [[Writable]]: true, [[Enumerable]]: true, [[Configurable]]:
                // true, [[Value]]: value } and Boolean flag false.
                let Ok(property_name) = CString::new(property_name) else {
                    continue;
                };

                let success = JS_DefineProperty(
                    cx,
                    output_keyframe.handle(),
                    &property_name,
                    value.handle(),
                    PropertyFlags::ENUMERABLE |
                        PropertyFlags::WRITABLE |
                        PropertyFlags::CONFIGURABLE,
                );
                if !success {
                    if cfg!(debug_assertions) {
                        unreachable!("Setting a property on output_keyframe should never fail");
                    }
                    return Err(Error::Operation(None));
                }
            }

            // Step 3.4 Append output keyframe to result.
            result.push(Heap::boxed(output_keyframe.get()))
        }

        // Step 4. Return result.
        Ok(())
    }

    /// <https://drafts.csswg.org/web-animations-1/#dom-keyframeeffect-setkeyframes>
    fn SetKeyframes(&self, cx: &mut JSContext, keyframes: *mut JSObject) -> ErrorResult {
        // > This effect’s set of keyframes is replaced with the result of performing the procedure to
        // > process a keyframes argument. If that procedure throws an exception, this effect’s
        // > keyframes are not modified.
        let document = self.upcast::<AnimationEffect>().window().Document();
        let keyframes = process_a_keyframes_argument(cx, &document, keyframes)?;
        *self.keyframes.safe_borrow_mut(cx.no_gc()) = keyframes;
        self.changed();
        Ok(())
    }
}

/// <https://drafts.csswg.org/web-animations-1/#compute-missing-keyframe-offsets>, after the
/// checks of the offsets that the specification asks for.
fn compute_offsets(keyframes: &mut [Keyframe]) -> ErrorResult {
    let mut previous = 0.;
    for offset in keyframes.iter().filter_map(|keyframe| keyframe.offset) {
        if *offset < previous || *offset > 1. {
            return Err(Error::Type(
                c"Keyframe offsets must be between 0 and 1 and in order".to_owned(),
            ));
        }
        previous = *offset;
    }

    let count = keyframes.len();
    let mut known: Vec<(usize, f64)> = keyframes
        .iter()
        .enumerate()
        .filter_map(|(index, keyframe)| keyframe.offset.map(|offset| (index, *offset)))
        .collect();
    if count > 1 && known.first().is_none_or(|(index, _)| *index != 0) {
        known.insert(0, (0, 0.));
    }
    if count > 0 && known.last().is_none_or(|(index, _)| *index != count - 1) {
        known.push((count - 1, 1.));
    }
    if let Some(&(index, offset)) = known.first() {
        keyframes[index].computed_offset = offset;
    }
    for pair in known.windows(2) {
        let ((start, from), (end, to)) = (pair[0], pair[1]);
        for (index, keyframe) in keyframes.iter_mut().enumerate().take(end + 1).skip(start) {
            keyframe.computed_offset =
                from + (to - from) * (index - start) as f64 / (end - start) as f64;
        }
    }
    Ok(())
}

fn parse_easing(document: &Document, easing: &DOMString) -> Fallible<TimingFunction> {
    let urlextradata = document.url().into_url().into();
    let parser_context = parser_context_for_document(
        document,
        CssRuleType::Style,
        ParsingMode::DEFAULT,
        &urlextradata,
    );
    let easing = easing.str();
    Parser::new(&easing)
        .parse_entirely(|parser| SpecifiedTimingFunction::parse(&parser_context, parser))
        .map(|function| function.to_computed_value_without_context())
        .map_err(|_| Error::Type(c"\"easing\" is not a valid timing function".to_owned()))
}

/// A value that a property-indexed keyframe gives as one item or as a list of items.
fn list_of<T>(
    cx: &mut JSContext,
    value: HandleValue,
    mut convert: impl FnMut(&mut JSContext, HandleValue) -> Fallible<T>,
) -> Fallible<Vec<T>> {
    if !value.is_object() {
        return Ok(vec![convert(cx, value)?]);
    }
    let mut items = vec![];
    let result = for_of(cx, value, |cx, item| {
        items.push(convert(cx, item).map_err(ForOfIterationFailure::Other)?);
        Ok(ControlFlow::Continue(()))
    });
    match result {
        Ok(()) => Ok(items),
        Err(ForOfIterationFailure::ValueIsNotIterable) => Ok(vec![convert(cx, value)?]),
        Err(ForOfIterationFailure::JSFailed) => Err(Error::JSFailed),
        Err(ForOfIterationFailure::Other(error)) => Err(error),
    }
}

fn to_string(cx: &mut JSContext, value: HandleValue) -> Fallible<DOMString> {
    match DOMString::from_jsval(cx, value, StringificationBehavior::Default) {
        Ok(ConversionResult::Success(string)) => Ok(string),
        _ => Err(Error::JSFailed),
    }
}

/// The form `{opacity: [0, 1], offset: [0, 1]}` of a keyframes argument.
#[expect(unsafe_code)]
fn process_property_indexed_keyframes(
    cx: &mut JSContext,
    document: &Document,
    object: HandleObject,
) -> Fallible<Vec<Keyframe>> {
    let mut ids = IdVector::new(cx);
    if !GetPropertyKeys(cx, object, JSITER_OWNONLY, ids.handle_mut()) {
        return Err(Error::JSFailed);
    }
    let urlextradata = document.url().into_url().into();
    let mut parser_context = parser_context_for_document(
        document,
        CssRuleType::Style,
        ParsingMode::DEFAULT,
        &urlextradata,
    );

    let mut offsets: Vec<Option<Finite<f64>>> = vec![];
    let mut easings: Vec<DOMString> = vec![];
    let mut composites: Vec<DOMString> = vec![];
    // The computed offset of a value, and the value.
    let mut values: Vec<(f64, KeyframePropertyDeclaration)> = vec![];
    for id in ids.iter() {
        rooted!(&in(cx) let id = *id);
        if !id.is_string() {
            continue;
        }
        rooted!(&in(cx) let mut key_value = UndefinedValue());
        if !JS_IdToValue(cx, id.handle().get(), key_value.handle_mut()) {
            continue;
        }
        rooted!(&in(cx) let js_string = key_value.to_string());
        let Some(js_string) = NonNull::new(js_string.get()) else {
            continue;
        };
        let name = unsafe { jsstr_to_string(cx, js_string) };
        let property = lookup_css_property_by_idl_attribute_name(&name);
        if property.is_none() && !matches!(&*name, "offset" | "easing" | "composite") {
            continue;
        }
        rooted!(&in(cx) let mut value = UndefinedValue());
        if !JS_GetPropertyById(cx, object, id.handle(), value.handle_mut()) {
            return Err(Error::JSFailed);
        }
        match &*name {
            "offset" => {
                offsets = list_of(cx, value.handle(), |cx, item| {
                    if item.is_null_or_undefined() {
                        return Ok(None);
                    }
                    match f64::from_jsval(cx, item, ()) {
                        Ok(ConversionResult::Success(number)) => Finite::new(number)
                            .map(Some)
                            .ok_or_else(|| Error::Type(c"offset must be finite".to_owned())),
                        _ => Err(Error::JSFailed),
                    }
                })?;
            },
            "easing" => easings = list_of(cx, value.handle(), to_string)?,
            "composite" => composites = list_of(cx, value.handle(), to_string)?,
            _ => {
                let Some(property) = property else {
                    continue;
                };
                let strings = list_of(cx, value.handle(), to_string)?;
                let count = strings.len();
                for (index, string) in strings.into_iter().enumerate() {
                    let offset = if count == 1 {
                        1.
                    } else {
                        index as f64 / (count - 1) as f64
                    };
                    if let Some(declaration) = parse_single_property_declaration(
                        property,
                        &string.str(),
                        &mut parser_context,
                    ) {
                        values.push((offset, declaration));
                    }
                }
            },
        }
    }

    values.sort_by(|a, b| a.0.total_cmp(&b.0));
    let linear =
        SpecifiedTimingFunction::Keyword(TimingKeyword::Linear).to_computed_value_without_context();
    let mut merged: Vec<(f64, Vec<KeyframePropertyDeclaration>)> = vec![];
    for (offset, declaration) in values {
        match merged.last_mut() {
            Some((last, declarations)) if *last == offset => declarations.push(declaration),
            _ => merged.push((offset, vec![declaration])),
        }
    }

    let easings = easings
        .iter()
        .map(|easing| parse_easing(document, easing))
        .collect::<Fallible<Vec<_>>>()?;
    let composites = composites
        .iter()
        .map(|composite| match &*composite.str() {
            "replace" => Ok(CompositeOperationOrAuto::Replace),
            "add" => Ok(CompositeOperationOrAuto::Add),
            "accumulate" => Ok(CompositeOperationOrAuto::Accumulate),
            "auto" => Ok(CompositeOperationOrAuto::Auto),
            _ => Err(Error::Type(c"Unknown composite operation".to_owned())),
        })
        .collect::<Fallible<Vec<_>>>()?;

    let mut keyframes: Vec<Keyframe> = merged
        .into_iter()
        .enumerate()
        .map(|(index, (offset, declarations))| Keyframe {
            offset: offsets.get(index).copied().flatten(),
            computed_offset: offset,
            easing: easings
                .get(index % easings.len().max(1))
                .unwrap_or(&linear)
                .clone(),
            composite: composites
                .get(index % composites.len().max(1))
                .copied()
                .unwrap_or(CompositeOperationOrAuto::Auto),
            declarations,
        })
        .collect();
    // Offsets that the argument gives replace the ones of the values.
    if !offsets.is_empty() {
        compute_offsets(&mut keyframes)?;
    }
    Ok(keyframes)
}

/// <https://drafts.csswg.org/web-animations-1/#process-a-keyframes-argument>
fn process_a_keyframes_argument(
    cx: &mut JSContext,
    document: &Document,
    keyframes: *mut JSObject,
) -> Fallible<Vec<Keyframe>> {
    // Step 1. If object is null, return an empty sequence of keyframes.
    if keyframes.is_null() {
        return Ok(Vec::new());
    }

    // Step 2. Let processed keyframes be an empty sequence of keyframes.

    // Step 3. Let method be the result of GetMethod(object, @@iterator).
    // Step 4. Check the completion record of method.
    // Step 5. Perform the steps corresponding to the first matching condition below:
    rooted!(&in(cx) let iterable = ObjectValue(keyframes));
    let mut keyframes = Vec::new();
    let result = for_of(cx, iterable.handle(), |cx, iterator_element| {
        // Step 5.3.4 Let nextItem be IteratorValue(next).
        // Step 5.3.5 Check the completion record of nextItem.
        // Note: This happens inside the "for_of" call.

        // Step 5.3.6 If Type(nextItem) is not Undefined, Null or Object, then throw a TypeError
        // and abort these steps.
        if !iterator_element.is_null_or_undefined() && !iterator_element.is_object() {
            return Err(ForOfIterationFailure::Other(Error::Type(
                c"Keyframe must be an object, null or undefined".to_owned(),
            )));
        }

        // Step 5.3.7 Append to processed keyframes the result of running the procedure to process a
        // keyframe-like object passing nextItem as the keyframe input with the allow lists flag set to false.
        keyframes.push(process_a_keyframe_like_object(
            cx,
            document,
            iterator_element,
        )?);

        Ok(ControlFlow::Continue(()))
    });
    match result {
        Ok(()) => {
            compute_offsets(&mut keyframes)?;
            Ok(keyframes)
        },
        Err(ForOfIterationFailure::ValueIsNotIterable) => {
            rooted!(&in(cx) let object = iterable.to_object());
            process_property_indexed_keyframes(cx, document, object.handle())
        },
        Err(ForOfIterationFailure::JSFailed) => Err(Error::JSFailed),
        Err(ForOfIterationFailure::Other(error)) => Err(error),
    }
}

/// <https://drafts.csswg.org/web-animations-1/#keyframe>
#[derive(JSTraceable, MallocSizeOf)]
struct Keyframe {
    offset: Option<Finite<f64>>,
    computed_offset: f64,
    #[no_trace]
    easing: TimingFunction,
    composite: CompositeOperationOrAuto,
    declarations: Vec<KeyframePropertyDeclaration>,
}

#[derive(JSTraceable, MallocSizeOf)]
struct KeyframePropertyDeclaration {
    #[no_trace]
    property_id: PropertyId,
    /// The block is known to only contain declarations for `property_id`. There might
    /// be more than one value if `property_id` is a shorthand.
    #[no_trace]
    block: PropertyDeclarationBlock,
}

/// <https://drafts.csswg.org/web-animations-1/#process-a-keyframe-like-object>
fn process_a_keyframe_like_object(
    cx: &mut JSContext,
    document: &Document,
    keyframe_input: HandleValue,
) -> Fallible<Keyframe> {
    // Step 1. Run the procedure to convert an ECMAScript value to a dictionary type [WEBIDL] with keyframe input
    // as the ECMAScript value, and the dictionary type depending on the value of the allow lists flag as follows:
    // If allow lists is true,
    // Use the following dictionary type:
    //
    // dictionary BasePropertyIndexedKeyframe {
    //   (double? or sequence<double?>)                         offset = [];
    //   (DOMString or sequence<DOMString>)                     easing = [];
    //   (CompositeOperationOrAuto or sequence<CompositeOperationOrAuto>) composite = [];
    // };
    //
    // Otherwise,
    //     Use the following dictionary type:
    //
    //     dictionary BaseKeyframe {
    //       double?                  offset = null;
    //       DOMString                easing = "linear";
    //       CompositeOperationOrAuto composite = "auto";
    //     };
    //
    // Store the result of this procedure as keyframe output.
    //
    // Note: 'allow lists' is currently never true.
    // Use the following dictionary type:
    let Ok(keyframe_output) = BaseKeyframe::from_jsval(cx, keyframe_input, ()) else {
        return Err(Error::JSFailed);
    };
    let ConversionResult::Success(keyframe_output) = keyframe_output else {
        return Err(Error::Operation(None));
    };
    let mut keyframe_output = Keyframe {
        offset: keyframe_output.offset,
        computed_offset: 0.,
        easing: parse_easing(document, &keyframe_output.easing)?,
        composite: keyframe_output.composite,
        declarations: Vec::new(),
    };

    // Step 2. If keyframe input is null or undefined, return keyframe output.
    if keyframe_input.is_null_or_undefined() {
        return Ok(keyframe_output);
    }

    // From Step 3 onwards our implementation diverges from the specification. The spec
    // wants us to build a list of animatable CSS properties and a list of properties on
    // the object, then compute the union between the two.
    //
    // Instead, we iterate over all properties on the object and then check if they correspond
    // to an animatable property.
    let urlextradata = document.url().into_url().into();
    let mut parser_context = parser_context_for_document(
        document,
        CssRuleType::Style,
        ParsingMode::DEFAULT,
        &urlextradata,
    );
    rooted!(&in(cx) let object = keyframe_input.to_object());

    // Steps 2 - 6 are in get_property_declarations
    keyframe_output.declarations =
        get_property_declarations(cx, object.handle(), &mut parser_context)?;

    // Step 7. Return keyframe output.
    Ok(keyframe_output)
}

/// Implements Step 2-6 of  <https://drafts.csswg.org/web-animations-1/#process-a-keyframe-like-object>.
#[expect(unsafe_code)]
fn get_property_declarations(
    cx: &mut JSContext,
    object: HandleObject,
    parser_context: &mut ParserContext<'_>,
) -> Fallible<Vec<KeyframePropertyDeclaration>> {
    // The spec tells us to iterate over all animatable properties and see if they're defined
    // on the object. Instead we can iterate over the own properties of the object and see
    // if they're animated properties, that's easier.
    let mut ids = IdVector::new(cx);
    if !GetPropertyKeys(cx, object, JSITER_OWNONLY, ids.handle_mut()) {
        return Ok(Vec::new());
    }

    let mut declarations = Vec::with_capacity(ids.len());
    for id in ids.iter() {
        rooted!(&in(cx) let id = *id);

        // See if the id for the current property on the object represents a animatable CSS property.
        if !id.is_string() {
            continue;
        }
        rooted!(&in(cx) let mut key_value = UndefinedValue());
        if !JS_IdToValue(cx, id.handle().get(), key_value.handle_mut()) {
            continue;
        }
        rooted!(&in(cx) let js_string = key_value.to_string());
        let Some(js_string) = NonNull::new(js_string.get()) else {
            continue;
        };
        let property_name = unsafe { jsstr_to_string(cx, js_string) };

        let Some(property_id) = lookup_css_property_by_idl_attribute_name(&property_name) else {
            continue;
        };
        debug_assert!(property_id.is_animatable());

        // Step 6.1 Let raw value be the result of calling the [[Get]] internal method on keyframe input,
        // with property name as the property key and keyframe input as the receiver.
        // Step 6.2 Check the completion record of raw value.
        rooted!(&in(cx) let mut property_value = UndefinedValue());
        if !JS_GetPropertyById(cx, object, id.handle(), property_value.handle_mut()) {
            continue;
        }

        // Step 6.3 Convert raw value to a DOMString or to a sequence of DOMStrings property values as follows:
        // If allow lists is true, [..] (Note: We don't implement "allow lists")
        // Otherwise,
        // Let property values be the result of converting raw value to a DOMString using the procedure
        // for converting an ECMAScript value to a DOMString [WEBIDL].
        let property_value = match DOMString::from_jsval(
            cx,
            property_value.handle(),
            StringificationBehavior::Default,
        ) {
            Ok(ConversionResult::Success(property_value)) => property_value,
            Ok(ConversionResult::Failure(error_message)) => {
                return Err(Error::Operation(
                    error_message
                        .to_str()
                        .ok()
                        .map(|message| message.to_owned()),
                ));
            },
            Err(_) => return Err(Error::JSFailed),
        };

        // Step 6.4 Calculate the normalized property name as the result of applying the IDL attribute name
        // to animation property name algorithm to property name.
        // Note: Due to the way our implementation differs from the spec (refer to the comment at
        // the top of this function), we already have the normalized property name.

        // Parse the property value as a value for the given animatable CSS property.
        // The specification continues to treat the value as a plain string, but there's not much point.
        let Some(declaration) =
            parse_single_property_declaration(property_id, &property_value.str(), parser_context)
        else {
            continue;
        };

        // Step 6.5 Add a property to keyframe output with normalized property name as the property name,
        // and property values as the property value.
        declarations.push(declaration);
    }

    Ok(declarations)
}

/// Parses `input` as a value for `property`, returning `None` on failure.
fn parse_single_property_declaration(
    property: NonCustomPropertyId,
    input: &str,
    parser_context: &mut ParserContext<'_>,
) -> Option<KeyframePropertyDeclaration> {
    let mut declaration = SourcePropertyDeclaration::default();
    let mut parser = Parser::new(input);

    // TODO: Consider reporting parse errors somewhere useful, like the devtools console.
    parser
        .parse_entirely(|parser| {
            PropertyDeclaration::parse_into(
                &mut declaration,
                PropertyId::NonCustom(property),
                parser_context,
                parser,
            )
        })
        .ok()?;

    let mut block = PropertyDeclarationBlock::new();
    block.extend(declaration.drain(), Importance::Normal);

    Some(KeyframePropertyDeclaration {
        property_id: PropertyId::NonCustom(property),
        block,
    })
}

/// This is the inverse of <https://drafts.csswg.org/web-animations-1/#animation-property-name-to-idl-attribute-name>.
fn lookup_css_property_by_idl_attribute_name(attribute_name: &str) -> Option<NonCustomPropertyId> {
    // TODO: Step 1. If property follows the <custom-property-name> production, return property.

    // Step 2. If property refers to the CSS float property, return the string "cssFloat".
    if attribute_name == "cssFloat" {
        return Some(LonghandId::Float.into());
    }

    // Step 3. If property refers to the CSS offset property, return the string "cssOffset".
    // NOTE: "offset" is not supported yet.

    // Step 4. Otherwise, return the result of applying the CSS property to IDL attribute algorithm
    // [CSSOM] to property.
    static IDL_ATTRIBUTE_TO_ANIMATED_PROPERTY_LOOKUP_TABLE: LazyLock<
        FxHashMap<String, NonCustomPropertyId>,
    > = LazyLock::new(|| {
        log::debug!("Initializing map from IDL attribute names to CSS properties");

        NonCustomPropertyId::iter()
            .filter(|non_custom_property| non_custom_property.is_animatable())
            .filter(|non_custom_property| {
                non_custom_property
                    .to_property_id()
                    .enabled_for_all_content()
            })
            .map(|non_custom_property| {
                let idl_attribute_name =
                    animation_property_name_to_idl_attribute_name(non_custom_property.name());
                (idl_attribute_name, non_custom_property)
            })
            .collect()
    });
    IDL_ATTRIBUTE_TO_ANIMATED_PROPERTY_LOOKUP_TABLE
        .get(attribute_name)
        .copied()
}

/// <https://drafts.csswg.org/web-animations-1/#animation-property-name-to-idl-attribute-name>
///
/// # Panics
/// Panics when the property name is empty or consists only of `-` characters.
/// In general it is assumed that `property_name` is a CSS property.
fn animation_property_name_to_idl_attribute_name(property_name: &str) -> String {
    let mut idl_attribute_name = String::with_capacity(property_name.len());

    let mut chunks = property_name.split('-');
    let Some(first_chunk) = chunks.next() else {
        unreachable!("CSS property name should not consist only of dashes");
    };
    idl_attribute_name.push_str(first_chunk);
    for chunk in chunks {
        let mut characters = chunk.chars();
        let Some(to_capitalize) = characters.next() else {
            continue;
        };
        idl_attribute_name.push(to_capitalize.to_ascii_uppercase());
        idl_attribute_name.push_str(characters.as_str());
    }

    idl_attribute_name
}
