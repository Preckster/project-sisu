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

#[cfg(test)]
mod tests {
    use iced::advanced::layout::{Layout, Limits};
    use iced::advanced::widget::Tree;
    use iced::advanced::widget::operation::scrollable::scroll_to;
    use iced::{Element, Font, Pixels, Renderer, Size, Vector};

    use super::*;
    use crate::history::describe::{Item, describe};
    use crate::history::model::History;
    use crate::history::page::{Page, Stop};
    use crate::{history_view, look};

    const WINDOW: Size = Size::new(1000.0, 700.0);

    /// Every place reported for the widgets that are asked about.
    struct Places {
        wanted: Vec<widget::Id>,
        found: Vec<(usize, Rectangle)>,
    }

    impl Operation for Places {
        fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
            operate(self);
        }

        fn container(&mut self, id: Option<&widget::Id>, bounds: Rectangle) {
            if let Some(at) = self.wanted.iter().position(|wanted| Some(wanted) == id) {
                self.found.push((at, bounds));
            }
        }
    }

    /// Walks the page and then what hangs over it, in the order of Iced's `UserInterface`.
    fn walk(element: &mut Element<'_, Stop>, tree: &mut Tree, operation: &mut dyn Operation) {
        let renderer = crate::drawing::processor_renderer(Font::DEFAULT, Pixels(look::TEXT));
        let limits = Limits::new(Size::ZERO, WINDOW);
        let node = element.as_widget_mut().layout(tree, &renderer, &limits);
        element
            .as_widget_mut()
            .operate(tree, Layout::new(&node), &renderer, operation);
        let viewport = Rectangle::with_size(WINDOW);
        let overlay = element.as_widget_mut().overlay(
            tree,
            Layout::new(&node),
            &renderer,
            &viewport,
            Vector::ZERO,
        );
        if let Some(mut overlay) = overlay {
            let node = overlay.as_overlay_mut().layout(&renderer, WINDOW);
            overlay
                .as_overlay_mut()
                .operate(Layout::new(&node), &renderer, operation);
        }
    }

    fn view<'a>(page: &'a Page, items: &'a [Item]) -> Element<'a, Stop> {
        history_view::page(
            crate::paint::Paint::new(look::Colours::new(
                look::Scheme::Fjord,
                look::Variant::Light,
                &look::System::default(),
            )),
            page,
            items,
            |stop| stop,
            true,
            None,
            history_view::Around {
                narrow: false,
                scale: 1.0,
                close: Stop::Search,
            },
        )
    }

    /// Opens the menu of a row far down the page, which is scrolled so that the row's dots stand
    /// `from_top` under the top of the window. Gives where the dots and the menu's first entry
    /// are reported in the content, and fails if the window would scroll to show that entry.
    fn menu_far_down(from_top: f32) -> (Rectangle, Rectangle) {
        let mut page = Page::new(History::default(), None);
        page.now = 1_800_000_000;
        for number in 0..100 {
            page.visit(
                &format!("https://site{number}.example/"),
                Some("A page"),
                page.now - number * 60,
            );
        }
        let url = "https://site60.example/".to_owned();
        page.click(Stop::More(url.clone()));
        let items = describe(&page);
        let item = |stop: Stop| {
            let at = items
                .iter()
                .position(|item| item.stop.as_ref() == Some(&stop));
            history_view::item_id(at.expect("the item is on the page"))
        };
        let dots = item(Stop::More(url.clone()));
        let entry = item(Stop::NewTab(url));
        let mut element = view(&page, &items);
        let mut tree = Tree::new(&element);
        let mut places = Places {
            wanted: vec![dots, entry.clone()],
            found: Vec::new(),
        };
        walk(&mut element, &mut tree, &mut places);
        let row = places
            .found
            .iter()
            .find(|(at, _)| *at == 0)
            .expect("dots")
            .1;
        let main = widget::Id::new(history_view::MAIN_ID);
        let mut turn = scroll_to::<()>(
            main.clone(),
            AbsoluteOffset {
                x: None,
                y: Some(row.y - from_top),
            },
        );
        walk(&mut element, &mut tree, &mut turn);

        let mut reveal = Reveal::new(entry.clone(), entry, main);
        walk(&mut element, &mut tree, &mut reveal);
        assert!(
            matches!(Operation::<()>::finish(&reveal), Outcome::None),
            "the page would scroll away from the menu"
        );
        places.found.clear();
        walk(&mut element, &mut tree, &mut places);
        let of = |wanted: usize| {
            let found: Vec<_> = places
                .found
                .iter()
                .filter(|(at, _)| *at == wanted)
                .collect();
            assert_eq!(found.len(), 1, "one place for {wanted}: {found:?}");
            found[0].1
        };
        (of(0), of(1))
    }

    #[test]
    fn the_menu_of_a_row_far_down_is_reported_under_it_in_the_content() {
        let (dots, entry) = menu_far_down(200.0);
        let under = entry.y - (dots.y + dots.height);
        assert!((0.0..20.0).contains(&under), "{dots:?} {entry:?}");
    }

    #[test]
    fn a_menu_that_stands_over_its_row_is_reported_over_it() {
        let (dots, entry) = menu_far_down(WINDOW.height - look::LIST_BUTTON - 10.0);
        let over = dots.y - (entry.y + entry.height);
        assert!((0.0..60.0).contains(&over), "{dots:?} {entry:?}");
    }
}
