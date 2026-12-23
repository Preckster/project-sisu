/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::cell::Cell;
use std::rc::Rc;

use atomic_refcell::AtomicRefCell;
use base64::Engine as _;
use cssparser::Parser;
use dom_struct::dom_struct;
use html5ever::{LocalName, Prefix, local_name, ns};
use js::context::{JSContext, NoGC};
use js::rust::HandleObject;
use layout_api::SVGElementData;
use rustc_hash::{FxHashMap, FxHashSet};
use script_bindings::cell::DomRefCell;
use servo_url::ServoUrl;
use style::attr::{AttrValue, parse_double};
use style::dom::OpaqueNode;
use style::parser::ParserContext;
use style::str::char_is_whitespace;
use style::stylesheets::Origin;
use style::values::specified::LengthPercentage;
use style_traits::ParsingMode;
use stylo_atoms::Atom;
use uuid::Uuid;
use xml5ever::serialize::TraversalScope;

use crate::dom::bindings::codegen::Bindings::DocumentBinding::DocumentMethods;
use crate::dom::bindings::codegen::Bindings::NodeBinding::NodeMethods;
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::reflector::DomGlobal;
use crate::dom::bindings::root::{DomRoot, LayoutDom};
use crate::dom::bindings::str::DOMString;
use crate::dom::console::Console;
use crate::dom::document::Document;
use crate::dom::element::attributes::storage::AttrRef;
use crate::dom::element::{AttributeMutation, Element};
use crate::dom::iterators::ShadowIncluding;
use crate::dom::node::virtualmethods::VirtualMethods;
use crate::dom::node::{
    ChildrenMutation, CloneChildrenFlag, Node, NodeDamage, NodeTraits, UnbindContext,
};
use crate::dom::svg::picture_style::{PictureRoot, PictureStyle};
use crate::dom::svg::svg_file::FileDefinitions;
use crate::dom::svg::svgdefselement::SVGDefsElement;
use crate::dom::svg::svggraphicselement::SVGGraphicsElement;
use crate::dom::svg::svguseelement::{SVGUseElement, UseReference};

#[dom_struct]
pub(crate) struct SVGSVGElement {
    svggraphicselement: SVGGraphicsElement,
    #[no_trace]
    uuid: Uuid,
    viewbox_ratio: Cell<Option<f32>>,
    // The XML source of subtree rooted at this SVG element, serialized into
    // a base64 encoded `data:` url. This is cached to avoid recomputation
    // on each layout and must be invalidated when the subtree changes.
    #[no_trace]
    cached_serialized_data_url: AtomicRefCell<Option<Result<ServoUrl, ()>>>,
    /// The picture before the current one. It is shown until the current one can be, so that a
    /// change of style does not leave a gap.
    #[no_trace]
    previous_serialized_data_url: AtomicRefCell<Option<ServoUrl>>,
    /// The page's styles that the cached source was made with: those of this element's subtree,
    /// followed by those of each tree that a `<use>` brings in from elsewhere.
    #[no_trace]
    serialized_styles: DomRefCell<Vec<PictureStyle>>,
    /// The state of the page's elements that the cached source was made from.
    #[no_trace]
    serialized_content: DomRefCell<PictureContent>,
}

/// The state of the elements that a picture is made from, to find out whether they have changed.
#[derive(Default, MallocSizeOf, PartialEq)]
struct PictureContent {
    /// The version of what is inside of the `<svg>` itself.
    own_version: u64,
    /// Each id that a `<use>` in the picture refers to, with the element outside of the `<svg>` that
    /// has it. An id that no such element has is there as well, because one can get it later.
    used: Vec<(Atom, Option<UsedElement>)>,
    /// Each other file that is needed, with whether it was there.
    files: Vec<(ServoUrl, bool)>,
}

/// An element at one point in time. The node is only compared and never followed.
#[derive(MallocSizeOf, PartialEq)]
struct UsedElement {
    node: OpaqueNode,
    version: u64,
}

