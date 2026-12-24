/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::{Cell, RefCell};

use app_units::Au;
use cssparser::Parser;
use dom_struct::dom_struct;
use euclid::{Box2D, Point2D, Rect, SideOffsets2D, Size2D};
use js::context::{JSContext, NoGC};
use js::rust::{HandleObject, MutableHandleValue};
use layout_api::{BoxAreaType, ContentBoxMapping};
use script_bindings::callback::{RootedCallback, TracedCallback};
use script_bindings::cell::DomRefCell;
use script_bindings::reflector::{Reflector, reflect_dom_object_with_proto};
use servo_base::cross_process_instant::CrossProcessInstant;
use servo_geometry::f32_rect_to_au_rect;
use style::parser::Parse;
use style::stylesheets::CssRuleType;
use style::values::computed::Overflow;
use style::values::specified::intersection_observer::IntersectionObserverMargin;
use style_traits::{CSSPixel, ParsingMode, ToCss};

use crate::css::css::{ANONYMOUS_CONTENT_URL_DATA, parser_context_for_anonymous_content};
use crate::dom::bindings::callback::ExceptionHandling;
use crate::dom::bindings::codegen::Bindings::IntersectionObserverBinding::{
    IntersectionObserverCallback, IntersectionObserverInit, IntersectionObserverMethods,
};
use crate::dom::bindings::codegen::Bindings::IntersectionObserverEntryBinding::IntersectionObserverEntryMethods;
use crate::dom::bindings::codegen::Bindings::WindowBinding::WindowMethods;
use crate::dom::bindings::codegen::UnionTypes::{DoubleOrDoubleSequence, ElementOrDocument};
use crate::dom::bindings::error::{Error, Fallible};
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::num::Finite;
use crate::dom::bindings::root::{Dom, DomRoot};
use crate::dom::bindings::str::DOMString;
use crate::dom::bindings::utils::to_frozen_array;
use crate::dom::document::{Document, RenderingUpdateReason};
use crate::dom::domrectreadonly::DOMRectReadOnly;
use crate::dom::element::Element;
use crate::dom::intersectionobserverentry::IntersectionObserverEntry;
use crate::dom::node::{Node, NodeTraits};
use crate::dom::window::Window;

/// The spec leaves the "lazy load scroll margin" implementation-defined.
/// 600px on every side is the value Firefox uses.
const LAZY_LOAD_SCROLL_MARGIN: &str = "600px";

#[cfg_attr(crown, crown::unrooted_must_root_lint::must_root)]
#[derive(JSTraceable, MallocSizeOf)]
pub(crate) enum UnrootedElementOrDocument {
    Element(Dom<Element>),
    Document(Dom<Document>),
}

impl From<&ElementOrDocument> for UnrootedElementOrDocument {
    fn from(value: &ElementOrDocument) -> Self {
        match value {
            ElementOrDocument::Document(document) => {
                UnrootedElementOrDocument::Document(document.as_traced())
            },
            ElementOrDocument::Element(element) => {
                UnrootedElementOrDocument::Element(element.as_traced())
            },
        }
    }
}

impl From<&UnrootedElementOrDocument> for ElementOrDocument {
    fn from(value: &UnrootedElementOrDocument) -> Self {
        match value {
            UnrootedElementOrDocument::Document(document) => {
                ElementOrDocument::Document(document.as_rooted())
            },
            UnrootedElementOrDocument::Element(element) => {
                ElementOrDocument::Element(element.as_rooted())
            },
        }
    }
}

/// > The intersection root for an IntersectionObserver is the value of its root attribute if the attribute is non-null;
/// > otherwise, it is the top-level browsing context’s document node, referred to as the implicit root.
///
/// <https://w3c.github.io/IntersectionObserver/#intersectionobserver-intersection-root>
pub type IntersectionRoot = Option<UnrootedElementOrDocument>;

/// What an [`IntersectionObserver`] does when it has queued entries to deliver.
#[cfg_attr(crown, crown::unrooted_must_root_lint::must_root)]
#[derive(JSTraceable, MallocSizeOf)]
pub(crate) enum IntersectionObserverCallbackKind {
    /// A JavaScript function passed to `new IntersectionObserver(callback)`.
    Script(TracedCallback<IntersectionObserverCallback>),
    /// The observer used for lazy-loading iframes and images. It runs Rust code instead of a
    /// script callback.
    /// <https://html.spec.whatwg.org/multipage/#lazy-load-intersection-observer>
    LazyLoad,
}

/// The Intersection Observer interface
///
/// > The IntersectionObserver interface can be used to observe changes in the intersection
/// > of an intersection root and one or more target Elements.
///
/// <https://w3c.github.io/IntersectionObserver/#intersection-observer-interface>
#[dom_struct]
pub(crate) struct IntersectionObserver {
    reflector_: Reflector,

    /// [`Document`] that should process this observer's observation steps.
    /// Following Chrome and Firefox, it is the current document on construction.
    /// <https://github.com/w3c/IntersectionObserver/issues/525>
    owner_doc: Dom<Document>,

    /// > The root provided to the IntersectionObserver constructor, or null if none was provided.
    /// <https://w3c.github.io/IntersectionObserver/#dom-intersectionobserver-root>
    root: IntersectionRoot,

    /// > This callback will be invoked when there are changes to a target’s intersection
    /// > with the intersection root, as per the processing model.
    ///
    /// <https://w3c.github.io/IntersectionObserver/#intersection-observer-callback>
    callback: IntersectionObserverCallbackKind,

    /// <https://w3c.github.io/IntersectionObserver/#dom-intersectionobserver-queuedentries-slot>
    queued_entries: DomRefCell<Vec<Dom<IntersectionObserverEntry>>>,

    /// <https://w3c.github.io/IntersectionObserver/#dom-intersectionobserver-observationtargets-slot>
    observation_targets: DomRefCell<Vec<Dom<Element>>>,

    /// <https://w3c.github.io/IntersectionObserver/#dom-intersectionobserver-rootmargin-slot>
    #[no_trace]
    #[ignore_malloc_size_of = "Defined in style"]
    root_margin: RefCell<IntersectionObserverMargin>,

    /// <https://w3c.github.io/IntersectionObserver/#dom-intersectionobserver-scrollmargin-slot>
    #[no_trace]
    #[ignore_malloc_size_of = "Defined in style"]
    scroll_margin: RefCell<IntersectionObserverMargin>,

    /// <https://w3c.github.io/IntersectionObserver/#dom-intersectionobserver-thresholds-slot>
    thresholds: RefCell<Vec<Finite<f64>>>,

    /// <https://w3c.github.io/IntersectionObserver/#dom-intersectionobserver-delay-slot>
    delay: Cell<i32>,

