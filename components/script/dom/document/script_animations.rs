/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The animations of a document that script knows about: the ones it made, the values they give
//! their targets, and the objects it got for CSS animations and transitions.

use std::cell::Cell;

use cssparser::ToCss;
use html5ever::local_name;
use js::context::JSContext;
use script_bindings::cell::DomRefCell;
use script_bindings::inheritance::Castable;
use script_bindings::num::Finite;
use script_bindings::str::DOMString;
use servo_arc::Arc as ServoArc;
use style::animation::{AnimationSetKey, AnimationState, KeyframesIterationState};
use style::properties::animated_properties::AnimationValue;
use style::properties::{Importance, OwnedPropertyDeclarationId, PropertyDeclarationBlock};
use style::selector_parser::PseudoElement;
use style::values::computed::AnimationFillMode;
use stylo_atoms::Atom;

use crate::dom::animation::{Animation, CssSource};
use crate::dom::animationeffect::AnimationEffect;
use crate::dom::animationplaybackevent::AnimationPlaybackEvent;
use crate::dom::bindings::codegen::Bindings::AnimationBinding::AnimationPlayState;
use crate::dom::bindings::codegen::Bindings::AnimationEffectBinding::{
    FillMode, OptionalEffectTiming,
};
use crate::dom::bindings::codegen::Bindings::AnimationPlaybackEventBinding::AnimationPlaybackEventInit;
use crate::dom::bindings::codegen::Bindings::EventBinding::EventInit;
use crate::dom::bindings::codegen::UnionTypes::UnrestrictedDoubleOrString;
use crate::dom::bindings::root::{Dom, DomRoot};
use crate::dom::cssanimation::CSSAnimation;
use crate::dom::csstransition::CSSTransition;
use crate::dom::document::Document;
use crate::dom::element::Element;
use crate::dom::event::Event;
use crate::dom::keyframeeffect::KeyframeEffect;
use crate::dom::node::{Node, NodeDamage, NodeFlags, NodeTraits};

type Values = Vec<(OwnedPropertyDeclarationId, AnimationValue)>;

/// An element that script animations give values to.
#[derive(JSTraceable, MallocSizeOf)]
#[cfg_attr(crown, crown::unrooted_must_root_lint::must_root)]
struct Target {
    element: Dom<Element>,
    /// The values that the animated properties had before they were animated.
    #[no_trace]
    #[ignore_malloc_size_of = "stylo types"]
    base: Values,
    /// The values that the element has now.
    #[no_trace]
    #[ignore_malloc_size_of = "stylo types"]
    applied: Values,
}

#[derive(JSTraceable, MallocSizeOf)]
#[cfg_attr(crown, crown::unrooted_must_root_lint::must_root)]
struct PendingEvent {
    animation: Dom<Animation>,
    #[no_trace]
    name: Atom,
    current_time: Option<f64>,
    timeline_time: Option<f64>,
}

#[derive(Default, JSTraceable, MallocSizeOf)]
#[cfg_attr(crown, crown::unrooted_must_root_lint::must_root)]
pub(crate) struct ScriptAnimations {
    /// The animations that script made and that still run or give values, oldest first.
    tracked: DomRefCell<Vec<Dom<Animation>>>,
    /// The objects made for CSS animations and transitions.
    css: DomRefCell<Vec<Dom<Animation>>>,
    /// CSS objects whose animation the style dropped, to be told at the next update.
    canceled: DomRefCell<Vec<Dom<Animation>>>,
    targets: DomRefCell<Vec<Target>>,
    events: DomRefCell<Vec<PendingEvent>>,
    /// Whether the values of the targets have to be calculated again before the next layout.
    stale: Cell<bool>,
    applying: Cell<bool>,
}

impl ScriptAnimations {
    pub(crate) fn is_stale(&self) -> bool {
        self.stale.get() && !self.applying.get()
    }

    /// Whether another rendering update is needed.
    pub(crate) fn needs_ticks(&self) -> bool {
        !self.events.borrow().is_empty() ||
            !self.canceled.borrow().is_empty() ||
            self.tracked
                .borrow()
                .iter()
                .any(|animation| animation.needs_ticks())
    }

    pub(crate) fn clear(&self) {
        self.tracked.borrow_mut().clear();
        self.css.borrow_mut().clear();
        self.canceled.borrow_mut().clear();
        self.targets.borrow_mut().clear();
        self.events.borrow_mut().clear();
    }

    /// An animation or its effect has changed.
    pub(crate) fn note_change(&self, document: &Document, animation: &Animation) {
        if animation.css().is_none() {
            let mut tracked = self.tracked.borrow_mut();
            if animation.play_state() != AnimationPlayState::Idle &&
                !tracked.iter().any(|other| **other == *animation)
            {
                tracked.push(Dom::from_ref(animation));
            }
        }
        self.stale.set(true);
        self.update_presence(document);
    }

