// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Each place of the window that has a press area, tapped and swiped on its real view: taken
//! out of one of them, a row there acts at the press or keeps a swipe from scrolling.

use iced::advanced::clipboard;
use iced::advanced::widget::Id;
use iced::advanced::widget::operation::Scrollable;
use iced::widget::Space;
use iced::{Font, Pixels, Theme};

use super::*;
use crate::look::{Colours, Scheme, System, Variant};
use crate::paint::Paint;
use crate::sidebar::{Current, Sidebar};

type View<'a> = Element<'a, String, Theme, iced::Renderer>;

/// Windows that are low enough for the page to scroll, a wide one and a narrow one.
const WIDE: Size = Size::new(1000.0, 260.0);
const NARROW: Size = Size::new(420.0, 330.0);
const TALL: Size = Size::new(1000.0, 500.0);

/// What the menu says at a mouse or finger press that no control of it kept.
const INSIDE: &str = "inside";

fn paint() -> Paint {
    Paint::new(Colours::new(
        Scheme::Fjord,
        Variant::Light,
        &System::default(),
    ))
}

/// Each scrolling part: its place, that of what it holds, and how far that has moved.
#[derive(Default)]
struct Scrolls(Vec<(Rectangle, Rectangle, Vector)>);

impl Operation for Scrolls {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        operate(self);
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        content_bounds: Rectangle,
        translation: Vector,
        _state: &mut dyn Scrollable,
    ) {
        self.0.push((bounds, content_bounds, translation));
    }
}

struct Window<'a> {
    page: View<'a>,
    tree: Tree,
    renderer: iced::Renderer,
    node: layout::Node,
    size: Size,
    said: Vec<String>,
}

impl<'a> Window<'a> {
    fn new(mut page: View<'a>, size: Size) -> Window<'a> {
        let renderer = crate::drawing::processor_renderer(Font::DEFAULT, Pixels(16.0));
        let mut tree = Tree::new(&page);
        let limits = layout::Limits::new(Size::ZERO, size);
        let node = page.as_widget_mut().layout(&mut tree, &renderer, &limits);
        Window {
            page,
            tree,
            renderer,
            node,
            size,
            said: Vec::new(),
        }
    }

    fn finger(&mut self, what: fn(Finger, Point) -> touch::Event, at: Point) {
        let mut shell = Shell::new(&mut self.said);
        self.page.as_widget_mut().update(
            &mut self.tree,
            &Event::Touch(what(Finger(1), at)),
            Layout::new(&self.node),
            mouse::Cursor::Available(at),
            &self.renderer,
            &mut clipboard::Null,
            &mut shell,
            &Rectangle::with_size(self.size),
        );
    }

    fn down(&mut self, at: Point) {
        self.finger(
            |id, position| touch::Event::FingerPressed { id, position },
            at,
        );
    }

    fn to(&mut self, at: Point) {
        self.finger(
            |id, position| touch::Event::FingerMoved { id, position },
            at,
        );
    }

    fn up(&mut self, at: Point) {
        self.finger(
            |id, position| touch::Event::FingerLifted { id, position },
            at,
        );
    }

    /// What the controls said.
    fn acts(&self) -> Vec<String> {
        self.said
            .iter()
            .filter(|said| *said != INSIDE)
            .cloned()
            .collect()
    }

    /// Where the widget with `id` is.
    fn bounds_of(&mut self, id: Id) -> Rectangle {
        struct Find(Id, Option<Rectangle>);
        impl Operation for Find {
            fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
                operate(self);
            }

            fn container(&mut self, id: Option<&Id>, bounds: Rectangle) {
                if id == Some(&self.0) {
                    self.1 = Some(bounds);
                }
            }
        }
        let mut find = Find(id, None);
        self.page.as_widget_mut().operate(
            &mut self.tree,
            Layout::new(&self.node),
            &self.renderer,
            &mut find,
        );
        find.1.expect("the widget is there")
    }