    /// <https://w3c.github.io/IntersectionObserver/#dom-intersectionobserver-trackvisibility-slot>
    track_visibility: Cell<bool>,

    /// Whether or not this [`IntersectionObserver`] is connected to its owning [`Document`].
    connected_to_document: Cell<bool>,
}

impl IntersectionObserver {
    #[cfg_attr(crown, expect(crown::unrooted_must_root))]
    fn new_inherited(
        window: &Window,
        callback: IntersectionObserverCallbackKind,
        root: &Option<ElementOrDocument>,
        root_margin: IntersectionObserverMargin,
        scroll_margin: IntersectionObserverMargin,
    ) -> Self {
        Self {
            reflector_: Reflector::new(),
            owner_doc: window.Document().as_traced(),
            root: root.as_ref().map(|root| root.into()),
            callback,
            queued_entries: Default::default(),
            observation_targets: Default::default(),
            root_margin: RefCell::new(root_margin),
            scroll_margin: RefCell::new(scroll_margin),
            thresholds: Default::default(),
            delay: Default::default(),
            track_visibility: Default::default(),
            connected_to_document: Cell::new(false),
        }
    }

    /// <https://w3c.github.io/IntersectionObserver/#initialize-new-intersection-observer>
    #[cfg_attr(crown, expect(crown::unrooted_must_root))]
    fn new(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        callback: IntersectionObserverCallbackKind,
        init: &IntersectionObserverInit,
    ) -> Fallible<DomRoot<Self>> {
        // Step 3.
        // > Attempt to parse a margin from options.rootMargin. If a list is returned,
        // > set this’s internal [[rootMargin]] slot to that. Otherwise, throw a SyntaxError exception.
        let root_margin = if let Ok(margin) = parse_a_margin(init.rootMargin.as_ref()) {
            margin
        } else {
            return Err(Error::Syntax(None));
        };

        // Step 4.
        // > Attempt to parse a margin from options.scrollMargin. If a list is returned,
        // > set this’s internal [[scrollMargin]] slot to that. Otherwise, throw a SyntaxError exception.
        let scroll_margin = if let Ok(margin) = parse_a_margin(init.scrollMargin.as_ref()) {
            margin
        } else {
            return Err(Error::Syntax(None));
        };

        // Step 1 and step 2, 3, 4 setter
        // > 1. Let this be a new IntersectionObserver object
        // > 2. Set this’s internal [[callback]] slot to callback.
        // > 3. ... set this’s internal [[rootMargin]] slot to that.
        // > 4. ... set this’s internal [[scrollMargin]] slot to that.
        let observer = reflect_dom_object_with_proto(
            cx,
            Box::new(Self::new_inherited(
                window,
                callback,
                &init.root,
                root_margin,
                scroll_margin,
            )),
            window,
            proto,
        );

        // Step 5-13
        observer.init_observer(init)?;

        Ok(observer)
    }

    /// <https://html.spec.whatwg.org/multipage/#start-intersection-observing-a-lazy-loading-element>
    pub(crate) fn new_lazy_load(cx: &mut JSContext, window: &Window) -> DomRoot<Self> {
        let mut init = IntersectionObserverInit::empty();
        init.scrollMargin = Some(DOMString::from(LAZY_LOAD_SCROLL_MARGIN));

        Self::new(
            cx,
            window,
            None,
            IntersectionObserverCallbackKind::LazyLoad,
            &init,
        )
        .expect("Parsing shouldn't fail as the lazy load scroll margin is a valid constant")
    }

    /// Step 5-13 of <https://w3c.github.io/IntersectionObserver/#initialize-new-intersection-observer>
    fn init_observer(&self, init: &IntersectionObserverInit) -> Fallible<()> {
        // Step 5
        // > Let thresholds be a list equal to options.threshold.
        //
        // Non-sequence value should be converted into Vec.
        // Default value of thresholds is [0].
        let mut thresholds = match &init.threshold {
            Some(DoubleOrDoubleSequence::Double(num)) => vec![*num],
            Some(DoubleOrDoubleSequence::DoubleSequence(sequence)) => sequence.clone(),
            None => vec![Finite::wrap(0.)],
        };

        // Step 6
        // > If any value in thresholds is less than 0.0 or greater than 1.0, throw a RangeError exception.
        for num in &thresholds {
            if **num < 0.0 || **num > 1.0 {
                return Err(Error::Range(
                    c"Value in thresholds should not be less than 0.0 or greater than 1.0"
                        .to_owned(),
                ));
            }
        }

        // Step 7
        // > Sort thresholds in ascending order.
        thresholds.sort_by(|lhs, rhs| lhs.partial_cmp(&**rhs).unwrap());

        // Step 8
        // > If thresholds is empty, append 0 to thresholds.
        if thresholds.is_empty() {
            thresholds.push(Finite::wrap(0.));
        }

        // Step 9
        // > The thresholds attribute getter will return this sorted thresholds list.
        //
        // Set this internal [[thresholds]] slot to the sorted thresholds list
        // and getter will return the internal [[thresholds]] slot.
        self.thresholds.replace(thresholds);

        // Step 10
        // > Let delay be the value of options.delay.
        //
        // Default value of delay is 0.
        let mut delay = init.delay.unwrap_or(0);

        // Step 11
        // > If options.trackVisibility is true and delay is less than 100, set delay to 100.
        //
        // In Chromium, the minimum delay required is 100 milliseconds for observation that consider trackVisibilty.
        // Currently, visibility is not implemented.
        if init.trackVisibility {
            delay = delay.max(100);
        }

        // Step 12
        // > Set this’s internal [[delay]] slot to options.delay to delay.
        self.delay.set(delay);

        // Step 13
        // > Set this’s internal [[trackVisibility]] slot to options.trackVisibility.
        self.track_visibility.set(init.trackVisibility);

        Ok(())
    }

    /// <https://w3c.github.io/IntersectionObserver/#observe-target-element>
    fn observe_target_element(&self, target: &Element, no_gc: &NoGC) {
        // Step 1
        // > If target is in observer’s internal [[ObservationTargets]] slot, return.
        let is_present = self
            .observation_targets
            .borrow()
            .iter()
            .any(|element| &**element == target);
        if is_present {
            return;
        }

        // Step 2
        // > Let intersectionObserverRegistration be an IntersectionObserverRegistration record with
        // > an observer property set to observer, a previousThresholdIndex property set to -1,
        // > a previousIsIntersecting property set to false, and a previousIsVisible property set to false.
        // Step 3
        // > Append intersectionObserverRegistration to target’s internal [[RegisteredIntersectionObservers]] slot.
        target.add_initial_intersection_observer_registration(self, no_gc);

        if self.observation_targets.borrow().is_empty() {
            self.connect_to_owner();
        }

        // Step 4
        // > Add target to observer’s internal [[ObservationTargets]] slot.
        self.observation_targets
            .safe_borrow_mut(no_gc)
            .push(Dom::from_ref(target));

        target
            .owner_window()
            .Document()
            .add_rendering_update_reason(
                RenderingUpdateReason::IntersectionObserverStartedObservingTarget,
            );
    }