    /// The timing or the keyframes of an effect have changed.
    pub(crate) fn note_effect_change(&self, document: &Document) {
        self.stale.set(true);
        self.update_presence(document);
    }

    fn update_presence(&self, document: &Document) {
        let needs_ticks = self.needs_ticks();
        document
            .animation_manager()
            .set_script_animations_present(document.window(), needs_ticks);
    }

    pub(crate) fn queue_event(
        &self,
        animation: &Animation,
        name: Atom,
        current_time: Option<f64>,
        timeline_time: Option<f64>,
    ) {
        self.events.borrow_mut().push(PendingEvent {
            animation: Dom::from_ref(animation),
            name,
            current_time,
            timeline_time,
        });
    }

    /// The style system has canceled a CSS animation or transition.
    pub(crate) fn css_canceled(&self, node: &Node, name: &Atom, is_transition: bool) {
        self.css.borrow_mut().retain(|animation| {
            let matches = animation.css().is_some_and(|source| {
                *source.node == *node &&
                    source.name == *name &&
                    source.is_transition == is_transition
            });
            if matches {
                self.canceled.borrow_mut().push(Dom::from_ref(animation));
            }
            !matches
        });
    }

    /// The part of <https://drafts.csswg.org/web-animations-1/#update-animations-and-send-events>
    /// for these animations, before the events are sent.
    pub(crate) fn update(&self, cx: &mut JSContext, document: &Document) {
        let tracked: Vec<DomRoot<Animation>> = self
            .tracked
            .borrow()
            .iter()
            .chain(self.css.borrow().iter())
            .map(|animation| DomRoot::from_ref(&**animation))
            .collect();
        for animation in tracked {
            animation.run_pending_task(cx);
            animation.update_finished_state(cx, false, true);
        }
        let canceled: Vec<DomRoot<Animation>> = self
            .canceled
            .borrow_mut()
            .drain(..)
            .map(|animation| DomRoot::from_ref(&*animation))
            .collect();
        for animation in canceled {
            animation.css_was_canceled(cx);
        }
        if !self.tracked.borrow().is_empty() || !self.targets.borrow().is_empty() {
            self.stale.set(true);
            self.apply(cx, document);
        }
    }

    pub(crate) fn send_events(&self, cx: &mut JSContext, document: &Document) {
        let events: Vec<_> = std::mem::take(&mut *self.events.borrow_mut())
            .into_iter()
            .map(|event| {
                (
                    DomRoot::from_ref(&*event.animation),
                    event.name,
                    event.current_time,
                    event.timeline_time,
                )
            })
            .collect();
        for (animation, name, current_time, timeline_time) in events {
            let init = AnimationPlaybackEventInit {
                parent: EventInit::default(),
                currentTime: current_time.and_then(Finite::new),
                timelineTime: timeline_time.and_then(Finite::new),
            };
            AnimationPlaybackEvent::new(cx, document.window(), None, name, &init)
                .upcast::<Event>()
                .fire(cx, animation.upcast());
        }
        // Forget the animations that no longer run and give no values.
        self.tracked
            .borrow_mut()
            .retain(|animation| animation.needs_ticks() || animation.is_relevant());
        self.update_presence(document);
    }

    /// Give every target the values that its animations have now.
    pub(crate) fn apply(&self, cx: &mut JSContext, document: &Document) {
        if self.applying.replace(true) {
            return;
        }
        self.stale.set(false);
        // The keyframes are computed against the style of their target.
        document
            .window()
            .reflow_for_non_flushing_update_the_rendering_queries(cx);

        for animation in self.tracked.borrow().iter() {
            let Some(target) = animation
                .effect()
                .and_then(|effect| effect.element_target())
            else {
                continue;
            };
            if *target.owner_document() != *document {
                continue;
            }
            let mut targets = self.targets.borrow_mut();
            if !targets.iter().any(|other| *other.element == *target) {
                targets.push(Target {
                    element: Dom::from_ref(&*target),
                    base: vec![],
                    applied: vec![],
                });
            }
        }

        let elements: Vec<DomRoot<Element>> = self
            .targets
            .borrow()
            .iter()
            .map(|target| DomRoot::from_ref(&*target.element))
            .collect();
        for element in elements {
            self.apply_to(cx, document, &element);
        }
        self.targets
            .borrow_mut()
            .retain(|target| !target.applied.is_empty());
        self.applying.set(false);
    }

