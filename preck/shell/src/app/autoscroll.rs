// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Scrolling with the middle button (issue #1227; the model is `autoscroll.rs`), and the link
//! that was clicked with it.

use super::*;
use crate::autoscroll::{Axes, sign_picture};
use crate::page_view::Sign;

/// What the window keeps of the scrolling with the middle button.
#[derive(Default)]
pub(super) struct MiddleScroll {
    model: crate::autoscroll::Autoscroll<mouse::Button, (TabId, u64)>,
    /// The picture of the sign, while scrolling.
    picture: Option<Handle>,
}

impl App {
    /// A button went down or up over the page. Says whether it was taken here: the click that
    /// ends the scrolling does nothing else.
    pub(super) fn autoscroll_takes(&mut self, button: mouse::Button, pressed: bool) -> bool {
        let taken = self.middle.model.takes(button, pressed);
        self.autoscroll_settle();
        taken
    }

    /// The page got a press or a release at `point`.
    pub(super) fn autoscroll_button(&mut self, button: mouse::Button, pressed: bool, point: Point) {
        if pressed {
            self.middle.model.end();
            if button == mouse::Button::Middle &&
                settings_window::scrolls_with_middle_button(&self.loaded.profile, &self.context)
            {
                let place = self.autoscroll_place();
                self.middle.model.press((point.x, point.y), place);
            }
        } else if button == mouse::Button::Middle {
            self.middle.model.release();
        }
        self.autoscroll_settle();
    }

    /// The pointer moved. Says whether the page is not to hear of it.
    pub(super) fn autoscroll_moved(&mut self, point: Point) -> bool {
        self.middle.model.moved((point.x, point.y));
        let scrolling = self.middle.model.is_scrolling();
        if scrolling {
            self.send_autoscroll_speed();
        }
        scrolling
    }

    /// The wheel turned over the page. Says whether that only ended the scrolling.
    pub(super) fn autoscroll_takes_wheel(&mut self) -> bool {
        let taken = self.middle.model.wheel();
        self.autoscroll_settle();
        taken
    }

    /// Ends the scrolling, and forgets a press that waits for the engine.
    pub(super) fn end_autoscroll(&mut self) {
        self.middle.model.end();
        self.autoscroll_settle();
    }

    /// Takes what the engine said of middle clicks: a press that the page left to the window,
    /// and links to open behind.
    pub(super) fn pump_middle(&mut self) -> Task<Message> {
        let Some(engine) = &self.engine else {
            return Task::none();
        };
        let unused = engine.take_middle_press();
        let links = engine.take_middle_links();
        let scale = self.pixel_scale();
        if unused && let Some((x, y)) = self.middle.model.waiting_at() {
            let axes =
                engine
                    .start_autoscroll(x * scale, y * scale)
                    .map(|(sideways, up_and_down)| Axes {
                        sideways,
                        up_and_down,
                    });
            self.middle.model.start(axes);
            if let Some((_, axes)) = self.middle.model.sign() {
                let (side, pixels) = sign_picture(scale, axes);
                self.middle.picture = Some(Handle::from_rgba(side, side, pixels));
                self.send_autoscroll_speed();
            }
        }
        Task::batch(
            links
                .into_iter()
                .filter(|(url, from)| opens_behind(url, from.as_ref()))
                .map(|(url, _)| self.open_tab(Some(url), false))
                .collect::<Vec<_>>(),
        )
    }

    /// The scrolling ends when the tab or its page is no longer the one it began on.
    pub(super) fn autoscroll_follow(&mut self) {
        if !self.middle.model.is_idle() {
            let place = self.autoscroll_place();
            self.middle.model.now_at(place);
            self.autoscroll_settle();
        }
    }

    /// Escape ends the scrolling, and is then nobody else's: the window and the page each hear
    /// of a key in a message of their own, and of its release. Says whether this message is one
    /// of those.
    pub(super) fn autoscroll_takes_key(&mut self, message: &Message) -> bool {
        use keyboard::key::Named;
        let released = match message {
            Message::Key(shortcut) if shortcut.key == Key::Escape => false,
            Message::Chord(chord) if chord == "Escape" => false,
            Message::PageKey(keyboard::Event::KeyPressed { key, .. })
                if *key == keyboard::Key::Named(Named::Escape) =>
            {
                false
            },
            Message::PageKey(keyboard::Event::KeyReleased { key, .. })
                if *key == keyboard::Key::Named(Named::Escape) =>
            {
                true
            },
            _ => return false,
        };
        let taken = self.middle.model.escape(released);
        self.autoscroll_settle();
        taken
    }