    /// <https://w3c.github.io/IntersectionObserver/#unobserve-target-element>
    fn unobserve_target_element(&self, target: &Element, no_gc: &NoGC) {
        // Step 1
        // > Remove the IntersectionObserverRegistration record whose observer property is equal to
        // > this from target’s internal [[RegisteredIntersectionObservers]] slot, if present.
        target
            .registered_intersection_observers_mut(no_gc)
            .retain(|registration| &*registration.observer != self);

        // Step 2
        // > Remove target from this’s internal [[ObservationTargets]] slot, if present
        self.observation_targets
            .safe_borrow_mut(no_gc)
            .retain(|element| &**element != target);

        // Should disconnect from owner if it is not observing anything.
        if self.observation_targets.borrow().is_empty() {
            self.disconnect_from_owner();
        }
    }

    /// <https://w3c.github.io/IntersectionObserver/#queue-an-intersectionobserverentry>
    #[allow(clippy::too_many_arguments)]
    fn queue_an_intersectionobserverentry(
        &self,
        cx: &mut JSContext,
        document: &Document,
        time: CrossProcessInstant,
        root_bounds: Option<Rect<Au, CSSPixel>>,
        bounding_client_rect: Rect<Au, CSSPixel>,
        intersection_rect: Rect<Au, CSSPixel>,
        is_intersecting: bool,
        is_visible: bool,
        intersection_ratio: f64,
        target: &Element,
    ) {
        let mut rect_to_domrectreadonly = |rect: Rect<Au, CSSPixel>| {
            DOMRectReadOnly::new(
                cx,
                self.owner_doc.window().as_global_scope(),
                None,
                rect.origin.x.to_f64_px(),
                rect.origin.y.to_f64_px(),
                rect.size.width.to_f64_px(),
                rect.size.height.to_f64_px(),
            )
        };

        let root_bounds = root_bounds.map(&mut rect_to_domrectreadonly);
        let bounding_client_rect = rect_to_domrectreadonly(bounding_client_rect);
        let intersection_rect = rect_to_domrectreadonly(intersection_rect);

        // Step 1. Construct an IntersectionObserverEntry, passing in time, rootBounds,
        // >    boundingClientRect, intersectionRect, isIntersecting, and target.
        let time = document
            .owner_global()
            .performance(cx)
            .to_dom_high_res_time_stamp(time);
        let entry = IntersectionObserverEntry::new(
            cx,
            self.owner_doc.window(),
            None,
            time,
            root_bounds.as_deref(),
            &bounding_client_rect,
            &intersection_rect,
            is_intersecting,
            is_visible,
            Finite::wrap(intersection_ratio),
            target,
        );

        // Step 2. Append it to observer's internal [[QueuedEntries]] slot.
        self.queued_entries
            .safe_borrow_mut(cx.no_gc())
            .push(entry.as_traced());

        // Step 3. Queue an intersection observer task for document.
        document.queue_an_intersection_observer_task();
    }

    /// Step 3.1-3.5 of <https://w3c.github.io/IntersectionObserver/#notify-intersection-observers-algo>
    pub(crate) fn invoke_callback_if_necessary(&self, cx: &mut js::context::JSContext) {
        // Step 1
        // > If observer’s internal [[QueuedEntries]] slot is empty, continue.
        if self.queued_entries.borrow().is_empty() {
            return;
        }

        // Step 2-3
        // We trivially moved the entries and root them.
        let queued_entries = self
            .queued_entries
            .take()
            .iter_mut()
            .map(|entry| entry.as_rooted())
            .collect();

        // Step 4-5
        match &self.callback {
            IntersectionObserverCallbackKind::Script(callback) => {
                let _ = callback.Call_(cx, self, queued_entries, self, ExceptionHandling::Report);
            },
            IntersectionObserverCallbackKind::LazyLoad => {
                // <https://html.spec.whatwg.org/multipage/#lazy-load-intersection-observer>
                //
                // `queued_entries` is a Rust Vec, so no page script can
                // interfere with the iteration.
                for entry in &queued_entries {
                    // Step 1. If entry.isIntersecting is true, ...
                    if !entry.IsIntersecting() {
                        continue;
                    }
                    let target = entry.Target();
                    // Step 2. If resumptionSteps is null, then continue.
                    if !target.has_lazy_load_resumption_steps() {
                        continue;
                    }
                    // Step 3. Stop intersection-observing entry.target.
                    target
                        .owner_document()
                        .stop_intersection_observing_a_lazy_loading_element(cx.no_gc(), &target);
                    // Steps 4-5. Set the resumption steps to null and invoke them.
                    target.resume_lazy_load(cx);
                }
            },
        }
    }

    /// Connect the observer itself into owner doc if it is unconnected.
    /// If the [`IntersectionObserver`] is already connected, do nothing.
    fn connect_to_owner(&self) {
        if !self.connected_to_document.get() {
            self.owner_doc.add_intersection_observer(self);
            self.connected_to_document.set(true);
        }
    }

    /// Disconnect the observer itself from owner doc.
    /// If not connected to a [`Document`], do nothing.
    fn disconnect_from_owner(&self) {
        if self.connected_to_document.get() {
            self.owner_doc.remove_intersection_observer(self);
            self.connected_to_document.set(false);
        }
    }

    /// <https://w3c.github.io/IntersectionObserver/#ref-for-intersectionobserver-content-clip>
    /// An Element is defined as having a content clip if its computed style has overflow properties
    /// that cause its content to be clipped to the element’s padding edge.
    // TODO: this is not clear for `overflow: clip` since it is clipped based on overflow clip rect.
    fn has_content_clip(element: &Element) -> bool {
        element
            .upcast::<Node>()
            .effective_overflow_without_reflow()
            .is_some_and(|overflow_axes| {
                overflow_axes.x != Overflow::Visible || overflow_axes.y != Overflow::Visible
            })
    }