    /// The values that the animations of `element` give it, up to and including `last`.
    fn values_for(
        &self,
        element: &Element,
        base: &mut Values,
        last: Option<&Animation>,
    ) -> Option<Values> {
        let style = element.style_without_reflow()?;
        let mut values: Values = vec![];
        for animation in self.tracked.borrow().iter() {
            let effect = animation.effect();
            if let Some(effect) = effect &&
                effect
                    .element_target()
                    .is_some_and(|target| *target == *element)
            {
                let sample = effect
                    .timing()
                    .sample(animation.current_time(), animation.playback_rate() < 0.);
                if let Some(progress) = sample.progress {
                    effect.sample_keyframes(progress, &style, base, &mut values);
                }
            }
            if last.is_some_and(|last| **animation == *last) {
                break;
            }
        }
        Some(values)
    }

    fn apply_to(&self, cx: &mut JSContext, document: &Document, element: &Element) {
        let (mut base, applied) = {
            let targets = self.targets.borrow();
            let Some(target) = targets.iter().find(|target| *target.element == *element) else {
                return;
            };
            (target.base.clone(), target.applied.clone())
        };
        // An element without a style (not rendered) keeps what it has.
        let Some(values) = self.values_for(element, &mut base, None) else {
            return;
        };
        base.retain(|(property, _)| values.iter().any(|(other, _)| other == property));

        if values != applied {
            let block = (!values.is_empty()).then(|| {
                ServoArc::new(
                    document
                        .style_shared_author_lock()
                        .wrap(block_from(&values)),
                )
            });
            element.set_script_animation_values(cx.no_gc(), block);
            let node = element.upcast::<Node>();
            node.set_flag(NodeFlags::HAS_EVER_ANIMATED, true);
            node.dirty(cx.no_gc(), NodeDamage::Style);
        }

        if let Some(target) = self
            .targets
            .borrow_mut()
            .iter_mut()
            .find(|target| *target.element == *element)
        {
            target.base = base;
            target.applied = values;
        }
    }

    /// <https://drafts.csswg.org/web-animations-1/#commit-computed-styles>
    pub(crate) fn commit_styles(
        &self,
        cx: &mut JSContext,
        document: &Document,
        animation: &Animation,
    ) -> Result<(), script_bindings::error::Error> {
        use script_bindings::error::Error;

        let Some(effect) = animation.effect() else {
            return Ok(());
        };
        let Some(element) = effect.element_target() else {
            if effect.has_pseudo_element() {
                return Err(Error::NoModificationAllowed(Some(
                    "A pseudo-element has no style attribute".into(),
                )));
            }
            return Ok(());
        };
        document
            .window()
            .reflow_for_non_flushing_update_the_rendering_queries(cx);
        let mut base = self
            .targets
            .borrow()
            .iter()
            .find(|target| *target.element == *element)
            .map(|target| target.base.clone())
            .unwrap_or_default();
        let Some(values) = self.values_for(&element, &mut base, Some(animation)) else {
            return Err(Error::InvalidState(Some(
                "The target of the animation is not rendered".into(),
            )));
        };

        let mut css_text = String::new();
        {
            let lock = document.style_shared_author_lock();
            let guard = lock.read();
            let mut block = element
                .style_attribute()
                .borrow()
                .as_ref()
                .map_or_else(PropertyDeclarationBlock::new, |block| {
                    block.read_with(&guard).clone()
                });
            for (_, value) in &values {
                block.push(value.uncompute(), Importance::Normal);
            }
            if block.to_css(&mut css_text).is_err() {
                return Ok(());
            }
        }
        element.set_string_attribute(cx, &local_name!("style"), css_text.into());
        Ok(())
    }

