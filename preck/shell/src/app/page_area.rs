// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Where things stand below the toolbar's line. A page of the web goes to the edges of the window
//! (issue #827). The window's own pages, the line under the toolbar, the find bar and what hangs
//! over the page keep their room from the edges. The ring of the page is drawn over it.

use iced::widget::{Column, Space, Stack, column, container};
use iced::{Element, Fill, Padding};

use crate::look;
use crate::paint::Paint;
use crate::tab::Content;

/// The room that the window's own pages, and what hangs over the page, keep from the edges of
/// the page area.
pub(super) const PAGE_INSET: f32 = look::GAP + look::RING_WIDTH + look::RING_GAP;

/// That room. Under the line or the find bar (`rows`) there is less of it above, because the
/// rows have their own room below them.
pub(super) fn inset(rows: bool) -> Padding {
    let all = Padding::new(PAGE_INSET);
    if rows {
        all.top(look::RING_WIDTH + look::RING_GAP)
    } else {
        all
    }
}

/// The room that what fills the page area keeps: none for a page of the web, which goes to the
/// edges, and `inset` for a page of the window's own, `ours` (a load that failed) among them.
pub(super) fn room(content: Content, ours: bool, inset: Padding) -> Padding {
    if content == Content::Web && !ours {
        Padding::ZERO
    } else {
        inset
    }
}

/// What hangs over the page (a panel, a card, a message), in from the edges by `inset`.
pub(super) fn hung<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    inset: Padding,
) -> Element<'a, Message> {
    container(content)
        .padding(inset)
        .width(Fill)
        .height(Fill)
        .into()
}

/// The page area with what fills it and, over that, the ring that says the keyboard is on the
/// page. The ring takes no room, so the page does not move when it comes or goes. What hangs
/// over the page is pushed on what this returns.
pub(super) fn page_area<'a, Message: 'a>(
    paint: Paint,
    content: Element<'a, Message>,
    room: Padding,
    focused: bool,
) -> Stack<'a, Message> {
    let line =
        container(Space::new().width(Fill).height(Fill)).style(paint.page_ring_line(focused));
    let ring = container(line)
        .padding(look::RING_WIDTH)
        .style(paint.ring(focused));
    Stack::new()
        .push(container(content).padding(room).width(Fill).height(Fill))
        .push(ring)
        .width(Fill)
        .height(Fill)
}

/// Everything below the toolbar's line: the rows (the line under the toolbar and the find bar),
/// which cover nothing, and then the page area, down to the window's edges. The page area is at
/// the same place in the tree with rows and without, so that it keeps its state.
pub(super) fn below<'a, Message: 'a>(
    rows: Vec<impl Into<Element<'a, Message>>>,
    page: Element<'a, Message>,
) -> Column<'a, Message> {
    let room = if rows.is_empty() { 0.0 } else { look::GAP };
    let rows = Column::with_children(rows.into_iter().map(Into::into))
        .spacing(look::GAP)
        .padding(room)
        .width(Fill);
    column![rows, page].width(Fill).height(Fill)
}

#[cfg(test)]
mod tests {
    use iced::advanced::widget::Tree;
    use iced::advanced::{Layout, Shell, clipboard, layout};
    use iced::{Event, Font, Pixels, Point, Rectangle, Size, mouse};

    use super::*;
    use crate::look::{Colours, Scheme, System, Variant};
    use crate::page_view::{PageEvent, PageView};
    use crate::paint::LIT;

    fn paint() -> Paint {
        Paint::new(Colours::new(
            Scheme::Fjord,
            Variant::Light,
            &System::default(),
        ))
    }