    /// > The root intersection rectangle for an IntersectionObserver is
    /// > the rectangle we’ll use to check against the targets.
    ///
    /// <https://w3c.github.io/IntersectionObserver/#intersectionobserver-root-intersection-rectangle>
    ///
    /// The rectangle is returned without the `rootMargin`, which counts only for some
    /// targets: see [`IntersectionObserver::is_same_origin_domain_target`].
    pub(crate) fn root_intersection_rectangle(&self) -> Option<Rect<Au, CSSPixel>> {
        let root = match &self.root {
            Some(root) => Some(root.into()),
            None => self
                .owner_doc
                .window()
                .top_level_document_if_local()
                .map(ElementOrDocument::Document),
        };
        match root {
            // Handle if root is an element.
            Some(ElementOrDocument::Element(element)) => {
                // TODO: recheck scrollbar approach and clip-path clipping from Chromium implementation.
                if IntersectionObserver::has_content_clip(&element) {
                    // > Otherwise, if the intersection root has a content clip, it’s the element’s padding area.
                    element.upcast::<Node>().padding_box_without_reflow()
                } else {
                    // > Otherwise, it’s the result of getting the bounding box for the intersection root.
                    element.upcast::<Node>().border_box_without_reflow()
                }
            },
            // Handle if root is a Document, which includes implicit root and explicit Document root.
            Some(ElementOrDocument::Document(document)) => {
                // > If the intersection root is a document, it’s the size of the document's viewport
                // > (note that this processing step can only be reached if the document is fully active).
                // TODO: viewport should consider native scrollbar if exist. Recheck Servo's scrollbar approach.
                let viewport = document.window().viewport_details().size;
                Some(Rect::from_size(Size2D::new(
                    Au::from_f32_px(viewport.width),
                    Au::from_f32_px(viewport.height),
                )))
            },
            None => None,
        }
    }

    /// > When calculating the root intersection rectangle for a same-origin-domain target,
    /// > the rectangle is then expanded according to the offsets in the IntersectionObserver’s
    /// > [[rootMargin]] slot in a manner similar to CSS’s margin property, with the four values
    /// > indicating the amount the top, right, bottom, and left edges, respectively, are offset by,
    /// > with positive lengths indicating an outward offset. Percentages are resolved relative to
    /// > the width of the undilated rectangle.
    fn expand_by_root_margin(&self, rectangle: Rect<Au, CSSPixel>) -> Rect<Au, CSSPixel> {
        rectangle.outer_rect(Self::resolve_percentages_with_basis(
            &self.root_margin.borrow(),
            rectangle,
        ))
    }

    /// Whether `target` is "a target whose relevant settings object’s origin is same
    /// origin-domain with the top-level origin". Any target of an explicit root is one, since
    /// it has to be in the root's document. Only such a target has `rootBounds` in its
    /// entries, and only for it do `rootMargin` and `scrollMargin` count: with them a frame
    /// of another origin could find out the size of the window and where it is in the page.
    ///
    /// <https://w3c.github.io/IntersectionObserver/#intersectionobserver-same-origin-domain-target>
    fn is_same_origin_domain_target(&self, target: &Element) -> bool {
        if self.root.is_some() {
            return true;
        }
        // A top-level document that is in another script thread is of another origin.
        self.owner_doc
            .window()
            .top_level_document_if_local()
            .is_some_and(|top_level| {
                target
                    .owner_document()
                    .origin()
                    .same_origin_domain(&top_level.origin())
            })
    }

    /// Where the intersection of `target` is computed up to, and the rectangle that it is
    /// clipped with there. `root_bounds` is the root intersection rectangle, where this script
    /// thread knows it.
    ///
    /// For the implicit root, the way up from `target` may end below the top-level document, at
    /// a frame whose parent runs in another script thread. What can be seen of that frame's
    /// viewport, which its parent says, then stands for everything above.
    /// <https://w3c.github.io/IntersectionObserver/#intersectionobserver-intersection-root>
    fn clip_root(
        &self,
        target: &Element,
        root_bounds: Option<Rect<Au, CSSPixel>>,
    ) -> Option<(ElementOrDocument, Rect<Au, CSSPixel>)> {
        if let Some(root) = &self.root {
            return Some((root.into(), root_bounds?));
        }
        let local_root = highest_local_document(&target.owner_document());
        let window = local_root.window();
        let bounds = if window.is_top_level() {
            root_bounds?
        } else {
            f32_rect_to_au_rect(window.visible_part()?)
        };
        Some((ElementOrDocument::Document(local_root), bounds))
    }

