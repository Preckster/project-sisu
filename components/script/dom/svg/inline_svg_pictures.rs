/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The inline SVGs of a document that are drawn from a picture of their own, and which of these
//! pictures are out of date.
//!
//! A page can have thousands of icons and changes for many other reasons. So a reflow does not look
//! at each icon: [`InlineSvgPictures`] keeps the few that something has happened to, and looks up
//! each id that a `<use>` refers to once for all the icons that share it. Only an icon that one of
//! the two points to is compared with what its picture was made from.

use std::cell::Cell;

use js::context::NoGC;
use rustc_hash::{FxBuildHasher, FxHashSet};
use script_bindings::cell::DomRefCell;
use servo_url::ServoUrl;
use style::dom::OpaqueNode;
use stylo_atoms::Atom;

use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::root::{Dom, DomRoot};
use crate::dom::bindings::trace::HashMapTracedValues;
use crate::dom::document::Document;
use crate::dom::element::Element;
use crate::dom::iterators::ShadowIncluding;
use crate::dom::node::{Node, NodeDamage, NodeFlags};
use crate::dom::svg::svgsvgelement::SVGSVGElement;

pub(crate) type UsedIds = HashMapTracedValues<Atom, UsedId, FxBuildHasher>;

#[derive(Default, JSTraceable, MallocSizeOf)]
#[cfg_attr(crown, crown::unrooted_must_root_lint::must_root)]
pub(crate) struct InlineSvgPictures {
    svgs: DomRefCell<FxHashSet<Dom<SVGSVGElement>>>,
    /// Those with a change inside since they were last looked at, or whose update was put off.
    changed: DomRefCell<FxHashSet<Dom<SVGSVGElement>>>,
    /// Each id that a `<use>` in one of the pictures refers to.
    used: DomRefCell<UsedIds>,
    /// The version of the document when the pictures were last looked at.
    version: Cell<u64>,
}

/// An id that a `<use>` in a picture refers to.
#[derive(Default, JSTraceable, MallocSizeOf)]
#[cfg_attr(crown, crown::unrooted_must_root_lint::must_root)]
pub(crate) struct UsedId {
    /// The inline SVGs whose pictures need it, directly or through other elements.
    svgs: FxHashSet<Dom<SVGSVGElement>>,
    /// What it stood for when it was last looked up. `None` if that was not done yet.
    #[no_trace]
    target: Option<UsedTarget>,
    /// Whether the last reflow has styled an inline SVG anew that the element is in.
    is_restyled: bool,
}

#[derive(MallocSizeOf, PartialEq)]
struct UsedTarget {
    /// The element with the id, if it is in an `<svg>`.
    element: Option<UsedElement>,
    /// The `<svg>` elements that it is in.
    svgs: Vec<OpaqueNode>,
}

/// An element at one point in time. The node is only compared and never followed.
#[derive(MallocSizeOf, PartialEq)]
pub(crate) struct UsedElement {
    node: OpaqueNode,
    version: u64,
}

impl UsedElement {
    pub(crate) fn new(element: &Element) -> Self {
        let node = element.upcast::<Node>();
        Self {
            node: node.to_opaque(),
            version: node.inclusive_descendants_version(),
        }
    }
}

impl UsedTarget {
    fn find(no_gc: &NoGC, document: &Document, id: &Atom) -> Self {
        let element = document.get_element_by_id(no_gc, id);
        let svgs = element
            .as_deref()
            .map(|element| svgs_around(no_gc, element))
            .unwrap_or_default();
        Self {
            element: element
                .as_deref()
                .filter(|_| !svgs.is_empty())
                .map(UsedElement::new),
            svgs,
        }
    }
}

impl UsedId {
    /// The element with this id, if a picture of this `<svg>` has to bring it in. These are the same
    /// elements as in `SVGSVGElement::element_from_elsewhere`.
    pub(crate) fn element_outside_of(&self, svg: OpaqueNode) -> Option<&UsedElement> {
        self.target
            .as_ref()
            .filter(|target| !target.svgs.contains(&svg))?
            .element
            .as_ref()
    }

    pub(crate) fn is_restyled(&self) -> bool {
        self.is_restyled
    }
}

/// The `<svg>` elements that this element is in, itself included.
pub(crate) fn svgs_around(no_gc: &NoGC, element: &Element) -> Vec<OpaqueNode> {
    element
        .upcast::<Node>()
        .inclusive_ancestors_unrooted(no_gc, ShadowIncluding::No)
        .filter(|ancestor| ancestor.is::<SVGSVGElement>())
        .map(|ancestor| ancestor.to_opaque())
        .collect()
}