    /// The scrolling parts that hold more than they show.
    fn scrolls(&mut self) -> Vec<(Rectangle, Rectangle, Vector)> {
        let mut found = Scrolls::default();
        self.page.as_widget_mut().operate(
            &mut self.tree,
            Layout::new(&self.node),
            &self.renderer,
            &mut found,
        );
        found.0.retain(|(b, c, _)| c.height > b.height + 30.0);
        found.0
    }
}

/// The first control in view of a scrolling part whose message `wanted` takes: a finger on it
/// says nothing until it lifts, then one thing, and a swipe from it scrolls and says nothing.
fn check<'a>(make: impl Fn() -> View<'a>, size: Size, wanted: impl Fn(&str) -> bool) {
    let parts = Window::new(make(), size).scrolls();
    assert!(!parts.is_empty(), "nothing scrolls");
    let columns = (0..size.width as u32 / 10).map(|x| x as f32 * 10.0 + 4.0);
    let points = (0..size.height as u32 / 8).flat_map(|y| {
        columns
            .clone()
            .map(move |x| Point::new(x, y as f32 * 8.0 + 4.0))
    });
    let (index, at, message) = points
        .filter_map(|at| {
            let index = parts.iter().position(|(b, _, _)| b.contains(at))?;
            // A window for each point: a tap on the track of a bar scrolls.
            let mut window = Window::new(make(), size);
            window.down(at);
            window.up(at);
            let message = window.acts().into_iter().find(|said| wanted(said))?;
            Some((index, at, message))
        })
        .next()
        .expect("no control is in view");

    let mut window = Window::new(make(), size);
    window.down(at);
    assert!(window.acts().is_empty(), "{message}: acts at the press");
    window.up(at);
    assert_eq!(window.acts(), std::slice::from_ref(&message), "the tap");

    let mut window = Window::new(make(), size);
    let up = |by: f32| Point::new(at.x, at.y - by);
    window.down(at);
    for by in [10.0, 20.0, 30.0] {
        window.to(up(by));
    }
    window.up(up(30.0));
    assert!(window.acts().is_empty(), "{message}: a swipe acts");
    assert!(
        window.scrolls()[index].2.y > 0.0,
        "{message}: a swipe does not scroll"
    );
}

fn any(_: &str) -> bool {
    true
}

fn of_the_sidebar(said: &str) -> bool {
    said.starts_with("side")
}

fn sidebar(current: Current) -> Sidebar {
    Sidebar {
        current,
        bookmarks: 3,
        downloads: 1,
        version: "1".into(),
    }
}

#[test]
fn a_line_of_history_acts_at_the_lift() {
    use crate::history::describe::describe;
    use crate::history::model::History;
    use crate::history::page::Page;

    let mut page = Page::new(History::default(), None);
    page.now = 1_800_000_000;
    for n in 0..12u64 {
        let url = format!("https://p{n}.test/");
        page.visit(&url, Some("Page"), 1_800_000_000 - 100 * n);
    }
    let items = describe(&page);
    let make = || {
        crate::history_view::page(
            paint(),
            &page,
            &items,
            |stop| format!("{stop:?}"),
            true,
            None,
            crate::history_view::Around {
                narrow: false,
                scale: 1.0,
                close: INSIDE.to_string(),
            },
        )
    };
    check(make, WIDE, any);

    // The whole row opens its page, and its cross does not.
    let row = items
        .iter()
        .position(|item| item.kind == crate::bookmarks::describe::Kind::Row)
        .expect("a row");
    let mut window = Window::new(make(), WIDE);
    let row = window.bounds_of(crate::history_view::item_id(row));
    let said = |at: Point| {
        let mut window = Window::new(make(), WIDE);
        window.down(at);
        window.up(at);
        window.acts()
    };
    let y = row.center_y();
    for x in [row.x + 4.0, row.center_x()] {
        let acts = said(Point::new(x, y));
        assert!(
            acts.len() == 1 && acts[0].starts_with("Open("),
            "{x}: {acts:?}"
        );
    }
    let cross = row.x + row.width - crate::look::ROW_SIDE - 4.0;
    let acts = said(Point::new(cross, y));
    assert!(
        acts.len() == 1 && acts[0].starts_with("Delete("),
        "the cross: {acts:?}"
    );
}