    /// Step 2.2.4-2.2.21 of <https://w3c.github.io/IntersectionObserver/#update-intersection-observations-algo>
    ///
    /// If some conditions require to skips "processing further", we will skips those steps and
    /// return default values conformant to step 2.2.4. See [`IntersectionObservationOutput::default_skipped`].
    ///
    /// Note that current draft specs skipped wrong steps, as it should skip computing fields that
    /// would result in different intersection entry other than the default entry per published spec.
    /// <https://www.w3.org/TR/intersection-observer/>
    fn maybe_compute_intersection_output(
        &self,
        cx: &mut JSContext,
        target: &Element,
        maybe_root_bounds: Option<Rect<Au, CSSPixel>>,
        same_origin_domain: bool,
    ) -> IntersectionObservationOutput {
        // The lazy-load observer hands nothing to the page, so it keeps its margin in
        // frames of other origins too.
        let apply_margins = same_origin_domain ||
            matches!(self.callback, IntersectionObserverCallbackKind::LazyLoad);
        let maybe_root_bounds = maybe_root_bounds.map(|bounds| {
            if apply_margins {
                self.expand_by_root_margin(bounds)
            } else {
                bounds
            }
        });

        // Step 5
        // > If the intersection root is not the implicit root, and target is not in
        // > the same document as the intersection root, skip to step 11.
        // Step 6
        // > If the intersection root is an Element, and target is not a descendant of
        // > the intersection root in the containing block chain, skip to step 11.
        match &self.root {
            Some(UnrootedElementOrDocument::Document(document))
                if document.as_rooted() != target.owner_document() =>
            {
                return IntersectionObservationOutput::default_skipped();
            },
            Some(UnrootedElementOrDocument::Element(element)) => {
                // To ensure consistency, we also check for elements right now, but we can depend on the
                // layout query later.
                if element.owner_document() != target.owner_document() {
                    return IntersectionObservationOutput::default_skipped();
                }
                if !element
                    .owner_window()
                    .is_containing_block_descendant_query_without_reflow(
                        element.upcast(),
                        target.upcast(),
                    )
                {
                    return IntersectionObservationOutput::default_skipped();
                }
            },
            _ => {},
        }

        // Step 7
        // > Set targetRect to the DOMRectReadOnly obtained by getting the bounding box for target.
        let maybe_target_rect = target.upcast::<Node>().border_box_without_reflow();

        // Following the implementation of Gecko, we will skip further processing if these
        // information not available. This would also handle display none element.
        let (Some(target_rect), Some((root_intersection, clip_bounds))) =
            (maybe_target_rect, self.clip_root(target, maybe_root_bounds))
        else {
            return IntersectionObservationOutput::default_skipped();
        };
        // What an entry says as `rootBounds`. Only a same-origin-domain target is told, and the
        // top-level document of one is here, so the rectangle is known.
        let root_bounds = maybe_root_bounds.unwrap_or_default();

        // TODO(stevennovaryo): we should probably also consider adding visibity check, ideally
        //                      it would require new query from LayoutThread.

        // Step 8
        // > Let intersectionRect be the result of running the compute the intersection algorithm on
        // > target and observer’s intersection root.
        let scroll_margin = self.scroll_margin.borrow();
        let no_margin =
            (!apply_margins).then(|| parse_a_margin(None).expect("The default margin parses"));
        let maybe_intersection_rect = compute_the_intersection(
            cx,
            target,
            &root_intersection,
            clip_bounds,
            target_rect,
            no_margin.as_ref().unwrap_or(&scroll_margin),
        );
        let intersection_rect = maybe_intersection_rect.unwrap_or_default();

        // Step 9
        // > Let targetArea be targetRect’s area.
        // Step 10
        // > Let intersectionArea be intersectionRect’s area.
        // These steps are folded in Step 12, rewriting (w1 * h1) / (w2 * h2) as (w1 / w2) * (h1 / h2)
        // to avoid multiplication overflows.

        // Step 11
        // > Let isIntersecting be true if targetRect and rootBounds intersect or are edge-adjacent,
        // > even if the intersection has zero area (because rootBounds or targetRect have zero area).
        // Because we are considering edge-adjacent, instead of checking whether the rectangle is empty,
        // we are checking whether the rectangle is negative or not.
        let is_intersecting = maybe_intersection_rect.is_some();

        // Step 12
        // > If targetArea is non-zero, let intersectionRatio be intersectionArea divided by targetArea.
        // > Otherwise, let intersectionRatio be 1 if isIntersecting is true, or 0 if isIntersecting is false.
        let intersection_ratio = if target_rect.size.width.0 == 0 || target_rect.size.height.0 == 0
        {
            is_intersecting.into()
        } else {
            (intersection_rect.size.width.0 as f64 / target_rect.size.width.0 as f64) *
                (intersection_rect.size.height.0 as f64 / target_rect.size.height.0 as f64)
        };

        // Step 13
        // > Set thresholdIndex to the index of the first entry in observer.thresholds whose value is
        // > greater than intersectionRatio, or the length of observer.thresholds if intersectionRatio is
        // > greater than or equal to the last entry in observer.thresholds.
        let threshold_index = self
            .thresholds
            .borrow()
            .iter()
            .position(|threshold| **threshold > intersection_ratio)
            .unwrap_or(self.thresholds.borrow().len());

        // If the index is 0, the first threshold value is greater
        // than the observed ratio, so we're not actually matching yet.
        // The spec differentiates between this case and the case where
        // there is no intersection, but other browser engines do not.
        let threshold_index = if is_intersecting && threshold_index > 0 {
            ThresholdIndex::Matching(threshold_index)
        } else {
            ThresholdIndex::NotMatching
        };

        // Step 14
        // > Let isVisible be the result of running the visibility algorithm on target.
        // TODO: Implement visibility algorithm
        let is_visible = false;

        // We never report isIntersecting as true unless we have exceeded a threshold,
        // which matches other browser eengines.
        // See https://github.com/w3c/IntersectionObserver/issues/432 for background.
        let is_intersecting = matches!(threshold_index, ThresholdIndex::Matching(..));

        IntersectionObservationOutput::new_computed(
            threshold_index,
            is_intersecting,
            target_rect,
            intersection_rect,
            intersection_ratio,
            is_visible,
            root_bounds,
        )
    }

    /// Step 2.2.1-2.2.21 of <https://w3c.github.io/IntersectionObserver/#update-intersection-observations-algo>
    ///
    /// Returns the earliest time at which a target that the `delay` held back, and that has
    /// something to tell, is due. The [`Document`] has to update the rendering again then:
    /// a page that stands still would not do so by itself.
    pub(crate) fn update_intersection_observations_steps(
        &self,
        cx: &mut JSContext,
        document: &Document,
        time: CrossProcessInstant,
        root_bounds: Option<Rect<Au, CSSPixel>>,
    ) -> Option<CrossProcessInstant> {
        let delay = time::Duration::milliseconds(self.delay.get().max(0).into());
        let mut held_back_until: Option<CrossProcessInstant> = None;

        for target in &*self.observation_targets.borrow() {
            // Step 1
            // > Let registration be the IntersectionObserverRegistration record in target’s internal
            // > [[RegisteredIntersectionObservers]] slot whose observer property is equal to observer.
            let registration = target.get_intersection_observer_registration(self).unwrap();

            // Step 2
            // > If (time - registration.lastUpdateTime < observer.delay), skip further processing for target.
            // A target that was never looked at has no last update and is not held back.
            let due = registration
                .last_update_time
                .get()
                .map(|last_update_time| last_update_time + delay)
                .filter(|due| time < *due);

            // Step 3
            // > Set registration.lastUpdateTime to time.
            if due.is_none() {
                registration.last_update_time.set(Some(time));
            }

            // step 4-14
            // These change nothing, so they also tell whether a held back target has
            // something to tell.
            let same_origin_domain = self.is_same_origin_domain_target(target);
            let intersection_output =
                self.maybe_compute_intersection_output(cx, target, root_bounds, same_origin_domain);

            // Step 15-17
            // > 15. Let previousThresholdIndex be the registration’s previousThresholdIndex property.
            // > 16. Let previousIsIntersecting be the registration’s previousIsIntersecting property.
            // > 17. Let previousIsVisible be the registration’s previousIsVisible property.
            let previous_threshold_index = registration.previous_threshold_index.get();
            let previous_is_intersecting = registration.previous_is_intersecting.get();
            let previous_is_visible = registration.previous_is_visible.get();

            // Step 18
            // > If thresholdIndex does not equal previousThresholdIndex, or
            // > if isIntersecting does not equal previousIsIntersecting, or
            // > if isVisible does not equal previousIsVisible,
            // > queue an IntersectionObserverEntry, passing in observer, time, rootBounds,
            // > targetRect, intersectionRect, isIntersecting, isVisible, and target.
            let changed = Some(intersection_output.threshold_index) != previous_threshold_index ||
                intersection_output.is_intersecting != previous_is_intersecting ||
                intersection_output.is_visible != previous_is_visible;

            // The rest of step 2 waits until the target is due. Only a target with
            // something to tell asks for that: otherwise targets that are due at
            // different times would keep asking for each other for ever.
            if let Some(due) = due {
                if changed {
                    held_back_until = Some(held_back_until.map_or(due, |other| other.min(due)));
                }
                continue;
            }

            if changed {
                // > For a same-origin-domain target, this will be the root intersection
                // > rectangle. Otherwise, this will be null.
                self.queue_an_intersectionobserverentry(
                    cx,
                    document,
                    time,
                    same_origin_domain.then_some(intersection_output.root_bounds),
                    intersection_output.target_rect,
                    intersection_output.intersection_rect,
                    intersection_output.is_intersecting,
                    intersection_output.is_visible,
                    intersection_output.intersection_ratio,
                    target,
                );
            }

            // Step 19-21
            // > 19. Assign thresholdIndex to registration’s previousThresholdIndex property.
            // > 20. Assign isIntersecting to registration’s previousIsIntersecting property.
            // > 21. Assign isVisible to registration’s previousIsVisible property.
            registration
                .previous_threshold_index
                .set(Some(intersection_output.threshold_index));
            registration
                .previous_is_intersecting
                .set(intersection_output.is_intersecting);
            registration
                .previous_is_visible
                .set(intersection_output.is_visible);
        }

        held_back_until
    }