impl UsedElement {
    fn new(element: &Element) -> Self {
        let node = element.upcast::<Node>();
        Self {
            node: node.to_opaque(),
            version: node.inclusive_descendants_version(),
        }
    }
}

/// What the ids that pictures refer to stand for at the moment. Many icons share a few symbols, so
/// each id is looked up once for all of them. This is only right as long as the page stays as it is.
pub(crate) struct UsedElementsNow<'a> {
    document: &'a Document,
    /// The inline SVGs that the last reflow has styled anew.
    restyled: &'a FxHashSet<OpaqueNode>,
    elements: FxHashMap<Atom, Option<UsedElementNow>>,
}

struct UsedElementNow {
    element: UsedElement,
    /// The `<svg>` elements that it is in.
    svgs: Vec<OpaqueNode>,
    is_restyled: bool,
}

impl<'a> UsedElementsNow<'a> {
    pub(crate) fn new(document: &'a Document, restyled: &'a FxHashSet<OpaqueNode>) -> Self {
        Self {
            document,
            restyled,
            elements: Default::default(),
        }
    }

    /// The element with this id, if it is in an `<svg>`.
    fn get(&mut self, no_gc: &NoGC, id: &Atom) -> Option<&UsedElementNow> {
        if !self.elements.contains_key(id) {
            let element = self.document.get_element_by_id(no_gc, id);
            let element = element.and_then(|element| {
                let svgs = svgs_around(no_gc, &element);
                (!svgs.is_empty()).then(|| UsedElementNow {
                    element: UsedElement::new(&element),
                    is_restyled: svgs.iter().any(|svg| self.restyled.contains(svg)),
                    svgs,
                })
            });
            self.elements.insert(id.clone(), element);
        }
        self.elements.get(id)?.as_ref()
    }
}

/// The `<svg>` elements that this element is in, itself included.
fn svgs_around(no_gc: &NoGC, element: &Element) -> Vec<OpaqueNode> {
    element
        .upcast::<Node>()
        .inclusive_ancestors_unrooted(no_gc, ShadowIncluding::No)
        .filter(|ancestor| ancestor.is::<SVGSVGElement>())
        .map(|ancestor| ancestor.to_opaque())
        .collect()
}

/// Give each `<use>` in the copy of a tree the id that what it refers to has in the picture. Returns
/// what has to come from other files.
fn name_used_elements(cx: &mut JSContext, root: &Node) -> FileDefinitions {
    let mut definitions = FileDefinitions::default();
    for node in root.traverse_preorder(ShadowIncluding::No) {
        let Some(use_element) = node.downcast::<SVGUseElement>() else {
            continue;
        };
        let id = match use_element.reference() {
            Some(UseReference::InPage(id)) => id.to_string(),
            Some(UseReference::InFile(reference)) => definitions.name(reference),
            None => continue,
        };
        use_element.upcast::<Element>().set_attribute(
            cx,
            &local_name!("href"),
            AttrValue::String(format!("#{id}")),
        );
    }
    definitions
}

/// Of the attributes of one element that have the same name in different namespaces, keep the one
/// without a namespace, or else the first. The source is written without prefixes, and the picture's
/// parser refuses a whole document in which an attribute is there twice, such as `href` with
/// `xlink:href`.
fn remove_doubled_attributes(cx: &mut JSContext, root: &Node) {
    for node in root.traverse_preorder(ShadowIncluding::No) {
        let Some(element) = node.downcast::<Element>() else {
            continue;
        };
        let doubled: Vec<_> = {
            let attributes = element.attrs().borrow();
            attributes
                .iter()
                .enumerate()
                .filter(|(index, attribute)| {
                    *attribute.namespace() != ns!() &&
                        attributes.iter().enumerate().any(|(other_index, other)| {
                            other.local_name() == attribute.local_name() &&
                                (*other.namespace() == ns!() || other_index < *index)
                        })
                })
                .map(|(_, attribute)| {
                    (
                        attribute.namespace().clone(),
                        attribute.local_name().clone(),
                    )
                })
                .collect()
        };
        for (namespace, local_name) in doubled {
            element.remove_attribute(cx, &namespace, &local_name);
        }
    }
}