#[test]
fn a_bookmark_acts_at_the_lift() {
    use crate::bookmarks::describe::describe;
    use crate::bookmarks::model::Bookmarks;
    use crate::bookmarks::page::Page;

    let mut marks = Bookmarks::default();
    for n in 0..12u64 {
        let _ = marks.add_link(&[], "Page", &format!("https://p{n}.test/"), n);
    }
    let page = Page::new(marks, None);
    let items = describe(&page);
    let make = || {
        crate::bookmarks_view::page(
            paint(),
            &page,
            &items,
            |stop| format!("{stop:?}"),
            true,
            None,
            crate::bookmarks_view::Around {
                narrow: false,
                scale: 1.0,
                close: INSIDE.to_string(),
            },
        )
    };
    check(make, WIDE, any);
}

#[test]
fn a_row_of_downloads_acts_at_the_lift() {
    use crate::download::{Entry, State};
    use crate::download_page::Screen;

    let mut list = crate::download_list::List::in_memory();
    for n in 0..7 {
        let _ = list.add(Entry {
            id: 0,
            name: format!("{n}.zip"),
            folder: "/tmp".to_string(),
            url: format!("https://example.org/{n}"),
            ask_url: String::new(),
            host: "example.org".to_string(),
            state: State::Finished,
            received: 10,
            total: Some(100),
            accepts_ranges: true,
            validator: None,
            referrer: None,
            repeatable: true,
            started: 0,
        });
    }
    let zone = jiff::tz::TimeZone::system();
    let screen = Screen::page(&list).arranged("", &zone, crate::history::now());
    let make = || {
        let around = crate::download_view::Around {
            narrow: false,
            scale: 1.0,
            close: String::new(),
        };
        crate::download_view::page(
            paint(),
            &screen,
            None,
            |stop| format!("{stop:?}"),
            None,
            around,
        )
    };
    check(make, WIDE, any);
}

#[test]
fn a_row_of_the_sidebar_beside_a_page_acts_at_the_lift() {
    let sidebar = sidebar(Current::History);
    let make = || {
        crate::sidebar_view::beside(
            paint(),
            &sidebar,
            None,
            1.0,
            |entry| format!("side {entry:?}"),
            Space::new().into(),
            std::time::Duration::ZERO,
            None,
        )
    };
    check(make, WIDE, of_the_sidebar);
}

#[test]
fn a_row_over_a_narrow_page_acts_at_the_lift() {
    let sidebar = sidebar(Current::Downloads);
    let make = || -> View<'_> {
        let rows = crate::sidebar_view::above(paint(), &sidebar, None, 1.0, |entry| {
            format!("side {entry:?}")
        });
        crate::sidebar_view::narrow_page("narrow", rows, Space::new().height(400))
    };
    check(make, NARROW, of_the_sidebar);
}

#[test]
fn a_row_of_settings_acts_at_the_lift() {
    use crate::settings::describe::{Kind, describe};
    use crate::settings::keys::Keymap;
    use crate::settings::page::{Facts, OpenAt, Page};
    use crate::settings::profile::{Context, Profile};

    let context = Context::model();
    let profile = Profile::new(&context);
    let page = Page::open(
        context,
        Keymap::model(),
        profile,
        Facts::default(),
        OpenAt::Menu,
    );
    let items = describe(&page);
    let sidebar = sidebar(Current::Settings);
    let make = || {
        crate::settings_view::page(
            paint(),
            &page,
            &items,
            |act| format!("{act:?}"),
            crate::settings_view::Around {
                sidebar: Some(sidebar.clone()),
                focused: None,
                narrow: false,
                scale: 1.0,
                active: true,
                sample: Variant::Light,
                press: |entry| format!("side {entry:?}"),
            },
        )
    };
    // A row with a switch or a mode has a press area of its own, so the one round the whole
    // page shows only on a control outside such a row: a list that opens.
    let lists: Vec<String> = items
        .iter()
        .filter(|item| matches!(item.kind, Kind::Choice { .. }))
        .map(|item| format!("{:?}", item.act))
        .collect();
    check(make, TALL, |said| lists.iter().any(|act| act == said));
}