impl InlineSvgPictures {
    /// Add an `<svg>` that has a new picture, with the ids that its `<use>` elements refer to.
    pub(crate) fn register<'a>(&self, svg: &SVGSVGElement, ids: impl Iterator<Item = &'a Atom>) {
        svg.upcast::<Node>()
            .set_flag(NodeFlags::HAS_INLINE_SVG_PICTURE, true);
        self.svgs.borrow_mut().insert(Dom::from_ref(svg));
        let mut used = self.used.borrow_mut();
        for id in ids {
            used.entry(id.clone())
                .or_default()
                .svgs
                .insert(Dom::from_ref(svg));
        }
    }

    /// Remove an `<svg>`, with the ids that it was added with.
    pub(crate) fn unregister<'a>(&self, svg: &SVGSVGElement, ids: impl Iterator<Item = &'a Atom>) {
        svg.upcast::<Node>()
            .set_flag(NodeFlags::HAS_INLINE_SVG_PICTURE, false);
        self.svgs.borrow_mut().remove(&Dom::from_ref(svg));
        self.changed.borrow_mut().remove(&Dom::from_ref(svg));
        let mut used = self.used.borrow_mut();
        for id in ids {
            if let Some(used_id) = used.get_mut(id) {
                used_id.svgs.remove(&Dom::from_ref(svg));
                if used_id.svgs.is_empty() {
                    used.remove(id);
                }
            }
        }
    }

    /// Something in this `<svg>`, or the element itself, has changed, or its update was put off.
    pub(crate) fn note_change(&self, svg: &SVGSVGElement) {
        self.changed.borrow_mut().insert(Dom::from_ref(svg));
    }

    /// Have each `<svg>` whose picture needs this other file laid out, and so drawn, again.
    pub(crate) fn dirty_those_with_file(&self, no_gc: &NoGC, url: &ServoUrl) {
        for svg in self.svgs.borrow().iter() {
            if svg.has_picture_with_file(url) {
                svg.upcast::<Node>().dirty(no_gc, NodeDamage::Other);
            }
        }
    }

    /// The `<svg>` elements whose picture was made from something that has changed since. The
    /// inline SVGs that the last reflow has styled anew are in `restyled`. They were updated
    /// already. `stylesheets_changed` says whether the last reflow had other style sheets.
    pub(crate) fn find_outdated(
        &self,
        no_gc: &NoGC,
        document: &Document,
        restyled: &FxHashSet<OpaqueNode>,
        stylesheets_changed: bool,
    ) -> Vec<DomRoot<SVGSVGElement>> {
        let version = document.upcast::<Node>().inclusive_descendants_version();
        let is_same_version = self.version.replace(version) == version;
        if is_same_version &&
            restyled.is_empty() &&
            !stylesheets_changed &&
            self.changed.borrow().is_empty()
        {
            return Vec::new();
        }

        let mut candidates: Vec<DomRoot<SVGSVGElement>> = self
            .changed
            .borrow()
            .iter()
            .map(|svg| DomRoot::from_ref(&**svg))
            .collect();
        self.changed.borrow_mut().clear();
        if stylesheets_changed {
            let svgs = self.svgs.borrow();
            let with_copies = svgs.iter().filter(|svg| svg.has_picture_with_copies());
            candidates.extend(with_copies.map(|svg| DomRoot::from_ref(&**svg)));
        }
        // Not a `for` loop: that binds the iterator, which `crown` takes for an unrooted value.
        self.used.borrow_mut().iter_mut().for_each(|(id, used)| {
            let target = UsedTarget::find(no_gc, document, id);
            used.is_restyled = target.svgs.iter().any(|svg| restyled.contains(svg));
            if used.is_restyled || used.target.as_ref() != Some(&target) {
                candidates.extend(used.svgs.iter().map(|svg| DomRoot::from_ref(&**svg)));
            }
            used.target = Some(target);
        });

        let used = self.used.borrow();
        let mut seen = FxHashSet::default();
        candidates.retain(|svg| {
            let node = svg.upcast::<Node>().to_opaque();
            seen.insert(node) &&
                svg.has_outdated_picture(
                    no_gc,
                    &used,
                    restyled.contains(&node),
                    stylesheets_changed,
                )
        });
        candidates
    }
}
