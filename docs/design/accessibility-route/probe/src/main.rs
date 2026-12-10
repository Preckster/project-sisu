// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Probe: can a window drawn by Iced, as published, be read by a screen reader on Windows?
//!
//! The window has a toolbar (Back, Forward, Reload, Address), a status line and a stand-in
//! for a page. Iced 0.14 tells the system nothing about any of them. Here the application
//! describes itself: after every change it builds an AccessKit tree from its own state
//! (`tree.rs`) and hands it to AccessKit's adapter for Windows, attached to Iced's window from
//! outside (`bridge.rs`). What Iced is asked for is only where each control is, whether the
//! address field has the keyboard, and where its caret is (`watch.rs`).
//!
//! ```text
//! a11y-probe [--dump-tree] [--exit-after SECONDS]
//! ```
//!
//! `--dump-tree` prints the tree whenever it changes. Every line the probe prints starts with
//! `probe:`. docs/design/accessibility-route.md says what was found.

mod bridge;
mod tree;
mod watch;

use std::any::Any;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use accesskit::{Action, ActionData, Rect, TreeId};
use iced::advanced::widget::operation::{Focusable, Outcome, TextInput};
use iced::advanced::widget::{self, Operation};
use iced::futures::channel::mpsc::{self, UnboundedReceiver, UnboundedSender};
use iced::futures::{SinkExt, Stream, StreamExt};
use iced::keyboard::{self, Key, key};
use iced::widget::{button, column, container, row, text, text_input};
use iced::{
    Border, Center, Color, Element, Event, Fill, Rectangle, Size, Subscription, Task, event, mouse,
    window,
};

use crate::bridge::{FromPlatform, Published};
use crate::tree::{Control, Layout, Model, Page, Part};
use crate::watch::{Caret, character_lengths, watched};

const TOOLBAR_ID: &str = "toolbar";
const BACK_ID: &str = "back";
const FORWARD_ID: &str = "forward";
const RELOAD_ID: &str = "reload";
const ADDRESS_ID: &str = "address";
const STATUS_ID: &str = "status";
const PAGE_ID: &str = "page";
const HEADING_ID: &str = "heading";
const PARAGRAPH_ID: &str = "paragraph";

/// The parts of the window whose place the tree reports, with the name each has in Iced.
const PARTS: [(&str, Part); 9] = [
    (TOOLBAR_ID, Part::Toolbar),
    (BACK_ID, Part::Control(Control::Back)),
    (FORWARD_ID, Part::Control(Control::Forward)),
    (RELOAD_ID, Part::Control(Control::Reload)),
    (ADDRESS_ID, Part::Control(Control::Address)),
    (STATUS_ID, Part::Status),
    (PAGE_ID, Part::Page),
    (HEADING_ID, Part::Heading),
    (PARAGRAPH_ID, Part::Paragraph),
];

fn widget_id(control: Control) -> &'static str {
    match control {
        Control::Back => BACK_ID,
        Control::Forward => FORWARD_ID,
        Control::Reload => RELOAD_ID,
        Control::Address => ADDRESS_ID,
    }
}

/// What arrives from outside the window's own events.
#[derive(Clone, Debug)]
enum Outside {
    Platform(FromPlatform),
    /// `--exit-after` has run out.
    TimeIsUp,
}

// The adapter and the timer speak from wherever they are called. Their messages go through one
// channel, made before the window starts and read by a subscription.
static OUTSIDE_SENDER: OnceLock<UnboundedSender<Outside>> = OnceLock::new();
static OUTSIDE_RECEIVER: Mutex<Option<UnboundedReceiver<Outside>>> = Mutex::new(None);

fn send_outside(message: Outside) {
    if let Some(sender) = OUTSIDE_SENDER.get() {
        let _ = sender.unbounded_send(message);
    }
}

fn outside_messages() -> impl Stream<Item = Message> {
    iced::stream::channel(16, async |mut output| {
        let receiver = OUTSIDE_RECEIVER
            .lock()
            .ok()
            .and_then(|mut slot| slot.take());
        if let Some(mut receiver) = receiver {
            while let Some(message) = receiver.next().await {
                if output.send(Message::Outside(message)).await.is_err() {
                    break;
                }
            }
        }
    })
}

/// Where the parts of the window are, whether the address field has the keyboard, and where
/// its caret is. Iced is asked for this after every change, by [`Survey`].
#[derive(Clone, Debug, Default)]
struct Surveyed {
    parts: HashMap<Part, Rect>,
    address_focused: bool,
    address_caret: Option<Caret>,
}

