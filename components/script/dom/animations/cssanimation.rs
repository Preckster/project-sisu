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
use crate::dom::bindings::codegen::Bindings::CSSAnimationBinding::CSSAnimationMethods;
use crate::dom::window::Window;

/// <https://drafts.csswg.org/css-animations-2/#cssanimation>
#[dom_struct]
pub(crate) struct CSSAnimation {
    animation: Animation,
}

impl CSSAnimation {
    #[cfg_attr(crown, expect(crown::unrooted_must_root))]
    pub(crate) fn new(
        cx: &mut JSContext,
        window: &Window,
        source: CssSource,
    ) -> DomRoot<CSSAnimation> {
        reflect_dom_object(
            cx,
            Box::new(CSSAnimation {
                animation: Animation::new_inherited(Some(source)),
            }),
            window,
        )
    }
}

impl CSSAnimationMethods<crate::DomTypeHolder> for CSSAnimation {
    /// <https://drafts.csswg.org/css-animations-2/#dom-cssanimation-animationname>
    fn AnimationName(&self) -> DOMString {
        self.animation
            .css()
            .map(|source| DOMString::from(&*source.name))
            .unwrap_or_default()
    }
}
