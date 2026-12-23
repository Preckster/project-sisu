/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::rc::Rc;

use dom_struct::dom_struct;
use html5ever::{LocalName, Prefix, local_name, ns};
use js::context::JSContext;
use js::rust::HandleObject;
use script_bindings::cell::DomRefCell;
use stylo_atoms::Atom;

use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::root::DomRoot;
use crate::dom::document::Document;
use crate::dom::element::attributes::storage::AttrRef;
use crate::dom::element::{AttributeMutation, Element};
use crate::dom::node::virtualmethods::VirtualMethods;
use crate::dom::node::{BindContext, CloneChildrenFlag, Node, NodeTraits};
use crate::dom::svg::svg_file::{FileReference, decode_id};
use crate::dom::svg::svggraphicselement::SVGGraphicsElement;

#[dom_struct]
pub(crate) struct SVGUseElement {
    svggraphicselement: SVGGraphicsElement,
    #[no_trace]
    reference: DomRefCell<Option<UseReference>>,
}

impl SVGUseElement {
    fn new_inherited(
        local_name: LocalName,
        prefix: Option<Prefix>,
        document: &Document,
    ) -> SVGUseElement {
        SVGUseElement {
            svggraphicselement: SVGGraphicsElement::new_inherited(local_name, prefix, document),
            reference: Default::default(),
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

    /// What this element refers to. The address was resolved when the element came into the page or
    /// got its `href`, and stays so if the base URL of the page changes: the file was fetched from
    /// there, and its picture must not disappear. A copy refers to the same as its original.
    pub(crate) fn reference(&self) -> Option<UseReference> {
        self.reference.borrow().clone()
    }

    /// Resolve the `href` of this element. `xlink:href` counts only where there is no `href`.
    ///
    /// <https://svgwg.org/svg2-draft/linking.html#XLinkRefAttrs>
    fn resolve_reference(&self) -> Option<UseReference> {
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
        let document = self.owner_document();
        let url = document.encoding_parse_a_url(href).ok()?;
        if url.is_equal_excluding_fragments(&document.url()) {
            return url.fragment().and_then(in_page);
        }
        Some(UseReference::InFile(FileReference::new(url)))
    }

    /// Find out what this element refers to now, and fetch the file if it is in one.
    fn update_reference(&self) {
        let reference = self.resolve_reference();
        if let Some(UseReference::InFile(reference)) = &reference {
            self.owner_document().load_svg_file(reference.file.clone());
        }
        *self.reference.borrow_mut() = reference;
    }
}

/// What a `<use>` refers to.
#[derive(Clone, MallocSizeOf)]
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
            self.update_reference();
        }
    }

    fn bind_to_tree(&self, cx: &mut JSContext, context: &BindContext) {
        if let Some(super_type) = self.super_type() {
            super_type.bind_to_tree(cx, context);
        }
        if context.tree_connected {
            self.update_reference();
        }
    }

    fn cloning_steps(
        &self,
        cx: &mut JSContext,
        copy: &Node,
        maybe_doc: Option<&Document>,
        clone_children: CloneChildrenFlag,
    ) {
        if let Some(super_type) = self.super_type() {
            super_type.cloning_steps(cx, copy, maybe_doc, clone_children);
        }
        // For the copy in a picture. One that comes into a page finds out for itself.
        if let Some(copy) = copy.downcast::<SVGUseElement>() {
            *copy.reference.borrow_mut() = self.reference();
        }
    }
}