/// Walks Iced's widgets, notes the place of each named part, and reads whether the address
/// field has the keyboard and where its caret is. If `set_address_focus` is given, it first
/// gives the keyboard to the address field or takes it away, so that the window's idea of the
/// focus and Iced's agree. If `select` is given, it first moves the caret of the address field.
struct Survey {
    set_address_focus: Option<bool>,
    select: Option<Caret>,
    found: Surveyed,
}

impl Survey {
    fn note(&mut self, id: Option<&widget::Id>, bounds: Rectangle) {
        let Some(id) = id else {
            return;
        };
        for (name, part) in PARTS {
            if *id == widget::Id::new(name) {
                self.found.parts.insert(
                    part,
                    Rect {
                        x0: f64::from(bounds.x),
                        y0: f64::from(bounds.y),
                        x1: f64::from(bounds.x + bounds.width),
                        y1: f64::from(bounds.y + bounds.height),
                    },
                );
            }
        }
    }
}

impl Operation<Surveyed> for Survey {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<Surveyed>)) {
        operate(self);
    }

    fn container(&mut self, id: Option<&widget::Id>, bounds: Rectangle) {
        self.note(id, bounds);
    }

    fn text_input(
        &mut self,
        id: Option<&widget::Id>,
        bounds: Rectangle,
        state: &mut dyn TextInput,
    ) {
        self.note(id, bounds);
        if id == Some(&widget::Id::new(ADDRESS_ID)) &&
            let Some(caret) = self.select
        {
            if caret.anchor == caret.focus {
                state.move_cursor_to(caret.focus);
            } else {
                state.select_range(caret.anchor, caret.focus);
            }
        }
    }

    fn custom(&mut self, id: Option<&widget::Id>, _bounds: Rectangle, state: &mut dyn Any) {
        if id == Some(&widget::Id::new(ADDRESS_ID)) &&
            let Some(caret) = state.downcast_ref::<Caret>()
        {
            self.found.address_caret = Some(*caret);
        }
    }

    fn focusable(
        &mut self,
        id: Option<&widget::Id>,
        _bounds: Rectangle,
        state: &mut dyn Focusable,
    ) {
        if id != Some(&widget::Id::new(ADDRESS_ID)) {
            return;
        }
        match self.set_address_focus {
            Some(true) if !state.is_focused() => state.focus(),
            Some(false) if state.is_focused() => state.unfocus(),
            _ => {},
        }
        self.found.address_focused = state.is_focused();
    }

    fn finish(&self) -> Outcome<Surveyed> {
        Outcome::Some(self.found.clone())
    }
}

#[derive(Clone, Debug)]
enum Message {
    Opened(window::Id),
    /// The adapter is attached, or could not be.
    Installed(Result<&'static str, String>),
    Resized,
    Scale(f32),
    Surveyed(Surveyed),
    Pressed(Control),
    AddressEdited(String),
    AddressSubmitted,
    Key(keyboard::Event),
    /// A key or a mouse button went down or up somewhere in the window. Iced does not say when
    /// the caret of a text field moves, so the window looks again after each of these.
    Input,
    Outside(Outside),
}

/// What became of a request from an assistive tool.
enum Acted {
    Nothing,
    Changed,
    /// The caret of the address field is to go here.
    Select(Caret),
}

#[derive(Clone, Copy, Debug, Default)]
struct Options {
    dump_tree: bool,
    exit_after: Option<u64>,
}

impl Options {
    fn from_args() -> Result<Options, String> {
        let mut options = Options::default();
        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--dump-tree" => options.dump_tree = true,
                "--exit-after" => {
                    let seconds = args
                        .next()
                        .and_then(|value| value.parse().ok())
                        .ok_or("--exit-after needs a number of seconds")?;
                    options.exit_after = Some(seconds);
                },
                other => return Err(format!("unknown argument: {other}")),
            }
        }
        Ok(options)
    }
}

struct App {
    options: Options,
    window: Option<window::Id>,
    scale: f32,
    /// What is in the address field.
    address: String,
    /// The addresses that were shown, oldest first, and which of them is shown now.
    history: Vec<String>,
    position: usize,
    status: String,
    /// The control that has the keyboard. Iced has no keyboard focus for buttons, so the
    /// window keeps its own.
    focus: Option<Control>,
    /// Where an assistive tool asked the caret of the address field to go. It is applied by
    /// a second survey, after the one that gives the field the keyboard: Iced puts the caret at
    /// the end when a field gains the keyboard.
    select: Option<Caret>,
    surveyed: Surveyed,
    /// The last model that was published, so that only changes are published and printed.
    published_model: Option<Model>,
    published: Option<Published>,
}