    fn resolve_percentages_with_basis(
        margin: &IntersectionObserverMargin,
        containing_block: Rect<Au, CSSPixel>,
    ) -> SideOffsets2D<Au, CSSPixel> {
        let inner = &margin.0;
        SideOffsets2D::new(
            inner.0.to_used_value(containing_block.height()),
            inner.1.to_used_value(containing_block.width()),
            inner.2.to_used_value(containing_block.height()),
            inner.3.to_used_value(containing_block.width()),
        )
    }
}

impl IntersectionObserverMethods<crate::DomTypeHolder> for IntersectionObserver {
    /// > The root provided to the IntersectionObserver constructor, or null if none was provided.
    ///
    /// <https://w3c.github.io/IntersectionObserver/#dom-intersectionobserver-root>
    fn GetRoot(&self) -> Option<ElementOrDocument> {
        self.root.as_ref().map(|root| root.into())
    }

    /// > Offsets applied to the root intersection rectangle, effectively growing or
    /// > shrinking the box that is used to calculate intersections. These offsets are only
    /// > applied when handling same-origin-domain targets; for cross-origin-domain targets
    /// > they are ignored.
    ///
    /// <https://w3c.github.io/IntersectionObserver/#dom-intersectionobserver-rootmargin>
    fn RootMargin(&self) -> DOMString {
        self.root_margin.borrow().to_css_string().into()
    }

    /// > Offsets are applied to scrollports on the path from intersection root to target,
    /// > effectively growing or shrinking the clip rects used to calculate intersections.
    ///
    /// <https://w3c.github.io/IntersectionObserver/#dom-intersectionobserver-scrollmargin>
    fn ScrollMargin(&self) -> DOMString {
        self.scroll_margin.borrow().to_css_string().into()
    }

    /// > A list of thresholds, sorted in increasing numeric order, where each threshold
    /// > is a ratio of intersection area to bounding box area of an observed target.
    /// > Notifications for a target are generated when any of the thresholds are crossed
    /// > for that target. If no options.threshold was provided to the IntersectionObserver
    /// > constructor, or the sequence is empty, the value of this attribute will be `[0]`.
    ///
    /// <https://w3c.github.io/IntersectionObserver/#dom-intersectionobserver-thresholds>
    fn Thresholds(&self, cx: &mut JSContext, retval: MutableHandleValue) {
        to_frozen_array(cx, &self.thresholds.borrow(), retval);
    }

    /// > A number indicating the minimum delay in milliseconds between notifications from
    /// > this observer for a given target.
    ///
    /// <https://w3c.github.io/IntersectionObserver/#dom-intersectionobserver-delay>
    fn Delay(&self) -> i32 {
        self.delay.get()
    }

    /// > A boolean indicating whether this IntersectionObserver will track changes in a target’s visibility.
    ///
    /// <https://w3c.github.io/IntersectionObserver/#dom-intersectionobserver-trackvisibility>
    fn TrackVisibility(&self) -> bool {
        self.track_visibility.get()
    }

    /// > Run the observe a target Element algorithm, providing this and target.
    ///
    /// <https://w3c.github.io/IntersectionObserver/#dom-intersectionobserver-observe>
    fn Observe(&self, no_gc: &NoGC, target: &Element) {
        self.observe_target_element(target, no_gc);
    }

    /// > Run the unobserve a target Element algorithm, providing this and target.
    ///
    /// <https://w3c.github.io/IntersectionObserver/#dom-intersectionobserver-unobserve>
    fn Unobserve(&self, no_gc: &NoGC, target: &Element) {
        self.unobserve_target_element(target, no_gc);
    }

    /// <https://w3c.github.io/IntersectionObserver/#dom-intersectionobserver-disconnect>
    fn Disconnect(&self, no_gc: &NoGC) {
        // > For each target in this’s internal [[ObservationTargets]] slot:
        self.observation_targets.borrow().iter().for_each(|target| {
            // > 1. Remove the IntersectionObserverRegistration record whose observer property is equal to
            // >    this from target’s internal [[RegisteredIntersectionObservers]] slot.
            target.remove_intersection_observer(self, no_gc);
        });
        // > 2. Remove target from this’s internal [[ObservationTargets]] slot.
        self.observation_targets.safe_borrow_mut(no_gc).clear();

        // We should remove this observer from the event loop.
        self.disconnect_from_owner();
    }

    /// <https://w3c.github.io/IntersectionObserver/#dom-intersectionobserver-takerecords>
    fn TakeRecords(&self) -> Vec<DomRoot<IntersectionObserverEntry>> {
        // Step 1-3.
        self.queued_entries
            .take()
            .iter()
            .map(|entry| entry.as_rooted())
            .collect()
    }

    /// <https://w3c.github.io/IntersectionObserver/#dom-intersectionobserver-intersectionobserver>
    fn Constructor(
        cx: &mut JSContext,
        window: &Window,
        proto: Option<HandleObject>,
        callback: RootedCallback<IntersectionObserverCallback>,
        init: &IntersectionObserverInit,
    ) -> Fallible<DomRoot<IntersectionObserver>> {
        Self::new(
            cx,
            window,
            proto,
            IntersectionObserverCallbackKind::Script(callback.to_traced()),
            init,
        )
    }
}

#[derive(Clone, Copy, Debug, JSTraceable, MallocSizeOf, PartialEq)]
enum ThresholdIndex {
    NotMatching,
    Matching(usize),
}