impl SVGSVGElement {
    fn new_inherited(
        local_name: LocalName,
        prefix: Option<Prefix>,
        document: &Document,
    ) -> SVGSVGElement {
        SVGSVGElement {
            svggraphicselement: SVGGraphicsElement::new_inherited(local_name, prefix, document),
            uuid: Uuid::new_v4(),
            viewbox_ratio: Default::default(),
            cached_serialized_data_url: Default::default(),
            previous_serialized_data_url: Default::default(),
            serialized_styles: Default::default(),
            serialized_content: Default::default(),
        }
    }

    #[cfg_attr(crown, allow(crown::unrooted_must_root))]
    pub(crate) fn new(
        cx: &mut js::context::JSContext,
        local_name: LocalName,
        prefix: Option<Prefix>,
        document: &Document,
        proto: Option<HandleObject>,
    ) -> DomRoot<SVGSVGElement> {
        Node::reflect_weak_referenceable_node_with_proto(
            cx,
            Rc::new(SVGSVGElement::new_inherited(local_name, prefix, document)),
            document,
            proto,
        )
    }

    /// Serialize the subtree if that was not done yet, or if the page has changed it, what it uses
    /// from elsewhere, or the styles of these since. Returns whether there is a new source. This is
    /// called after a reflow, when the styles are up to date.
    pub(crate) fn update_serialized_subtree(&self, cx: &mut js::context::JSContext) -> bool {
        let is_serialized = self.cached_serialized_data_url.borrow().is_some();
        // One picture at a time: with a new one for each frame of a transition, none would ever
        // be ready. This element is laid out again when the picture is, and then comes back here.
        if is_serialized && self.owner_window().is_waiting_for_image(self.upcast()) {
            return false;
        }

        let (content, used_elements) = self.collect_content(cx.no_gc());
        let styles: Vec<_> =
            std::iter::once(PictureStyle::collect(self.upcast(), PictureRoot::Yes))
                .chain(
                    used_elements
                        .iter()
                        .map(|element| PictureStyle::collect(element.upcast(), PictureRoot::No)),
                )
                .collect();

        let is_same = is_serialized &&
            *self.serialized_content.borrow() == content &&
            *self.serialized_styles.borrow() == styles;
        if !is_same {
            let source = self.serialize_subtree(cx, &used_elements, &styles);
            *self.serialized_content.borrow_mut() = content;
            *self.serialized_styles.borrow_mut() = styles;
            self.owner_document().register_inline_svg_picture(self);

            // Not every change shows in the source.
            if self.cached_serialized_data_url.borrow().as_ref() != Some(&source) {
                let old = self.cached_serialized_data_url.borrow_mut().replace(source);
                let stale = std::mem::replace(
                    &mut *self.previous_serialized_data_url.borrow_mut(),
                    old.and_then(Result::ok),
                );
                if let Some(stale) = stale {
                    self.evict_picture(&stale);
                }
                return true;
            }
        }

        let previous = self.previous_serialized_data_url.borrow_mut().take();
        if let Some(previous) = previous {
            self.evict_picture(&previous);
        }
        false
    }

    /// Whether the current picture was made while it needed this other file.
    pub(crate) fn has_picture_with_file(&self, url: &ServoUrl) -> bool {
        self.serialized_content
            .borrow()
            .files
            .iter()
            .any(|(file, _)| file == url)
    }