impl App {
    fn new(options: Options) -> App {
        let history = vec![
            "https://example.org/first".to_owned(),
            "https://example.org/second".to_owned(),
        ];
        let position = history.len() - 1;
        App {
            options,
            window: None,
            scale: 1.0,
            address: history[position].clone(),
            status: format!("Showing {}", history[position]),
            history,
            position,
            focus: None,
            select: None,
            surveyed: Surveyed::default(),
            published_model: None,
            published: None,
        }
    }

    fn enabled(&self, control: Control) -> bool {
        match control {
            Control::Back => self.position > 0,
            Control::Forward => self.position + 1 < self.history.len(),
            Control::Reload | Control::Address => true,
        }
    }

    fn page(&self) -> Page {
        let address = &self.history[self.position];
        let name = address.rsplit('/').next().unwrap_or(address);
        Page {
            heading: format!("The {name} page"),
            paragraph: format!(
                "This text stands in for the page at {address}. In the browser, Servo describes \
                 the page."
            ),
        }
    }

    fn model(&self) -> Model {
        Model {
            title: "Accessibility probe".to_owned(),
            address: self.address.clone(),
            address_characters: character_lengths(&self.address),
            address_caret: self
                .surveyed
                .address_caret
                .map(|caret| (caret.anchor, caret.focus)),
            status: self.status.clone(),
            can_go_back: self.enabled(Control::Back),
            can_go_forward: self.enabled(Control::Forward),
            focus: self.focus,
            page: self.page(),
            layout: Layout {
                scale: f64::from(self.scale),
                parts: self.surveyed.parts.clone(),
            },
        }
    }

    /// Asks Iced where everything is, and then publishes the tree. With `set_focus`, Iced's
    /// address field is first made to agree with `self.focus`.
    fn survey(&self, set_focus: bool) -> Task<Message> {
        widget::operate(Survey {
            set_address_focus: set_focus.then_some(self.focus == Some(Control::Address)),
            select: None,
            found: Surveyed::default(),
        })
        .map(Message::Surveyed)
    }

    /// Moves the caret of the address field, and asks Iced where everything is.
    fn survey_and_select(&self, caret: Caret) -> Task<Message> {
        widget::operate(Survey {
            set_address_focus: None,
            select: Some(caret),
            found: Surveyed::default(),
        })
        .map(Message::Surveyed)
    }

    /// Builds the tree from the window's state and hands it to the adapter.
    fn publish(&mut self, again: bool) {
        let model = self.model();
        if !again && self.published_model.as_ref() == Some(&model) {
            return;
        }
        let updates = tree::build(&model);
        if self.options.dump_tree && self.published_model.as_ref() != Some(&model) {
            println!("probe: the tree is now:");
            for line in tree::outline(&updates).lines() {
                println!("probe:   {line}");
            }
        }
        self.published_model = Some(model);
        let published = bridge::publish(updates);
        if self.published != Some(published) {
            println!("probe: tree handed to the adapter: {published:?}");
            self.published = Some(published);
        }
    }

    fn show(&mut self, position: usize, how: &str) {
        self.position = position;
        self.address = self.history[position].clone();
        self.status = format!("{how} {}", self.address);
        // A button that has just become unusable cannot keep the keyboard.
        if self.focus.is_some_and(|control| !self.enabled(control)) {
            self.focus = None;
        }
    }

    fn press(&mut self, control: Control) {
        if !self.enabled(control) {
            println!("probe: {} was pressed, but it is disabled", control.name());
            return;
        }
        println!("probe: {} was pressed", control.name());
        match control {
            Control::Back => self.show(self.position - 1, "Went back to"),
            Control::Forward => self.show(self.position + 1, "Went forward to"),
            Control::Reload => self.show(self.position, "Loaded again"),
            Control::Address => {},
        }
    }

    fn submit(&mut self) {
        let address = self.address.trim().to_owned();
        if address.is_empty() {
            return;
        }
        println!("probe: the address was submitted: {address}");
        self.history.truncate(self.position + 1);
        self.history.push(address);
        self.show(self.history.len() - 1, "Showing");
    }