/// <https://w3c.github.io/IntersectionObserver/#intersectionobserverregistration>
#[derive(Clone, JSTraceable, MallocSizeOf)]
#[cfg_attr(crown, crown::unrooted_must_root_lint::must_root)]
pub(crate) struct IntersectionObserverRegistration {
    pub(crate) observer: Dom<IntersectionObserver>,
    previous_threshold_index: Cell<Option<ThresholdIndex>>,
    previous_is_intersecting: Cell<bool>,
    #[no_trace]
    last_update_time: Cell<Option<CrossProcessInstant>>,
    previous_is_visible: Cell<bool>,
}

impl IntersectionObserverRegistration {
    /// Initial value of [`IntersectionObserverRegistration`] according to
    /// step 2 of <https://w3c.github.io/IntersectionObserver/#observe-target-element>.
    /// > Let intersectionObserverRegistration be an IntersectionObserverRegistration record with
    /// > an observer property set to observer, a previousThresholdIndex property set to -1,
    /// > a previousIsIntersecting property set to false, and a previousIsVisible property set to false.
    pub(crate) fn new_initial(observer: &IntersectionObserver) -> Self {
        IntersectionObserverRegistration {
            observer: Dom::from_ref(observer),
            previous_threshold_index: Cell::new(None),
            previous_is_intersecting: Cell::new(false),
            last_update_time: Cell::new(None),
            previous_is_visible: Cell::new(false),
        }
    }
}

/// The document itself, or the highest document above it that can be reached through frames
/// of this script thread.
fn highest_local_document(document: &Document) -> DomRoot<Document> {
    let mut highest = DomRoot::from_ref(document);
    while let Some(frame) = highest
        .browsing_context()
        .and_then(|context| context.frame_element().map(DomRoot::from_ref))
    {
        highest = frame.owner_document();
    }
    highest
}

/// What part of the viewport of the page in `iframe`, whose size is `viewport_size`, the person
/// can see, in the coordinates of that viewport. It is what an `IntersectionObserver` of the
/// implicit root would see of the frame's content box, with no margins.
pub(crate) fn visible_part_of_iframe(
    cx: &mut JSContext,
    iframe: &Element,
    viewport_size: Size2D<f32, CSSPixel>,
) -> Option<Rect<f32, CSSPixel>> {
    let node = iframe.upcast::<Node>();
    let content_box =
        node.owner_window()
            .box_area_query_without_reflow(node, BoxAreaType::Content, false)?;
    // A transform can turn a frame so that it is seen edge-on, with no area left of it. Its
    // edge must not count as seen, or everything that reaches the edge would intersect.
    if content_box.size.is_empty() && !viewport_size.is_empty() {
        return None;
    }
    let local_root = highest_local_document(&iframe.owner_document());
    let window = local_root.window();
    let bounds = if window.is_top_level() {
        Rect::from_size(window.viewport_details().size)
    } else {
        window.visible_part()?
    };
    let visible = compute_the_intersection(
        cx,
        iframe,
        &ElementOrDocument::Document(local_root),
        f32_rect_to_au_rect(bounds),
        content_box,
        &parse_a_margin(None).expect("The default margin parses"),
    )?;
    // A frame that is scaled by a transform is seen smaller or larger than its viewport is.
    let scale = |viewport: f32, content: Au| {
        if content.0 == 0 {
            1.
        } else {
            viewport / content.to_f32_px()
        }
    };
    let horizontal = scale(viewport_size.width, content_box.size.width);
    let vertical = scale(viewport_size.height, content_box.size.height);
    let offset = visible.origin - content_box.origin;
    Some(Rect::new(
        Point2D::new(
            offset.x.to_f32_px() * horizontal,
            offset.y.to_f32_px() * vertical,
        ),
        Size2D::new(
            visible.size.width.to_f32_px() * horizontal,
            visible.size.height.to_f32_px() * vertical,
        ),
    ))
}

/// <https://w3c.github.io/IntersectionObserver/#parse-a-margin>
fn parse_a_margin(value: Option<&DOMString>) -> Result<IntersectionObserverMargin, ()> {
    // <https://w3c.github.io/IntersectionObserver/#dom-intersectionobserverinit-rootmargin> &&
    // <https://w3c.github.io/IntersectionObserver/#dom-intersectionobserverinit-scrollmargin>
    // > ... defaulting to "0px".
    let value = match value {
        Some(str) => &str.str(),
        _ => "0px",
    };

    // Create necessary style ParserContext and utilize stylo's IntersectionObserverMargin
    let mut parser = Parser::new(value);

    let context = parser_context_for_anonymous_content(
        CssRuleType::Style,
        ParsingMode::DEFAULT,
        &ANONYMOUS_CONTENT_URL_DATA,
    );

    parser
        .parse_entirely(|p| IntersectionObserverMargin::parse(&context, p))
        .map_err(|_| ())
}

/// In terms of intersection observer, we consider zero-area rectangles as long as the area is not negative.
fn intersect_rectangle(
    lhs: &Rect<Au, CSSPixel>,
    rhs: &Rect<Au, CSSPixel>,
) -> Option<Rect<Au, CSSPixel>> {
    let box_result = lhs.to_box2d().intersection_unchecked(&rhs.to_box2d());
    if box_result.is_negative() {
        None
    } else {
        Some(box_result.to_rect())
    }
}

