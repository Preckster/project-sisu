// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What is copied in a private window goes on the system's clipboard with the marks that keep it
//! out of the clipboard's history and the cloud (rule PV2). It is pasted as anything else is.
//! A page's copy comes here from `engine.rs`, the window's Copy buttons from `app/private.rs`,
//! and the window's own fields through [`unrecorded`], which stands round the whole window.

use std::cell::RefCell;

use iced::advanced::clipboard::{Clipboard, Kind};
use iced::advanced::widget::{Operation, Tree, tree};
use iced::advanced::{Layout, Shell, Widget, layout, mouse, overlay, renderer};
use iced::{Element, Event, Length, Rectangle, Renderer, Size, Theme, Vector};

/// How a copy is put on the clipboard.
pub type Write = fn(Kind, String);

thread_local! {
    /// Held for as long as the thread: on X11 the text is there only while its owner is.
    static SYSTEM: RefCell<Option<arboard::Clipboard>> = const { RefCell::new(None) };
}

/// Puts `text` on the clipboard, marked as private. A failure is reported without the text, and
/// nothing is written the unmarked way instead.
pub fn write(kind: Kind, text: String) {
    SYSTEM.with_borrow_mut(|system| {
        if system.is_none() {
            *system = arboard::Clipboard::new()
                .map_err(|error| eprintln!("preck-shell: no clipboard: {error}"))
                .ok();
        }
        let Some(system) = system else {
            return;
        };
        if let Err(error) = set(system, kind, text) {
            eprintln!("preck-shell: could not copy: {error}");
        }
    });
}

#[cfg(target_os = "windows")]
fn set(system: &mut arboard::Clipboard, _: Kind, text: String) -> Result<(), arboard::Error> {
    use arboard::SetExtWindows;

    system
        .set()
        .exclude_from_history()
        .exclude_from_cloud()
        .exclude_from_monitoring()
        .text(text)
}

#[cfg(target_os = "linux")]
fn set(system: &mut arboard::Clipboard, kind: Kind, text: String) -> Result<(), arboard::Error> {
    use arboard::{LinuxClipboardKind, SetExtLinux};

    let kind = match kind {
        Kind::Standard => LinuxClipboardKind::Clipboard,
        Kind::Primary => LinuxClipboardKind::Primary,
    };
    system
        .set()
        .clipboard(kind)
        .exclude_from_history()
        .text(text)
}

/// No mark is known for other systems.
#[cfg(not(any(target_os = "windows", target_os = "linux")))]
fn set(system: &mut arboard::Clipboard, _: Kind, text: String) -> Result<(), arboard::Error> {
    system.set().text(text)
}

/// `content`, where whatever a widget copies is written with [`write`]. Reading is as before.
pub fn unrecorded<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    Element::new(Unrecorded {
        content: content.into(),
        write,
    })
}

/// The clipboard that the widgets inside are given.
struct Private<'a> {
    system: &'a mut dyn Clipboard,
    write: Write,
}

impl Clipboard for Private<'_> {
    fn read(&self, kind: Kind) -> Option<String> {
        self.system.read(kind)
    }

    fn write(&mut self, kind: Kind, contents: String) {
        (self.write)(kind, contents);
    }
}

/// Everything but the clipboard is the content's own, its state too, so that the tree of widgets
/// is the same as without it.
struct Unrecorded<'a, Message> {
    content: Element<'a, Message>,
    write: Write,
}