    fn move_focus(&mut self, forward: bool) {
        let stops: Vec<Control> = Control::ALL
            .into_iter()
            .filter(|control| self.enabled(*control))
            .collect();
        let current = self
            .focus
            .and_then(|focus| stops.iter().position(|stop| *stop == focus));
        let next = match (current, forward) {
            (None, true) => 0,
            (None, false) => stops.len() - 1,
            (Some(index), true) => (index + 1) % stops.len(),
            (Some(index), false) => (index + stops.len() - 1) % stops.len(),
        };
        self.focus = Some(stops[next]);
        println!("probe: the keyboard is now on {}", stops[next].name());
    }

    /// Does what an assistive tool asked for.
    fn act(&mut self, request: accesskit::ActionRequest) -> Acted {
        println!(
            "probe: asked from outside: {:?} on node {} {:?}",
            request.action, request.target_node.0, request.data
        );
        if request.target_tree != TreeId::ROOT {
            // In the browser this goes to Servo (`Servo::forward_accessibility_action`).
            println!("probe: that node belongs to the page; the probe has no page to tell");
            return Acted::Nothing;
        }
        let Some(control) = Control::from_node(request.target_node) else {
            return Acted::Nothing;
        };
        match (request.action, request.data) {
            (Action::Click, _) if control != Control::Address => self.press(control),
            (Action::Focus, _) if self.enabled(control) => {
                self.focus = Some(control);
                println!("probe: the keyboard is now on {}", control.name());
            },
            (Action::SetValue, Some(ActionData::Value(value)))
                if control == Control::Address =>
            {
                self.address = value.into();
                println!("probe: the address field now holds: {}", self.address);
            },
            (Action::SetTextSelection, Some(ActionData::SetTextSelection(selection)))
                if control == Control::Address =>
            {
                let (Some(anchor), Some(focus)) = (
                    tree::character_of(selection.anchor),
                    tree::character_of(selection.focus),
                ) else {
                    return Acted::Nothing;
                };
                println!("probe: the caret of the address field is to go to {anchor}..{focus}");
                return Acted::Select(Caret { anchor, focus });
            },
            _ => return Acted::Nothing,
        }
        Acted::Changed
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Opened(id) => {
                self.window = Some(id);
                let notify = |event| send_outside(Outside::Platform(event));
                Task::batch([
                    window::run(id, move |window| bridge::install(window, notify))
                        .map(Message::Installed),
                    window::scale_factor(id).map(Message::Scale),
                ])
            },
            Message::Installed(result) => {
                match result {
                    Ok(note) => println!("probe: {note}"),
                    Err(error) => println!("probe: no adapter: {error}"),
                }
                // The window was opened hidden, for the adapter's sake. Show it now.
                let show = self
                    .window
                    .map_or_else(Task::none, |id| window::set_mode(id, window::Mode::Windowed));
                Task::batch([show, self.survey(false)])
            },
            Message::Resized => {
                let scale = self
                    .window
                    .map_or_else(Task::none, |id| window::scale_factor(id).map(Message::Scale));
                Task::batch([scale, self.survey(false)])
            },
            Message::Scale(scale) => {
                self.scale = scale;
                self.publish(false);
                Task::none()
            },
            Message::Surveyed(surveyed) => {
                // If the address field took or lost the keyboard by itself (a click), follow.
                match (surveyed.address_focused, self.focus) {
                    (true, focus) if focus != Some(Control::Address) => {
                        self.focus = Some(Control::Address);
                    },
                    (false, Some(Control::Address)) => self.focus = None,
                    _ => {},
                }
                self.surveyed = surveyed;
                if let Some(caret) = self.select.take() {
                    return self.survey_and_select(caret);
                }
                self.publish(false);
                Task::none()
            },
            Message::Input => self.survey(false),
            Message::Pressed(control) => {
                self.press(control);
                self.survey(true)
            },
            Message::AddressEdited(address) => {
                self.address = address;
                self.survey(false)
            },
            Message::AddressSubmitted => {
                self.submit();
                self.survey(false)
            },
            Message::Key(keyboard::Event::KeyPressed { key, modifiers, .. }) => match key {
                Key::Named(key::Named::Tab) => {
                    self.move_focus(!modifiers.shift());
                    self.survey(true)
                },
                Key::Named(key::Named::Enter | key::Named::Space) => match self.focus {
                    Some(control) if control != Control::Address => {
                        self.press(control);
                        self.survey(true)
                    },
                    _ => Task::none(),
                },
                _ => Task::none(),
            },
            Message::Key(_) => Task::none(),
            Message::Outside(Outside::Platform(FromPlatform::Activated)) => {
                println!("probe: an assistive tool asked for the tree for the first time");
                self.publish(true);
                self.survey(false)
            },
            Message::Outside(Outside::Platform(FromPlatform::Action(request))) => {
                match self.act(request) {
                    Acted::Nothing => Task::none(),
                    Acted::Changed => self.survey(true),
                    Acted::Select(caret) => {
                        // First the keyboard, then, in a second survey, the caret.
                        self.focus = Some(Control::Address);
                        self.select = Some(caret);
                        self.survey(true)
                    },
                }
            },
            Message::Outside(Outside::TimeIsUp) => {
                println!("probe: the time of --exit-after is up");
                iced::exit()
            },
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let toolbar_button = |control: Control, face: &'static str| {
            let focused = self.focus == Some(control);
            container(
                button(text(face))
                    .on_press_maybe(self.enabled(control).then_some(Message::Pressed(control)))
                    .style(move |theme, status| {
                        let mut style = button::primary(theme, status);
                        if focused {
                            // The focus ring that Iced's buttons do not have.
                            style.border = Border {
                                color: Color::BLACK,
                                width: 3.0,
                                radius: 4.0.into(),
                            };
                        }
                        style
                    }),
            )
            .id(widget_id(control))
        };