    /// The window below the toolbar, as `view` puts it together for a page of the web.
    fn web<'a>(rows: bool, focused: bool) -> Element<'a, PageEvent> {
        let rows: Vec<Element<'a, PageEvent>> = if rows {
            vec![Space::new().width(Fill).height(30).into()]
        } else {
            Vec::new()
        };
        let view = PageView::new(None, |event| event);
        let page = page_area(paint(), view.into(), Padding::ZERO, focused);
        below(rows, page.into()).into()
    }

    /// What the page is told when the pointer moves to `at`, in a window of this size.
    fn moved(mut window: Element<'_, PageEvent>, size: Size, at: Point) -> Option<PageEvent> {
        let renderer = iced::Renderer::new(Font::DEFAULT, Pixels(16.0));
        let mut tree = Tree::new(&window);
        let limits = layout::Limits::new(Size::ZERO, size);
        let node = window.as_widget_mut().layout(&mut tree, &renderer, &limits);
        let mut said = Vec::new();
        let mut shell = Shell::new(&mut said);
        window.as_widget_mut().update(
            &mut tree,
            &Event::Mouse(mouse::Event::CursorMoved { position: at }),
            Layout::new(&node),
            mouse::Cursor::Available(at),
            &renderer,
            &mut clipboard::Null,
            &mut shell,
            &Rectangle::with_size(size),
        );
        said.pop()
    }

    /// The pointer hits the page at each of its edges, and what it is told is the place in the
    /// page, with and without the ring (issue #827).
    #[test]
    fn a_page_of_the_web_goes_to_every_edge() {
        for width in [1000.0, 600.0] {
            let size = Size::new(width, 500.0);
            for focused in [false, true] {
                let (right, bottom) = (width - 0.5, 499.5);
                for (x, y) in [
                    (0.0, 0.0),
                    (right, 0.0),
                    (0.0, bottom),
                    (right, bottom),
                    (0.0, 250.0),
                    (right, 250.0),
                    (300.0, 0.0),
                    (300.0, bottom),
                ] {
                    let at = Point::new(x, y);
                    assert_eq!(
                        moved(web(false, focused), size, at),
                        Some(PageEvent::Moved(at)),
                        "{width} {focused}"
                    );
                }
            }
        }
    }

    #[test]
    fn under_a_row_the_page_begins_after_the_rows_own_room() {
        let size = Size::new(1000.0, 500.0);
        let top = 30.0 + 2.0 * look::GAP;
        assert_eq!(
            moved(web(true, false), size, Point::new(0.0, top - 0.5)),
            None
        );
        assert_eq!(
            moved(web(true, false), size, Point::new(0.0, top)),
            Some(PageEvent::Moved(Point::ORIGIN))
        );
    }

    /// The window's own pages and the panels are where they were: 10 from the edges below the
    /// toolbar, and below a row the row's room and 4.
    #[test]
    fn the_windows_own_things_keep_their_room() {
        assert_eq!(inset(false), Padding::new(10.0));
        assert_eq!(inset(true), Padding::new(10.0).top(4.0));
        let mut own: Element<'_, ()> = hung(Space::new().width(Fill).height(Fill), inset(false));
        let renderer = iced::Renderer::new(Font::DEFAULT, Pixels(16.0));
        let mut tree = Tree::new(&own);
        let limits = layout::Limits::new(Size::ZERO, Size::new(600.0, 500.0));
        let node = own.as_widget_mut().layout(&mut tree, &renderer, &limits);
        assert_eq!(
            node.children()[0].bounds(),
            Rectangle::new(Point::new(10.0, 10.0), Size::new(580.0, 480.0))
        );
    }

    #[test]
    fn only_a_page_of_the_web_has_no_room_round_it() {
        let inset = inset(false);
        assert_eq!(room(Content::Web, false, inset), Padding::ZERO);
        assert_eq!(room(Content::Web, true, inset), inset);
        assert_eq!(room(Content::Settings, false, inset), inset);
    }

    #[test]
    fn the_ring_of_the_page_is_for_the_keyboard() {
        for (rings, focused, lit) in [(true, true, 1), (false, true, 0), (true, false, 0)] {
            LIT.set(0);
            let paint = paint().with_rings(rings);
            drop(page_area::<()>(
                paint,
                Space::new().into(),
                Padding::ZERO,
                focused,
            ));
            assert_eq!(LIT.get(), lit, "{rings} {focused}");
            let line = paint.page_ring_line(focused)(&paint.theme()).border.color;
            assert_eq!(line.a > 0.0, lit == 1, "{rings} {focused}");
        }
    }
}
