// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Bringing a stretch of a page that scrolls into view (issue #472, W6). The numbers are worked
//! out in `scroll.rs`; this reads them out of Iced's widgets and does the scroll.

use iced::advanced::widget::operation::scrollable::{self, AbsoluteOffset};

use super::*;
use crate::scroll;

/// An operation that finds where the items `first` and `last` stand in the part `target`, and
/// where the part is and how far it has scrolled, and then scrolls the part so that the two, and
/// what is between them, are in view. It scrolls no further than that, and not at all if they
/// are in view already.
pub(super) struct Reveal {
    first: widget::Id,
    last: widget::Id,
    target: widget::Id,
    part: Option<scroll::Part>,
    top: Option<f32>,
    bottom: Option<f32>,
}

impl Reveal {
    pub(super) fn new(first: widget::Id, last: widget::Id, target: widget::Id) -> Reveal {
        Reveal {
            first,
            last,
            target,
            part: None,
            top: None,
            bottom: None,
        }
    }
}

impl<T: 'static> Operation<T> for Reveal {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&widget::Id>, bounds: Rectangle) {
        if id == Some(&self.first) {
            self.top = Some(bounds.y);
        }
        if id == Some(&self.last) {
            self.bottom = Some(bounds.y + bounds.height);
        }
    }

    fn scrollable(
        &mut self,
        id: Option<&widget::Id>,
        bounds: Rectangle,
        content_bounds: Rectangle,
        translation: iced::Vector,
        _state: &mut dyn Scrollable,
    ) {
        if id == Some(&self.target) {
            self.part = Some(scroll::Part {
                origin: content_bounds.y,
                height: bounds.height,
                shown: translation.y,
            });
        }
    }

    fn finish(&self) -> Outcome<T> {
        let (Some(part), Some(top), Some(bottom)) = (self.part, self.top, self.bottom) else {
            return Outcome::None;
        };
        match scroll::offset_to_show(part, top, bottom) {
            Some(at) => Outcome::Chain(Box::new(scrollable::scroll_to(
                self.target.clone(),
                AbsoluteOffset {
                    x: None,
                    y: Some(at),
                },
            ))),
            None => Outcome::None,
        }
    }
}
