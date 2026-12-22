/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

#![deny(missing_docs)]

use encoding_rs::Encoding;
use layout_api::DangerousStyleElement;
use selectors::matching::QuirksMode;
use style::dom::{TDocument, TNode};
use style::shared_lock::{
    SharedRwLock as StyleSharedRwLock, SharedRwLockReadGuard as StyleSharedRwLockReadGuard,
};
use style::stylist::Stylist;
use style::values::AtomIdent;

use crate::dom::bindings::root::LayoutDom;
use crate::dom::document::Document;
use crate::event_loop::script_thread::SharedRwLocks;
use crate::layout_dom::{ServoDangerousStyleElement, ServoDangerousStyleNode, ServoLayoutElement};

/// A wrapper around documents that ensures layout can only ever access safe properties.
///
/// TODO: This should become a trait like `LayoutNode`.
#[derive(Clone, Copy)]
pub struct ServoDangerousStyleDocument<'dom> {
    /// The wrapped private DOM Document
    document: LayoutDom<'dom, Document>,
}

impl<'dom> From<LayoutDom<'dom, Document>> for ServoDangerousStyleDocument<'dom> {
    fn from(document: LayoutDom<'dom, Document>) -> Self {
        Self { document }
    }
}

impl<'dom> ::style::dom::TDocument for ServoDangerousStyleDocument<'dom> {
    type ConcreteNode = ServoDangerousStyleNode<'dom>;

    fn as_node(&self) -> ServoDangerousStyleNode<'dom> {
        self.document.upcast().into()
    }

    fn quirks_mode(&self) -> QuirksMode {
        self.document.quirks_mode()
    }

    fn is_html_document(&self) -> bool {
        self.document.is_html_document_for_layout()
    }

    fn shared_lock(&self) -> &StyleSharedRwLock {
        &self.document.shared_style_locks().author
    }

    fn elements_with_id<'a>(
        &self,
        id: &AtomIdent,
    ) -> Result<&'a [ServoDangerousStyleElement<'dom>], ()>
    where
        Self: 'a,
    {
        let elements_with_id = self.document.elements_with_id(&id.0);

        // `ServoDangerousStyleElement` is `#[repr(transparent)]` over `LayoutDom<Element>`:
        // `from_layout_slice` reads one row as the other. The row is `LayoutDom<Element>`
        // already on both engines (on Boa the entry's own row of references, not its handles).
        Ok(ServoDangerousStyleElement::from_layout_slice(
            elements_with_id,
        ))
    }
}

impl<'dom> ServoDangerousStyleDocument<'dom> {
    /// Get the root node for this [`ServoDangerousStyleDocument`].
    pub fn root_element(&self) -> Option<ServoLayoutElement<'dom>> {
        self.as_node()
            .dom_children()
            .flat_map(|n| n.as_element())
            .next()
            .map(|element| element.layout_element())
    }

    /// Get the shared style lock for author stylesheets for this [`ServoDangerousStyleDocument`].
    pub fn shared_style_locks(&self) -> &SharedRwLocks {
        self.document.shared_style_locks()
    }

    /// The encoding that was used to decode the document.
    pub fn encoding(&self) -> &'static Encoding {
        self.document.encoding_for_layout()
    }

    /// Flush the the stylesheets of all descendant shadow roots.
    pub fn flush_shadow_root_stylesheets_if_necessary(
        &self,
        stylist: &mut Stylist,
        guard: &StyleSharedRwLockReadGuard,
    ) {
        self.document
            .flush_shadow_root_stylesheets_if_necessary(stylist, guard);
    }
}