    /// The objects for the CSS transitions and animations of the document that are current or
    /// in effect, transitions first.
    fn css_animations(&self, cx: &mut JSContext, document: &Document) -> Vec<DomRoot<Animation>> {
        let manager = document.animation_manager();
        // In seconds: duration and delay, then the iteration count and whether it fills.
        type Times = (f64, f64, f64, FillMode);
        let mut found: Vec<(bool, AnimationSetKey, Atom, Times)> = vec![];
        for (key, set) in manager.sets().sets.read().iter() {
            for transition in &set.transitions {
                if !matches!(
                    transition.state,
                    AnimationState::Canceled | AnimationState::Finished
                ) {
                    let name = Atom::from(&*transition.property_animation.property_id().name());
                    let times = (
                        transition.property_animation.duration,
                        transition.delay,
                        1.,
                        FillMode::Backwards,
                    );
                    found.push((true, key.clone(), name, times));
                }
            }
            for animation in &set.animations {
                let fills = matches!(
                    animation.fill_mode,
                    AnimationFillMode::Forwards | AnimationFillMode::Both
                );
                if animation.state != AnimationState::Canceled &&
                    (animation.state != AnimationState::Finished || fills)
                {
                    let iterations = match animation.iteration_state {
                        KeyframesIterationState::Finite(_, max) => max,
                        KeyframesIterationState::Infinite(_) => f64::INFINITY,
                    };
                    let fill = match animation.fill_mode {
                        AnimationFillMode::None => FillMode::None,
                        AnimationFillMode::Forwards => FillMode::Forwards,
                        AnimationFillMode::Backwards => FillMode::Backwards,
                        AnimationFillMode::Both => FillMode::Both,
                    };
                    let times = (animation.duration, animation.delay, iterations, fill);
                    found.push((false, key.clone(), animation.name.clone(), times));
                }
            }
        }
        // The sets are in a hash map: give the same order every time.
        found.sort_by_key(|(is_transition, key, name, _)| {
            (!is_transition, key.node.0, name.to_string())
        });

        found
            .into_iter()
            .filter_map(
                |(is_transition, key, name, (duration, delay, iterations, fill))| {
                    let node = manager.animating_node(key.node)?;
                    let animation = self.css_animation(
                        cx,
                        document,
                        &node,
                        key.pseudo_element,
                        name,
                        is_transition,
                    );
                    if let Some(effect) = animation.effect() {
                        let mut timing = OptionalEffectTiming::empty();
                        timing.duration = Some(UnrestrictedDoubleOrString::UnrestrictedDouble(
                            duration * 1000.,
                        ));
                        timing.delay = Finite::new(delay * 1000.);
                        timing.iterations = Some(iterations);
                        timing.fill = Some(fill);
                        // The style system has checked these values.
                        let _ = effect
                            .upcast::<AnimationEffect>()
                            .update_the_timing_properties(&timing);
                    }
                    Some(animation)
                },
            )
            .collect()
    }

    #[cfg_attr(crown, expect(crown::unrooted_must_root))]
    fn css_animation(
        &self,
        cx: &mut JSContext,
        document: &Document,
        node: &Node,
        pseudo_element: Option<PseudoElement>,
        name: Atom,
        is_transition: bool,
    ) -> DomRoot<Animation> {
        let known = self
            .css
            .borrow()
            .iter()
            .find(|animation| {
                animation.css().is_some_and(|source| {
                    *source.node == *node &&
                        source.pseudo_element == pseudo_element &&
                        source.name == name &&
                        source.is_transition == is_transition
                })
            })
            .map(|animation| DomRoot::from_ref(&**animation));
        if let Some(animation) = known {
            return animation;
        }
        let effect = KeyframeEffect::for_css(
            cx,
            document.window(),
            node.downcast::<Element>(),
            pseudo_element.map(|pseudo| DOMString::from(pseudo.to_css_string())),
        );
        let source = CssSource {
            node: Dom::from_ref(node),
            pseudo_element,
            name,
            is_transition,
        };
        let animation: DomRoot<Animation> = if is_transition {
            DomRoot::upcast(CSSTransition::new(cx, document.window(), source))
        } else {
            DomRoot::upcast(CSSAnimation::new(cx, document.window(), source))
        };
        animation.set_the_timeline(Some(document.timeline().upcast()));
        animation.set_the_associated_effect(Some(effect.upcast()));
        self.css.borrow_mut().push(Dom::from_ref(&*animation));
        animation
    }

    /// The relevant animations of the document whose target passes `filter`, in the order of
    /// <https://drafts.csswg.org/web-animations-1/#animation-composite-order>.
    pub(crate) fn get_animations(
        &self,
        cx: &mut JSContext,
        document: &Document,
        filter: impl Fn(&Node, bool) -> bool,
    ) -> Vec<DomRoot<Animation>> {
        // Bring the style up to date, so that new CSS animations and transitions are known.
        self.apply(cx, document);
        document
            .window()
            .reflow_for_non_flushing_update_the_rendering_queries(cx);

        let mut animations = self.css_animations(cx, document);
        animations.retain(|animation| {
            animation
                .css()
                .is_some_and(|source| filter(&source.node, source.pseudo_element.is_some()))
        });
        animations.extend(
            self.tracked
                .borrow()
                .iter()
                .filter(|animation| {
                    animation.is_relevant() &&
                        animation.effect().is_some_and(|effect| {
                            effect
                                .target_node()
                                .is_some_and(|node| filter(&node, effect.has_pseudo_element()))
                        })
                })
                .map(|animation| DomRoot::from_ref(&**animation)),
        );
        animations
    }
}

fn block_from(values: &Values) -> PropertyDeclarationBlock {
    let mut block = PropertyDeclarationBlock::new();
    for (_, value) in values {
        block.push(value.uncompute(), Importance::Normal);
    }
    block
}