impl<Message> Widget<Message, Theme, Renderer> for Unrecorded<'_, Message> {
    fn tag(&self) -> tree::Tag {
        self.content.as_widget().tag()
    }

    fn state(&self) -> tree::State {
        self.content.as_widget().state()
    }

    fn children(&self) -> Vec<Tree> {
        self.content.as_widget().children()
    }

    fn diff(&self, tree: &mut Tree) {
        self.content.as_widget().diff(tree);
    }

    fn size(&self) -> Size<Length> {
        self.content.as_widget().size()
    }

    fn size_hint(&self) -> Size<Length> {
        self.content.as_widget().size_hint()
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        self.content.as_widget_mut().layout(tree, renderer, limits)
    }

    fn operate(
        &mut self,
        tree: &mut Tree,
        layout: Layout<'_>,
        renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        self.content
            .as_widget_mut()
            .operate(tree, layout, renderer, operation);
    }

    fn update(
        &mut self,
        tree: &mut Tree,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        viewport: &Rectangle,
    ) {
        let mut private = Private {
            system: clipboard,
            write: self.write,
        };
        self.content.as_widget_mut().update(
            tree,
            event,
            layout,
            cursor,
            renderer,
            &mut private,
            shell,
            viewport,
        );
    }

    fn mouse_interaction(
        &self,
        tree: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.content
            .as_widget()
            .mouse_interaction(tree, layout, cursor, viewport, renderer)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        self.content
            .as_widget()
            .draw(tree, renderer, theme, style, layout, cursor, viewport);
    }

    fn overlay<'b>(
        &'b mut self,
        tree: &'b mut Tree,
        layout: Layout<'b>,
        renderer: &Renderer,
        viewport: &Rectangle,
        translation: Vector,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let write = self.write;
        self.content
            .as_widget_mut()
            .overlay(tree, layout, renderer, viewport, translation)
            .map(|inner| Over::wrap(inner, write))
    }
}

/// The same for what stands over the window, where menus have fields of their own.
struct Over<'a, Message> {
    inner: overlay::Element<'a, Message, Theme, Renderer>,
    write: Write,
}

impl<'a, Message: 'a> Over<'a, Message> {
    fn wrap(
        inner: overlay::Element<'a, Message, Theme, Renderer>,
        write: Write,
    ) -> overlay::Element<'a, Message, Theme, Renderer> {
        overlay::Element::new(Box::new(Over { inner, write }))
    }
}

impl<Message> overlay::Overlay<Message, Theme, Renderer> for Over<'_, Message> {
    fn layout(&mut self, renderer: &Renderer, bounds: Size) -> layout::Node {
        self.inner.as_overlay_mut().layout(renderer, bounds)
    }

    fn draw(
        &self,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
    ) {
        self.inner
            .as_overlay()
            .draw(renderer, theme, style, layout, cursor);
    }

    fn operate(&mut self, layout: Layout<'_>, renderer: &Renderer, operation: &mut dyn Operation) {
        self.inner
            .as_overlay_mut()
            .operate(layout, renderer, operation);
    }

    fn update(
        &mut self,
        event: &Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
    ) {
        let mut private = Private {
            system: clipboard,
            write: self.write,
        };
        self.inner
            .as_overlay_mut()
            .update(event, layout, cursor, renderer, &mut private, shell);
    }

    fn mouse_interaction(
        &self,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        renderer: &Renderer,
    ) -> mouse::Interaction {
        self.inner
            .as_overlay()
            .mouse_interaction(layout, cursor, renderer)
    }

    fn overlay<'b>(
        &'b mut self,
        layout: Layout<'b>,
        renderer: &Renderer,
    ) -> Option<overlay::Element<'b, Message, Theme, Renderer>> {
        let write = self.write;
        self.inner
            .as_overlay_mut()
            .overlay(layout, renderer)
            .map(|inner| Over::wrap(inner, write))
    }

    fn index(&self) -> f32 {
        self.inner.as_overlay().index()
    }
}

#[cfg(test)]
mod tests {
    use iced::Point;

    use super::*;