/// A control of the Appearance page whose message has `wanted` in it.
fn check_appearance(size: Size, wanted: &str) {
    use crate::settings::describe::describe;
    use crate::settings::keys::Keymap;
    use crate::settings::page::{Facts, OpenAt, Page};
    use crate::settings::profile::{Context, Profile};
    use crate::settings::tree::Cat;

    let context = Context::model();
    let profile = Profile::new(&context);
    let mut page = Page::open(
        context,
        Keymap::model(),
        profile,
        Facts::default(),
        OpenAt::Menu,
    );
    page.show_category(Cat::Appearance);
    let items = describe(&page);
    let sidebar = sidebar(Current::Settings);
    let make = || {
        crate::settings_view::page(
            paint(),
            &page,
            &items,
            |act| format!("{act:?}"),
            crate::settings_view::Around {
                sidebar: Some(sidebar.clone()),
                focused: None,
                narrow: false,
                scale: 1.0,
                active: true,
                sample: Variant::Light,
                press: |entry| format!("side {entry:?}"),
            },
        )
    };
    check(make, size, |said| said.contains(wanted));
}

#[test]
fn a_row_of_a_palette_acts_at_the_lift() {
    check_appearance(TALL, "Choose(\"appearance.palette\"");
}

#[test]
fn the_row_of_the_colours_acts_at_the_lift() {
    check_appearance(
        Size::new(1000.0, 650.0),
        "Press(Thing(\"appearance.theme\"))",
    );
}

#[test]
fn a_line_of_the_menu_acts_at_the_lift() {
    let facts = crate::menu::Facts {
        update: None,
        find: true,
        zoom: Some(100),
    };
    let menu = crate::menu::Menu::new(&facts, |_| None);
    let make = || {
        crate::menu_view::menu(
            paint(),
            &menu,
            None,
            300.0,
            1.0,
            |stop| format!("{stop:?}"),
            INSIDE.to_string(),
        )
    };
    check(make, Size::new(400.0, 200.0), any);
}

#[test]
fn a_line_under_the_address_field_acts_at_the_lift() {
    use crate::suggest::{Kind, Panel, Row};

    let rows = vec![Row {
        kind: Kind::History,
        path: None,
        title: "Page".into(),
        url: "https://example.org/".into(),
        shown: "example.org".into(),
        not_secure: false,
        tab: None,
    }];
    let panel = Panel::new("page", rows).expect("a panel");
    let make = || {
        crate::suggest_view::panel(
            paint(),
            &panel,
            &[None],
            crate::suggest_view::Place {
                window_width: 1000.0,
                scale: 1.0,
            },
            |index| format!("row {index}"),
            "enter".to_string(),
            INSIDE.to_string(),
        )
    };
    let size = Size::new(1000.0, 200.0);
    let mut found = Vec::new();
    for y in (4..200).step_by(8) {
        let at = Point::new(500.0, y as f32);
        let mut window = Window::new(make(), size);
        window.down(at);
        assert!(window.acts().is_empty(), "acts at the press");
        let held = window.said.iter().any(|said| said == INSIDE);
        window.up(at);
        if let Some(said) = window.acts().pop() {
            assert!(held, "{said}: the window is not told of the press");
            found.push(said);
        }
    }
    found.dedup();
    assert_eq!(found, ["enter", "row 0"]);
}