        // The faces are not the names: a screen reader says "Back", not "less than".
        let toolbar = container(
            row![
                toolbar_button(Control::Back, "<"),
                toolbar_button(Control::Forward, ">"),
                toolbar_button(Control::Reload, "Reload"),
                watched(
                    ADDRESS_ID,
                    &self.address,
                    text_input("Type an address", &self.address)
                        .on_input(Message::AddressEdited)
                        .on_submit(Message::AddressSubmitted),
                ),
            ]
            .spacing(8)
            .align_y(Center),
        )
        .id(TOOLBAR_ID)
        .padding(6);

        let status = container(text(&self.status).size(14))
            .id(STATUS_ID)
            .padding([2, 8])
            .width(Fill);

        let page = self.page();
        let page = container(
            column![
                container(text(page.heading).size(30)).id(HEADING_ID),
                container(text(page.paragraph)).id(PARAGRAPH_ID),
            ]
            .spacing(8),
        )
        .id(PAGE_ID)
        .padding(16)
        .width(Fill)
        .height(Fill);

        column![toolbar, status, page].into()
    }

    fn subscription(&self) -> Subscription<Message> {
        Subscription::batch([
            window::open_events().map(Message::Opened),
            window::resize_events().map(|_| Message::Resized),
            keyboard::listen().map(Message::Key),
            event::listen_with(input_happened),
            Subscription::run(outside_messages),
        ])
    }
}

/// Every press of a key or a mouse button, also those that a widget has used: a text field
/// uses the arrow keys to move its caret and tells nobody.
fn input_happened(event: Event, _status: event::Status, _window: window::Id) -> Option<Message> {
    match event {
        Event::Keyboard(keyboard::Event::KeyPressed { .. }) |
        Event::Mouse(mouse::Event::ButtonPressed(_) | mouse::Event::ButtonReleased(_)) => {
            Some(Message::Input)
        },
        _ => None,
    }
}

fn main() -> iced::Result {
    let options = match Options::from_args() {
        Ok(options) => options,
        Err(error) => {
            eprintln!("a11y-probe: {error}");
            std::process::exit(2);
        },
    };

    let (sender, receiver) = mpsc::unbounded();
    let _ = OUTSIDE_SENDER.set(sender);
    if let Ok(mut slot) = OUTSIDE_RECEIVER.lock() {
        *slot = Some(receiver);
    }
    if let Some(seconds) = options.exit_after {
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(seconds));
            send_outside(Outside::TimeIsUp);
        });
    }

    println!(
        "probe: started, process {}; Iced 0.14.0 as published, AccessKit 0.25.2",
        std::process::id()
    );
    iced::application(move || App::new(options), App::update, App::view)
        .title("Accessibility probe")
        .subscription(App::subscription)
        .window(window::Settings {
            size: Size::new(900.0, 600.0),
            // AccessKit's adapter must be attached before the window is first shown.
            visible: false,
            ..window::Settings::default()
        })
        .run()
}