/// Compute the intersection rectangle of the target [`Element`] returning the results of intersection in the coordinate
/// space of the target's owning [`Document`]. Additionally, we assume that both the target and the root is connected.
/// <https://w3c.github.io/IntersectionObserver/#compute-the-intersection>
fn compute_the_intersection(
    cx: &mut JSContext,
    target: &Element,
    root: &ElementOrDocument,
    root_bounds: Rect<Au, CSSPixel>,
    mut intersection_rect: Rect<Au, CSSPixel>,
    scroll_margin: &IntersectionObserverMargin,
) -> Option<Rect<Au, CSSPixel>> {
    // > 1. Let intersectionRect be the result of getting the bounding box for target.
    // We had delegated the computation of this to the caller of the function.

    // > 2. Let container be the containing block of target.
    let mut container = match target
        .upcast::<Node>()
        .containing_block_node_without_reflow()
    {
        Some(node) => ElementOrDocument::Element(DomRoot::downcast(node).unwrap()),
        None => ElementOrDocument::Document(target.owner_document()),
    };

    // The navigable containers passed on the way, each with the rectangle that was mapped out
    // of its page, in the coordinates of that page. Used to map the result back in step 6.
    let mut frames_passed = Vec::new();

    // > 3. While container is not root:
    while container != *root {
        let containing_element = match container {
            ElementOrDocument::Document(ref containing_document) => {
                // > 3.1. If container is the document of a nested browsing context, update intersectionRect by clipping
                // >      to the viewport of the document, and update container to be the browsing context container of container.
                if let Some(frame_container) = containing_document
                    .browsing_context()
                    .and_then(|window| window.frame_element().map(DomRoot::from_ref))
                {
                    let viewport_rect = f32_rect_to_au_rect(Rect::from_size(
                        containing_document.window().viewport_details().size,
                    ));

                    intersection_rect = intersect_rectangle(&intersection_rect, &viewport_rect)?;

                    // The frame's page is drawn in the content box, with its transforms.
                    frames_passed.push((frame_container.clone(), intersection_rect));
                    intersection_rect = frame_container.owner_window().content_box_mapping_query(
                        cx,
                        frame_container.upcast(),
                        intersection_rect,
                        ContentBoxMapping::ToDocument,
                    )?;

                    frame_container
                } else {
                    // TODO: Theoritically, this shouldn't be reachable as we have ensured that the root is reachable
                    // in the previous steps. But we are still unable to iterate through cross-origin ancestor iframes,
                    // and we will need to stop the iteration for that case.
                    break;
                }
            },
            ElementOrDocument::Element(ref root) => root.clone(),
        };

        // > 3.2. Map intersectionRect to the coordinate space of container.
        // TODO(#35767): We don't map the coordinate space per each iteration yet, instead all the rectangles are
        // in the viewport coordinate space. But this would cause the scroll margin calculation to be inaccurate
        // with respect to transforms.

        // > 3.3. If container is a scroll container, apply the IntersectionObserver’s [[scrollMargin]]
        // >      to the container’s clip rect as described in apply scroll margin to a scrollport.
        // > 3.4. If container has a content clip or a css clip-path property, update intersectionRect
        // >      by applying container’s clip.
        // TODO(#35767): handle `overflow: clip` and resolve clipping for x-axis and y-axis independently.
        // Additionally, handle css `clip-path` as well.
        if IntersectionObserver::has_content_clip(&containing_element) &&
            let Some(container_padding_box) = containing_element
                .upcast::<Node>()
                .padding_box_without_reflow()
        {
            let container_padding_box =
                if containing_element.establishes_scroll_container_without_reflow() {
                    let margin = IntersectionObserver::resolve_percentages_with_basis(
                        scroll_margin,
                        container_padding_box,
                    );
                    container_padding_box.outer_rect(margin)
                } else {
                    container_padding_box
                };

            intersection_rect = intersect_rectangle(&intersection_rect, &container_padding_box)?;
        }

        // > 3.5. If container is the root element of a browsing context, update container to be the
        // >      browsing context’s document; otherwise, update container to be the containing block
        // >      of container.
        // Additionally, for a node that doesn't have an element that establishes its containing block, we should
        // refer to the browsing context's document.
        container = match containing_element
            .upcast::<Node>()
            .containing_block_node_without_reflow()
            .and_then(DomRoot::downcast::<Element>)
        {
            Some(element) => ElementOrDocument::Element(element),
            None => ElementOrDocument::Document(containing_element.owner_document()),
        };
    }

    // Step 4
    // > Map intersectionRect to the coordinate space of root.
    // TODO(#35767): we don't map the coordinate space per each iteration yet, instead all the rectangles are
    // in the viewport coordinate space.

    // Step 5
    // > Update intersectionRect by intersecting it with the root intersection rectangle.
    intersection_rect = intersect_rectangle(&intersection_rect, &root_bounds)?;

    // Step 6
    // > Map intersectionRect to the coordinate space of the viewport of the document containing target.
    // Map the intersectionRect back to the coordinate space of target's document.
    for (frame_container, rect_in_frame) in frames_passed.into_iter().rev() {
        let mapped = frame_container.owner_window().content_box_mapping_query(
            cx,
            frame_container.upcast(),
            intersection_rect,
            ContentBoxMapping::FromDocument,
        )?;
        // Mapping there and back again can grow the bounding box of a turned frame.
        // Clamping, unlike intersecting, cannot lose a rectangle of no area to rounding.
        let bounds = rect_in_frame.to_box2d();
        let mapped = mapped.to_box2d();
        intersection_rect = Box2D::new(
            mapped.min.clamp(bounds.min, bounds.max),
            mapped.max.clamp(bounds.min, bounds.max),
        )
        .to_rect();
    }

    // Step 7
    // > Return intersectionRect.
    Some(intersection_rect)
}

/// The values from computing step 2.2.4-2.2.14 in
/// <https://w3c.github.io/IntersectionObserver/#update-intersection-observations-algo>.
/// See [`IntersectionObserver::maybe_compute_intersection_output`].
struct IntersectionObservationOutput {
    pub(crate) threshold_index: ThresholdIndex,
    pub(crate) is_intersecting: bool,
    pub(crate) target_rect: Rect<Au, CSSPixel>,
    pub(crate) intersection_rect: Rect<Au, CSSPixel>,
    pub(crate) intersection_ratio: f64,
    pub(crate) is_visible: bool,

    /// The root intersection rectangle [`IntersectionObserver::root_intersection_rectangle`].
    /// If the processing is skipped, computation should report the default zero value.
    pub(crate) root_bounds: Rect<Au, CSSPixel>,
}

impl IntersectionObservationOutput {
    /// Default values according to
    /// <https://w3c.github.io/IntersectionObserver/#update-intersection-observations-algo>.
    /// Step 4.
    /// > Let:
    /// > - thresholdIndex be 0.
    /// > - isIntersecting be false.
    /// > - targetRect be a DOMRectReadOnly with x, y, width, and height set to 0.
    /// > - intersectionRect be a DOMRectReadOnly with x, y, width, and height set to 0.
    ///
    /// For fields that the default values is not directly mentioned, the values conformant
    /// to current browser implementation or WPT test is used instead.
    fn default_skipped() -> Self {
        Self {
            threshold_index: ThresholdIndex::NotMatching,
            is_intersecting: false,
            target_rect: Rect::zero(),
            intersection_rect: Rect::zero(),
            intersection_ratio: 0.,
            is_visible: false,
            root_bounds: Rect::zero(),
        }
    }

    fn new_computed(
        threshold_index: ThresholdIndex,
        is_intersecting: bool,
        target_rect: Rect<Au, CSSPixel>,
        intersection_rect: Rect<Au, CSSPixel>,
        intersection_ratio: f64,
        is_visible: bool,
        root_bounds: Rect<Au, CSSPixel>,
    ) -> Self {
        Self {
            threshold_index,
            is_intersecting,
            target_rect,
            intersection_rect,
            intersection_ratio,
            is_visible,
            root_bounds,
        }
    }
}

impl script_bindings::callback::OwnerWindow<crate::DomTypeHolder> for IntersectionObserver {}
