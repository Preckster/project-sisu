/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::rc::Rc;

use dom_struct::dom_struct;
use html5ever::{LocalName, Prefix, local_name, ns};
use js::context::JSContext;
use js::rust::HandleObject;
use stylo_atoms::Atom;

use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::root::DomRoot;
use crate::dom::document::Document;
use crate::dom::element::attributes::storage::AttrRef;
use crate::dom::element::{AttributeMutation, Element};
use crate::dom::node::virtualmethods::VirtualMethods;
use crate::dom::node::{BindContext, Node, NodeTraits};
use crate::dom::svg::svg_file::{FileReference, decode_id};
use crate::dom::svg::svggraphicselement::SVGGraphicsElement;

#[dom_struct]
pub(crate) struct SVGUseElement {
    svggraphicselement: SVGGraphicsElement,
}

impl SVGUseElement {
    fn new_inherited(
        local_name: LocalName,
        prefix: Option<Prefix>,
        document: &Document,
    ) -> SVGUseElement {
        SVGUseElement {
            svggraphicselement: SVGGraphicsElement::new_inherited(local_name, prefix, document),
        }
    }

    pub(crate) fn new(
        cx: &mut js::context::JSContext,
        local_name: LocalName,
        prefix: Option<Prefix>,
        document: &Document,
        proto: Option<HandleObject>,
    ) -> DomRoot<SVGUseElement> {
        Node::reflect_weak_referenceable_node_with_proto(
            cx,
            Rc::new(SVGUseElement::new_inherited(local_name, prefix, document)),
            document,
            proto,
        )
    }

    /// What this element refers to. `xlink:href` counts only where there is no `href`.
    ///
    /// <https://svgwg.org/svg2-draft/linking.html#XLinkRefAttrs>
    pub(crate) fn reference(&self) -> Option<UseReference> {
        self.reference_in(&self.owner_document())
    }

    /// Like [`Self::reference`], for the copy of an element of `document` in another document.
    pub(crate) fn reference_in(&self, document: &Document) -> Option<UseReference> {
        let element = self.upcast::<Element>();
        let href = [ns!(), ns!(xlink)].iter().find_map(|namespace| {
            element.get_attribute_string_value_with_namespace(namespace, &local_name!("href"))
        })?;
        let href = href.trim();
        let in_page =
            |fragment: &str| decode_id(fragment).map(|id| UseReference::InPage(Atom::from(id)));
        // This is so whatever the base URL is.
        if let Some(fragment) = href.strip_prefix('#') {
            return in_page(fragment);
        }
        if href.is_empty() {
            return None;
        }
        let url = document.encoding_parse_a_url(href).ok()?;
        if url.is_equal_excluding_fragments(&document.url()) {
            return url.fragment().and_then(in_page);
        }
        Some(UseReference::InFile(FileReference::new(url)))
    }

    /// Fetch the file that this element refers to, if it does.
    fn load_file(&self) {
        if let Some(UseReference::InFile(reference)) = self.reference() {
            self.owner_document().load_svg_file(reference.file);
        }
    }
}

/// What a `<use>` refers to.
pub(crate) enum UseReference {
    /// The element of the document with this id.
    InPage(Atom),
    InFile(FileReference),
}

impl VirtualMethods for SVGUseElement {
    fn super_type(&self) -> Option<&dyn VirtualMethods> {
        Some(self.upcast::<SVGGraphicsElement>() as &dyn VirtualMethods)
    }

    fn attribute_mutated(
        &self,
        cx: &mut JSContext,
        attr: AttrRef<'_>,
        mutation: AttributeMutation,
    ) {
        self.super_type()
            .unwrap()
            .attribute_mutated(cx, attr, mutation);
        if attr.local_name() == &local_name!("href") &&
            matches!(attr.namespace(), &ns!() | &ns!(xlink)) &&
            self.upcast::<Node>().is_connected()
        {
            self.load_file();
        }
    }

    fn bind_to_tree(&self, cx: &mut JSContext, context: &BindContext) {
        if let Some(super_type) = self.super_type() {
            super_type.bind_to_tree(cx, context);
        }
        if context.tree_connected {
            self.load_file();
        }
    }
}