    /// Whether the page has changed something that the current picture was made from. Of the styles
    /// only those of used elements in an inline SVG that the last reflow has styled anew are taken
    /// into account. This is called for each picture of the page after many reflows, so it has to
    /// be quick.
    pub(crate) fn has_outdated_picture(
        &self,
        no_gc: &NoGC,
        used_elements: &mut UsedElementsNow,
    ) -> bool {
        if self.cached_serialized_data_url.borrow().is_none() {
            return false;
        }
        let content = self.serialized_content.borrow();
        if content.own_version != self.content_version(no_gc) {
            return true;
        }
        let this_svg = self.upcast::<Node>().to_opaque();
        content.used.iter().any(|(id, used)| {
            // The same elements as in `element_from_elsewhere`.
            let now = used_elements
                .get(no_gc, id)
                .filter(|now| !now.svgs.contains(&this_svg));
            used.as_ref() != now.map(|now| &now.element) || now.is_some_and(|now| now.is_restyled)
        })
    }

    fn serialize_subtree(
        &self,
        cx: &mut js::context::JSContext,
        used_elements: &[DomRoot<Element>],
        styles: &[PictureStyle],
    ) -> Result<ServoUrl, ()> {
        // The copies are made in a document that is not shown and runs no scripts, like the content
        // of a `<template>`. Otherwise an `<img onload>` in a `<foreignObject>` would call the page
        // again for each new picture, and without end if that changes the drawing.
        let inert_document = self
            .owner_document()
            .appropriate_template_contents_owner_document(cx);
        let document_fragment = inert_document.CreateDocumentFragment(cx);
        let cloned_node = Node::clone(
            cx,
            self.upcast(),
            Some(&inert_document),
            CloneChildrenFlag::CloneChildren,
            None,
        );
        if document_fragment
            .upcast::<Node>()
            .AppendChild(cx, &cloned_node)
            .is_err()
        {
            error!("Unable to clone SVG tree");
            return Err(());
        }

        let (own_style, used_styles) = styles
            .split_first()
            .expect("The style of this element is always there");
        own_style.apply(cx, &cloned_node);
        if !used_elements.is_empty() {
            // These are shown where they are used and not where they are written.
            let definitions =
                SVGDefsElement::new(cx, local_name!("defs"), None, &inert_document, None);
            for (element, style) in used_elements.iter().zip(used_styles) {
                let used_node = Node::clone(
                    cx,
                    element.upcast(),
                    Some(&inert_document),
                    CloneChildrenFlag::CloneChildren,
                    None,
                );
                style.apply(cx, &used_node);
                let _ = definitions.upcast::<Node>().AppendChild(cx, &used_node);
            }
            let _ = cloned_node.AppendChild(cx, definitions.upcast());
        }
        let definitions_from_files = name_used_elements(cx, &cloned_node);
        remove_doubled_attributes(cx, &cloned_node);

        let mut xml_source: String = cloned_node
            .xml_serialize(TraversalScope::IncludeNode)
            .map_err(|_| ())?
            .into();
        let document = self.owner_document();
        let definitions = definitions_from_files.into_source(|url| document.loaded_svg_file(url));
        const END: &str = "</svg>";
        if !definitions.is_empty() && xml_source.ends_with(END) {
            xml_source.truncate(xml_source.len() - END.len());
            xml_source.push_str(&format!("<defs>{definitions}</defs>{END}"));
        }
        let base64_encoded_source = base64::engine::general_purpose::STANDARD.encode(xml_source);
        let data_url = format!("data:image/svg+xml;base64,{base64_encoded_source}");
        ServoUrl::parse(&data_url)
            .map_err(|error| error!("Unable to parse serialized SVG data url: {error}"))
    }