    /// The sign over the page, while scrolling.
    pub(super) fn autoscroll_sign(&self) -> Option<Sign> {
        let ((x, y), axes) = self.middle.model.sign()?;
        Some(Sign {
            at: Point::new(x, y),
            picture: self.middle.picture.clone()?,
            sideways: axes.sideways,
            up_and_down: axes.up_and_down,
        })
    }

    /// Stops the page and takes the sign away, if the scrolling is over.
    fn autoscroll_settle(&mut self) {
        if !self.middle.model.is_scrolling() &&
            self.middle.picture.take().is_some() &&
            let Some(engine) = &self.engine
        {
            engine.stop_autoscroll();
        }
    }

    fn autoscroll_place(&self) -> Option<(TabId, u64)> {
        let tab = self.tabs.active();
        let engine = self.engine.as_ref()?;
        (tab.content == Content::Web && self.ours().is_none()).then(|| (tab.id, engine.document()))
    }

    fn send_autoscroll_speed(&self) {
        if let Some(engine) = &self.engine {
            let (x, y) = self.middle.model.speed();
            let scale = self.pixel_scale();
            engine.set_autoscroll_speed(x * scale, y * scale);
        }
    }
}

/// Whether a link clicked with the middle button is opened: a page of the web, and a file only
/// from a page that is a file itself.
fn opens_behind(url: &Url, from: Option<&Url>) -> bool {
    match url.scheme() {
        "http" | "https" => true,
        "file" => from.is_some_and(|from| from.scheme() == "file"),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_middle_clicked_link_opens_for_the_web_and_a_file_only_from_a_file() {
        let url = |address: &str| Url::parse(address).expect("an address");
        let web = url("https://example.org/");
        let file = url("file:///tmp/a.html");
        assert!(opens_behind(&url("http://example.org/a"), Some(&web)));
        assert!(opens_behind(&web, None));
        assert!(opens_behind(&file, Some(&file)));
        assert!(!opens_behind(&file, Some(&web)));
        assert!(!opens_behind(&file, None));
        assert!(!opens_behind(&url("javascript:alert(1)"), Some(&web)));
        assert!(!opens_behind(&url("data:text/html,a"), Some(&web)));
    }

    /// A window with no engine.
    fn window() -> App {
        let system = look::System {
            dark: false,
            contrast: appearance::contrast(),
        };
        App::without_engine(Options::default(), system).0
    }

    /// Scrolling that began with a click at `place`. With no engine the window shows no
    /// page, which is the place `None`.
    fn scroll_at(app: &mut App, place: Option<(TabId, u64)>) {
        app.middle.model = Default::default();
        app.middle.model.press((100.0, 100.0), place);
        app.middle.model.release();
        app.middle.model.start(Some(Axes {
            sideways: true,
            up_and_down: true,
        }));
        assert!(app.middle.model.is_scrolling());
    }

    #[test]
    fn the_window_ends_scrolling_for_each_thing_that_ends_it() {
        let point = Point::new(10.0, 10.0);
        let button = Message::Page(PageEvent::Button {
            button: mouse::Button::Left,
            pressed: true,
            point,
        });
        let ends = [
            Message::Unfocused,
            Message::Page(PageEvent::PressedOutside),
            Message::Page(PageEvent::Wheel {
                delta: mouse::ScrollDelta::Lines { x: 0.0, y: 1.0 },
                point,
            }),
            button.clone(),
            Message::Chord("Escape".into()),
        ];
        let mut app = window();
        for message in ends {
            scroll_at(&mut app, None);
            let name = format!("{message:?}");
            let _ = app.update(message);
            assert!(app.middle.model.is_idle(), "{name}");
        }

        // The click that ended it is nobody's: its release is taken too.
        scroll_at(&mut app, None);
        let _ = app.update(button);
        assert!(app.middle.model.takes(mouse::Button::Left, false));
    }

    #[test]
    fn the_window_ends_scrolling_when_it_shows_another_place() {
        let mut app = window();
        // A message that ends nothing by itself.
        scroll_at(&mut app, None);
        let _ = app.update(Message::Page(PageEvent::Left));
        assert!(app.middle.model.is_scrolling());

        let place = Some((app.tabs.active().id, 0));
        scroll_at(&mut app, place);
        let _ = app.update(Message::Page(PageEvent::Left));
        assert!(app.middle.model.is_idle());
    }
}
