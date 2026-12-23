/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use std::rc::Rc;

use dom_struct::dom_struct;
use html5ever::{LocalName, Prefix, local_name, ns};
use js::rust::HandleObject;
use stylo_atoms::Atom;

use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::root::DomRoot;
use crate::dom::document::Document;
use crate::dom::element::Element;
use crate::dom::node::Node;
use crate::dom::node::virtualmethods::VirtualMethods;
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

    /// The id of the element of this document that this one refers to. `xlink:href` counts only
    /// where there is no `href`.
    ///
    /// <https://svgwg.org/svg2-draft/linking.html#XLinkRefAttrs>
    pub(crate) fn referenced_id(&self) -> Option<Atom> {
        let element = self.upcast::<Element>();
        let href = [ns!(), ns!(xlink)].iter().find_map(|namespace| {
            element.get_attribute_string_value_with_namespace(namespace, &local_name!("href"))
        })?;
        href.strip_prefix('#')
            .filter(|id| !id.is_empty())
            .map(Atom::from)
    }
}

impl VirtualMethods for SVGUseElement {
    fn super_type(&self) -> Option<&dyn VirtualMethods> {
        Some(self.upcast::<SVGGraphicsElement>() as &dyn VirtualMethods)
    }
}