    thread_local! {
        static MARKED: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    fn marked(_: Kind, text: String) {
        MARKED.with_borrow_mut(|kept| kept.push(text));
    }

    /// The system's clipboard, which only keeps what is written to it.
    #[derive(Default)]
    struct System(Vec<String>);

    impl Clipboard for System {
        fn read(&self, _: Kind) -> Option<String> {
            Some("from the system".to_owned())
        }

        fn write(&mut self, _: Kind, contents: String) {
            self.0.push(contents);
        }
    }

    /// Copies what it reads at every event, as itself and as a menu over itself.
    struct Copier(&'static str);

    fn copy(clipboard: &mut dyn Clipboard, from: &str) {
        let read = clipboard.read(Kind::Standard).unwrap_or_default();
        clipboard.write(Kind::Standard, format!("{from}, {read}"));
    }

    impl Widget<(), Theme, Renderer> for Copier {
        fn size(&self) -> Size<Length> {
            Size::new(Length::Fill, Length::Fill)
        }

        fn layout(&mut self, _: &mut Tree, _: &Renderer, limits: &layout::Limits) -> layout::Node {
            layout::Node::new(limits.max())
        }

        fn draw(
            &self,
            _: &Tree,
            _: &mut Renderer,
            _: &Theme,
            _: &renderer::Style,
            _: Layout<'_>,
            _: mouse::Cursor,
            _: &Rectangle,
        ) {
        }

        fn update(
            &mut self,
            _: &mut Tree,
            _: &Event,
            _: Layout<'_>,
            _: mouse::Cursor,
            _: &Renderer,
            clipboard: &mut dyn Clipboard,
            _: &mut Shell<'_, ()>,
            _: &Rectangle,
        ) {
            copy(clipboard, self.0);
        }

        fn overlay<'b>(
            &'b mut self,
            _: &'b mut Tree,
            _: Layout<'b>,
            _: &Renderer,
            _: &Rectangle,
            _: Vector,
        ) -> Option<overlay::Element<'b, (), Theme, Renderer>> {
            Some(overlay::Element::new(Box::new(Menu)))
        }
    }

    struct Menu;

    impl overlay::Overlay<(), Theme, Renderer> for Menu {
        fn layout(&mut self, _: &Renderer, bounds: Size) -> layout::Node {
            layout::Node::new(bounds)
        }

        fn draw(
            &self,
            _: &mut Renderer,
            _: &Theme,
            _: &renderer::Style,
            _: Layout<'_>,
            _: mouse::Cursor,
        ) {
        }

        fn update(
            &mut self,
            _: &Event,
            _: Layout<'_>,
            _: mouse::Cursor,
            _: &Renderer,
            clipboard: &mut dyn Clipboard,
            _: &mut Shell<'_, ()>,
        ) {
            copy(clipboard, "menu");
        }
    }

    /// A field of the window, and one in a menu over it, copy the marked way and paste from the
    /// system as before (rule PV2).
    #[test]
    fn what_a_widget_copies_is_written_the_marked_way() {
        let mut window: Element<'_, ()> = Element::new(Unrecorded {
            content: Element::new(Copier("window")),
            write: marked,
        });
        let renderer = crate::drawing::processor_renderer(iced::Font::DEFAULT, iced::Pixels(16.0));
        let size = Size::new(100.0, 100.0);
        let mut tree = Tree::new(&window);
        let limits = layout::Limits::new(Size::ZERO, size);
        let node = window.as_widget_mut().layout(&mut tree, &renderer, &limits);
        let event = Event::Mouse(mouse::Event::CursorMoved {
            position: Point::ORIGIN,
        });
        let mut system = System::default();
        let mut said = Vec::new();
        let mut shell = Shell::new(&mut said);
        window.as_widget_mut().update(
            &mut tree,
            &event,
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &renderer,
            &mut system,
            &mut shell,
            &Rectangle::with_size(size),
        );
        let mut menu = window
            .as_widget_mut()
            .overlay(
                &mut tree,
                Layout::new(&node),
                &renderer,
                &Rectangle::with_size(size),
                Vector::ZERO,
            )
            .expect("a menu");
        let node = menu.as_overlay_mut().layout(&renderer, size);
        menu.as_overlay_mut().update(
            &event,
            Layout::new(&node),
            mouse::Cursor::Unavailable,
            &renderer,
            &mut system,
            &mut shell,
        );
        assert!(system.0.is_empty(), "{:?}", system.0);
        assert_eq!(
            MARKED.take(),
            ["window, from the system", "menu, from the system"]
        );
    }
}