    /// What the picture is made from now, and the elements outside of this `<svg>` that it needs:
    /// those that a `<use>` in it refers to, and those that a `<use>` in one of these refers to.
    /// Each is there once, so symbols that use each other come to an end.
    fn collect_content(&self, no_gc: &NoGC) -> (PictureContent, Vec<DomRoot<Element>>) {
        let mut ids = FxHashSet::default();
        let mut used = Vec::new();
        let mut files = Vec::new();
        let mut used_elements: Vec<DomRoot<Element>> = Vec::new();
        let mut root = Some(DomRoot::from_ref(self.upcast::<Node>()));
        let mut next = 0;
        while let Some(node) = root {
            for node in node.traverse_preorder_unrooted(no_gc, ShadowIncluding::No) {
                let id = match node
                    .downcast::<SVGUseElement>()
                    .and_then(SVGUseElement::reference)
                {
                    Some(UseReference::InPage(id)) => id,
                    Some(UseReference::InFile(reference)) => {
                        if !files.contains(&reference.file) {
                            files.push(reference.file);
                        }
                        continue;
                    },
                    None => continue,
                };
                if !ids.insert(id.clone()) {
                    continue;
                }
                let element = self.element_from_elsewhere(no_gc, &id);
                used.push((id, element.as_deref().map(UsedElement::new)));
                used_elements.extend(element);
            }
            root = used_elements
                .get(next)
                .map(|element| DomRoot::from_ref(element.upcast()));
            next += 1;
        }
        let content = PictureContent {
            own_version: self.content_version(no_gc),
            used,
            files: self.owner_document().svg_files_behind(files),
        };
        (content, used_elements)
    }

    /// The version of everything inside of this element. A change of the element itself is left
    /// out: [`Self::attribute_mutated`] looks after that, and layout marks the element as dirty for
    /// each new picture.
    fn content_version(&self, no_gc: &NoGC) -> u64 {
        self.upcast::<Node>()
            .children_unrooted(no_gc)
            .map(|child| child.inclusive_descendants_version())
            .max()
            .unwrap_or_default()
    }

    /// The element with this id, if a picture of this `<svg>` has to bring it in.
    fn element_from_elsewhere(&self, no_gc: &NoGC, id: &Atom) -> Option<DomRoot<Element>> {
        let document = self.upcast::<Node>().owner_doc();
        let referenced_element = document.get_element_by_id(no_gc, id)?;
        // Don't use this element if it isn't in an `<svg>`, or if it is in this one already.
        let svgs = svgs_around(no_gc, &referenced_element);
        let is_elsewhere = !svgs.is_empty() && !svgs.contains(&self.upcast::<Node>().to_opaque());
        is_elsewhere.then_some(referenced_element)
    }

    /// Let go of a picture of this element. It stays in the caches while another `<svg>` with the
    /// same source shows it.
    fn evict_picture(&self, url: &ServoUrl) {
        if let Some(Ok(current)) = &*self.cached_serialized_data_url.borrow() &&
            current == url
        {
            return;
        }
        let owner_window = self.owner_window();
        if owner_window.image_cache().evict_inline_svg_picture(
            url,
            owner_window.origin().immutable(),
            &self.uuid,
        ) {
            owner_window.layout_mut().remove_cached_image(url);
        }
    }

    fn invalidate_cached_serialized_subtree_and_rasterization_result(&self, no_gc: &NoGC) {
        let current = self.cached_serialized_data_url.borrow_mut().take();
        let previous = self.previous_serialized_data_url.borrow_mut().take();
        for url in current.and_then(Result::ok).into_iter().chain(previous) {
            self.evict_picture(&url);
        }
        self.upcast::<Node>().dirty(no_gc, NodeDamage::Other);
    }

    /// <https://www.w3.org/TR/SVG11/coords.html#ViewBoxAttribute>
    pub fn ratio_from_view_box(&self, view_box: Option<&DOMString>) -> Option<f32> {
        let view_box = view_box?;

        let view_box_str = view_box.str();
        let mut iter = view_box_str
            .split(|c| char_is_whitespace(c) || c == ',')
            .filter(|part| !part.is_empty());
        let _min_x = iter.next().and_then(|string| parse_double(string).ok())?;
        let _min_y = iter.next().and_then(|string| parse_double(string).ok())?;

        let width = iter.next().and_then(|string| parse_double(string).ok())?;
        if width == 0f64 {
            return None;
        }
        let height = iter.next().and_then(|string| parse_double(string).ok())?;
        if height == 0f64 {
            return None;
        }
        if width < 0f64 || height < 0f64 {
            Console::error_to_console(
                &self.global(),
                "ViewBox does not have valid dimension".into(),
            );
            return None;
        }

        if iter.next().is_none() {
            Some(width as f32 / height as f32)
        } else {
            None
        }
    }
}

