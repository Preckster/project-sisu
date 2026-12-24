/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use dom_struct::dom_struct;
use js::context::JSContext;
use script_bindings::reflector::reflect_dom_object;
use script_bindings::root::DomRoot;
use script_bindings::str::DOMString;

use crate::dom::animation::{Animation, CssSource};
use crate::dom::bindings::codegen::Bindings::CSSTransitionBinding::CSSTransitionMethods;
use crate::dom::window::Window;

/// <https://drafts.csswg.org/css-transitions-2/#csstransition>
#[dom_struct]
pub(crate) struct CSSTransition {
    animation: Animation,
}

impl CSSTransition {
    #[cfg_attr(crown, expect(crown::unrooted_must_root))]
    pub(crate) fn new(
        cx: &mut JSContext,
        window: &Window,
        source: CssSource,
    ) -> DomRoot<CSSTransition> {
        reflect_dom_object(
            cx,
            Box::new(CSSTransition {
                animation: Animation::new_inherited(Some(source)),
            }),
            window,
        )
    }
}

impl CSSTransitionMethods<crate::DomTypeHolder> for CSSTransition {
    /// <https://drafts.csswg.org/css-transitions-2/#dom-csstransition-transitionproperty>
    fn TransitionProperty(&self) -> DOMString {
        self.animation
            .css()
            .map(|source| DOMString::from(&*source.name))
            .unwrap_or_default()
    }
}