impl<'dom> LayoutDom<'dom, SVGSVGElement> {
    pub(crate) fn data(self) -> SVGElementData<'dom> {
        let svg_id = self.unsafe_get().uuid;
        let element = self.upcast::<Element>();
        let width = element.get_attr_for_layout(&ns!(), &local_name!("width"));
        let height = element.get_attr_for_layout(&ns!(), &local_name!("height"));
        let view_box_ratio = self.unsafe_get().viewbox_ratio.get();
        SVGElementData {
            source: self
                .unsafe_get()
                .cached_serialized_data_url
                .borrow()
                .clone(),
            previous_source: self
                .unsafe_get()
                .previous_serialized_data_url
                .borrow()
                .clone(),
            width,
            height,
            view_box_ratio,
            svg_id,
        }
    }
}

impl VirtualMethods for SVGSVGElement {
    fn super_type(&self) -> Option<&dyn VirtualMethods> {
        Some(self.upcast::<SVGGraphicsElement>() as &dyn VirtualMethods)
    }

    fn attribute_mutated(
        &self,
        cx: &mut js::context::JSContext,
        attr: AttrRef<'_>,
        mutation: AttributeMutation,
    ) {
        self.super_type()
            .unwrap()
            .attribute_mutated(cx, attr, mutation);

        self.invalidate_cached_serialized_subtree_and_rasterization_result(cx.no_gc());
    }

    fn attribute_affects_presentational_hints(&self, attr: AttrRef<'_>) -> bool {
        match attr.local_name() {
            &local_name!("width") | &local_name!("height") => true,
            _ => self
                .super_type()
                .unwrap()
                .attribute_affects_presentational_hints(attr),
        }
    }

    fn parse_plain_attribute(&self, name: &LocalName, value: DOMString) -> AttrValue {
        match *name {
            local_name!("width") | local_name!("height") => {
                let value = &value.str();
                let parser = &mut Parser::new(value);
                let doc = self.owner_document();
                let url = doc.url().into_url().into();
                let context = ParserContext::new(
                    Origin::Author,
                    &url,
                    None,
                    ParsingMode::ALLOW_UNITLESS_LENGTH,
                    doc.quirks_mode(),
                    /* namespaces = */ Default::default(),
                    None,
                    None,
                    /* attr_taint = */ Default::default(),
                );
                let val = LengthPercentage::parse_quirky(
                    &context,
                    parser,
                    style::values::specified::AllowQuirks::Always,
                );
                AttrValue::LengthPercentage(value.to_string(), val.ok())
            },

            local_name!("viewBox") => {
                let viewbox_ratio = self.ratio_from_view_box(Some(&value));
                self.viewbox_ratio.set(viewbox_ratio);
                self.super_type()
                    .unwrap()
                    .parse_plain_attribute(name, value)
            },
            _ => self
                .super_type()
                .unwrap()
                .parse_plain_attribute(name, value),
        }
    }

    fn children_changed(&self, cx: &mut JSContext, mutation: &ChildrenMutation) {
        if let Some(super_type) = self.super_type() {
            super_type.children_changed(cx, mutation);
        }

        self.invalidate_cached_serialized_subtree_and_rasterization_result(cx.no_gc());
    }

    fn unbind_from_tree(&self, cx: &mut js::context::JSContext, context: &UnbindContext<'_>) {
        if let Some(s) = self.super_type() {
            s.unbind_from_tree(cx, context);
        }

        self.owner_document().unregister_inline_svg_picture(self);
        self.invalidate_cached_serialized_subtree_and_rasterization_result(cx.no_gc());
    }
}
