// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The window: Iced's application, with the engine inside it.
//!
//! The picture of the page comes from [`Engine::take_frame`] as RGBA pixels, becomes an Iced
//! image, and is drawn by [`PageView`]. Everything in this file runs on the main thread, where
//! the engine was made.

use std::any::Any;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use accesskit::{Action as AccessAction, ActionData, ActionRequest, Rect, TextSelection, TreeId};
use dpi::PhysicalSize;
use iced::advanced::image::Handle;
use iced::advanced::input_method;
use iced::advanced::widget::operation::{Outcome, Scrollable, TextInput};
use iced::advanced::widget::{self, Operation};
use iced::futures::channel::mpsc::{self, UnboundedReceiver, UnboundedSender};
use iced::futures::{SinkExt, Stream, StreamExt};
use iced::widget::{
    Space, Stack, button, column, container, mouse_area, operation, row, scrollable, text,
    text_editor, text_input, tooltip,
};
use iced::window::{self, Screenshot};
use iced::{
    Element, Fill, Point, Rectangle, Size, Subscription, Task, event, exit, keyboard, mouse,
    system, theme,
};
use preck_blocker::hook::Hook;
use preck_blocker::{Blocker, Named, Source, State};
use tempfile::TempDir;
use url::Url;

use crate::access::{self, Layout, Part};
use crate::address::{AddressError, parse_address};
use crate::bookmarks::describe::{self as bookmarks_describe, Item as BookmarkItem};
use crate::bookmarks::page::{
    Kept as BookmarkKept, Key as BookmarkKey, OpenAt as BookmarkOpenAt, Page as BookmarkPage,
    Stop as BookmarkStop,
};
use crate::bookmarks::store::Store as BookmarkStore;
use crate::bridge::{self, FromPlatform};
use crate::broken::line;
use crate::broken::report::{self as report_rules, Problem, Tick};
use crate::check::{Action, Observed, PAGE_ONE, PAGE_TWO, Script};
use crate::cli::Options;
use crate::commands::{Command, Key, Shortcut};
use crate::download_manager::Manager as Downloads;
use crate::engine::{Engine, Held, PageButton, PageWheel, PermissionAsk};
use crate::field::{self, Caret};
use crate::focus::{self, Focus, QuestionStop};
use crate::history::describe::{self as history_describe, Item as HistoryItem};
use crate::history::page::{Key as HistoryKey, Page as HistoryPage, Stop as HistoryStop};
use crate::history::store::Store as HistoryStore;
use crate::keys::{self, Decision, Owner, PageKeys};
use crate::loading::{self, Load};
use crate::notice::{self, LinePressed, PageNotice, Pressed as NoticePressed};
use crate::notification::Notifications;
use crate::page_tree::{PageFacts, Reader};
use crate::page_view::{InputField, PageEvent, PageView};
use crate::paint::Paint;
use crate::panel::{Control, Row};
use crate::permission::{
    Answer as PermissionAnswer, Closed as PermissionClosed, Outcome as PermissionOutcome,
    Permissions, Pressed as AnswerPressed,
};
use crate::press_watch::watch;
use crate::report_page::{self, Pressed as ReportPressed, ReportPage, Stop as ReportStop};
use crate::settings::describe::{
    self as settings_describe, Act as SettingsAct, Item as SettingsItem,
};
use crate::settings::page::{
    Key as SettingsKey, OpenAt, Page as SettingsPage, Stop as SettingsStop,
};
use crate::settings::profile::Context as SettingsContext;
use crate::settings::window::{self as settings_window, Loaded};
use crate::site::site_key;
use crate::site_state::{PageSite, Pressed, Seen, SiteState};
use crate::start_page::{self, Choice, Choices, PinnedSite, StartPage, Stop};
use crate::stats::Stats;
use crate::suggest::{self as address_suggest, Row as Suggested};
use crate::switch::{Blocker as SwitchBlocker, Profile};
use crate::tab::{Content, REPORT_ADDRESS, Tab, TabId, Tabs};
use crate::tab_row::{Drag, Row as TabRow};
use crate::watch::watched;
use crate::{
    appearance, bookmarks, bookmarks_view, check_tabs, download_view, history, history_view,
    licences, look, notice_view, notification_view, question_view, report_view, settings_view,
    site_view, start_view, strings, tab_view,
};

mod downloads;
mod find;
mod history_page;
mod location;
mod tabs;
mod zoom;

/// How long the self-check may take before it counts as failed.
const CHECK_TIMEOUT: Duration = Duration::from_secs(120);

/// How many redraws of the whole window `--stats` times, after the self-check.
const BENCH_ROUNDS: u32 = 30;

/// The timing of redraws, in progress.
#[derive(Default)]
struct Bench {
    /// When the redraw that is being timed was asked for.
    started: Option<Instant>,
    rounds: u32,
}

/// Asks Iced for a screenshot of the window. To make one, Iced draws the whole window again, with
/// the latest picture of the page in it, and reads the result back.
fn screenshot_task() -> Task<Message> {
    window::oldest()
        .and_then(window::screenshot)
        .map(Message::Screenshot)
}

/// The id of the address field, so that a command can put the focus in it.
const ADDRESS_ID: &str = "address";

// The ids of the other parts of the window whose place the accessibility tree reports. Iced's
// buttons and text do not pass an id to a survey, so each is wrapped in a container that has one.
const TOOLBAR_ID: &str = "toolbar";
const PAGE_ID: &str = "page";
const STATUS_ID: &str = "status";

/// The parts whose place is asked for, each with the id it has in Iced.
fn surveyed_parts(
    tabs: usize,
    panel: Option<&crate::panel::Panel>,
    settings: usize,
) -> Vec<(widget::Id, Part)> {
    let mut parts = vec![
        (widget::Id::new(TOOLBAR_ID), Part::Toolbar),
        (widget::Id::new(ADDRESS_ID), Part::Address),
        (widget::Id::new(site_view::BUTTON_ID), Part::Site),
        (widget::Id::new(PAGE_ID), Part::Page),
        (widget::Id::new(STATUS_ID), Part::Status),
    ];
    if let Some(panel) = panel {
        parts.push((widget::Id::new(site_view::PANEL_ID), Part::Panel));
        parts.push((widget::Id::new(site_view::HEADING_ID), Part::PanelHeading));
        for control in panel.controls() {
            parts.push((site_view::control_id(control), Part::PanelControl(control)));
        }
    }
    for command in access::BUTTONS {
        parts.push((widget::Id::new(command.name()), Part::Button(command)));
    }
    parts.push((tab_view::new_tab_id(), Part::Button(Command::NewTab)));
    for index in 0..tabs {
        parts.push((tab_view::tab_id(index), Part::Tab(index)));
    }
    for index in 0..settings {
        parts.push((settings_view::item_id(index), Part::Settings(index)));
    }
    parts
}

/// What a look at the window found: where its parts are, and where the caret of the address
/// field is.
#[derive(Clone, Debug, Default)]
struct Surveyed {
    parts: HashMap<Part, Rect>,
    /// `None` if the window has no address field to ask (or `watch.rs` did not answer).
    caret: Option<Caret>,
    /// What the window showed when the look was asked for.
    of: Option<Box<access::State>>,
}

/// Walks Iced's widgets and notes where each of the parts that have an id is. Iced's own widgets
/// know their place and say nothing about their name or role, so this is all the accessibility
/// tree takes from Iced (`docs/design/accessibility-route.md`, section 5.2), apart from the
/// caret of the address field, which `watch.rs` has to read out of the field itself.
struct Survey {
    wanted: Vec<(widget::Id, Part)>,
    found: Surveyed,
    /// The items of the settings page that stand in the part that scrolls.
    scrolled: std::collections::HashSet<usize>,
    /// How far that part has scrolled: Iced reports the places of what is in it as if it had
    /// not, and draws it moved.
    scroll: f32,
    /// The same for the row of tabs, which scrolls sideways when they do not fit.
    tab_scroll: f32,
}

impl Survey {
    fn note(&mut self, id: Option<&widget::Id>, bounds: Rectangle) {
        let Some(id) = id else {
            return;
        };
        for (wanted, part) in &self.wanted {
            if wanted == id {
                let moved = match part {
                    Part::Settings(index) | Part::Bookmarks(index) | Part::History(index)
                        if self.scrolled.contains(index) =>
                    {
                        self.scroll
                    },
                    _ => 0.0,
                };
                let moved_x = match part {
                    Part::Tab(_) => self.tab_scroll,
                    _ => 0.0,
                };
                self.found.parts.insert(
                    *part,
                    Rect {
                        x0: f64::from(bounds.x - moved_x),
                        y0: f64::from(bounds.y - moved),
                        x1: f64::from(bounds.x + bounds.width - moved_x),
                        y1: f64::from(bounds.y + bounds.height - moved),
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

    /// The part of the settings page that scrolls, which Iced asks about before what is in it.
    fn scrollable(
        &mut self,
        id: Option<&widget::Id>,
        _bounds: Rectangle,
        _content_bounds: Rectangle,
        translation: iced::Vector,
        _state: &mut dyn Scrollable,
    ) {
        if id == Some(&widget::Id::new(settings_view::MAIN_ID)) ||
            id == Some(&widget::Id::new(bookmarks_view::MAIN_ID)) ||
            id == Some(&widget::Id::new(history_view::MAIN_ID))
        {
            self.scroll = translation.y;
        }
        if id == Some(&tab_view::scroll_id()) {
            self.tab_scroll = translation.x;
        }
    }

    fn text_input(
        &mut self,
        id: Option<&widget::Id>,
        bounds: Rectangle,
        _state: &mut dyn TextInput,
    ) {
        self.note(id, bounds);
    }

    /// The caret, which `watch.rs` offers after the address field has answered.
    fn custom(&mut self, id: Option<&widget::Id>, _bounds: Rectangle, state: &mut dyn Any) {
        if id == Some(&widget::Id::new(ADDRESS_ID)) &&
            let Some(caret) = state.downcast_ref::<Caret>()
        {
            self.found.caret = Some(*caret);
        }
    }

    fn finish(&self) -> Outcome<Surveyed> {
        Outcome::Some(self.found.clone())
    }
}

/// Moves the caret of the address field, or selects part of its text. Iced lets an operation do
/// this and not read it back (`watch.rs` does that).
struct Select {
    caret: Caret,
}

impl<T> Operation<T> for Select {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation<T>)) {
        operate(self);
    }

    fn text_input(
        &mut self,
        id: Option<&widget::Id>,
        _bounds: Rectangle,
        state: &mut dyn TextInput,
    ) {
        if id != Some(&widget::Id::new(ADDRESS_ID)) {
            return;
        }
        if self.caret.is_collapsed() {
            state.move_cursor_to(self.caret.focus);
        } else {
            // The end that stays first, then the end that moves, as Iced's own field keeps them.
            state.select_range(self.caret.anchor, self.caret.focus);
        }
    }
}

/// What the window has told the accessibility interface of the system, and what it needs to.
#[derive(Default)]
struct Access {
    /// The window, once Iced has opened it.
    window: Option<window::Id>,
    /// Whether an adapter is attached to the window. Without one nothing here is done.
    attached: bool,
    /// Where the parts of the window were, the last time they were looked for.
    parts: HashMap<Part, Rect>,
    /// Where the caret of the address field was, the last time it was looked for.
    caret: Option<Caret>,
    /// What the window showed when its parts were last looked for. A change of it is the reason
    /// to look again. It never holds the caret: only a look finds that.
    surveyed: Option<access::State>,
    /// What the window showed when the look that was last answered was asked for.
    answered: Option<Box<access::State>>,
    /// How many times in a row a look has been made again because it did not find every item of
    /// the page of settings.
    survey_retries: u8,
    /// What the tree was last made from.
    published: Option<(access::State, Layout)>,
    /// What became of the last trees handed over.
    handed_over: Option<bridge::Published>,
    /// The id of the page's tree, once an assistive tool has asked and the engine was told to
    /// build it. Until then it is `None`, and the engine has built nothing (issue #119).
    page_tree: Option<TreeId>,
    /// Whether the engine's first tree of the page has been handed over.
    page_sent: bool,
    /// How many tree updates of the page have been handed over.
    page_updates: u64,
    /// AccessKit's reader, given what the adapter is given. Only the self-check has one: it is
    /// how it finds what a screen reader would find on systems that have no adapter.
    reader: Option<Reader>,
}

/// Reads a key press as a shortcut, if it is one the window knows. It is given every key press,
/// whether a widget used it or not: Ctrl+L must work while the cursor is in the field, and
/// Escape is what ends editing it.
fn shortcut_of(event: iced::Event, _status: event::Status, _window: window::Id) -> Option<Message> {
    let iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = event else {
        return None;
    };
    keys::shortcut(&key, modifiers).map(Message::Key)
}

/// Reads a key press as the table of commands writes keys (`Ctrl+,`, `Alt+Left`, `F9`), whatever
/// the key is: the keys that a person gave a command, and the keys that the row of the settings
/// page that waits for new keys takes (rule EK2).
fn chord_of(event: iced::Event, _status: event::Status, _window: window::Id) -> Option<Message> {
    let iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = event else {
        return None;
    };
    keys::chord(&key, modifiers).map(Message::Chord)
}

/// Reads every press and release of a key, so that the window can give them to the page when the
/// keyboard is on it (issue #331). Whether the page has the keyboard, and whether the key is the
/// window's, is decided where the message is taken (`keys.rs`).
fn page_key_of(event: iced::Event, _status: event::Status, _window: window::Id) -> Option<Message> {
    match event {
        iced::Event::Keyboard(
            event @ (keyboard::Event::KeyPressed { .. } | keyboard::Event::KeyReleased { .. }),
        ) => Some(Message::PageKey(event)),
        _ => None,
    }
}

/// Reads what the system's input method says, which is for the page when the keyboard is on it
/// and a field of it takes text (issue #331).
fn page_ime_of(event: iced::Event, _status: event::Status, _window: window::Id) -> Option<Message> {
    match event {
        iced::Event::InputMethod(event) => Some(Message::PageIme(event)),
        _ => None,
    }
}

/// Reads Ctrl being pressed or let go, which turns the wheel over the page into zoom (rule PZ1 of
/// `docs/design/ux/find-and-zoom.md`).
fn ctrl_of(event: iced::Event, _status: event::Status, _window: window::Id) -> Option<Message> {
    match event {
        iced::Event::Keyboard(keyboard::Event::ModifiersChanged(modifiers)) => {
            Some(Message::CtrlHeld(modifiers.control()))
        },
        _ => None,
    }
}

/// Reads the keys that only the settings page uses: Up and Down, Alt+Down, Ctrl+F, Backspace,
/// and the characters that are typed into its fields. The window sends them to the page when the
/// page has the keyboard, and drops them otherwise.
fn settings_input_of(
    event: iced::Event,
    _status: event::Status,
    _window: window::Id,
) -> Option<Message> {
    use keyboard::key::Named;
    let iced::Event::Keyboard(keyboard::Event::KeyPressed {
        key,
        modifiers,
        text,
        ..
    }) = event
    else {
        return None;
    };
    let input = match key.as_ref() {
        keyboard::Key::Named(Named::ArrowUp) if !modifiers.alt() => {
            SettingsInput::Key(SettingsKey::Up)
        },
        keyboard::Key::Named(Named::ArrowDown) if modifiers.alt() => {
            SettingsInput::Key(SettingsKey::AltDown)
        },
        keyboard::Key::Named(Named::ArrowDown) => SettingsInput::Key(SettingsKey::Down),
        keyboard::Key::Named(Named::Backspace) => SettingsInput::Backspace,
        keyboard::Key::Character(letter)
            if modifiers.control() && !modifiers.alt() && letter.eq_ignore_ascii_case("f") =>
        {
            SettingsInput::Key(SettingsKey::CtrlF)
        },
        keyboard::Key::Character(_) if !modifiers.control() && !modifiers.alt() => {
            SettingsInput::Text(text?.to_string())
        },
        _ => return None,
    };
    Some(Message::SettingsInput(input))
}

/// Reads a press of the left mouse button, whatever it was pressed on, so that the window can ask
/// whether the address field has the keyboard now (it takes it from a click on itself, and gives
/// it up on a click anywhere else).
fn left_press(event: iced::Event, _status: event::Status, _window: window::Id) -> Option<Message> {
    matches!(
        event,
        iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
    )
    .then_some(Message::MousePressed)
}

/// Reads the left button being let go, wherever the pointer is: the drag of a tab ends.
fn left_release(
    event: iced::Event,
    _status: event::Status,
    _window: window::Id,
) -> Option<Message> {
    matches!(
        event,
        iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
    )
    .then_some(Message::PointerReleased)
}

/// Reads any press or release of a key or of a mouse button, whatever it was for, so that the
/// window can look at the address field's caret again: arrow keys, Home, End, Shift with them
/// and a click all move it, and Iced does not say when.
fn input_seen(event: iced::Event, _status: event::Status, _window: window::Id) -> Option<Message> {
    matches!(
        event,
        iced::Event::Keyboard(
            keyboard::Event::KeyPressed { .. } | keyboard::Event::KeyReleased { .. }
        ) | iced::Event::Mouse(mouse::Event::ButtonPressed(_) | mouse::Event::ButtonReleased(_))
    )
    .then_some(Message::Input)
}

/// The exit code the program should end with, set by the self-check.
static EXIT_CODE: AtomicI32 = AtomicI32::new(0);

/// The code for the program to end with.
pub fn exit_code() -> i32 {
    EXIT_CODE.load(Ordering::Relaxed)
}

// The engine wakes the window from its own threads. The wake-ups go through one channel, made
// before the engine starts and read by the subscription below.
static WAKE_SENDER: OnceLock<UnboundedSender<()>> = OnceLock::new();
static WAKE_RECEIVER: Mutex<Option<UnboundedReceiver<()>>> = Mutex::new(None);
/// Set while a wake-up is on its way, so that a burst of them is one message.
static WAKE_PENDING: AtomicBool = AtomicBool::new(false);

fn wake() {
    if !WAKE_PENDING.swap(true, Ordering::SeqCst) &&
        let Some(sender) = WAKE_SENDER.get()
    {
        let _ = sender.unbounded_send(());
    }
}

/// How long "Page loaded" stays where it is said, before the window forgets the load.
const LOADED_SHOWN: Duration = Duration::from_secs(3);

/// A step of the moving line, a little more than fifteen times a second, for as long as this
/// stream is held, which is while a page loads and for a moment after (rule NG1). Iced has no
/// timer with its thread pool, so a thread of its own sleeps between the steps; it ends when the
/// stream is dropped and a step cannot be sent.
fn load_steps() -> impl Stream<Item = Message> {
    iced::stream::channel(1, async |mut output| {
        let (sender, mut receiver) = mpsc::unbounded::<()>();
        std::thread::spawn(move || {
            while sender.unbounded_send(()).is_ok() {
                std::thread::sleep(Duration::from_millis(loading::STEP_MILLIS));
            }
        });
        while receiver.next().await.is_some() {
            if output.send(Message::LoadStep).await.is_err() {
                break;
            }
        }
    })
}

fn wake_messages() -> impl Stream<Item = Message> {
    iced::stream::channel(8, async |mut output| {
        let receiver = WAKE_RECEIVER.lock().ok().and_then(|mut slot| slot.take());
        if let Some(mut receiver) = receiver {
            while receiver.next().await.is_some() {
                if output.send(Message::Wake).await.is_err() {
                    break;
                }
            }
        }
    })
}

#[derive(Clone, Debug)]
enum Message {
    /// The engine has something for the window to do.
    Wake,
    /// The moving line takes a step, and a load that ended is forgotten after a while.
    LoadStep,
    /// Time passes, while the self-check runs.
    Tick,
    AddressEdited(String),
    /// A button, a key or the self-check asks for a command.
    Command(Command),
    /// A button was clicked: the keyboard goes to it, and its command is run.
    Pressed(Command),
    /// The site button was pressed: the panel opens, or closes if it was open.
    SiteButton,
    /// A control of the panel was pressed.
    PanelPressed(Control),
    /// A click outside the panel, which closes it and does nothing else (section 9.3).
    ClosePanel,
    /// A key was pressed that may be a shortcut.
    Key(Shortcut),
    /// A key was pressed or released: the page has it if the keyboard is on the page and the key
    /// is not the window's (issue #331).
    PageKey(keyboard::Event),
    /// The system's input method composed or committed some text.
    PageIme(input_method::Event),
    /// The left button was pressed on a part of the window that is not the question, such as the
    /// toolbar: the question closes (rule PK9).
    OutsideQuestion,
    /// The left mouse button was pressed somewhere in the window.
    MousePressed,
    /// Whether Iced's address field has the keyboard, which is its own doing when it is clicked.
    AddressFocused(bool),
    /// A key was pressed or released, or a mouse button was: whatever it did to the address
    /// field's caret, the window looks at it again.
    Input,
    /// A choice of the welcome page was ticked or cleared.
    Choose(Choice),
    /// "Continue" on the welcome page.
    Proceed,
    /// A pinned site of the new tab page was opened.
    OpenSite(usize),
    /// A button of a page of ours (a failed load, a warning) was pressed, by its number.
    NoticePressed(usize),
    /// A choice of "What goes wrong?" on the report page was made with the pointer.
    ReportChoose(Problem),
    /// A tick of the report page was set or cleared with the pointer.
    ReportTick(Tick),
    /// The description on the report page was written in.
    ReportDescribe(String),
    /// Something was done to the report's text: it can be read and selected, not written in.
    ReportEdit(text_editor::Action),
    /// A button of the report page was pressed with the pointer, by its number.
    ReportPressed(usize),
    /// Whether Iced's field for the description has the keyboard, which is its own doing when it
    /// is clicked.
    DescribeFocused(bool),
    /// A button of the line under the toolbar was pressed, by its number.
    LinePressed(usize),
    /// An answer of the question that a site's request brought up was pressed.
    QuestionAnswer(PermissionAnswer),
    /// The label that stands beside the site button while a question is open was pressed: the
    /// keyboard goes into the question (rule PK2).
    QuestionLabel,
    /// The label "Location blocked" was pressed: the panel opens, on the row of that kind.
    BlockedLabel,
    /// "Close" on the card that shows a notification was pressed.
    NotificationClose,
    Page(PageEvent),
    /// Physical pixels to a logical one.
    Scale(f32),
    Screenshot(Screenshot),
    /// Iced has opened the window.
    Opened(window::Id),
    /// The adapter was attached to the window (`true`), there is none on this system (`false`),
    /// or attaching it failed.
    AccessAttached(Result<bool, String>),
    /// Where the parts of the window are, and the address field's caret.
    Surveyed(Surveyed),
    /// The system's accessibility interface asked for something.
    Platform(FromPlatform),
    /// The system says whether it is set to light or to dark colours.
    SystemMode(theme::Mode),
    /// The system's contrast theme was switched on, off, or changed. Only Windows has one to
    /// read (`appearance.rs`), so elsewhere nothing sends this.
    #[cfg_attr(not(windows), allow(dead_code))]
    SystemContrast(Option<look::SystemColours>),
    /// Something on the settings page was pressed or chosen with the pointer.
    SettingsAct(SettingsAct),
    /// A key that only the settings page uses: an arrow, Alt+Down, Ctrl+F, text, Backspace.
    SettingsInput(SettingsInput),
    /// Every press of a key with its modifiers, written as the table of commands writes it
    /// (`Ctrl+,`): for the keys that a person gave a command, and for the row of the settings
    /// page that waits for new keys.
    Chord(String),
    /// The star in the address field was pressed with the pointer.
    StarPressed,
    /// A stop of the bookmarks page was pressed or clicked.
    BookmarksAct(BookmarkStop),
    /// A stop of the history page was pressed or clicked.
    HistoryAct(HistoryStop),
    /// A row of the address field's suggestions was clicked, by its number.
    SuggestionPressed(usize),
    /// The pointer moved over the row of tabs, this far from its left edge.
    TabsMoved(Point),
    /// The left button was pressed on a tab: it is shown, and a drag may begin.
    TabsPressed,
    /// The middle button was let go over the row of tabs: the tab under it closes.
    TabsMiddle,
    /// The left button was let go, wherever the pointer is: a drag of a tab ends.
    PointerReleased,
    /// The row of tabs scrolled, this far.
    TabsScrolled(f32),
    /// The button on the tab with this number was pressed.
    CloseTab(usize),
    /// The text of the find bar's field was changed (`find.rs`).
    FindEdited(String),
    /// Whether Iced's find field has the keyboard, which is its own doing when it is clicked.
    FindFocused(bool),
    /// Ctrl was pressed or let go, which turns the wheel into zoom (`zoom.rs`).
    CtrlHeld(bool),
    /// The downloads button was pressed: the panel opens, or closes if it was open.
    DownloadsButton,
    /// A button of the downloads panel was pressed, by its number among the panel's stops.
    DownloadsPanelPressed(usize),
    /// A button of the page of downloads was pressed, by its number among the page's stops.
    DownloadsPagePressed(usize),
    /// A click outside the downloads panel, which closes it and does nothing else.
    CloseDownloads,
}

/// What the settings page takes from the keyboard besides the keys of the commands table.
#[derive(Clone, Debug)]
enum SettingsInput {
    Key(SettingsKey),
    Text(String),
    Backspace,
}

/// What the window keeps for a tab that is not shown: what its page counted and was told, its
/// line, and what it asked and was not answered. The tab that is shown has the same in the
/// window's own fields; showing another tab swaps them ([`App::take_live`], [`App::put_live`]).
/// A tab that is not shown goes on being told what its page does (`App::pump_behind`).
#[derive(Default)]
struct Parked {
    site: PageSite,
    notice: PageNotice,
    notice_shown: Option<(String, u64)>,
    load: Load,
    loaded_at: Option<Instant>,
    panel_closed_by_page: bool,
    held: Held,
    new_document: bool,
    question_from: Focus,
}

struct App {
    options: Options,
    engine: Option<Engine>,
    /// Why there is no engine, if there is none.
    problem: Option<String>,
    /// The tabs of the window: one, for now. The page, its address and the message about the
    /// address belong to the tab.
    tabs: Tabs,
    /// The sites on the new tab page. None are made by the browser.
    pinned: Vec<PinnedSite>,
    /// What is chosen on the welcome page. Neither is, in advance.
    choices: Choices,
    /// Whether the self-check wants the panel over the page to be shown.
    demo_panel: bool,
    frame: Option<Handle>,
    /// How many pictures have been shown.
    frames: u64,
    /// How many times the window has been drawn, while the script runs.
    redraws: u64,
    scale: f32,
    /// The size of the page area in logical pixels, once the window has reported it.
    page_size: Option<Size>,
    /// What the window tells screen readers.
    access: Access,
    /// The site button and its panel: what was blocked on the page, and the choices of the
    /// person (`site_state.rs`).
    site: SiteState,
    /// What the window says when a site does not work: the line under the toolbar, what was
    /// closed and agreed to, whether "Details" is open (`notice.rs`).
    notice: notice::State,
    /// The page of ours that was last shown, as its address and the number of loads then, so
    /// that the keyboard goes to its first button when a page appears (rule NK2).
    notice_shown: Option<(String, u64)>,
    /// The report's text as a field that can be read and selected and not written in (rule NR5):
    /// the same text as the report page's, put in again whenever the report changes.
    report_text: text_editor::Content,
    /// How the load of the page stands, for the moving line and the two things said of it (rules
    /// NG1 to NG3), where along its trip the line is, when the page loaded, and whether the system
    /// is set to show less motion.
    load: Load,
    load_phase: f32,
    loaded_at: Option<Instant>,
    less_motion: bool,
    /// Set if the blocker could not start, so that the button says that blocking does not work
    /// (rule SE6).
    blocker_failed: Option<Arc<AtomicBool>>,
    /// The picture of the button's shape, kept while what it is made from stays the same.
    shape: Option<(site_view::ShapeKey, Handle)>,
    /// The panel was closed because the page changed under it (rule SP3), and the status says
    /// so until the next key or click.
    panel_closed_by_page: bool,
    /// The control that has the keyboard (`focus.rs`). It may name a control that has just gone;
    /// [`App::access_state`] gives the one that really has it.
    focus: Focus,
    /// What the system says about colours: light or dark (Iced reads it), and the contrast
    /// theme, if one is on (Windows).
    system: look::System,
    /// The colours the window is drawn in, from `system` and `--colours`.
    paint: Paint,
    script: Option<Script>,
    screenshot_path: Option<PathBuf>,
    /// The timing of redraws of the window, which `--stats` runs after the self-check.
    bench: Option<Bench>,
    started: Instant,
    stats: Stats,
    stats_printed: bool,
    /// Keeps the self-check's test pages until the window closes.
    _pages: Option<TempDir>,
    /// The settings page, while a tab shows it, and the list of what it shows, made again after
    /// every key and click (`settings/describe.rs`): the window draws it and the accessibility
    /// tree is made from it.
    settings: Option<SettingsPage>,
    settings_items: Vec<SettingsItem>,
    /// The profile's settings, the file beside the program, and what they ask of the window.
    loaded: Loaded,
    context: SettingsContext,
    /// The setting `appearance.text_size`, as a factor: the browser's own windows are drawn this
    /// much larger.
    text_scale: f32,
    /// The page of licences, written for the window to open when About's button is pressed. It
    /// is kept until the window closes (`licences.rs`).
    licences: Option<licences::Shown>,
    /// What sites may do: the question that is open, and what was answered (`permission/`).
    permissions: Permissions,
    /// What the engine asked of the window and has not been answered: the page waits for it.
    held: Held,
    /// The notifications that pages were allowed to show, the first of them in a card over the
    /// page (`notification.rs`).
    notifications: Notifications,
    /// Whether a new document began since the permissions looked at the page.
    new_document: bool,
    /// Where the keyboard was before it went into the question, so that it can be put back
    /// (rule PK7).
    question_from: Focus,
    /// The keys that the page was given the press of, so that it is given the release (`keys.rs`).
    page_keys: PageKeys,
    /// Whether the engine was last told that the page has the keyboard.
    page_told: bool,
    /// The bookmarks, and the page that shows them (`bookmarks/`). Held from the start whether
    /// or not a tab shows the page: the star, the commands and the suggestions ask it.
    bookmarks: BookmarkPage,
    /// The list of what the bookmarks page shows, made again after every key and click, while a
    /// tab shows it: the window draws it and the accessibility tree is made from it.
    bookmarks_items: Vec<BookmarkItem>,
    /// The profile folder's file of bookmarks, if there is a profile folder.
    bookmarks_store: Option<BookmarkStore>,
    /// The history, and the page that shows it (`history/`). Held from the start whether or not
    /// a tab shows the page: a finished load, the command and the suggestions ask it.
    history: HistoryPage,
    /// The list of what the history page shows, made again after every key and click, while a
    /// tab shows it.
    history_items: Vec<HistoryItem>,
    /// The profile folder's file of the history, if there is a profile folder.
    history_store: Option<HistoryStore>,
    /// The suggestions that the address field makes for what is typed (bookmarks and history),
    /// and the row that is highlighted, while they are shown.
    suggestions: Option<(Vec<Suggested>, Option<usize>)>,
    /// The picture of the star, kept while what it is made from stays the same.
    star_picture: Option<(bookmarks_view::StarKey, Handle)>,
    /// What the tabs that are not shown keep, by their numbers.
    parked: HashMap<TabId, Parked>,
    /// Where the pointer was last seen on the row of tabs, from its left edge (for a press, a
    /// middle click and a drag).
    tabs_pointer: Option<f32>,
    /// A tab that is pressed, and perhaps being dragged.
    drag: Option<Drag>,
    /// How far the row of tabs is scrolled.
    tab_scroll: f32,
    /// The addresses of the tabs of last time that are not opened yet, after the first (rule
    /// TB11), until the engine has started.
    restore: Vec<String>,
    /// The addresses of the tabs that were last written for the next start (rule TB11).
    remembered: Vec<String>,
    /// The find bar (`app/find.rs`).
    find: find::FindState,
    /// The zoom of pages (`app/zoom.rs`).
    zoom: zoom::ZoomState,
    /// The files that were taken, and the list of them (`download_manager.rs`).
    downloads: Downloads,
    /// Whether the panel of the downloads button is open (rule DL6).
    downloads_open: bool,
    /// What the last download to end said, for the line at the foot of the page, until the next
    /// key or click.
    downloads_said: Option<String>,
}

/// Starts the content blocker if a lists file was given (issue #248). It reads the file in a
/// thread of its own, and every request of the first page waits until it can answer (BQ1), so
/// the engine can be started at once. Also makes what the site button knows ([`SiteState`]): the
/// hook is told not to ask the blocker about a page of a site where blocking is off (rule SE4),
/// and the flag is set if the blocker could not start, so that the button says so (rule SE6).
fn start_blocker(options: &Options) -> (Option<Hook>, SiteState, Option<Arc<AtomicBool>>) {
    let profile = options.profile.as_ref().map(Profile::new);
    let Some(path) = options.lists.as_ref() else {
        // Without a lists file nothing is blocked, and the button says that blocking is off for
        // all sites (rule SE5).
        return (None, SiteState::new(SwitchBlocker::Off, profile), None);
    };
    let site = SiteState::new(SwitchBlocker::On, profile);
    // A file that cannot be read is named by nothing, and the start says why it failed.
    let source = Source::from_file(path).unwrap_or_else(|_| Source {
        path: path.clone(),
        named: Named::of(b"", ""),
    });
    let blocker = Blocker::start(vec![source], None);
    let failed = Arc::new(AtomicBool::new(false));
    let (waiter, flag) = (blocker.clone(), failed.clone());
    std::thread::spawn(move || {
        if let State::NotWorking(why) = waiter.wait_for_start() {
            eprintln!("preck-shell: the content blocker is not working, nothing is blocked: {why}");
            flag.store(true, Ordering::SeqCst);
            wake();
        }
    });
    let shared = site.shared();
    let hook = Hook::new(blocker).with_exception(Arc::new(move |page| shared.is_off_for(page)));
    (Some(hook), site, Some(failed))
}

/// Opens the window and runs until it is closed. Returns when the window is gone.
pub fn run(options: Options) -> iced::Result {
    let (width, height) = options.size;
    iced::application(move || App::boot(options.clone()), App::update, App::view)
        .title(App::title)
        .subscription(App::subscription)
        .theme(|app: &App| app.paint.theme())
        .scale_factor(|app: &App| app.text_scale)
        .window(window::Settings {
            size: Size::new(width as f32, height as f32),
            // AccessKit's adapter must be attached before the window is first shown, so on a
            // system that has one the window is opened hidden and shown once it is attached.
            visible: !bridge::HIDE_UNTIL_INSTALLED,
            ..window::Settings::default()
        })
        .run()
}

impl App {
    fn boot(options: Options) -> (App, Task<Message>) {
        let (sender, receiver) = mpsc::unbounded();
        let _ = WAKE_SENDER.set(sender);
        if let Ok(mut slot) = WAKE_RECEIVER.lock() {
            *slot = Some(receiver);
        }

        // The system's contrast theme is read now; whether it is set to light or dark is asked
        // of Iced below, and the answer arrives as a message.
        let system = look::System {
            dark: false,
            contrast: appearance::contrast(),
        };
        let (hook, site, blocker_failed) = start_blocker(&options);
        let context = settings_window::context();
        let loaded = settings_window::load(
            options.profile.as_deref(),
            settings_window::fixed_file_beside_the_program().as_deref(),
            site.off_sites(),
        );
        let text_scale = settings_window::text_scale(&loaded.profile, &context);
        let downloads_folder = options
            .downloads_folder
            .clone()
            .or_else(|| settings_window::downloads_folder(&loaded.profile, &context));
        let downloads_ask = settings_window::asks_where_to_save(&loaded.profile, &context);
        let bookmarks_store = options.profile.as_deref().map(BookmarkStore::new);
        let bookmarks = bookmarks::open(bookmarks_store.as_ref());
        let history_store = options.profile.as_deref().map(HistoryStore::new);
        let mut history = history::open(history_store.as_ref());
        history.keeping = settings_window::keeps_history(&loaded.profile, &context);
        let mut app = App {
            bookmarks,
            bookmarks_items: Vec::new(),
            bookmarks_store,
            history,
            history_items: Vec::new(),
            history_store,
            suggestions: None,
            star_picture: None,
            engine: None,
            problem: None,
            tabs: Tabs::default(),
            pinned: start_page::default_sites(),
            choices: Choices::default(),
            demo_panel: false,
            frame: None,
            frames: 0,
            redraws: 0,
            scale: 1.0,
            page_size: None,
            access: Access::default(),
            site,
            notice: notice::State::default(),
            notice_shown: None,
            report_text: text_editor::Content::new(),
            load: Load::default(),
            load_phase: 0.0,
            loaded_at: None,
            less_motion: appearance::reduced_motion(),
            blocker_failed,
            shape: None,
            panel_closed_by_page: false,
            focus: Focus::default(),
            system,
            paint: Paint::new(look::Colours::new(
                look::variant(options.colours, &system),
                &system,
            )),
            script: None,
            screenshot_path: None,
            bench: None,
            started: Instant::now(),
            stats: Stats::default(),
            stats_printed: false,
            _pages: None,
            settings: None,
            settings_items: Vec::new(),
            loaded,
            context,
            text_scale,
            licences: None,
            permissions: Permissions::new(),
            held: Held::default(),
            notifications: Notifications::new(),
            new_document: false,
            question_from: Focus::Page,
            page_keys: PageKeys::default(),
            // The engine starts with the keyboard on its page.
            page_told: true,
            parked: HashMap::new(),
            tabs_pointer: None,
            drag: None,
            tab_scroll: 0.0,
            restore: Vec::new(),
            remembered: Vec::new(),
            find: find::FindState::default(),
            zoom: zoom::ZoomState::open(options.profile.as_deref()),
            downloads: Downloads::new(
                options.profile.as_deref(),
                downloads_folder,
                downloads_ask,
                Arc::new(wake),
            ),
            downloads_open: false,
            downloads_said: None,
            options,
        };
        app.apply_permission_settings();
        app.apply_blocking();

        let start = app.choose_start_page();
        let size = PhysicalSize::new(
            app.options.size.0,
            app.options
                .size
                .1
                .saturating_sub(look::CHROME_HEIGHT)
                .max(1),
        );
        match Engine::with_blocker(wake, size, 1.0, start, hook) {
            Ok(engine) => {
                app.engine = Some(engine);
                app.apply_zoom();
                app.apply_place();
                app.restore_tabs();
            },
            Err(error) => {
                eprintln!("preck-shell: {error}");
                app.problem = Some(error.to_string());
                if app.script.is_some() {
                    EXIT_CODE.store(1, Ordering::Relaxed);
                    return (app, exit());
                }
            },
        }
        // The new tab page opens with the cursor in the address field (section 5.5). The welcome
        // page does not take the keyboard: the first Tab goes to its first choice.
        let focus = match app.tabs.active().content {
            Content::Start(StartPage::NewTab) => app.set_focus(Focus::Address),
            Content::Settings => app.set_focus(Focus::Page),
            Content::Bookmarks => app.set_focus(Focus::Page),
            Content::History => app.set_focus(Focus::Page),
            // The report page has the keyboard on its first stop (rule NK2).
            Content::Report => app.set_focus(Focus::Stop(0)),
            Content::Downloads => app.set_focus(Focus::Page),
            _ => Task::none(),
        };
        (
            app,
            Task::batch([focus, system::theme().map(Message::SystemMode)]),
        )
    }

    /// Decides which page to open, and sets up the script if there is one.
    fn choose_start_page(&mut self) -> Url {
        // The page test of the tabs, or its second half (`check_tabs.rs`).
        if (self.options.check_tabs || self.options.check_tabs_again) &&
            let Err(error) = self.start_tabs_check(self.options.check_tabs_again)
        {
            self.problem = Some(error);
            eprintln!(
                "preck-shell: {}",
                self.problem.as_deref().unwrap_or_default()
            );
            EXIT_CODE.store(1, Ordering::Relaxed);
        }
        // The page test of downloads (`check_downloads.rs`).
        if self.options.check_downloads &&
            let Err(error) = self.start_downloads_check()
        {
            self.problem = Some(error);
            eprintln!(
                "preck-shell: {}",
                self.problem.as_deref().unwrap_or_default()
            );
            EXIT_CODE.store(1, Ordering::Relaxed);
        }
        // The page test of the place in Settings (`check_place.rs`).
        if self.options.check_place &&
            let Err(error) = self.start_place_check()
        {
            self.problem = Some(error);
            eprintln!(
                "preck-shell: {}",
                self.problem.as_deref().unwrap_or_default()
            );
            EXIT_CODE.store(1, Ordering::Relaxed);
        }
        if self.options.check {
            match write_test_pages() {
                Ok((directory, one, two)) => {
                    self.script = Some(Script::check(
                        one.to_string(),
                        two.to_string(),
                        self.options.screenshot.clone(),
                    ));
                    self._pages = Some(directory);
                    let tab = self.tabs.active_mut();
                    tab.content = Content::Web;
                    tab.address = one.to_string();
                    return one;
                },
                Err(error) => {
                    self.problem = Some(format!("the test pages could not be written: {error}"));
                    eprintln!(
                        "preck-shell: {}",
                        self.problem.as_deref().unwrap_or_default()
                    );
                    EXIT_CODE.store(1, Ordering::Relaxed);
                },
            }
        }

        // The engine always has a page, and its own blank one stands behind the window's pages.
        // The window's pages ask it for nothing (`start_page::open`).
        let blank = Url::parse("about:blank").expect("a fixed address");
        if self.options.address.as_deref().is_some_and(|typed| {
            typed
                .trim()
                .eq_ignore_ascii_case(strings::settings::ADDRESS)
        }) {
            self.show_settings(OpenAt::Menu);
            if let Some(path) = self.options.screenshot.clone() &&
                self.script.is_none()
            {
                self.script = Some(Script::screenshot_only(path));
            }
            return blank;
        }
        // The address of the page of downloads, given at the start: the page is shown, with the
        // new tab page behind it. Nothing is asked of the engine (rule DL7).
        if self.options.address.as_deref().is_some_and(|typed| {
            typed
                .trim()
                .eq_ignore_ascii_case(strings::downloads::ADDRESS)
        }) {
            let tab = self.tabs.active_mut();
            tab.return_to = Content::Start(StartPage::NewTab);
            tab.content = Content::Downloads;
            tab.address = strings::downloads::ADDRESS.to_string();
            if let Some(path) = self.options.screenshot.clone() &&
                self.script.is_none()
            {
                self.script = Some(Script::screenshot_only(path));
            }
            return blank;
        }
        if self.options.address.as_deref().is_some_and(|typed| {
            typed
                .trim()
                .eq_ignore_ascii_case(strings::bookmarks::ADDRESS)
        }) {
            self.show_bookmarks(BookmarkOpenAt::Top);
            if let Some(path) = self.options.screenshot.clone() {
                self.script = Some(Script::screenshot_only(path));
            }
            return blank;
        }
        if self
            .options
            .address
            .as_deref()
            .is_some_and(|typed| typed.trim().eq_ignore_ascii_case(strings::history::ADDRESS))
        {
            self.show_history();
            if let Some(path) = self.options.screenshot.clone() {
                self.script = Some(Script::screenshot_only(path));
            }
            return blank;
        }
        // The tabs of last time, when the person asked for them (the setting `startup.open`): the
        // first is this window's first tab, the others are opened after it (rule TB11).
        if self.options.address.is_none() &&
            !self.options.welcome &&
            !self.options.check_start_pages &&
            settings_window::opens_last_tabs(&self.loaded.profile, &self.context) &&
            let Some(store) = &self.loaded.store
        {
            let mut last = store.last_tabs().into_iter();
            if let Some(first) = last.next() {
                self.options.address = Some(first);
                self.restore = last.collect();
            }
        }
        let Some(typed) = self.options.address.clone() else {
            let page = if self.options.welcome || self.options.check_start_pages {
                StartPage::Welcome
            } else {
                StartPage::NewTab
            };
            let opened = start_page::open(page);
            let tab = self.tabs.active_mut();
            tab.content = Content::Start(page);
            tab.address = opened.address;
            if self.options.check_start_pages {
                self.script = Some(Script::start_pages(self.options.screenshot.clone()));
            } else if let Some(path) = self.options.screenshot.clone() &&
                self.script.is_none()
            {
                self.script = Some(Script::screenshot_only(path));
            }
            return opened.load.unwrap_or(blank);
        };
        // The address of the report page, given at the start: a report about the browser (rule
        // NR1), with the new tab page behind it. Nothing is asked of the engine.
        if typed.trim().eq_ignore_ascii_case(REPORT_ADDRESS) {
            let facts = self.report_facts(report_rules::Kind::Browser);
            let tab = self.tabs.active_mut();
            tab.return_to = Content::Start(StartPage::NewTab);
            tab.content = Content::Report;
            tab.report = Some(ReportPage::new(facts));
            tab.address = REPORT_ADDRESS.to_owned();
            self.refresh_report_text();
            if let Some(path) = self.options.screenshot.clone() &&
                self.script.is_none()
            {
                self.script = Some(Script::screenshot_only(path));
            }
            return blank;
        }
        match parse_address(&typed) {
            Ok(url) => {
                let tab = self.tabs.active_mut();
                tab.content = Content::Web;
                tab.address = url.to_string();
                if let Some(path) = self.options.screenshot.clone() &&
                    self.script.is_none()
                {
                    let script = Script::screenshot_only(path);
                    self.script = Some(if self.options.after_notification {
                        script.after_notification()
                    } else {
                        script
                    });
                }
                url
            },
            Err(error) => {
                eprintln!("preck-shell: {typed:?}: {error}");
                if let AddressError::CannotOpen(_) = error {
                    // NM8: an address of a kind that the browser cannot open, given to a tab
                    // that had no page. The tab shows the new tab page, and the line says so.
                    let opened = start_page::open(StartPage::NewTab);
                    let tab = self.tabs.active_mut();
                    tab.content = Content::Start(StartPage::NewTab);
                    tab.address = opened.address;
                    self.notice.sent_to(typed);
                    if let Some(path) = self.options.screenshot.clone() &&
                        self.script.is_none()
                    {
                        self.script = Some(Script::screenshot_only(path));
                    }
                    return blank;
                }
                let tab = self.tabs.active_mut();
                tab.address = typed;
                tab.notice = Some(error.to_string());
                blank
            },
        }
    }

    fn title(&self) -> String {
        let tab = self.tabs.active();
        match tab.content {
            Content::Start(page) => strings::window_title(Some(&page.tab_label(strings::NO_TITLE))),
            Content::Settings => strings::window_title(Some(strings::settings::TITLE)),
            Content::Bookmarks => strings::window_title(Some(strings::bookmarks::TITLE)),
            Content::History => strings::window_title(Some(strings::history::TITLE)),
            // The heading of the report page is the tab's title (NA5).
            Content::Report | Content::Downloads => {
                strings::window_title(Some(&tab.label(strings::NO_TITLE)))
            },
            // A page of ours gives the tab its heading as its title (NA5).
            Content::Web => match self.ours() {
                Some(screen) => strings::window_title(Some(&screen.heading)),
                None => strings::window_title(tab.page.title.as_deref()),
            },
        }
    }

    /// The page of ours that stands in the place of the engine's page for a failed load, if the
    /// tab shows one: the engine's own page for it stays behind, hidden, as its blank page does
    /// behind the new tab page.
    fn ours(&self) -> Option<notice::Screen> {
        let tab = self.tabs.active();
        if tab.content == Content::Web {
            self.notice.screen(&tab.page)
        } else {
            None
        }
    }

    /// The host of the page on screen, for the line under the toolbar: the lines that were closed
    /// are remembered by it. A page of the window's own has none.
    fn line_host(&self) -> String {
        let tab = self.tabs.active();
        match tab.content {
            Content::Start(_) |
            Content::Settings |
            Content::Bookmarks |
            Content::History |
            Content::Report |
            Content::Downloads => String::new(),
            Content::Web => tab
                .page
                .url
                .as_deref()
                .and_then(line::host_of)
                .unwrap_or_default(),
        }
    }

    /// The address of the page on screen, which the site button speaks of. It is not what is
    /// typed in the address field: a person who is typing another address has not left the page.
    /// A page of the window's own has its own address.
    fn page_address(&self) -> String {
        let tab = self.tabs.active();
        match tab.content {
            Content::Start(_) |
            Content::Settings |
            Content::Bookmarks |
            Content::History |
            Content::Report |
            Content::Downloads => tab.address.clone(),
            Content::Web => tab
                .page
                .url
                .clone()
                .filter(|url| url != "about:blank")
                .unwrap_or_else(|| tab.address.clone()),
        }
    }

    /// What the panel over the page says, if it is shown.
    fn status_text(&self) -> Option<String> {
        let tab = self.tabs.active();
        if self.demo_panel {
            Some(strings::OVERLAY_DEMO.to_string())
        } else if let Some(problem) = &self.problem {
            Some(problem.clone())
        } else if self.panel_closed_by_page {
            Some(strings::PANEL_CLOSED_PAGE_CHANGED.to_string())
        } else if let Some(notice) = &tab.notice {
            Some(notice.clone())
        } else if let Some(said) = &self.downloads_said {
            Some(said.clone())
        } else if tab.content == Content::Web &&
            let Some(said) = self.load.said(&self.page_address())
        {
            // NG3: "Loading example.org" when a load starts and "Page loaded" when it ends.
            Some(said)
        } else {
            None
        }
    }

    /// What the window shows, as far as a screen reader is concerned. The window is drawn from
    /// this, and so is its accessibility tree, so that the two cannot disagree about it.
    fn access_state(&self) -> access::State {
        let tab = self.tabs.active();
        let ours = self.ours();
        let report = self.report_screen();
        let mut tabs: Vec<String> = self.tabs.iter().map(|tab| self.tab_name(tab)).collect();
        if let (Some(screen), Some(label)) = (&ours, tabs.get_mut(self.tabs.active_index())) {
            // The heading of a page of ours is the tab's title (NA5).
            label.clone_from(&screen.heading);
        }
        let mut state = access::State {
            title: self.title(),
            tabs,
            active_tab: self.tabs.active_index(),
            can_go_back: tab.page.can_go_back ||
                matches!(
                    tab.content,
                    Content::Report | Content::Downloads | Content::Settings
                ),
            can_go_forward: tab.page.can_go_forward,
            can_reload: self.engine.is_some() && tab.content == Content::Web,
            address: tab.address.clone(),
            caret: self.access.caret,
            site: self.site.button(&self.page_address()),
            panel: self.site_panel(),
            status: self.status_text(),
            settings: self.settings_for_tree(),
            bookmarks: self.bookmarks_for_tree(),
            history: self.history_for_tree(),
            star: self.star_state(),
            find: self.find.bar.facts(),
            zoom: self.zoom_indicator(),
            suggestions: self.suggestions.as_ref().map(|(rows, highlighted)| {
                access::SuggestionList {
                    rows: rows.iter().map(Suggested::name).collect(),
                    highlighted: *highlighted,
                }
            }),
            question: if self.shows_a_site() {
                self.permissions.question()
            } else {
                None
            },
            blocked: if self.shows_a_site() && self.permissions.question().is_none() {
                // A label that says something is blocked comes before the one that says that no
                // place is chosen (rule PI8 with LQ3).
                self.permissions.blocked_label().or_else(|| {
                    self.engine
                        .as_ref()
                        .is_some_and(Engine::told_no_place)
                        .then(|| strings::location::NO_PLACE_LABEL.to_owned())
                })
            } else {
                None
            },
            line: self.notice.row(&self.line_host()),
            notification: self.notifications.shown(),
            downloads: self.downloads_bar(),
            downloads_page: self.downloads_screen(),
            page_stops: match (&ours, &report) {
                (Some(screen), _) => screen.buttons.len(),
                (None, Some(screen)) => screen.stops.len(),
                (None, None) => match self.downloads_screen() {
                    Some(screen) => screen.stops().len(),
                    None => self.page_stops().len(),
                },
            },
            focus: Focus::default(),
            page_tree: self.access.page_tree.map(|id| access::PageTree {
                id,
                sent: self.access.page_sent,
                shown: tab.content == Content::Web && ours.is_none(),
            }),
            ours,
            report,
        };
        // The control that has the keyboard, or the one that took its place if it has gone.
        state.focus = self.focus.settled(&state);
        state
    }

    /// Gives the keyboard to a control, and says so to Iced's own field: it is given the keyboard
    /// when it is the address field, and is taken from it for any other control. The field's
    /// caret moves when it takes the keyboard (everything is selected), so it is looked at again
    /// afterwards.
    fn set_focus(&mut self, focus: Focus) -> Task<Message> {
        // Where the keyboard was before it went into the question comes back when the question
        // closes (rule PK7).
        if matches!(focus, Focus::Question(_)) && !matches!(self.focus, Focus::Question(_)) {
            self.question_from = self.access_state().focus;
        }
        self.focus = focus;
        // The suggestions close when the keyboard leaves the address field (rule G3).
        if focus != Focus::Address {
            self.suggestions = None;
        }
        let moved = self
            .report_focus_task(focus)
            .unwrap_or_else(|| focus_task(focus));
        if self.watched() {
            moved.chain(self.survey())
        } else {
            moved
        }
    }

    /// If the control that was meant to have the keyboard has gone (a button that was disabled
    /// while it had it), moves it to the one that took its place.
    fn settle_focus(&mut self) -> Option<Task<Message>> {
        let settled = self.access_state().focus;
        (settled != self.focus).then(|| self.set_focus(settled))
    }

    /// Presses the button of a command, if it can be pressed now.
    fn press(&mut self, command: Command) -> Task<Message> {
        if self.access_state().enabled(command) {
            self.run(command)
        } else {
            Task::none()
        }
    }

    /// Does what a key press asks, if it is one the window knows.
    fn key(&mut self, shortcut: Shortcut) -> Task<Message> {
        // The keys that the field of the find bar has for itself: Enter, Shift+Enter and Escape.
        if let Some(task) = self.find_key(shortcut) {
            return task;
        }
        // On the settings page, with the keyboard on it, the keys that move about it and press
        // are the page's (section 10.1 of its specification).
        if self.settings_has_the_keyboard() {
            // While a row waits for new keys no key does anything else (rule EK2): the keys
            // arrive as chords, which the page takes.
            if self
                .settings
                .as_ref()
                .is_some_and(SettingsPage::is_waiting_for_keys)
            {
                return if shortcut ==
                    (Shortcut {
                        ctrl: false,
                        alt: false,
                        shift: false,
                        key: Key::Escape,
                    }) {
                    self.settings_key(SettingsKey::Escape)
                } else {
                    Task::none()
                };
            }
            let key = match (shortcut.ctrl, shortcut.alt, shortcut.shift, shortcut.key) {
                (false, false, false, Key::Tab) => Some(SettingsKey::Tab),
                (false, false, true, Key::Tab) => Some(SettingsKey::ShiftTab),
                (false, false, false, Key::Space) => Some(SettingsKey::Space),
                (false, false, false, Key::Enter) => Some(SettingsKey::Enter),
                (false, false, false, Key::Escape) => Some(SettingsKey::Escape),
                _ => None,
            };
            if let Some(key) = key {
                return self.settings_key(key);
            }
        }
        // On the bookmarks page, with the keyboard on it, the keys that move about it and press
        // are the page's (rule BK5); Escape that the page does not use is the window's.
        if self.bookmarks_has_the_keyboard() {
            let key = match (shortcut.ctrl, shortcut.alt, shortcut.shift, shortcut.key) {
                (false, false, false, Key::Tab) => Some(BookmarkKey::Tab),
                (false, false, true, Key::Tab) => Some(BookmarkKey::ShiftTab),
                (false, false, false, Key::Space) => Some(BookmarkKey::Space),
                (false, false, false, Key::Enter) => Some(BookmarkKey::Enter),
                (false, false, false, Key::Escape) => Some(BookmarkKey::Escape),
                _ => None,
            };
            if let Some(key) = key &&
                let Some(task) = self.bookmarks_key(key)
            {
                return task;
            }
        }
        // The same on the history page (rule HI4).
        if self.history_has_the_keyboard() {
            let key = match (shortcut.ctrl, shortcut.alt, shortcut.shift, shortcut.key) {
                (false, false, false, Key::Tab) => Some(HistoryKey::Tab),
                (false, false, true, Key::Tab) => Some(HistoryKey::ShiftTab),
                (false, false, false, Key::Space) => Some(HistoryKey::Space),
                (false, false, false, Key::Enter) => Some(HistoryKey::Enter),
                (false, false, false, Key::Escape) => Some(HistoryKey::Escape),
                _ => None,
            };
            if let Some(key) = key &&
                let Some(task) = self.history_key(key)
            {
                return task;
            }
        }
        // The suggestions under the address field: Down and Up move the highlight, and Escape
        // closes them (section 7.1 of the address field's specification). Shift+Delete takes a
        // page of the history out of the list (rule HI7).
        if self.suggestions.is_some() && self.access_state().focus == Focus::Address {
            match (shortcut.ctrl, shortcut.alt, shortcut.shift, shortcut.key) {
                (false, false, false, Key::Down) => return self.move_suggestion(true),
                (false, false, false, Key::Up) => return self.move_suggestion(false),
                (false, false, true, Key::Delete) if self.forget_highlighted_suggestion() => {
                    return Task::none();
                },
                (false, false, false, Key::Escape) => {
                    self.suggestions = None;
                    return Task::none();
                },
                _ => {},
            }
        }
        // Arrow keys on the group of choices of the report page choose, as in any group.
        if let Some(task) = self.report_arrow(shortcut) {
            return task;
        }
        // A command whose keys the person changed answers to the new ones, and not to its own.
        let command = Command::for_shortcut(shortcut).filter(|command| {
            !settings_window::keys_left(&self.loaded.profile, *command, &shortcut.describe())
        });
        match command {
            None => Task::none(),
            // Enter belongs to the address field, which sends the command itself when it has the
            // keyboard. On a button it presses the button, and elsewhere it does nothing.
            Some(Command::GoToAddress) => match self.access_state().focus {
                Focus::Tab(index) => self.show_tab(index),
                Focus::Button(command) => self.press(command),
                Focus::Stop(index) => self.activate(index),
                Focus::Line(index) => self.line_press(index),
                Focus::Site => self.toggle_site_panel(),
                Focus::Star => self.bookmark_this_page(),
                Focus::Panel(control) => self.panel_press(control),
                Focus::Blocked => self.blocked_press(),
                Focus::Notification => self.close_notification(),
                Focus::Downloads => self.toggle_downloads(),
                Focus::Download(index) => self.downloads_panel_press(index),
                Focus::Question(QuestionStop::Answer(answer)) => self.answer_question(answer),
                _ => Task::none(),
            },
            Some(command) => self.run(command),
        }
    }

    /// Whether the window is being read, by an assistive tool (an adapter is attached) or by its
    /// own self-check, which reads the tree on every system.
    fn watched(&self) -> bool {
        self.access.attached || self.script.is_some()
    }

    /// What the window shows, as far as a survey is concerned: the same as the tree's, without
    /// the caret, which only a survey finds out.
    fn surveyable_state(&self) -> access::State {
        access::State {
            caret: None,
            ..self.access_state()
        }
    }

    /// Asks Iced where the parts of the window are, and where the address field's caret is. The
    /// answer comes back as [`Message::Surveyed`], and the tree is made again from it.
    fn survey(&mut self) -> Task<Message> {
        self.access.surveyed = Some(self.surveyable_state());
        let mut wanted = surveyed_parts(
            self.tabs.len(),
            self.site_panel().as_ref(),
            self.settings_items.len(),
        );
        wanted.extend(notice_view::wanted(&self.surveyable_state()));
        wanted.extend(self.find_parts(&self.surveyable_state()));
        wanted.extend(question_view::wanted(&self.surveyable_state()));
        wanted.extend(notification_view::wanted(&self.surveyable_state()));
        wanted.extend(report_view::wanted(&self.surveyable_state()));
        wanted.extend(download_view::wanted(&self.surveyable_state()));
        wanted.extend(bookmarks_view::wanted(
            &self.surveyable_state(),
            self.bookmarks_items.len(),
        ));
        wanted.extend(history_view::wanted(
            &self.surveyable_state(),
            self.history_items.len(),
        ));
        // The items of the bookmarks page that stand in the part that scrolls: those from the
        // list on. The same for the history page, which is the only one of the two that is
        // shown when it has items.
        let list_at = self
            .bookmarks_items
            .iter()
            .position(|item| item.kind == crate::bookmarks::describe::Kind::List);
        let history_list_at = self
            .history_items
            .iter()
            .position(|item| item.kind == crate::bookmarks::describe::Kind::List);
        widget::operate(Survey {
            wanted,
            found: Surveyed {
                of: Some(Box::new(self.surveyable_state())),
                ..Surveyed::default()
            },
            scrolled: self
                .settings_items
                .iter()
                .enumerate()
                .filter(|(_, item)| item.region == crate::settings::describe::Region::Main)
                .map(|(index, _)| index)
                .chain(list_at.map_or(0..0, |at| at..self.bookmarks_items.len()))
                .chain(history_list_at.map_or(0..0, |at| at..self.history_items.len()))
                .collect(),
            scroll: 0.0,
            tab_scroll: 0.0,
        })
        .map(Message::Surveyed)
    }

    /// Looks for the parts again, if the window shows something other than it did last time.
    fn survey_if_changed(&mut self) -> Option<Task<Message>> {
        if !self.watched() || self.access.surveyed.as_ref() == Some(&self.surveyable_state()) {
            return None;
        }
        self.access.survey_retries = 0;
        Some(self.survey())
    }

    /// A look at the window that was made before Iced had drawn the page of settings as it now
    /// is does not find every item of it. The look is made again a moment later, a few times at
    /// most, so that the tree has a place for every item (and says so, if it still has not).
    fn look_again_if_items_are_missing(&mut self) -> Task<Message> {
        const LIMIT: u8 = 30;
        if self.tabs.active().content != Content::Settings || self.settings.is_none() {
            return Task::none();
        }
        let wanted = self
            .settings_items
            .iter()
            .filter(|item| settings_view::drawn(item))
            .count();
        let found = self
            .access
            .parts
            .keys()
            .filter(|part| matches!(part, Part::Settings(_)))
            .count();
        if found >= wanted {
            self.access.survey_retries = 0;
            return Task::none();
        }
        if self.access.survey_retries >= LIMIT {
            if self.access.survey_retries == LIMIT {
                self.access.survey_retries += 1;
                eprintln!(
                    "preck-shell: the window found the place of {found} of {wanted} items of the \
                     settings page"
                );
            }
            return Task::none();
        }
        if self.access.survey_retries == 0 {
            eprintln!(
                "preck-shell: the look at the window found the place of {found} of {wanted} items \
                 of the settings page; it is made again"
            );
        }
        self.access.survey_retries += 1;
        let (send, wait) = iced::futures::channel::oneshot::channel::<()>();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            let _ = send.send(());
        });
        Task::perform(
            async move {
                let _ = wait.await;
            },
            |()| Message::Input,
        )
    }

    /// Makes the tree from what the window shows and where it is, and hands it to the adapter,
    /// unless the adapter has it already. With `again`, it is handed over in any case. The
    /// self-check has no adapter on most systems, and reads what the adapter would be given.
    fn publish_tree(&mut self, again: bool) {
        if !self.access.attached && self.script.is_none() {
            return;
        }
        let state = self.access_state();
        // The places of the settings page's items are those of the items of the last survey, and
        // are numbered by their place in the list: after the list has changed and before the
        // window has been looked at again, they would be those of other items.
        let mut parts = self.access.parts.clone();
        if self.access.answered.as_deref() != Some(&self.surveyable_state()) {
            parts.retain(|part, _| !matches!(part, Part::Settings(_)));
        }
        let layout = Layout {
            scale: f64::from(self.pixel_scale()),
            parts,
        };
        if !again && self.access.published.as_ref() == Some(&(state.clone(), layout.clone())) {
            return;
        }
        let update = access::build(&state, &layout);
        self.access.published = Some((state, layout));
        if self.script.is_some() {
            match &mut self.access.reader {
                Some(reader) => reader.apply(update.clone()),
                None => self.access.reader = Some(Reader::new(update.clone())),
            }
        }
        if !self.access.attached {
            return;
        }
        let handed_over = bridge::publish(vec![update]);
        if self.access.handed_over != Some(handed_over) {
            eprintln!("preck-shell: the window's tree was handed to the adapter: {handed_over:?}");
            self.access.handed_over = Some(handed_over);
        }
    }

    /// An assistive tool has asked for the window's tree: the engine is asked to build the tree
    /// of the page too, which it does not do until now, and the window's tree is made again with
    /// the node the page's hangs from. Nothing of the page is handed over before that node is.
    fn start_page_tree(&mut self) {
        if self.access.page_tree.is_none() &&
            let Some(engine) = &self.engine
        {
            self.access.page_tree = engine.start_page_tree();
            match self.access.page_tree {
                Some(_) => eprintln!("preck-shell: the engine is asked to build the page's tree"),
                None => eprintln!("preck-shell: the engine would not build the page's tree"),
            }
        }
    }

    /// Hands over what the engine has sent of the page's tree since the last time, in order. The
    /// window's own tree follows when this changes it (the keyboard may now be on the page).
    fn forward_page_updates(&mut self) {
        let Some(updates) = self.engine.as_ref().map(Engine::take_tree_updates) else {
            return;
        };
        if updates.is_empty() {
            return;
        }
        let Some(id) = self.access.page_tree else {
            return;
        };
        if let Some(reader) = &mut self.access.reader {
            for update in &updates {
                reader.apply(update.clone());
            }
        }
        let first = updates.iter().any(|update| update.tree_id == id);
        self.access.page_updates += updates.len() as u64;
        // The node that the tree hangs from comes first, whatever changed it.
        self.publish_tree(false);
        if self.access.attached {
            bridge::publish_page(updates);
        }
        if first && !self.access.page_sent {
            self.access.page_sent = true;
            eprintln!(
                "preck-shell: the page's tree was handed to the adapter ({} updates so far)",
                self.access.page_updates
            );
        }
        self.publish_tree(false);
    }

    /// Does what an assistive tool asked of a node of the page's tree: the request goes to the
    /// engine, which knows the node (press it, give it the keyboard). When it is the keyboard
    /// that was asked for, the window's own idea of where the keyboard is follows: it is on the
    /// page, and the window's tree says so (issue #119).
    fn page_action(&mut self, request: ActionRequest) -> Task<Message> {
        let Some(engine) = &self.engine else {
            return Task::none();
        };
        if self.access.page_tree.is_none() {
            return Task::none();
        }
        eprintln!(
            "preck-shell: an assistive tool asked the page for {:?}",
            request.action
        );
        let keyboard = request.action == AccessAction::Focus;
        engine.forward_page_action(request);
        if keyboard {
            self.set_focus(Focus::Page)
        } else {
            Task::none()
        }
    }

    /// Does what an assistive tool asked for: pressing a button, putting the keyboard on a
    /// control, and, in the address field, putting in a new text or moving the caret.
    fn access_action(&mut self, request: ActionRequest) -> Task<Message> {
        if request.target_tree != TreeId::ROOT {
            return self.page_action(request);
        }
        if matches!(request.action, AccessAction::Click | AccessAction::Focus) &&
            self.settings.is_some() &&
            access::settings_item_of(request.target_node).is_some()
        {
            return self.settings_node_action(&request);
        }
        if matches!(request.action, AccessAction::Click | AccessAction::Focus) &&
            self.tabs.active().content == Content::Bookmarks &&
            access::bookmarks_item_of(request.target_node).is_some()
        {
            return self.bookmarks_node_action(&request);
        }
        if matches!(request.action, AccessAction::Click | AccessAction::Focus) &&
            self.tabs.active().content == Content::History &&
            access::history_item_of(request.target_node).is_some()
        {
            return self.history_node_action(&request);
        }
        match request.action {
            AccessAction::Click if request.target_node == access::STAR => {
                eprintln!("preck-shell: an assistive tool pressed the star");
                self.bookmark_this_page()
            },
            AccessAction::Click if access::suggestion_of(request.target_node).is_some() => {
                match access::suggestion_of(request.target_node) {
                    Some(index) => self.open_suggestion(index),
                    None => Task::none(),
                }
            },
            // The three answers and the label after a blocked request, as an assistive tool
            // presses them (section 12 of the specification).
            AccessAction::Click if access::answer_of(request.target_node).is_some() => {
                match access::answer_of(request.target_node) {
                    Some(answer) => {
                        eprintln!("preck-shell: an assistive tool pressed the answer {answer:?}");
                        self.answer_question(answer)
                    },
                    None => Task::none(),
                }
            },
            AccessAction::Click if request.target_node == access::BLOCKED => {
                eprintln!(
                    "preck-shell: an assistive tool pressed the label after a blocked request"
                );
                self.blocked_press()
            },
            // The downloads button, and the buttons of its panel and of its page: what a press does
            // is what the pointer and the keyboard do (rules DL5 to DL8).
            AccessAction::Click | AccessAction::Expand | AccessAction::Collapse
                if request.target_node == access::DOWNLOADS_BUTTON =>
            {
                let open = self.downloads_open;
                match request.action {
                    AccessAction::Expand if open => Task::none(),
                    AccessAction::Collapse if !open => Task::none(),
                    _ => {
                        eprintln!("preck-shell: an assistive tool pressed the downloads button");
                        self.handle(Message::DownloadsButton)
                    },
                }
            },
            AccessAction::Click
                if access::download_panel_stop_of(request.target_node).is_some() =>
            {
                let index = access::download_panel_stop_of(request.target_node).unwrap_or_default();
                eprintln!(
                    "preck-shell: an assistive tool pressed button {index} of the downloads panel"
                );
                self.handle(Message::DownloadsPanelPressed(index))
            },
            AccessAction::Click
                if self.tabs.active().content == Content::Downloads &&
                    access::ours_button_of(request.target_node).is_some() =>
            {
                let index = access::ours_button_of(request.target_node).unwrap_or_default();
                eprintln!(
                    "preck-shell: an assistive tool pressed button {index} of the downloads page"
                );
                self.handle(Message::DownloadsPagePressed(index))
            },
            AccessAction::Click if request.target_node == access::NOTIFICATION_CLOSE => {
                eprintln!("preck-shell: an assistive tool pressed Close on a notification");
                self.close_notification()
            },
            AccessAction::Click if request.target_node == access::SITE_BUTTON => {
                eprintln!("preck-shell: an assistive tool pressed the site button");
                self.toggle_site_panel()
            },
            // The button keeps a state (its panel is open or not), so UI Automation gives it
            // Expand and Collapse and no Invoke: a request that the panel be in the state it is
            // in already does nothing.
            AccessAction::Expand | AccessAction::Collapse
                if request.target_node == access::SITE_BUTTON =>
            {
                let wanted = request.action == AccessAction::Expand;
                if wanted == self.site.is_open() {
                    return Task::none();
                }
                eprintln!(
                    "preck-shell: an assistive tool {} the site panel",
                    if wanted { "opened" } else { "closed" }
                );
                self.toggle_site_panel()
            },
            // A row of the list of what was blocked opens and closes its addresses the same way.
            AccessAction::Expand | AccessAction::Collapse
                if access::control_of(request.target_node).is_some() =>
            {
                let Some(control) = access::control_of(request.target_node) else {
                    return Task::none();
                };
                let wanted = request.action == AccessAction::Expand;
                if self.panel_row_expanded(control) == Some(wanted) {
                    return Task::none();
                }
                self.panel_press(control)
            },
            AccessAction::Click
                if self.site.is_open() && access::control_of(request.target_node).is_some() =>
            {
                let control = access::control_of(request.target_node);
                match control {
                    Some(control)
                        if self
                            .access_state()
                            .panel
                            .is_some_and(|panel| panel.controls().contains(&control)) =>
                    {
                        eprintln!(
                            "preck-shell: an assistive tool pressed {:?} of the panel",
                            control.id()
                        );
                        self.panel_press(control)
                    },
                    _ => Task::none(),
                }
            },
            AccessAction::Click if access::line_button_of(request.target_node).is_some() => {
                let Some(index) = access::line_button_of(request.target_node) else {
                    return Task::none();
                };
                eprintln!("preck-shell: an assistive tool pressed button {index} of the line");
                self.line_press(index)
            },
            // The controls of the report page. A choice of "What goes wrong?" is a node of its
            // own; every other control is a stop of the page, numbered as the keyboard numbers
            // them. Pressing one does what the keyboard and the pointer do.
            AccessAction::Click
                if self.tabs.active().content == Content::Report &&
                    access::report_radio_of(request.target_node).is_some() =>
            {
                let at = access::report_radio_of(request.target_node).unwrap_or_default();
                let kind = self.tabs.active().report.as_ref().map(ReportPage::kind);
                let problem = kind.and_then(|kind| Problem::of(kind).get(at).copied());
                match problem {
                    Some(problem) => {
                        eprintln!("preck-shell: an assistive tool chose {problem:?} on the report");
                        self.handle(Message::ReportChoose(problem))
                    },
                    None => Task::none(),
                }
            },
            AccessAction::SetValue
                if self.tabs.active().content == Content::Report &&
                    access::ours_button_of(request.target_node)
                        .and_then(|index| self.report_stop_at(index)) ==
                        Some(ReportStop::Describe) =>
            {
                match request.data {
                    Some(ActionData::Value(value)) => {
                        eprintln!(
                            "preck-shell: an assistive tool wrote {} characters in the report's \
                             description",
                            value.chars().count()
                        );
                        self.handle(Message::ReportDescribe(value.to_string()))
                    },
                    _ => Task::none(),
                }
            },
            AccessAction::Click | AccessAction::Expand | AccessAction::Collapse
                if self.tabs.active().content == Content::Report &&
                    access::ours_button_of(request.target_node).is_some() =>
            {
                let Some(index) = access::ours_button_of(request.target_node) else {
                    return Task::none();
                };
                if request.action != AccessAction::Click {
                    return Task::none();
                }
                eprintln!("preck-shell: an assistive tool pressed stop {index} of the report");
                self.handle(Message::ReportPressed(index))
            },
            // The buttons of a page of ours: "Details" and "More" keep a state, so that
            // UI Automation gives them Expand and Collapse as well as Invoke.
            AccessAction::Click | AccessAction::Expand | AccessAction::Collapse
                if access::ours_button_of(request.target_node).is_some() =>
            {
                let Some(index) = access::ours_button_of(request.target_node) else {
                    return Task::none();
                };
                let Some(screen) = self.ours() else {
                    return Task::none();
                };
                let toggle = screen
                    .buttons
                    .get(index)
                    .is_some_and(notice::Action::is_toggle);
                match request.action {
                    AccessAction::Click => {},
                    // A request that the page be in the state it is in already does nothing.
                    _ if !toggle || (request.action == AccessAction::Expand) == screen.open => {
                        return Task::none();
                    },
                    _ => {},
                }
                eprintln!("preck-shell: an assistive tool pressed button {index} of the page");
                self.notice_press(index)
            },
            AccessAction::Click
                if matches!(
                    access::focus_of(request.target_node, self.tabs.len()),
                    Some(Focus::Tab(_))
                ) =>
            {
                // A tab is chosen, as a screen reader's user chooses it (rule TB6).
                match access::focus_of(request.target_node, self.tabs.len()) {
                    Some(Focus::Tab(index)) => {
                        eprintln!("preck-shell: an assistive tool chose tab {}", index + 1);
                        self.show_tab(index)
                    },
                    _ => Task::none(),
                }
            },
            AccessAction::Click => match access::command_of(request.target_node) {
                Some(command) if self.access_state().enabled(command) => {
                    eprintln!(
                        "preck-shell: an assistive tool pressed {:?}",
                        command.name()
                    );
                    self.run(command)
                },
                _ => Task::none(),
            },
            AccessAction::Focus => {
                let state = self.access_state();
                match access::focus_of(request.target_node, state.tabs.len()) {
                    // A control that Tab would skip (a disabled button) cannot be given the
                    // keyboard from outside either.
                    Some(focus)
                        if Focus::order(&state).contains(&focus) ||
                            (matches!(focus, Focus::Question(_)) &&
                                state.question.is_some()) =>
                    {
                        eprintln!("preck-shell: an assistive tool moved the keyboard to {focus:?}");
                        self.set_focus(focus)
                    },
                    _ => Task::none(),
                }
            },
            AccessAction::SetValue if request.target_node == access::ADDRESS => {
                match request.data {
                    Some(ActionData::Value(value)) => self.set_address_from_outside(&value),
                    _ => Task::none(),
                }
            },
            AccessAction::SetTextSelection if request.target_node == access::ADDRESS => {
                match request.data {
                    Some(ActionData::SetTextSelection(selection)) => {
                        self.select_from_outside(selection)
                    },
                    _ => Task::none(),
                }
            },
            _ => Task::none(),
        }
    }

    /// Puts a whole new text in the address field, as a person does by selecting everything and
    /// typing: the text is the person's to send with Enter (nothing is loaded), the caret is at
    /// its end, and a line break, which a single line cannot hold, is left out.
    fn set_address_from_outside(&mut self, value: &str) -> Task<Message> {
        let value = field::one_line(value);
        eprintln!(
            "preck-shell: an assistive tool put a text of {} characters in the address field",
            field::length(&value)
        );
        let tab = self.tabs.active_mut();
        tab.address = value;
        tab.address_edited = true;
        tab.notice = None;
        operation::move_cursor_to_end(ADDRESS_ID).chain(self.survey())
    }

    /// Moves the caret of the address field, or selects part of its text, where an assistive
    /// tool asked, and gives the field the keyboard, which it needs to show a caret. Iced puts the
    /// caret at the end of the text when a field takes the keyboard, so the keyboard comes first
    /// and the caret after it.
    fn select_from_outside(&mut self, selection: TextSelection) -> Task<Message> {
        let length = field::length(&self.tabs.active().address);
        let Some(caret) = access::caret_asked(selection, length) else {
            return Task::none();
        };
        eprintln!(
            "preck-shell: an assistive tool moved the caret of the address field to {}..{}",
            caret.anchor, caret.focus
        );
        let keyboard = if self.focus == Focus::Address {
            Task::none()
        } else {
            self.focus = Focus::Address;
            operation::focus(ADDRESS_ID)
        };
        keyboard
            .chain(widget::operate(Select { caret }))
            .chain(self.survey())
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut subscriptions = vec![
            Subscription::run(wake_messages),
            window::events().filter_map(|(_, event)| match event {
                window::Event::Rescaled(scale) => Some(Message::Scale(scale)),
                _ => None,
            }),
        ];
        subscriptions.push(event::listen_with(shortcut_of));
        subscriptions.push(event::listen_with(chord_of));
        subscriptions.push(event::listen_with(settings_input_of));
        subscriptions.push(event::listen_with(left_press));
        subscriptions.push(event::listen_with(input_seen));
        subscriptions.push(event::listen_with(page_key_of));
        subscriptions.push(event::listen_with(page_ime_of));
        subscriptions.push(event::listen_with(ctrl_of));
        subscriptions.push(window::open_events().map(Message::Opened));
        if self.drag.is_some() {
            // The button may be let go anywhere: the drag of a tab ends where it is.
            subscriptions.push(event::listen_with(left_release));
        }
        if self.load != Load::Idle {
            subscriptions.push(Subscription::run(load_steps));
        }
        subscriptions.push(Subscription::run(bridge::events).map(Message::Platform));
        subscriptions.push(system::theme_changes().map(Message::SystemMode));
        #[cfg(windows)]
        subscriptions.push(Subscription::run(appearance::changes).map(Message::SystemContrast));
        if self.script.is_some() {
            // The script is looked at once for every picture the window draws, which also gives
            // the time-out something to count with.
            subscriptions.push(window::frames().map(|_| Message::Tick));
        }
        Subscription::batch(subscriptions)
    }

    /// Makes the picture of the button's shape again if what it is made from has changed: the
    /// shape, the scale of the window, or the colours.
    fn refresh_shape(&mut self) {
        let shape = self.site.button(&self.page_address()).shape;
        let key = site_view::shape_key(self.paint, shape, self.scale);
        if self.shape.as_ref().map(|(cached, _)| cached) != Some(&key) {
            self.shape = Some((key, site_view::shape_handle(key)));
        }
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        let task = self.handle(message);
        // The engine is told when the page gains or loses the keyboard, so that a field of the
        // page shows its caret only while the person can type into it.
        self.tell_page_about_the_keyboard();
        // The tabs that are open are written for the next start, if they changed (rule TB11).
        self.remember_tabs();
        // The connection of a page of ours is the one of a page that could not be loaded.
        self.site.set_failed(self.ours().is_some());
        self.refresh_shape();
        self.refresh_star();
        self.refresh_bookmarks();
        self.refresh_history();
        // What the page answered to the find bar, and the zoom that each page has (`app/find.rs`,
        // `app/zoom.rs`).
        self.find_follow();
        self.zoom_follow();
        // A control that had the keyboard may have gone (a button that was disabled).
        let task = match self.settle_focus() {
            Some(moved) => Task::batch([task, moved]),
            None => task,
        };
        // Whatever the message did, the window may now show something else. If it does, its
        // parts are looked for again, and the tree is made again from what is found.
        match self.survey_if_changed() {
            Some(survey) => Task::batch([task, survey]),
            None => task,
        }
    }

    fn handle(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Wake => {
                // Cleared first: a wake-up that arrives while the engine works starts another round.
                WAKE_PENDING.store(false, Ordering::SeqCst);
                self.pump()
            },
            Message::LoadStep => {
                self.load_phase = loading::advance(self.load_phase);
                if self.load == Load::Loaded &&
                    self.loaded_at.is_some_and(|at| at.elapsed() > LOADED_SHOWN)
                {
                    self.load = Load::Idle;
                    self.loaded_at = None;
                }
                Task::none()
            },
            Message::Tick => {
                self.redraws += 1;
                self.pump()
            },
            Message::AddressEdited(typed) => {
                // The suggestions follow the text typed or pasted (rule G3): nothing when it is
                // empty, and no empty box when nothing matches.
                let rows = address_suggest::suggest(
                    &self.bookmarks.bookmarks,
                    &self.history.history,
                    &typed,
                    history::now(),
                );
                self.suggestions = (!rows.is_empty()).then_some((rows, None));
                let tab = self.tabs.active_mut();
                tab.address = typed;
                tab.address_edited = true;
                tab.notice = None;
                Task::none()
            },
            Message::Command(command) => self.run(command),
            Message::StarPressed => {
                self.site.close_panel();
                let moved = self.set_focus(Focus::Star);
                Task::batch([moved, self.bookmark_this_page()])
            },
            Message::BookmarksAct(stop) => self.bookmarks_act(stop),
            Message::HistoryAct(stop) => self.history_act(stop),
            Message::SuggestionPressed(index) => self.open_suggestion(index),
            Message::SettingsAct(act) => self.settings_act(act),
            Message::SettingsInput(input) => self.settings_input(input),
            Message::Chord(chord) => self.chord(chord),
            Message::TabsMoved(point) => self.tabs_moved(point),
            Message::TabsPressed => self.tabs_pressed(),
            Message::TabsMiddle => self.tabs_middle(),
            Message::PointerReleased => {
                self.drag = None;
                Task::none()
            },
            Message::TabsScrolled(offset) => {
                self.tab_scroll = offset;
                Task::none()
            },
            Message::CloseTab(index) => self.close_tab(index),
            Message::FindEdited(text) => self.find_edited(text),
            Message::FindFocused(focused) => {
                self.find_focused(focused);
                Task::none()
            },
            Message::CtrlHeld(held) => {
                self.zoom.hold_ctrl(held);
                Task::none()
            },
            Message::Pressed(command) => {
                // A click puts the keyboard on the button, and presses it. A click on another
                // control closes the panel without taking the keyboard back to its own button
                // (rule SK3).
                self.site.close_panel();
                let moved = self.set_focus(Focus::Button(command));
                Task::batch([moved, self.run(command)])
            },
            Message::SiteButton => self.toggle_site_panel(),
            Message::DownloadsButton => self.toggle_downloads(),
            Message::DownloadsPanelPressed(index) => self.downloads_panel_press(index),
            Message::DownloadsPagePressed(index) => {
                let moved = self.set_focus(Focus::Stop(index));
                Task::batch([moved, self.downloads_page_press(index)])
            },
            Message::CloseDownloads => self.close_downloads_panel(),
            Message::QuestionAnswer(answer) => self.answer_question(answer),
            Message::QuestionLabel => self.set_focus(Focus::Question(QuestionStop::Sentence)),
            Message::BlockedLabel => self.blocked_press(),
            Message::NotificationClose => {
                self.site.close_panel();
                self.close_notification()
            },
            Message::PanelPressed(control) => self.panel_press(control),
            Message::ClosePanel => {
                // A click outside the panel closes it and does nothing else (section 9.3).
                self.site.close_panel();
                self.set_focus(Focus::Site)
            },
            Message::Key(shortcut) => {
                self.panel_closed_by_page = false;
                self.downloads_said = None;
                self.key(shortcut)
            },
            Message::PageKey(event) => {
                self.page_key(&event);
                Task::none()
            },
            Message::PageIme(event) => {
                self.page_ime(&event);
                Task::none()
            },
            Message::OutsideQuestion => self.press_outside_question(),
            Message::MousePressed => {
                self.panel_closed_by_page = false;
                // A click takes the keyboard from a stop of the window's own page, as it does
                // from a button.
                if matches!(self.focus, Focus::Stop(_)) &&
                    self.ours().is_none() &&
                    self.tabs.active().content != Content::Report
                {
                    self.focus = Focus::Page;
                }
                let address = operation::is_focused(ADDRESS_ID).map(Message::AddressFocused);
                // The find bar's field is Iced's own as well: a click on it gives it the keyboard.
                let address = Task::batch([address, self.find_probe()]);
                // The description is Iced's own field too: a click on it gives it the keyboard.
                if self.tabs.active().content == Content::Report {
                    Task::batch([
                        address,
                        operation::is_focused(report_view::describe_id())
                            .map(Message::DescribeFocused),
                    ])
                } else {
                    address
                }
            },
            Message::AddressFocused(focused) => {
                // Iced's field takes the keyboard from a click on itself, and gives it up on a
                // click anywhere else. The window's own idea of it follows. A click on a button
                // or on the page says so itself, and comes to the same.
                if focused {
                    // The field took the keyboard from a click on itself: the panel is closed,
                    // and the keyboard is not taken back to the site button (rule SK3).
                    self.site.close_panel();
                    self.focus = Focus::Address;
                } else if self.focus == Focus::Address {
                    self.focus = Focus::Page;
                    self.suggestions = None;
                }
                Task::none()
            },
            Message::Choose(choice) => {
                self.choices.toggle(choice);
                Task::none()
            },
            Message::Proceed => self.proceed(),
            Message::OpenSite(index) => self.open_site(index),
            Message::NoticePressed(index) => {
                // A click on a button of a page of ours puts the keyboard on it and presses it.
                self.site.close_panel();
                let moved = self.set_focus(Focus::Stop(index));
                Task::batch([moved, self.notice_press(index)])
            },
            Message::LinePressed(index) => {
                self.site.close_panel();
                let moved = self.set_focus(Focus::Line(index));
                Task::batch([moved, self.line_press(index)])
            },
            Message::ReportChoose(problem) => {
                if let Some(report) = self.tabs.active_mut().report.as_mut() {
                    report.choose(problem);
                }
                self.refresh_report_text();
                self.set_focus(Focus::Stop(0))
            },
            Message::ReportTick(tick) => {
                if let Some(report) = self.tabs.active_mut().report.as_mut() {
                    report.toggle(tick);
                }
                self.refresh_report_text();
                match self.report_stop_index(ReportStop::Tick(tick)) {
                    Some(index) => self.set_focus(Focus::Stop(index)),
                    None => Task::none(),
                }
            },
            Message::ReportDescribe(written) => {
                if let Some(report) = self.tabs.active_mut().report.as_mut() {
                    report.describe(&written);
                }
                self.refresh_report_text();
                // Whatever is typed in the field, the field has the keyboard.
                if let Some(index) = self.report_stop_index(ReportStop::Describe) {
                    self.focus = Focus::Stop(index);
                }
                Task::none()
            },
            Message::ReportEdit(action) => {
                // The report can be read and selected, and not written in (NR5): a change is
                // dropped, and the text is what the page says it is.
                if !action.is_edit() {
                    if matches!(action, text_editor::Action::Click(_)) &&
                        let Some(index) = self.report_stop_index(ReportStop::Text)
                    {
                        self.focus = Focus::Stop(index);
                    }
                    self.report_text.perform(action);
                }
                Task::none()
            },
            Message::ReportPressed(index) => {
                self.site.close_panel();
                let moved = self.set_focus(Focus::Stop(index));
                Task::batch([moved, self.report_press(index)])
            },
            Message::DescribeFocused(focused) => {
                let describe = self.report_stop_index(ReportStop::Describe);
                if focused {
                    if let Some(index) = describe {
                        self.focus = Focus::Stop(index);
                    }
                } else if let Some(index) = describe &&
                    self.focus == Focus::Stop(index)
                {
                    self.focus = Focus::Page;
                }
                Task::none()
            },
            Message::Page(event) => {
                let resized = matches!(event, PageEvent::Resized(_));
                let task = self.page_event(event);
                // The page area changing size means the whole window has: look at it again.
                if resized && self.access.attached {
                    Task::batch([task, self.survey()])
                } else {
                    task
                }
            },
            Message::Scale(scale) => {
                if scale > 0.0 {
                    self.scale = scale;
                    self.apply_size();
                    self.publish_tree(false);
                }
                Task::none()
            },
            Message::Screenshot(screenshot) => {
                if let Some(bench) = self.bench.take() {
                    return self.bench_round(bench, Some(&screenshot));
                }
                let result = match self.screenshot_path.take() {
                    Some(path) => save_screenshot(&path, &screenshot),
                    None => Err("a screenshot arrived that nobody asked for".to_string()),
                };
                let Some(script) = self.script.as_mut() else {
                    return Task::none();
                };
                let action = script.screenshot_taken(result);
                match action {
                    Some(action) => self.perform(action),
                    None => Task::none(),
                }
            },
            Message::Opened(id) => {
                self.access.window = Some(id);
                window::run(id, |window| bridge::install(window)).map(Message::AccessAttached)
            },
            Message::AccessAttached(result) => {
                let attached = match result {
                    Ok(attached) => attached,
                    Err(error) => {
                        eprintln!("preck-shell: no screen reader can read the window: {error}");
                        false
                    },
                };
                self.access.attached = attached;
                if attached {
                    eprintln!("preck-shell: AccessKit's adapter is attached to the window");
                }
                // The window was opened hidden for the adapter's sake. Show it now.
                let show = match self.access.window {
                    Some(id) if bridge::HIDE_UNTIL_INSTALLED => {
                        window::set_mode(id, window::Mode::Windowed)
                    },
                    _ => Task::none(),
                };
                if !attached {
                    return show;
                }
                // The tree is there before anything asks for it, with no places in it yet.
                self.publish_tree(true);
                Task::batch([show, self.survey()])
            },
            Message::Surveyed(surveyed) => {
                self.access.parts = surveyed.parts;
                self.access.answered = surveyed.of;
                self.access.caret = surveyed.caret;
                self.publish_tree(false);
                self.look_again_if_items_are_missing()
            },
            Message::Input => {
                if self.watched() {
                    self.survey()
                } else {
                    Task::none()
                }
            },
            Message::Platform(FromPlatform::Activated) => {
                eprintln!("preck-shell: an assistive tool asked for the window's tree");
                // Only now does the engine build the tree of the page (issue #119), and the
                // window's tree is made again with the node that it hangs from, before
                // anything of the page is handed over.
                self.start_page_tree();
                self.publish_tree(true);
                self.forward_page_updates();
                self.survey()
            },
            Message::Platform(FromPlatform::Action(request)) => self.access_action(request),
            Message::SystemMode(mode) => {
                self.system.dark = mode == theme::Mode::Dark;
                self.restyle();
                Task::none()
            },
            Message::SystemContrast(contrast) => {
                self.system.contrast = contrast;
                self.restyle();
                Task::none()
            },
        }
    }

    /// Draws in the colours that `--colours` and the system now call for.
    fn restyle(&mut self) {
        let variant = look::variant(self.options.colours, &self.system);
        self.paint = Paint::new(look::Colours::new(variant, &self.system));
    }

    fn view(&self) -> Element<'_, Message> {
        let tab = self.tabs.active();
        let paint = self.paint;
        // The same state the accessibility tree is made from, so that what is drawn and what is
        // described are the same thing.
        let state = self.access_state();

        // The row of tabs. It is its own part of the layout, so that moving it into the title bar
        // later is a change to this one row.
        let focus = state.focus;
        // While a question is open, a press anywhere in the toolbar closes it (rule PK9). The
        // widgets are the same with or without the question, so that the address field keeps its
        // state when the question appears.
        let outside = state.question.is_some().then_some(Message::OutsideQuestion);
        let shape_key = site_view::shape_key(paint, state.site.shape, self.scale);
        let tab_row = watch(
            tab_view::tab_row(
                paint,
                &tab_view::Tabs {
                    labels: &state.tabs,
                    shown: state.active_tab,
                    keyboard: match focus {
                        Focus::Tab(index) => Some(index),
                        _ => None,
                    },
                    button_keyboard: focus == Focus::Button(Command::NewTab),
                },
                &self.tab_geometry(),
                &tab_view::Handlers {
                    moved: Message::TabsMoved,
                    pressed: Message::TabsPressed,
                    middle: Message::TabsMiddle,
                    close: Message::CloseTab,
                    scrolled: Message::TabsScrolled,
                    open: Message::Pressed(Command::NewTab),
                },
            ),
            outside.clone(),
        );

        let toolbar = row![
            watch(
                command_button(
                    paint,
                    Command::Back,
                    state.enabled(Command::Back),
                    focus == Focus::Button(Command::Back)
                ),
                outside.clone()
            ),
            watch(
                command_button(
                    paint,
                    Command::Forward,
                    state.enabled(Command::Forward),
                    focus == Focus::Button(Command::Forward)
                ),
                outside.clone()
            ),
            watch(
                command_button(
                    paint,
                    Command::Reload,
                    state.enabled(Command::Reload),
                    focus == Focus::Button(Command::Reload)
                ),
                outside.clone()
            ),
            {
                // The site button, and beside it the question in a few words while one is open
                // (rule PQ5), or the label after a blocked request (rule PA6).
                let mut group = row![site_view::site_button(
                    paint,
                    &state.site,
                    match &self.shape {
                        Some((cached, handle)) if *cached == shape_key => handle.clone(),
                        _ => site_view::shape_handle(shape_key),
                    },
                    focus == Focus::Site,
                    Message::SiteButton,
                )]
                .spacing(look::GAP)
                .align_y(iced::Center);
                if let Some(question) = &state.question {
                    group = group.push(question_view::label(
                        paint,
                        question.label,
                        false,
                        question_view::QUESTION_LABEL_ID,
                        Message::QuestionLabel,
                    ));
                } else if let Some(blocked) = &state.blocked {
                    group = group.push(question_view::label(
                        paint,
                        blocked,
                        focus == Focus::Blocked,
                        question_view::BLOCKED_ID,
                        Message::BlockedLabel,
                    ));
                }
                Element::from(group)
            },
            watch(
                {
                    let state_star = state.star;
                    let field = ring(
                        paint,
                        watched(
                            ADDRESS_ID,
                            &tab.address,
                            text_input(strings::ADDRESS_PLACEHOLDER, &tab.address)
                                .on_input(Message::AddressEdited)
                                .on_submit(Message::Command(Command::GoToAddress))
                                .size(look::TEXT)
                                .padding(iced::Padding {
                                    right: look::GAP +
                                        bookmarks_view::STAR_ROOM +
                                        if state.zoom.is_some() {
                                            zoom::INDICATOR_ROOM
                                        } else {
                                            0.0
                                        },
                                    ..iced::Padding::new(look::GAP)
                                })
                                .style(paint.field()),
                        ),
                        focus == Focus::Address,
                    )
                    .width(Fill);
                    // The star lies over the right end of the field (rule BK1).
                    let star_key = bookmarks_view::star_key(paint, state_star.kept, self.scale);
                    let picture = match &self.star_picture {
                        Some((cached, handle)) if *cached == star_key => handle.clone(),
                        _ => bookmarks_view::star_handle(star_key),
                    };
                    let mut stack = Stack::new().push(field).push(bookmarks_view::star(
                        paint,
                        picture,
                        state_star.available,
                        focus == Focus::Star,
                        Message::StarPressed,
                    ));
                    // The zoom, when the page is not at the default, stands left of the star
                    // (rule PZ5).
                    if let Some(indicator) = state.zoom {
                        stack =
                            stack.push(self.zoom_overlay(
                                indicator,
                                focus == Focus::Button(Command::ZoomReset),
                            ));
                    }
                    stack.width(Fill)
                },
                outside.clone()
            ),
        ]
        .spacing(look::GAP)
        .align_y(iced::Center);
        // The downloads button, after the address field, from the first download (rule DL5).
        let toolbar = match &state.downloads {
            Some(bar) => toolbar.push(watch(
                download_view::button_of(
                    paint,
                    bar,
                    matches!(focus, Focus::Downloads),
                    Message::DownloadsButton,
                ),
                outside.clone(),
            )),
            None => toolbar,
        };
        let toolbar: Element<'_, Message> = container(toolbar)
            .id(widget::Id::new(TOOLBAR_ID))
            .width(Fill)
            .into();
        // The line that moves along the toolbar's lower edge while a page loads, over the
        // toolbar and taking no room (NG1, NG2).
        let toolbar: Element<'_, Message> = if self.load.shows_the_line() {
            Stack::new()
                .push(toolbar)
                .push(notice_view::loading_bar(
                    paint,
                    self.load_phase,
                    self.less_motion,
                ))
                .width(Fill)
                .into()
        } else {
            toolbar
        };

        // What the window has to say about the page. It is drawn over the page, in its corner, by
        // Iced: the page is a picture inside Iced's own drawing, so anything of the interface
        // can cover it.
        // What fills the page area: the engine's picture, or one of the window's own pages, which
        // are drawn here by Iced and ask the engine for nothing.
        // The stop of a window page that has the keyboard, if one does.
        let stop = match focus {
            Focus::Stop(index) => Some(index),
            _ => None,
        };
        let content: Element<'_, Message> = match tab.content {
            // A page of ours stands in the place of the engine's page for a load that failed. The
            // engine's own page is not in the window's tree of widgets at all, so no pointer
            // reaches it: its button "Allow certificate temporarily" cannot be pressed.
            Content::Web => match &state.ours {
                Some(screen) => notice_view::page(paint, screen, stop, Message::NoticePressed),
                None => PageView::new(self.frame.as_ref(), Message::Page)
                    .input(self.page_input_field())
                    .into(),
            },
            Content::Start(StartPage::NewTab) => {
                start_view::new_tab(paint, &self.pinned, stop, Message::OpenSite)
            },
            Content::Start(StartPage::Welcome) => {
                start_view::welcome(paint, self.choices, stop, Message::Choose, Message::Proceed)
            },
            Content::Settings => match &self.settings {
                Some(page) => {
                    settings_view::page(paint, page, &self.settings_items, Message::SettingsAct)
                },
                None => Space::new().into(),
            },
            Content::Bookmarks => bookmarks_view::page(
                paint,
                &self.bookmarks,
                &self.bookmarks_items,
                Message::BookmarksAct,
            ),
            Content::History => history_view::page(
                paint,
                &self.history,
                &self.history_items,
                Message::HistoryAct,
            ),
            // The report page, drawn by the window. The engine is asked for nothing.
            Content::Report => match &state.report {
                Some(screen) => report_view::page(
                    paint,
                    screen,
                    stop,
                    &self.report_text,
                    report_view::Handlers {
                        choose: Message::ReportChoose,
                        tick: Message::ReportTick,
                        describe: Message::ReportDescribe,
                        edit: Message::ReportEdit,
                        press: Message::ReportPressed,
                    },
                ),
                None => Space::new().into(),
            },
            // The page of downloads, drawn by the window. The engine is asked for nothing.
            Content::Downloads => match &state.downloads_page {
                Some(screen) => {
                    download_view::page(paint, screen, stop, Message::DownloadsPagePressed)
                },
                None => Space::new().into(),
            },
        };
        let mut page = Stack::new().push(content).width(Fill).height(Fill);
        if let Some(screen) = state.downloads.as_ref().and_then(|bar| bar.panel.as_ref()) {
            // A click outside the panel closes it and does nothing else; the panel hangs below
            // the toolbar, at the right, under the button that opened it (rule DL6).
            page = page.push(
                mouse_area(container(Space::new()).width(Fill).height(Fill))
                    .on_press(Message::CloseDownloads),
            );
            page = page.push(
                container(download_view::panel(
                    paint,
                    screen,
                    match focus {
                        Focus::Download(index) => Some(index),
                        _ => None,
                    },
                    Message::DownloadsPanelPressed,
                ))
                .padding(look::GAP)
                .align_right(Fill)
                .align_top(Fill),
            );
        }
        if let Some((rows, highlighted)) = &self.suggestions {
            // The suggestions hang under the address field and do not stop the page (rules G3
            // and BK11); a click on a row opens it.
            page = page.push(
                container(bookmarks_view::suggestions(
                    paint,
                    *highlighted,
                    rows,
                    Message::SuggestionPressed,
                ))
                .align_top(Fill),
            );
        }
        if let Some(open) = &state.panel {
            // A click outside the panel closes it and is passed on to nothing (section 9.3); the
            // panel hangs below the toolbar, and the button that opened it stays in view.
            page = page.push(
                mouse_area(container(Space::new()).width(Fill).height(Fill))
                    .on_press(Message::ClosePanel),
            );
            page = page.push(
                container(site_view::panel(paint, open, focus, Message::PanelPressed))
                    .padding(look::GAP)
                    .align_left(Fill)
                    .align_top(Fill),
            );
        }
        if let Some(question) = &state.question {
            // The question hangs from the site button, under the toolbar, and does not stop the
            // page: a click outside it reaches the page (rule PK9).
            page = page.push(
                container(question_view::card(
                    paint,
                    question,
                    focus,
                    Message::QuestionAnswer,
                ))
                .padding(look::GAP)
                .align_left(Fill)
                .align_top(Fill),
            );
        }
        let find_bar = self.find_row(&state);
        if let Some(status) = state.status {
            page = page.push(
                container(
                    container(text(status).size(look::SMALL_TEXT))
                        .padding(look::PANEL_PADDING)
                        .style(paint.panel())
                        .id(widget::Id::new(STATUS_ID)),
                )
                .padding(look::GAP)
                .align_left(Fill)
                .align_bottom(Fill),
            );
        }
        if let Some(shown) = &state.notification {
            // The card that shows a notification stands over the lower right corner of the page,
            // and does not stop the page: a click outside it reaches the page.
            page = page.push(
                container(notification_view::card(
                    paint,
                    shown,
                    focus == Focus::Notification,
                    Message::NotificationClose,
                ))
                .padding(look::GAP)
                .align_right(Fill)
                .align_bottom(Fill),
            );
        }
        let page = ring(
            paint,
            container(page)
                .id(widget::Id::new(PAGE_ID))
                .width(Fill)
                .height(Fill),
            focus == Focus::Page &&
                state.page_stops == 0 &&
                !matches!(
                    tab.content,
                    Content::Settings | Content::Bookmarks | Content::History
                ),
        )
        .width(Fill)
        .height(Fill);

        let mut layout = column![tab_row, toolbar];
        // The line has a row of its own between the toolbar and the page, so it covers nothing
        // (NM3). The keyboard is on one of its buttons only if it was put there.
        if let Some(shown) = &state.line {
            layout = layout.push(notice_view::line(
                paint,
                shown,
                match focus {
                    Focus::Line(index) => Some(index),
                    _ => None,
                },
                Message::LinePressed,
            ));
        }
        // The find bar is the next row, under the line and over the page, and covers nothing
        // (rule FP2).
        if let Some(bar) = find_bar {
            layout = layout.push(bar);
        }
        layout
            .push(page)
            .spacing(look::GAP)
            .padding(look::GAP)
            .width(Fill)
            .height(Fill)
            .into()
    }

    /// Lets the engine work, takes the new picture if there is one, and looks at the script.
    fn pump(&mut self) -> Task<Message> {
        let Some(engine) = &self.engine else {
            return Task::none();
        };
        engine.spin();
        // What the blocker stopped, and the documents that began, for the site button's count.
        for seen in engine.take_seen() {
            // A new document ends what the engine said of the last one, for the line (NM5): on a
            // page of the web. The engine's blank page, which starts a document under the new
            // tab page, is not what an address given at the start was sent from.
            if matches!(seen, Seen::NewDocument) {
                let on_start_page = self.tabs.active().content != Content::Web;
                self.notice.document_started(on_start_page);
                // What was asked of the old document is gone with it (rules PQ9 and PG6).
                self.new_document = true;
            }
            self.site.see(seen);
        }
        // The addresses that a page sent the tab to and that the browser cannot open (NM8): the
        // tab stayed where it was, and the line says so.
        for address in engine.take_refused() {
            self.notice.sent_to(address);
        }
        if self
            .blocker_failed
            .as_ref()
            .is_some_and(|flag| flag.load(Ordering::SeqCst))
        {
            self.site.set_blocker(SwitchBlocker::Unavailable);
        }
        // What the engine has to say of the page's tree is handed over first, so that the
        // window's own tree, if it changes with it, follows.
        self.forward_page_updates();
        let facts = if self.script.is_some() && self.access.page_tree.is_some() {
            self.access.reader.as_ref().map(Reader::facts)
        } else {
            None
        };
        let Some(engine) = &self.engine else {
            return Task::none();
        };
        // What pages asked for, which the window answers (`permission/`), and the notifications
        // that pages were allowed to show (`notification.rs`).
        let asks = engine.take_permission_asks();
        let incoming = engine.take_notifications();
        if let Some(frame) = engine.take_frame() {
            let started = Instant::now();
            let (width, height, timing) = (frame.width, frame.height, frame.timing);
            self.frame = Some(Handle::from_rgba(width, height, frame.rgba));
            self.frames += 1;
            self.stats.record(timing, started.elapsed(), width, height);
        }

        let page = engine.page();
        if let Some(script) = self.script.as_mut() {
            script.observe(Observed {
                requested: &engine.requested(),
                shown: match self.tabs.active().content {
                    Content::Start(own) => Some(own),
                    Content::Web |
                    Content::Settings |
                    Content::Bookmarks |
                    Content::History |
                    Content::Report |
                    Content::Downloads => None,
                },
                tree_updates: engine.tree_updates_sent(),
                tree_asked: self.access.page_tree.is_some(),
                tree: facts.as_ref(),
            });
        }
        let tab = self.tabs.active_mut();
        let url_before = tab.page.url.clone();
        tab.adopt(page);
        // A page that finished loading is a visit (rule HI1).
        let visited: Vec<_> = tab.take_visited().into_iter().collect();
        self.note_visits(visited);
        // What the tabs that are behind were told, and what they asked.
        self.pump_behind();
        self.location_follow();
        self.pump_downloads();
        self.permissions_step(asks);
        for notification in incoming {
            self.notifications.add(notification);
        }
        // A page of another site replaces the one the panel was about: the panel closes and says
        // so (rule SP3).
        let url_now = self.tabs.active().page.url.clone();
        if self.site.is_open() &&
            url_before != url_now &&
            site_key(url_before.as_deref().unwrap_or_default()) !=
                site_key(url_now.as_deref().unwrap_or_default())
        {
            self.site.close_panel();
            self.panel_closed_by_page = true;
        }
        if self.script.is_some() && self.started.elapsed() > CHECK_TIMEOUT {
            let waiting_for = self.script.as_ref().map_or("nothing", Script::waiting_for);
            let seen = self
                .script
                .as_ref()
                .and_then(Script::tabs_seen)
                .or_else(|| self.script.as_ref().and_then(Script::downloads_seen))
                .or_else(|| self.script.as_ref().and_then(Script::place_seen))
                .map(|seen| format!(" ({seen})"))
                .unwrap_or_default();
            return self.perform(Action::Finish(Err(format!(
                "timed out after {} s, waiting for {waiting_for}{seen}",
                CHECK_TIMEOUT.as_secs()
            ))));
        }
        // The load, for the moving line and the two things said of it (NG1 to NG3): only a page
        // of the web that the engine drew has one; a page of ours for a failure is read as a page.
        let loading = self.engine.as_ref().is_some_and(Engine::is_loading);
        let tab = self.tabs.active();
        let shows_a_page = tab.content == Content::Web &&
            tab.page
                .url
                .as_deref()
                .is_some_and(|url| url != "about:blank") &&
            self.ours().is_none();
        let before = self.load;
        self.load = before.next(loading, shows_a_page);
        if before == Load::Loading && self.load == Load::Loaded {
            self.loaded_at = Some(Instant::now());
        }
        let moved = self.focus_new_notice();
        let focus = self.access_state().focus;
        let report = self.report_screen();
        let tab_facts = self.tab_facts();
        let download_facts = self.script.is_some().then(|| self.downloads_facts());
        let place_facts = self.options.check_place.then(|| self.place_facts());
        let Some(script) = self.script.as_mut() else {
            return moved;
        };
        if let Some(facts) = download_facts {
            script.see_downloads(facts);
        }
        if let Some(facts) = place_facts {
            script.see_place(facts);
        }
        script.see_report(report);
        script.see_tabs(tab_facts, self.tabs.active_index(), self.remembered.clone());
        script.see_notification(self.notifications.shown().is_some());
        script.see_field(&self.tabs.active().address, self.access.caret);
        match script.poll(&self.tabs.active().page, self.frames, self.redraws, focus) {
            Some(action) => Task::batch([moved, self.perform(action)]),
            None => moved,
        }
    }

    /// When a page of ours has appeared, the keyboard goes to its first button (rule NK2): "Try
    /// again" on a page for a load that failed, "Go back" on a warning, and the page itself on the
    /// one page that has no button. A page is new when its address or the number of loads that
    /// have finished is not what it was, so that a page that fails again after "Try again" is new.
    fn focus_new_notice(&mut self) -> Task<Message> {
        let screen = self.ours();
        let key = screen.as_ref().map(|_| {
            let page = &self.tabs.active().page;
            (page.url.clone().unwrap_or_default(), page.loads)
        });
        if key == self.notice_shown {
            return Task::none();
        }
        self.notice_shown.clone_from(&key);
        match (key, screen) {
            (Some(_), Some(screen)) => self.set_focus(match screen.first_stop() {
                Some(index) => Focus::Stop(index),
                None => Focus::Page,
            }),
            _ => Task::none(),
        }
    }

    /// Asks, as an assistive tool does through the adapter, for something to be done to the link
    /// of the page's tree that has this name. If the reader has no such link, the self-check
    /// fails, and says so.
    fn ask_of_link(&mut self, name: &str, action: AccessAction) -> Task<Message> {
        let facts: PageFacts = self
            .access
            .reader
            .as_ref()
            .map(Reader::facts)
            .unwrap_or_default();
        match facts.links.iter().find(|link| link.name == name) {
            Some(link) => self.access_action(ActionRequest {
                action,
                target_tree: link.tree,
                target_node: link.node,
                data: None,
            }),
            None => self.perform(Action::Finish(Err(format!(
                "the page's tree has no link named {name:?}, to ask {action:?} of"
            )))),
        }
    }

    /// Does what the script asks.
    fn perform(&mut self, action: Action) -> Task<Message> {
        match action {
            Action::TypeAddress(typed) => {
                self.tabs.active_mut().address = typed;
                self.run(Command::GoToAddress)
            },
            Action::Back => self.run(Command::Back),
            Action::Forward => self.run(Command::Forward),
            Action::Reload => self.run(Command::Reload),
            Action::FocusAddress => {
                self.demo_panel = true;
                self.run(Command::FocusAddress)
            },
            Action::Key(shortcut) => self.key(shortcut),
            Action::OpenSettingsAtPlace => self.open_settings(OpenAt::Place),
            Action::TypeText(typed) => self.settings_text(&typed),
            Action::SettingsDown => self.settings_input(SettingsInput::Key(SettingsKey::Down)),
            // A text for the report's description, put in as an assistive tool does it: the
            // request names the node of the stop that holds the field (`SetValue`).
            Action::ReportDescribe(value) => match self.report_stop_index(ReportStop::Describe) {
                Some(index) => self.access_action(ActionRequest {
                    action: AccessAction::SetValue,
                    target_tree: TreeId::ROOT,
                    target_node: access::ours_button_node(index),
                    data: Some(ActionData::Value(value.into_boxed_str())),
                }),
                None => self.perform(Action::Finish(Err(
                    "the report page has no field for a description".to_string(),
                ))),
            },
            Action::AccessSetValue(value) => self.access_action(ActionRequest {
                action: AccessAction::SetValue,
                target_tree: TreeId::ROOT,
                target_node: access::ADDRESS,
                data: Some(ActionData::Value(value.into_boxed_str())),
            }),
            Action::AccessSelect(caret) => {
                // The request is made as the adapter makes it: two places in the field's text.
                let length = field::length(&self.tabs.active().address);
                self.access_action(ActionRequest {
                    action: AccessAction::SetTextSelection,
                    target_tree: TreeId::ROOT,
                    target_node: access::ADDRESS,
                    data: Some(ActionData::SetTextSelection(TextSelection {
                        anchor: access::text_position(caret.anchor, length),
                        focus: access::text_position(caret.focus, length),
                    })),
                })
            },
            Action::AssistiveToolAsks => {
                // What the adapter does when an assistive tool first asks: it tells the window.
                self.handle(Message::Platform(FromPlatform::Activated))
            },
            Action::AccessFocusLink(name) => self.ask_of_link(&name, AccessAction::Focus),
            Action::AccessPressLink(name) => self.ask_of_link(&name, AccessAction::Click),
            Action::Screenshot(path) => {
                self.screenshot_path = Some(path);
                screenshot_task()
            },
            Action::Finish(result) => {
                // The tree the window describes itself with must have a node for each of its
                // controls, whatever system the check runs on.
                let tree = access::build(&self.access_state(), &Layout::default());
                let missing = access::missing_controls(&tree);
                let result = result.and_then(|()| {
                    if missing.is_empty() {
                        Ok(())
                    } else {
                        Err(format!(
                            "the accessibility tree has no node for: {}",
                            missing.join(", ")
                        ))
                    }
                });
                if let Some(script) = &self.script {
                    for line in script.report() {
                        println!("ok: {line}");
                    }
                    if missing.is_empty() {
                        println!(
                            "ok: the accessibility tree has a node for each of the {} controls",
                            strings::CONTROLS.len()
                        );
                    }
                }
                let passed = result.is_ok();
                match result {
                    Ok(()) => println!("preck-shell: the check passed"),
                    Err(reason) => {
                        eprintln!("preck-shell: the check failed: {reason}");
                        EXIT_CODE.store(1, Ordering::Relaxed);
                    },
                }
                if passed && self.options.stats && self.frame.is_some() {
                    // Time some redraws of the whole window first; the report comes after.
                    return self.bench_round(Bench::default(), None);
                }
                self.print_stats();
                exit()
            },
        }
    }

    /// One step of the timing of redraws: records the one that just ended (if any) and asks for
    /// the next, or ends the program once there are enough.
    fn bench_round(&mut self, mut bench: Bench, ended: Option<&Screenshot>) -> Task<Message> {
        if ended.is_some() &&
            let Some(started) = bench.started.take()
        {
            self.stats.record_redraw(started.elapsed());
            bench.rounds += 1;
        }
        if bench.rounds >= BENCH_ROUNDS {
            self.print_stats();
            return exit();
        }
        bench.started = Some(Instant::now());
        self.bench = Some(bench);
        screenshot_task()
    }

    /// Does what a command says. Buttons, keys and the self-check all come here.
    fn run(&mut self, command: Command) -> Task<Message> {
        match command {
            Command::Back => {
                // On the report page, Back leaves it for the page it was opened from, and asks
                // the engine for nothing: the page is still there behind it.
                if self.tabs.active().content == Content::Report {
                    return self.close_report();
                }
                if self.tabs.active().content == Content::Downloads {
                    return self.close_downloads_page();
                }
                // On the page of settings, Back leaves it (rule EL9) for the page the tab was
                // on, which was there all the time.
                if self.tabs.active().content == Content::Settings {
                    return self.close_settings_page();
                }
                if let Some(engine) = &self.engine {
                    engine.go_back();
                }
            },
            Command::Forward => {
                if let Some(engine) = &self.engine {
                    engine.go_forward();
                }
            },
            Command::Reload => {
                if let Some(engine) = &self.engine {
                    engine.reload();
                }
            },
            Command::GoToAddress => return self.submit_address(),
            Command::FocusAddress |
            Command::NextControl |
            Command::PreviousControl |
            Command::SwitchPane => {
                // F6 and Ctrl+L close the panel and move on (section 9.1): the keyboard is not
                // taken back to the site button (rule SK3).
                if matches!(command, Command::FocusAddress | Command::SwitchPane) {
                    self.site.close_panel();
                }
                // These move the keyboard. Where it goes is `focus.rs`' to say.
                if let Some(next) = focus::after(command, &self.access_state()) {
                    return self.set_focus(next);
                }
            },
            Command::PressFocused => match self.access_state().focus {
                Focus::Tab(index) => return self.show_tab(index),
                Focus::Button(button) => return self.press(button),
                Focus::Stop(index) => return self.activate(index),
                Focus::Line(index) => return self.line_press(index),
                Focus::Site => return self.toggle_site_panel(),
                Focus::Star => return self.bookmark_this_page(),
                Focus::Panel(control) => return self.panel_press(control),
                Focus::Blocked => return self.blocked_press(),
                Focus::Notification => return self.close_notification(),
                Focus::Downloads => return self.toggle_downloads(),
                Focus::Download(index) => return self.downloads_panel_press(index),
                Focus::Question(QuestionStop::Answer(answer)) => {
                    return self.answer_question(answer);
                },
                _ => {},
            },
            Command::ShowSiteInformation => return self.toggle_site_panel(),
            Command::OpenSettings => return self.open_settings(OpenAt::Menu),
            Command::OpenDownloads => return self.open_downloads(),
            Command::BookmarkPage => return self.bookmark_this_page(),
            Command::ShowBookmarks => return self.open_bookmarks(BookmarkOpenAt::Top),
            Command::ShowHistory => return self.open_history(),
            Command::ClearBrowsingData => return self.open_clearing(),
            Command::NewTab |
            Command::CloseTab |
            Command::NextTab |
            Command::PreviousTab |
            Command::ReopenTab |
            Command::MoveTabLeft |
            Command::MoveTabRight |
            Command::GoToTab(_) |
            Command::GoToLastTab => return self.run_tab_command(command),
            Command::Find => return self.find_open(),
            Command::FindNext => return self.find_step(true),
            Command::FindPrevious => return self.find_step(false),
            Command::FindClose => return self.find_close(),
            Command::ZoomIn | Command::ZoomOut | Command::ZoomReset => {
                return self.run_zoom_command(command);
            },
            Command::ToggleBlocking => {
                if self.site.turn(&self.page_address()) &&
                    let Some(engine) = &self.engine
                {
                    engine.reload();
                }
            },
            Command::Cancel => {
                // Escape closes the suggestions first, and keeps what was typed (rule G3).
                if self.suggestions.take().is_some() {
                    return Task::none();
                }
                // Escape while a tab is dragged puts it back where it was picked up (rule TB7).
                if let Some(back) = self.cancel_drag() {
                    return back;
                }
                // Escape in the question closes it without an answer (rule PK6); with the
                // keyboard in the page it is the page's, and the question stays.
                if matches!(self.access_state().focus, Focus::Question(_)) {
                    return self.close_question();
                }
                // Escape on the card that shows a notification closes it.
                if self.access_state().focus == Focus::Notification {
                    return self.close_notification();
                }
                // Escape in the downloads panel closes it, with the keyboard back on the button
                // (rule DL6).
                if self.downloads_open {
                    return self.close_downloads_panel();
                }
                // Escape: from the list of what was blocked to the panel, and from the panel
                // out of it, with the keyboard on the control it came from (section 9.1).
                if self.site.is_open() {
                    return match self.site.escape() {
                        Some(control) => self.set_focus(Focus::Panel(control)),
                        None => self.set_focus(Focus::Site),
                    };
                }
                // In the line, Escape closes it and puts the keyboard in the page (NK5). On a
                // page of ours it does nothing, as on any page that is not loading.
                if matches!(self.access_state().focus, Focus::Line(_)) &&
                    self.notice.close_line(&self.line_host())
                {
                    return self.set_focus(Focus::Page);
                }
                let tab = self.tabs.active_mut();
                if tab.address_edited || tab.notice.is_some() {
                    tab.restore_address();
                }
            },
        }
        Task::none()
    }

    // ---------- the settings page (`settings.md`, issue #285) ----------

    /// Whether a tab shows the settings page and the keyboard is on the page.
    fn settings_has_the_keyboard(&self) -> bool {
        self.settings.is_some() &&
            self.tabs.active().content == Content::Settings &&
            self.focus == Focus::Page
    }

    /// The facts the page states, and the line that says that nothing is blocked where the
    /// window has no blocker (rule EE10: the switch must not say what the browser does not do).
    fn settings_facts(&self) -> crate::settings::page::Facts {
        let mut facts = self.loaded.facts();
        if self.options.lists.is_none() {
            facts
                .notices
                .push(strings::settings::BLOCKER_NOT_STARTED.to_owned());
        }
        facts
    }

    /// Shows the settings page in this tab (rule EL1).
    fn show_settings(&mut self, at: OpenAt) {
        let page = SettingsPage::open(
            self.context.clone(),
            settings_window::keymap(),
            self.loaded.profile.clone(),
            self.settings_facts(),
            at,
        );
        let tab = self.tabs.active_mut();
        tab.content = Content::Settings;
        tab.address = strings::settings::ADDRESS.to_string();
        tab.address_edited = false;
        tab.notice = None;
        self.settings = Some(page);
        self.refresh_settings();
    }

    /// The command "Settings": the page is shown, with the keyboard on it.
    fn open_settings(&mut self, at: OpenAt) -> Task<Message> {
        self.site.close_panel();
        // There is one page of settings in a window: a tab that shows it is brought forward.
        if let Some(place) = self.settings_tab() &&
            place != self.tabs.active_index()
        {
            return Task::batch([self.show_tab(place), self.set_focus(Focus::Page)]);
        }
        if self.tabs.active().content != Content::Settings || self.settings.is_none() {
            self.show_settings(at);
        }
        self.set_focus(Focus::Page)
    }

    /// "Licences and notices" under About: the page that `--licences` opens is opened in this
    /// tab. It is written to a folder of its own and loaded as a `file:` address, so nothing is
    /// fetched. If it cannot be written, the settings page stays and a line says so.
    fn open_licences(&mut self) {
        if self.licences.is_none() {
            match licences::Shown::write() {
                Ok(shown) => self.licences = Some(shown),
                Err(error) => {
                    eprintln!(
                        "preck-shell: the licences could not be written for the window: {error}"
                    );
                    self.tabs.active_mut().notice =
                        Some(strings::settings::LICENCES_NOT_OPENED.to_owned());
                    return;
                },
            }
        }
        let Some(url) = self.licences.as_ref().and_then(licences::Shown::url) else {
            self.tabs.active_mut().notice = Some(strings::settings::LICENCES_NOT_OPENED.to_owned());
            return;
        };
        self.tabs.active_mut().address = url.to_string();
        let _ = self.submit_address();
    }

    /// Makes the list of what the page shows again, after anything changed.
    fn refresh_settings(&mut self) {
        // The page is kept while a tab shows it, whether or not that tab is shown.
        if self.settings_tab().is_none() {
            self.settings = None;
        }
        self.settings_items = self
            .settings
            .as_ref()
            .map(settings_describe::describe)
            .unwrap_or_default();
    }

    /// What the accessibility tree is given of the page.
    fn settings_for_tree(&self) -> Option<access::SettingsTree> {
        let page = self
            .settings
            .as_ref()
            .filter(|_| self.tabs.active().content == Content::Settings)?;
        Some(access::SettingsTree {
            items: self.settings_items.clone(),
            keyboard: self
                .settings_items
                .iter()
                .position(|item| settings_describe::has_keyboard(page, item)),
        })
    }

    /// A click, or an assistive tool's press, on something of the page.
    fn settings_act(&mut self, act: SettingsAct) -> Task<Message> {
        let Some(page) = self.settings.as_mut() else {
            return Task::none();
        };
        match act {
            SettingsAct::None => {},
            SettingsAct::Press(stop) => page.click(stop),
            SettingsAct::Category(cat) => page.show_category(cat),
            SettingsAct::Choose(id, value) => page.choose(id, &value),
            SettingsAct::InList(id, button) => page.click_list_button(id, button),
            SettingsAct::Town(at) => page.click_town(at),
        }
        let moved = self.set_focus(Focus::Page);
        Task::batch([moved, self.settings_changed()])
    }

    /// What an assistive tool asked of an item of the page: press it, or give it the keyboard.
    fn settings_node_action(&mut self, request: &ActionRequest) -> Task<Message> {
        let Some(item) = access::settings_item_of(request.target_node)
            .and_then(|index| self.settings_items.get(index))
            .cloned()
        else {
            return Task::none();
        };
        eprintln!(
            "preck-shell: an assistive tool asked {:?} of {:?} on the settings page",
            request.action, item.name
        );
        match request.action {
            AccessAction::Click if item.act != SettingsAct::None => self.settings_act(item.act),
            AccessAction::Focus => {
                if let (Some(stop), Some(page)) = (item.stop, self.settings.as_mut()) {
                    page.focus_stop(stop);
                }
                let moved = self.set_focus(Focus::Page);
                Task::batch([moved, self.settings_changed()])
            },
            _ => Task::none(),
        }
    }

    /// A key of the page's own (section 10.1 of its specification).
    fn settings_key(&mut self, key: SettingsKey) -> Task<Message> {
        let Some(page) = self.settings.as_mut() else {
            return Task::none();
        };
        // A space in the search field, in the field of "Add a site" or in the field of the place
        // is a space.
        let typing =
            page.focus == SettingsStop::Search || page.adding.is_some() || page.placing.is_some();
        if key == SettingsKey::Space && typing {
            return self.settings_text(" ");
        }
        if key == SettingsKey::Enter && page.adding.is_some() {
            page.add_site();
        } else {
            page.press(key);
        }
        self.settings_changed()
    }

    fn settings_input(&mut self, input: SettingsInput) -> Task<Message> {
        if self.bookmarks_has_the_keyboard() {
            return self.bookmarks_input(input);
        }
        if self.history_has_the_keyboard() {
            return self.history_input(input);
        }
        if !self.settings_has_the_keyboard() {
            return Task::none();
        }
        match input {
            SettingsInput::Key(key) => self.settings_key(key),
            SettingsInput::Text(typed) => self.settings_text(&typed),
            SettingsInput::Backspace => {
                let Some(page) = self.settings.as_mut() else {
                    return Task::none();
                };
                if let Some(field) = &page.adding {
                    let mut text = field.text.clone();
                    text.pop();
                    page.type_site(&text);
                } else if let Some(field) = &page.placing {
                    let mut text = field.text.clone();
                    text.pop();
                    page.type_place(&text);
                } else if page.focus == SettingsStop::Search && !page.is_waiting_for_keys() {
                    let mut text = page.text.clone();
                    text.pop();
                    page.type_search(&text);
                }
                self.settings_changed()
            },
        }
    }

    /// Typing, into the field of "Add a site" if it is open, and otherwise into the search field
    /// when it has the keyboard (rule EF1).
    fn settings_text(&mut self, typed: &str) -> Task<Message> {
        let Some(page) = self.settings.as_mut() else {
            return Task::none();
        };
        if page.is_waiting_for_keys() {
            return Task::none();
        }
        if let Some(field) = &page.adding {
            let text = format!("{}{typed}", field.text);
            page.type_site(&text);
        } else if let Some(field) = &page.placing {
            let text = format!("{}{typed}", field.text);
            page.type_place(&text);
        } else if page.focus == SettingsStop::Search && page.question.is_none() {
            let text = format!("{}{typed}", page.text);
            page.type_search(&text);
        }
        self.settings_changed()
    }

    /// Keys that were pressed, written as the table writes them: the row that waits for new keys
    /// takes them, and a command whose keys the person changed is run by them.
    fn chord(&mut self, chord: String) -> Task<Message> {
        if self.settings_has_the_keyboard() &&
            let Some(page) = self.settings.as_mut() &&
            page.is_waiting_for_keys()
        {
            if chord != "Escape" {
                page.capture_keys(&chord);
                return self.settings_changed();
            }
            return Task::none();
        }
        match settings_window::command_for_keys(&self.loaded.profile, &chord) {
            // The keys that a command has of its own are read as shortcuts, which is where it is
            // run from.
            Some(command)
                if !command
                    .shortcuts()
                    .iter()
                    .any(|shortcut| shortcut.describe() == chord) =>
            {
                self.run(command)
            },
            _ => Task::none(),
        }
    }

    /// What the page changed: the profile is written (rule EN3) and what the window does with
    /// each setting is done, at once (rule EE5); then the list of what is shown is made again.
    fn settings_changed(&mut self) -> Task<Message> {
        let Some(page) = self.settings.as_mut() else {
            return Task::none();
        };
        // The buttons of the page that need the window: "Licences and notices" opens the page of
        // licences. The others ("Choose a folder", "Check now", "Make this the default
        // browser") are not on a page of this build (rule EE10).
        let pressed = page.take_pressed();
        let profile = page.profile.clone();
        if profile != self.loaded.profile {
            self.apply_profile(&profile);
            let facts = self.settings_facts();
            if let Some(page) = self.settings.as_mut() {
                page.facts = facts;
            }
        }
        if pressed.contains(&settings_window::LICENCES) {
            self.open_licences();
        }
        // "Clear data" opens the form on the history page (rule CL1 of the history page).
        if pressed.contains(&settings_window::CLEAR_DATA) {
            return self.open_clearing();
        }
        self.refresh_settings();
        // The part that scrolls shows the stop that has the keyboard (rule EO5).
        let Some(page) = &self.settings else {
            return Task::none();
        };
        let main: Vec<&SettingsItem> = self
            .settings_items
            .iter()
            .filter(|item| item.region == crate::settings::describe::Region::Main)
            .collect();
        let at = main
            .iter()
            .position(|item| settings_describe::has_keyboard(page, item));
        match at {
            Some(at) if main.len() > 1 => operation::snap_to(
                settings_view::MAIN_ID,
                iced::widget::scrollable::RelativeOffset {
                    x: 0.0,
                    y: at as f32 / (main.len() - 1) as f32,
                },
            ),
            _ => Task::none(),
        }
    }

    /// Does what each setting says, with the window and the engine (rule EE5).
    fn apply_profile(&mut self, profile: &crate::settings::profile::Profile) {
        let sites: std::collections::BTreeSet<String> =
            profile.lists.off_sites.iter().cloned().collect();
        if &sites != self.site.off_sites() {
            self.site.set_off_sites(sites);
        }
        self.loaded.keep(profile);
        self.apply_permission_settings();
        // The tabs of last time are kept only while the setting asks for them.
        if !settings_window::opens_last_tabs(profile, &self.context) {
            self.loaded.forget_tabs();
        } else {
            // Written again at the next change, now that the setting asks for them.
            self.remembered.clear();
        }
        self.text_scale = settings_window::text_scale(profile, &self.context);
        self.downloads
            .set_ask(settings_window::asks_where_to_save(profile, &self.context));
        self.downloads.set_folder(
            self.options
                .downloads_folder
                .clone()
                .or_else(|| settings_window::downloads_folder(profile, &self.context)),
        );
        self.apply_history_setting();
        self.apply_blocking();
        self.apply_zoom();
        self.apply_place();
        self.apply_size();
    }

    /// The switch `blocking.enabled`: blocking is on for all sites or off for all sites. Where
    /// no blocker was started there is nothing to turn on, and the page says so.
    fn apply_blocking(&mut self) {
        if self.options.lists.is_some() {
            self.site.set_blocking_on(settings_window::blocking_on(
                &self.loaded.profile,
                &self.context,
            ));
        }
    }

    /// The setting `accessibility.zoom`, for web pages: the zoom that a page has when none was
    /// set for it (`app/zoom.rs`).
    fn apply_zoom(&mut self) {
        self.set_default_zoom();
    }

    /// Opens the panel of the site button, with the keyboard on its heading (rule SK1), or closes
    /// it if it is open, with the keyboard back on the button (rule SK3).
    fn toggle_site_panel(&mut self) -> Task<Message> {
        // While a question is open the site button takes the keyboard into it and does not open
        // the panel (rules SP9 and PL6).
        if self.access_state().question.is_some() {
            return self.set_focus(Focus::Question(QuestionStop::Sentence));
        }
        if self.site.is_open() {
            self.site.close_panel();
            return self.set_focus(Focus::Site);
        }
        self.site.open_panel();
        self.panel_closed_by_page = false;
        self.set_focus(Focus::Heading)
    }

    /// Whether the row of the panel's list for this control is open, if it is a row that opens.
    fn panel_row_expanded(&self, control: Control) -> Option<bool> {
        let panel = self.access_state().panel?;
        panel
            .sections
            .iter()
            .flat_map(|section| section.rows.iter())
            .find_map(|row| match row {
                Row::Button {
                    control: row_control,
                    expanded,
                    ..
                } if *row_control == control => *expanded,
                _ => None,
            })
    }

    /// A control of the panel was pressed, with the mouse, a key or an assistive tool.
    fn panel_press(&mut self, control: Control) -> Task<Message> {
        // The rows of what the site may do belong to the answers that the window keeps.
        if let Some(task) = self.permission_row_pressed(control) {
            return task;
        }
        let address = self.page_address();
        let pressed = self.site.press(control, &address);
        // Where the keyboard goes: into the list, to its "Back"; out of it, to "Show" (section
        // 9.1); and otherwise it stays where it was pressed.
        let focus = match control {
            Control::Show | Control::UpdateList => Focus::Panel(Control::Back),
            Control::Back => Focus::Panel(Control::Show),
            other => Focus::Panel(other),
        };
        let moved = self.set_focus(focus);
        let task = match pressed {
            Pressed::Nothing => Task::none(),
            // Step 2 of "Site not working?": the report opens, about the page that is on screen
            // (NR1). The panel is closed by it, and the keyboard is on the report's first stop.
            Pressed::Report => return self.open_report(report_rules::Kind::Site),
            Pressed::Reload => {
                if let Some(engine) = &self.engine {
                    engine.reload();
                }
                Task::none()
            },
            Pressed::Copy(text) => {
                self.tabs.active_mut().notice = Some(strings::LIST_COPIED.to_owned());
                iced::clipboard::write(text)
            },
        };
        Task::batch([moved, task])
    }

    fn submit_address(&mut self) -> Task<Message> {
        // The row of the suggestions that is highlighted is what Enter goes to (section 7.1 of
        // the address field's specification). Any other Enter closes the list.
        if let Some((rows, Some(index))) = self.suggestions.take() &&
            let Some(row) = rows.get(index)
        {
            self.tabs.active_mut().address = row.url.clone();
        }
        // The address of the bookmarks page opens it, as the address of settings opens that.
        if self
            .tabs
            .active()
            .address
            .trim()
            .eq_ignore_ascii_case(strings::bookmarks::ADDRESS)
        {
            // The tab that was typed in shows what it showed before, if another tab has the page.
            if let Some(place) = self.bookmarks_tab() &&
                place != self.tabs.active_index()
            {
                self.tabs.active_mut().restore_address();
            }
            return self.open_bookmarks(BookmarkOpenAt::Top);
        }
        // The address of the history page opens it in the same way (rule HI4).
        if self
            .tabs
            .active()
            .address
            .trim()
            .eq_ignore_ascii_case(strings::history::ADDRESS)
        {
            if let Some(place) = self.history_tab() &&
                place != self.tabs.active_index()
            {
                self.tabs.active_mut().restore_address();
            }
            return self.open_history();
        }
        // The address of the report page opens a report about the browser (rule NR1): nothing is
        // loaded, and there is no tab behind it to report on.
        if self
            .tabs
            .active()
            .address
            .trim()
            .eq_ignore_ascii_case(REPORT_ADDRESS)
        {
            return self.open_report(report_rules::Kind::Browser);
        }
        if self
            .tabs
            .active()
            .address
            .trim()
            .eq_ignore_ascii_case(strings::downloads::ADDRESS)
        {
            return self.open_downloads();
        }
        if self
            .tabs
            .active()
            .address
            .trim()
            .eq_ignore_ascii_case(strings::settings::ADDRESS)
        {
            // There is one page of settings in a window: the tab that shows it is brought
            // forward, and this one shows what it showed before.
            if let Some(place) = self.settings_tab() &&
                place != self.tabs.active_index()
            {
                self.tabs.active_mut().restore_address();
                return Task::batch([self.show_tab(place), self.set_focus(Focus::Page)]);
            }
            self.show_settings(OpenAt::Menu);
            return Task::none();
        }
        let tab = self.tabs.active_mut();
        match parse_address(&tab.address) {
            Ok(url) => {
                // A name typed with no scheme is tried with encryption first, and is asked about
                // when nobody answers (NH2); one that the person agreed to open without
                // encryption is loaded with `http:` straight away (NH4).
                let url = self.notice.typed(&tab.address, url);
                tab.notice = None;
                tab.address = url.to_string();
                tab.address_edited = false;
                tab.content = Content::Web;
                tab.report = None;
                // The page of settings stays where it is if another tab shows it.
                self.refresh_settings();
                if let Some(engine) = &self.engine {
                    engine.load(url);
                }
            },
            Err(error) => tab.notice = Some(error.to_string()),
        }
        Task::none()
    }

    /// The stops of the page the window is showing itself, if it is.
    fn page_stops(&self) -> Vec<Stop> {
        match self.tabs.active().content {
            Content::Start(page) => start_page::stops(page, self.pinned.len()),
            Content::Web |
            Content::Settings |
            Content::Bookmarks |
            Content::History |
            Content::Report |
            Content::Downloads => Vec::new(),
        }
    }

    /// Presses the stop of the window's own page with this number (Space or Enter on it).
    fn activate(&mut self, index: usize) -> Task<Message> {
        if self.tabs.active().content == Content::Downloads {
            return self.downloads_page_press(index);
        }
        if self.tabs.active().content == Content::Report {
            return self.report_press(index);
        }
        if self.ours().is_some() {
            return self.notice_press(index);
        }
        match self.page_stops().get(index) {
            Some(Stop::Site(site)) => self.open_site(*site),
            Some(Stop::Choice(choice)) => {
                self.choices.toggle(*choice);
                Task::none()
            },
            Some(Stop::Continue) => self.proceed(),
            None => Task::none(),
        }
    }

    /// "Continue" on the welcome page: the tab becomes a new tab page. Bringing bookmarks in from
    /// a file (issue #83), if it was chosen, opens the page of bookmarks with the form of import
    /// open. What cannot be done yet is said in a plain sentence. Nothing is loaded.
    fn proceed(&mut self) -> Task<Message> {
        let wants_bookmarks = self.choices.is_chosen(Choice::Bookmarks);
        let notice = self.choices.cannot_yet();
        let opened = start_page::open(StartPage::NewTab);
        let tab = self.tabs.active_mut();
        tab.content = Content::Start(StartPage::NewTab);
        tab.address = opened.address;
        tab.address_edited = false;
        tab.notice = notice.clone();
        self.choices = Choices::default();
        if wants_bookmarks {
            let shown = self.open_bookmarks(BookmarkOpenAt::Import);
            // Showing the page clears the line under the toolbar; what is not possible yet is
            // still said.
            self.tabs.active_mut().notice = notice;
            return shown;
        }
        self.set_focus(Focus::Address)
    }

    /// Presses a button of the page of ours that stands in the place of the engine's page (a
    /// press with the keyboard, the mouse or an assistive tool).
    fn notice_press(&mut self, index: usize) -> Task<Message> {
        let Some(screen) = self.ours() else {
            return Task::none();
        };
        let address = self.tabs.active().page.url.clone().unwrap_or_default();
        match self.notice.press(&screen, index, &address) {
            // "Details" and "More" open in place, and the keyboard stays on the button (NK3).
            NoticePressed::Nothing => Task::none(),
            // The page is asked for again, as Reload asks. The keyboard goes to the page, which
            // is where it is when a page is loading; a page of ours that comes back again takes
            // it to its first button.
            NoticePressed::TryAgain => {
                if let Some(engine) = &self.engine {
                    engine.reload();
                }
                self.set_focus(Focus::Page)
            },
            NoticePressed::GoBack => {
                if self.tabs.active().page.can_go_back {
                    if let Some(engine) = &self.engine {
                        engine.go_back();
                    }
                    return self.set_focus(Focus::Page);
                }
                // A tab with no earlier page shows the page that a new tab starts with. The engine
                // stays on the address that failed, behind it, as it stays on its blank page.
                let opened = start_page::open(StartPage::NewTab);
                let tab = self.tabs.active_mut();
                tab.content = Content::Start(StartPage::NewTab);
                tab.address = opened.address;
                tab.address_edited = false;
                tab.notice = None;
                self.set_focus(Focus::Address)
            },
            NoticePressed::Report => self.open_report(report_rules::Kind::Site),
            NoticePressed::Load(url) => {
                let tab = self.tabs.active_mut();
                tab.address = url.to_string();
                tab.address_edited = false;
                tab.notice = None;
                if let Some(engine) = &self.engine {
                    engine.load(url);
                }
                self.set_focus(Focus::Page)
            },
        }
    }

    /// Presses a button of the line under the toolbar.
    fn line_press(&mut self, index: usize) -> Task<Message> {
        match self.notice.press_line(&self.line_host(), index) {
            LinePressed::Nothing => Task::none(),
            // The address goes on the clipboard, and the line says "Copied." (NM9). The keyboard
            // stays on the button.
            LinePressed::Copy(address) => iced::clipboard::write(address),
            // A button that is gone cannot keep the keyboard: it goes to the page (NK5).
            LinePressed::Closed => self.set_focus(Focus::Page),
        }
    }

    /// Opens a pinned site of the new tab page, as if its address had been typed.
    fn open_site(&mut self, index: usize) -> Task<Message> {
        if let Some(site) = self.pinned.get(index) {
            self.tabs.active_mut().address = site.address.clone();
            return self.submit_address();
        }
        Task::none()
    }

    fn page_event(&mut self, event: PageEvent) -> Task<Message> {
        let scale = self.pixel_scale();
        match event {
            PageEvent::Resized(size) => {
                let first = self.page_size.is_none();
                self.page_size = Some(size);
                self.apply_size();
                if first {
                    // The window is open now, so it can be asked for its scale.
                    return window::oldest()
                        .and_then(window::scale_factor)
                        .map(Message::Scale);
                }
            },
            PageEvent::Moved(point) => {
                if let Some(engine) = &self.engine {
                    engine.mouse_moved(point.x * scale, point.y * scale);
                }
            },
            PageEvent::Left => {},
            PageEvent::Button {
                button,
                pressed,
                point,
            } => {
                let mut moved = Task::none();
                if pressed {
                    // A click on the page takes the keyboard to the page, out of the address
                    // field if it was there.
                    moved = self.set_focus(Focus::Page);
                    // And it is a click for the next request of a page (rule PG1); it closes the
                    // question that is open unless that has only just appeared (rule PK9).
                    moved = Task::batch([moved, self.page_clicked()]);
                }
                let button = match button {
                    mouse::Button::Left => Some(PageButton::Left),
                    mouse::Button::Middle => Some(PageButton::Middle),
                    mouse::Button::Right => Some(PageButton::Right),
                    mouse::Button::Back => Some(PageButton::Back),
                    mouse::Button::Forward => Some(PageButton::Forward),
                    mouse::Button::Other(_) => None,
                };
                if let (Some(engine), Some(button)) = (&self.engine, button) {
                    engine.mouse_button(pressed, button, point.x * scale, point.y * scale);
                }
                return moved;
            },
            PageEvent::Wheel { delta, point } => {
                // With Ctrl held down the wheel zooms the page and does not scroll it (rule PZ1).
                if self.zoom.ctrl {
                    return self.zoom_wheel(delta);
                }
                let wheel = match delta {
                    mouse::ScrollDelta::Lines { x, y } => PageWheel::Lines { x, y },
                    mouse::ScrollDelta::Pixels { x, y } => PageWheel::Pixels { x, y },
                };
                if let Some(engine) = &self.engine {
                    engine.wheel(wheel, point.x * scale, point.y * scale);
                }
            },
        }
        Task::none()
    }

    /// Gives the page as many physical pixels as the page area has.
    fn apply_size(&self) {
        let (Some(engine), Some(size)) = (&self.engine, self.page_size) else {
            return;
        };
        let scale = self.pixel_scale();
        let width = (size.width * scale).round().max(1.0) as u32;
        let height = (size.height * scale).round().max(1.0) as u32;
        engine.resize(PhysicalSize::new(width, height), scale);
    }

    /// Physical pixels to one logical pixel of the page area: the window's scale, and the
    /// setting `appearance.text_size`, which makes the browser's own windows larger.
    fn pixel_scale(&self) -> f32 {
        self.scale * self.text_scale
    }

    fn print_stats(&mut self) {
        if self.options.stats && !self.stats_printed {
            self.stats_printed = true;
            print!("{}", self.stats.report());
        }
    }
}

/// The report page: what opens it, what its controls do, and where the keyboard goes on it
/// (`report_page.rs` has the rules, `report_view.rs` the drawing).
impl App {
    /// The report page, if the tab shows it.
    fn report_screen(&self) -> Option<report_page::Screen> {
        let tab = self.tabs.active();
        if tab.content == Content::Report {
            tab.report.as_ref().map(ReportPage::screen)
        } else {
            None
        }
    }

    /// The stop of the report page with this number.
    fn report_stop_at(&self, index: usize) -> Option<ReportStop> {
        self.report_screen()?.stops.get(index).copied()
    }

    /// The number of this stop on the report page, if it has it.
    fn report_stop_index(&self, stop: ReportStop) -> Option<usize> {
        self.report_screen()?
            .stops
            .iter()
            .position(|other| *other == stop)
    }

    /// Puts the report's text in the field that shows it again. It is done when the report
    /// changes, and not otherwise, so that a selection stays while it is read (rule NR5).
    fn refresh_report_text(&mut self) {
        let text = self
            .tabs
            .active()
            .report
            .as_ref()
            .map(ReportPage::text)
            .unwrap_or_default();
        self.report_text = text_editor::Content::with_text(&text);
    }

    /// What the report says about the browser and the tab it was opened from, taken once (rule
    /// NR3). The protection line is what the browser does: its settings do not exist yet (#79,
    /// #129), so they are the ones of the mode that opens first, and nothing here can change them.
    fn report_facts(&self, kind: report_rules::Kind) -> report_rules::Facts {
        let platform = report_rules::platform();
        let version = report_rules::version();
        if kind == report_rules::Kind::Browser {
            return report_rules::Facts::browser(version, &platform);
        }
        let tab = self.tabs.active();
        let address = tab
            .page
            .url
            .clone()
            .filter(|url| url != "about:blank")
            .unwrap_or_default();
        let host = line::host_of(&address).unwrap_or_default();
        let mut facts = report_rules::Facts::site(&host, &address, version, &platform);
        let ours = self.ours();
        // What was on screen in the tab: the heading of a page of ours, or the line (NR4).
        facts.shown = match &ours {
            Some(screen) => Some(screen.heading.clone()),
            None => self.notice.row(&host).map(|row| row.sentence),
        };
        facts.engine_said = ours
            .as_ref()
            .and(tab.page.failure.as_ref())
            .map(|failure| failure.reason.clone());
        facts.blocking = match self.site.blocking_for_report(&address) {
            crate::site_button::Blocking::On => report_rules::Blocking::On,
            crate::site_button::Blocking::OffHere => report_rules::Blocking::OffForThisSite,
            crate::site_button::Blocking::OffEverywhere => report_rules::Blocking::OffForAllSites,
            crate::site_button::Blocking::NotWorking => report_rules::Blocking::NotWorking,
        };
        facts.blocked = self.site.blocked_addresses();
        facts.window = notice::WINDOW;
        facts
    }

    /// Opens the report page in this tab, in the place of the page, which stays behind it (the
    /// window has one tab, so the page cannot open beside it as rule NR1 says). The keyboard goes
    /// to its first stop (rule NK2). Nothing is asked of the engine.
    fn open_report(&mut self, kind: report_rules::Kind) -> Task<Message> {
        let facts = self.report_facts(kind);
        self.site.close_panel();
        let tab = self.tabs.active_mut();
        if tab.content != Content::Report {
            tab.return_to = tab.content;
        }
        tab.content = Content::Report;
        tab.report = Some(ReportPage::new(facts));
        tab.address = REPORT_ADDRESS.to_owned();
        tab.address_edited = false;
        tab.notice = None;
        self.refresh_report_text();
        self.set_focus(Focus::Stop(0))
    }

    /// Leaves the report page for the page it was opened from, which was there all the time (rule
    /// NR13: the report is gone).
    fn close_report(&mut self) -> Task<Message> {
        let tab = self.tabs.active_mut();
        let back = match tab.return_to {
            Content::Report => Content::default(),
            other => other,
        };
        tab.content = back;
        tab.report = None;
        tab.restore_address();
        // The settings page, if that is where the report was opened from, is shown again as it
        // was left; when the window has let go of it meanwhile, it is opened afresh.
        if back == Content::Settings && self.settings.is_none() {
            self.show_settings(OpenAt::Menu);
        }
        self.refresh_report_text();
        self.set_focus(match back {
            Content::Start(StartPage::NewTab) => Focus::Address,
            _ => Focus::Page,
        })
    }

    /// Presses the stop of the report page with this number: a choice, a tick, "Copy the report"
    /// or a button that opens a page. Copying puts the text of the page, and nothing else, on the
    /// clipboard (NR5); opening a page asks for the one address of the button, with nothing of
    /// the report in it (NW3), in this tab, in the place of the report.
    fn report_press(&mut self, index: usize) -> Task<Message> {
        let Some(report) = self.tabs.active_mut().report.as_mut() else {
            return Task::none();
        };
        let pressed = report.press(index);
        self.refresh_report_text();
        match pressed {
            ReportPressed::Nothing => Task::none(),
            ReportPressed::Copy(text) => iced::clipboard::write(text),
            ReportPressed::Open(address) => {
                let Ok(url) = Url::parse(address) else {
                    return Task::none();
                };
                self.notice.document_started(false);
                let tab = self.tabs.active_mut();
                tab.content = Content::Web;
                tab.report = None;
                tab.address = url.to_string();
                tab.address_edited = false;
                tab.notice = None;
                if let Some(engine) = &self.engine {
                    engine.load(url);
                }
                self.set_focus(Focus::Page)
            },
        }
    }

    /// Arrow keys on the group of choices of the report page choose, as in any group of choices:
    /// Left and Up the one before, Right and Down the one after, and the first where none was
    /// chosen (rule NR8: the page never chooses). `None` for any other key or place.
    fn report_arrow(&mut self, shortcut: Shortcut) -> Option<Task<Message>> {
        if shortcut.ctrl || shortcut.alt || shortcut.shift {
            return None;
        }
        let by = match shortcut.key {
            Key::Left | Key::Up => -1,
            Key::Right | Key::Down => 1,
            _ => return None,
        };
        let state = self.access_state();
        let screen = state.report.as_ref()?;
        match state.focus {
            Focus::Stop(index) if screen.stops.get(index) == Some(&ReportStop::Problems) => {},
            _ => return None,
        }
        if let Some(report) = self.tabs.active_mut().report.as_mut() {
            report.step_problem(by);
        }
        self.refresh_report_text();
        Some(Task::none())
    }

    /// What Iced has to do when the keyboard goes to a stop of the report page: the description
    /// and the report's text are Iced's own fields and are given the keyboard, so that a person
    /// can write and select in them; any other stop takes it from them. The page is scrolled to
    /// the stop, so that the ring is in sight. `None` where the report page has nothing to say
    /// about it.
    fn report_focus_task(&self, focus: Focus) -> Option<Task<Message>> {
        let Focus::Stop(index) = focus else {
            return None;
        };
        let screen = self.report_screen()?;
        let stop = *screen.stops.get(index)?;
        let ratio = if screen.stops.len() > 1 {
            index as f32 / (screen.stops.len() - 1) as f32
        } else {
            0.0
        };
        let scroll = operation::snap_to(
            report_view::scroll_id(),
            scrollable::RelativeOffset {
                x: None,
                y: Some(ratio),
            },
        );
        let keyboard = match stop {
            ReportStop::Describe => operation::focus(report_view::describe_id()),
            ReportStop::Text => operation::focus(report_view::text_id()),
            _ => widget::operate(widget::operation::focusable::unfocus::<Message>()),
        };
        Some(Task::batch([keyboard, scroll]))
    }
}

/// What sites may do: the questions, the answers and what is remembered (`permission/`, issue
/// #322; the rules are in `docs/design/ux/permission-prompts.md`).
impl App {
    /// Takes the settings of the profile that decide what sites may ask for and how long an
    /// allowance that is not used lasts (section 16), and the answers that the profile holds.
    /// What has gone unused for long enough is taken back at once (rule PU4).
    fn apply_permission_settings(&mut self) {
        let _taken = self.permissions.start(&self.loaded.profile, &self.context);
        self.keep_permissions();
    }

    /// Writes the answers into the profile if they changed (rule PA8). "Allow this time" changes
    /// nothing that is written.
    fn keep_permissions(&mut self) {
        self.permissions.keep(&mut self.loaded);
    }

    /// The panel of the site button, with the rows of what the site may do (section 8).
    fn site_panel(&self) -> Option<crate::panel::Panel> {
        let panel = self.site.panel(&self.page_address())?;
        Some(
            if self.tabs.active().content == Content::Web && self.ours().is_none() {
                panel.with_permissions(
                    &self.permissions.rows(),
                    self.permissions.weeks(),
                    self.engine
                        .as_ref()
                        .is_some_and(|engine| engine.place().is_none()),
                )
            } else {
                panel
            },
        )
    }

    /// Whether the tab shows a page of the web that the engine drew: the only page that can ask.
    fn shows_a_site(&self) -> bool {
        self.tabs.active().content == Content::Web && self.ours().is_none()
    }

    /// Looks at the page and at what the engine asked, once for each round of the pump.
    fn permissions_step(&mut self, asks: Vec<PermissionAsk>) {
        let asks = self.allow_location_for_the_check(asks);
        let tab = self.tabs.active();
        // A page that a page of the window's own stands in front of (Settings, say) is the same
        // document, and not in front: what it was allowed "this time" goes on, and its question
        // is there when the page is shown again (rules PQ9 and PA4 with LQ3 of
        // `docs/design/location.md`).
        let address = tab.page.url.clone().filter(|url| {
            (self.shows_a_site() || tab.content.leaves_the_page_behind()) && url != "about:blank"
        });
        let front = self.shows_a_site();
        let new_document = std::mem::take(&mut self.new_document);
        let step = self.held.step_in(
            &mut self.permissions,
            address.as_deref(),
            new_document,
            asks,
            front,
        );
        if let Some(had_question) = step.replaced {
            self.question_gone(had_question);
        }
        // The question hangs where the panel does (rule PQ5), so the panel gives way.
        if step
            .outcomes
            .iter()
            .any(|outcome| matches!(outcome, PermissionOutcome::Question(_)))
        {
            self.site.close_panel();
        }
        let _taken = self.permissions.new_day_maybe();
        // A page that watches the position is using the place on each day that it does so (rule
        // PU3), so an allowance of a site that is kept open is not taken back.
        if front &&
            self.engine
                .as_ref()
                .is_some_and(|engine| engine.is_watching() && engine.place().is_some())
        {
            self.permissions.used(&[crate::permission::Kind::Location]);
        }
        self.keep_permissions();
    }

    /// The question closed because its document was replaced (rule PQ9): what the page asked is
    /// refused, nothing is remembered, and the person is told.
    fn question_gone(&mut self, had_question: bool) {
        if had_question {
            self.tabs.active_mut().notice = Some(strings::permission::SAID_GONE.to_owned());
            if matches!(self.focus, Focus::Question(_)) {
                self.focus = Focus::Page;
            }
        }
    }

    /// A click on the page, as the pointer meets it (rules PG1 and PK9): it counts as a click
    /// for the next request, and it closes the question, unless the question has only just
    /// appeared. The click reaches the page either way.
    fn page_clicked(&mut self) -> Task<Message> {
        let Some(question) = self.permissions.question() else {
            self.permissions.click_on_page();
            return Task::none();
        };
        match self.permissions.click_elsewhere() {
            Some(closed) => self.question_closed(&closed, None, question.said_closed()),
            None => Task::none(),
        }
    }

    /// A press of the left button on a part of the window that is not the question (rule PK9): on
    /// the toolbar, say. It closes the question, as a click on the page does, and goes on to what
    /// was pressed. It is not a click on the page, so it does not count for the next request of
    /// a page.
    fn press_outside_question(&mut self) -> Task<Message> {
        let Some(question) = self.permissions.question() else {
            return Task::none();
        };
        match self.permissions.click_outside() {
            Some(closed) => self.question_closed(&closed, None, question.said_closed()),
            None => Task::none(),
        }
    }

    // ---------- the keyboard on the page (issue #331) ----------

    /// Whether key presses go to the page of the web that the engine draws: the keyboard is on
    /// the page (focus rules of issue #117), and the tab shows that page and not one of the
    /// window's own, nor the panel of the site button, which keeps Tab to itself.
    fn page_has_keyboard(&self) -> bool {
        self.engine.is_some() &&
            self.focus == Focus::Page &&
            self.tabs.active().content == Content::Web &&
            self.ours().is_none() &&
            !self.site.is_open()
    }

    /// A key was pressed or released. If the keyboard is on the page, and the key is not one that
    /// the window keeps (the table of commands, and the keys that the person gave a command), the
    /// page gets it. A press that counts for the permission questions is a click on the page for
    /// them (rule PG1).
    fn page_key(&mut self, event: &keyboard::Event) {
        let on_page = self.page_has_keyboard();
        let tab = self.tabs.active();
        let owner = Owner {
            profile: &self.loaded.profile,
            // Escape puts the address back when the field was edited or a message is shown.
            escape_has_work: tab.address_edited || tab.notice.is_some(),
        };
        let Decision::Deliver { event, activation } = self.page_keys.decide(event, &owner, on_page)
        else {
            return;
        };
        if let Some(engine) = &self.engine {
            engine.key(event);
        }
        if activation {
            self.permissions.click_on_page();
        }
    }

    /// What the system's input method composed or committed goes to the field of the page that
    /// takes text, if the keyboard is on the page and a field has asked for an input method.
    fn page_ime(&mut self, event: &input_method::Event) {
        if !self.page_has_keyboard() {
            return;
        }
        let Some(engine) = &self.engine else {
            return;
        };
        if engine.input_area().is_none() {
            return;
        }
        if let Some(ime) = keys::ime_event(event) {
            engine.ime(ime);
        }
    }

    /// Tells the engine that the page has the keyboard, or has not, when that changed.
    fn tell_page_about_the_keyboard(&mut self) {
        let has = self.page_has_keyboard();
        if has != self.page_told {
            self.page_told = has;
            if let Some(engine) = &self.engine {
                engine.set_has_keyboard(has);
            }
        }
    }

    /// Where the system's input method goes: beside the field of the page that takes text, while
    /// the keyboard is on the page.
    fn page_input_field(&self) -> Option<InputField> {
        if !self.page_has_keyboard() {
            return None;
        }
        let area = self.engine.as_ref()?.input_area()?;
        let scale = self.pixel_scale();
        Some(InputField {
            area: Rectangle::new(
                Point::new(area.x / scale, area.y / scale),
                Size::new(area.width / scale, area.height / scale),
            ),
            secret: area.secret,
        })
    }

    /// One of the three answers was pressed, with the pointer, a key or an assistive tool.
    fn answer_question(&mut self, answer: PermissionAnswer) -> Task<Message> {
        let Some(question) = self.permissions.question() else {
            return Task::none();
        };
        match self.permissions.press(answer) {
            (AnswerPressed::Answered(given), Some(closed)) => {
                self.question_closed(&closed, Some(given), question.said_after(given))
            },
            _ => Task::none(),
        }
    }

    /// Escape in the question: it closes without an answer, and nothing is remembered (rules PA7
    /// and PK6).
    fn close_question(&mut self) -> Task<Message> {
        let Some(question) = self.permissions.question() else {
            return Task::none();
        };
        match self.permissions.dismiss() {
            Some(closed) => self.question_closed(&closed, None, question.said_closed()),
            None => Task::none(),
        }
    }

    /// What the window does when a question is over: what the engine asked is answered, the
    /// keyboard goes back to where it was (rule PK7), and the person is told what was done
    /// (rule PS4).
    fn question_closed(
        &mut self,
        closed: &PermissionClosed,
        answer: Option<PermissionAnswer>,
        said: String,
    ) -> Task<Message> {
        self.held.answered(&mut self.permissions, closed, answer);
        self.tabs.active_mut().notice = Some(said);
        self.keep_permissions();
        if matches!(self.focus, Focus::Question(_)) {
            let back = self.question_from;
            return self.set_focus(back);
        }
        Task::none()
    }

    /// "Close" on the card that shows a notification, with the pointer, a key or an assistive
    /// tool: the card goes and the next one, if there is one, takes its place. The keyboard, if
    /// it was on the button, goes to the page.
    fn close_notification(&mut self) -> Task<Message> {
        if !self.notifications.close() {
            return Task::none();
        }
        self.settle_focus().unwrap_or_else(Task::none)
    }

    /// The label beside the site button was pressed. After a blocked request, the panel opens,
    /// with the keyboard on the row of that kind (section 11.1). The label "No place chosen"
    /// opens Settings at the place instead (rule LQ3 of `docs/design/location.md`), in the tab of
    /// the page: Back shows the page again.
    fn blocked_press(&mut self) -> Task<Message> {
        let kind = self
            .permissions
            .blocked_kinds()
            .and_then(|kinds| kinds.first().copied());
        if kind.is_none() && self.engine.as_ref().is_some_and(Engine::told_no_place) {
            return self.open_settings(OpenAt::Place);
        }
        self.site.open_panel();
        self.panel_closed_by_page = false;
        match kind {
            Some(kind) => self.set_focus(Focus::Panel(Control::Remove(kind))),
            None => self.set_focus(Focus::Heading),
        }
    }

    /// "Remove" and "Show the question" in the panel (rules PL3 and PL4).
    fn permission_row_pressed(&mut self, control: Control) -> Option<Task<Message>> {
        match control {
            Control::Remove(kind) => {
                self.permissions.remove(kind);
                // The page that is open is told nothing new, but its document must forget what
                // it was answered, so that the next request asks again (rule PL3).
                if let Some(engine) = &self.engine {
                    engine.reset_permission(kind);
                }
                self.keep_permissions();
                self.tabs.active_mut().notice = None;
                Some(self.set_focus(Focus::Heading))
            },
            Control::Ask(kind) => {
                self.permissions.show_question(kind)?;
                self.site.close_panel();
                self.question_from = Focus::Page;
                Some(self.set_focus(Focus::Question(QuestionStop::Sentence)))
            },
            Control::ChoosePlace => {
                self.site.close_panel();
                Some(self.open_settings(OpenAt::Place))
            },
            _ => None,
        }
    }
}

/// A button that sends a command, with the command's label and key in its tooltip. The container
/// around it has the id that the accessibility tree finds the button's place by: Iced's button
/// passes none of its own on. A click sends [`Message::Pressed`], which also takes the keyboard
/// to the button.
fn command_button(
    paint: Paint,
    command: Command,
    enabled: bool,
    focused: bool,
) -> Element<'static, Message> {
    ring(
        paint,
        container(tooltip(
            button(text(command.label()).size(look::TEXT))
                .height(look::TARGET)
                .style(paint.button())
                .on_press_maybe(enabled.then_some(Message::Pressed(command))),
            container(text(command.hint()).size(look::SMALL_TEXT))
                .padding(look::GAP)
                .style(paint.panel()),
            tooltip::Position::Bottom,
        ))
        .id(widget::Id::new(command.name())),
        focused,
    )
    .into()
}

/// Draws a ring round a control if it has the keyboard. The space for the ring is always there
/// (and is empty when the control does not have the keyboard), so that nothing moves when the
/// keyboard does.
fn ring<'a>(
    paint: Paint,
    control: impl Into<Element<'a, Message>>,
    focused: bool,
) -> iced::widget::Container<'a, Message> {
    container(control)
        .padding(look::RING_WIDTH + look::RING_GAP)
        .style(paint.ring(focused))
}

impl App {
    // ---------- bookmarks (`bookmarks.md`, issue #345) ----------

    /// Whether a tab shows the bookmarks page and the keyboard is on the page.
    fn bookmarks_has_the_keyboard(&self) -> bool {
        self.tabs.active().content == Content::Bookmarks && self.focus == Focus::Page
    }

    /// Shows the bookmarks page in this tab (rule BK5).
    fn show_bookmarks(&mut self, at: BookmarkOpenAt) {
        self.bookmarks.open(at);
        let tab = self.tabs.active_mut();
        tab.content = Content::Bookmarks;
        tab.address = strings::bookmarks::ADDRESS.to_string();
        tab.address_edited = false;
        tab.notice = None;
        self.suggestions = None;
        self.refresh_bookmarks();
    }

    /// The command "Bookmarks": the page is shown, with the keyboard on it.
    fn open_bookmarks(&mut self, at: BookmarkOpenAt) -> Task<Message> {
        self.site.close_panel();
        // There is one bookmarks page in a window, as there is one page of settings: a tab that
        // shows it is brought forward.
        if let Some(place) = self.bookmarks_tab() &&
            place != self.tabs.active_index()
        {
            self.bookmarks.open(at);
            self.suggestions = None;
            return Task::batch([self.show_tab(place), self.set_focus(Focus::Page)]);
        }
        self.show_bookmarks(at);
        self.set_focus(Focus::Page)
    }

    /// The place of the tab that shows the bookmarks page, if one does.
    fn bookmarks_tab(&self) -> Option<usize> {
        self.tabs
            .iter()
            .position(|tab| tab.content == Content::Bookmarks)
    }

    /// Makes the list of what the page shows again, or lets go of it when no tab shows the page.
    fn refresh_bookmarks(&mut self) {
        self.bookmarks_items = if self.tabs.active().content == Content::Bookmarks {
            bookmarks_describe::describe(&self.bookmarks)
        } else {
            Vec::new()
        };
    }

    fn bookmarks_for_tree(&self) -> Option<access::BookmarksTree> {
        if self.tabs.active().content != Content::Bookmarks {
            return None;
        }
        Some(access::BookmarksTree {
            items: self.bookmarks_items.clone(),
            keyboard: bookmarks_describe::keyboard_index(&self.bookmarks, &self.bookmarks_items),
        })
    }

    /// What the star of the address field can do now, and says (rule BK1): it can be pressed
    /// for a page of the web that the engine shows, if bookmarks can be written.
    fn star_state(&self) -> access::Star {
        let tab = self.tabs.active();
        if tab.content != Content::Web || !self.bookmarks.can_write() || self.ours().is_some() {
            return access::Star::default();
        }
        match tab.page.url.as_deref() {
            Some(url) if bookmarks::model::can_keep(url) => access::Star {
                available: true,
                kept: self.bookmarks.kept_at(url).is_some(),
            },
            _ => access::Star::default(),
        }
    }

    /// Makes the picture of the star again if what it is made from has changed.
    fn refresh_star(&mut self) {
        let key = bookmarks_view::star_key(self.paint, self.star_state().kept, self.scale);
        if self.star_picture.as_ref().map(|(cached, _)| cached) != Some(&key) {
            self.star_picture = Some((key, bookmarks_view::star_handle(key)));
        }
    }

    /// Writes the bookmarks if they changed, and says so if they could not be written.
    fn save_bookmarks(&mut self) {
        if let Err(error) =
            bookmarks::write_changes(&mut self.bookmarks, self.bookmarks_store.as_ref())
        {
            eprintln!("preck-shell: the bookmarks could not be written: {error}");
            self.tabs.active_mut().notice = Some(strings::bookmarks::NOT_KEPT.to_owned());
        }
    }

    /// The star, or Ctrl+D: keeps the page on screen (rule BK2), or, if it is kept, opens the
    /// page of bookmarks with that bookmark to edit (rule BK3).
    fn bookmark_this_page(&mut self) -> Task<Message> {
        let tab = self.tabs.active();
        if tab.content != Content::Web || self.ours().is_some() {
            return Task::none();
        }
        let (Some(url), title) = (tab.page.url.clone(), tab.page.title.clone()) else {
            return Task::none();
        };
        if !self.bookmarks.can_write() {
            self.tabs.active_mut().notice = Some(strings::bookmarks::UNREADABLE.to_owned());
            return Task::none();
        }
        match self
            .bookmarks
            .keep(title.as_deref(), &url, bookmarks::now())
        {
            BookmarkKept::New(_) => {
                self.save_bookmarks();
                if self.tabs.active().notice.is_none() {
                    self.tabs.active_mut().notice = self.bookmarks.line.clone();
                }
                Task::none()
            },
            BookmarkKept::Already(path) => self.open_bookmarks(BookmarkOpenAt::Edit(path)),
            BookmarkKept::Refused => Task::none(),
        }
    }

    /// A key that the bookmarks page used, or `None` for one that it did not (Escape with nothing
    /// to do is the window's).
    fn bookmarks_key(&mut self, key: BookmarkKey) -> Option<Task<Message>> {
        self.bookmarks.press(key).then(|| self.bookmarks_changed())
    }

    /// Up, Down, typing and Backspace, for the bookmarks page.
    fn bookmarks_input(&mut self, input: SettingsInput) -> Task<Message> {
        match input {
            SettingsInput::Key(SettingsKey::Up) => {
                self.bookmarks.press(BookmarkKey::Up);
            },
            SettingsInput::Key(SettingsKey::Down) => {
                self.bookmarks.press(BookmarkKey::Down);
            },
            SettingsInput::Key(_) => return Task::none(),
            SettingsInput::Text(typed) => self.bookmarks.text(&typed),
            SettingsInput::Backspace => self.bookmarks.backspace(),
        }
        self.bookmarks_changed()
    }

    /// A stop of the page was pressed with the pointer or an assistive tool.
    fn bookmarks_act(&mut self, stop: BookmarkStop) -> Task<Message> {
        self.site.close_panel();
        let moved = self.set_focus(Focus::Page);
        self.bookmarks.click(stop);
        Task::batch([moved, self.bookmarks_changed()])
    }

    /// What the page changed: the bookmarks are written when they changed, a page that was
    /// pressed is opened, and the list shows the stop that has the keyboard.
    fn bookmarks_changed(&mut self) -> Task<Message> {
        // A file that the page asked to read or write (rule BK13) is read or written first, so
        // that what it brought in is saved with the rest.
        bookmarks::transfer::run(&mut self.bookmarks, bookmarks::now());
        self.save_bookmarks();
        if let Some(address) = self.bookmarks.take_open() {
            self.tabs.active_mut().address = address;
            let opened = self.submit_address();
            return Task::batch([opened, self.set_focus(Focus::Page)]);
        }
        self.refresh_bookmarks();
        let items = &self.bookmarks_items;
        let Some(start) = items
            .iter()
            .position(|item| item.kind == crate::bookmarks::describe::Kind::List)
        else {
            return Task::none();
        };
        let stops: Vec<&BookmarkItem> = items[start..]
            .iter()
            .filter(|item| item.stop.is_some())
            .collect();
        let at = stops
            .iter()
            .position(|item| bookmarks_describe::has_keyboard(&self.bookmarks, item));
        match at {
            Some(at) if stops.len() > 1 => operation::snap_to(
                bookmarks_view::MAIN_ID,
                iced::widget::scrollable::RelativeOffset {
                    x: 0.0,
                    y: at as f32 / (stops.len() - 1) as f32,
                },
            ),
            _ => Task::none(),
        }
    }

    /// Something an assistive tool asked of an item of the bookmarks page.
    fn bookmarks_node_action(&mut self, request: &ActionRequest) -> Task<Message> {
        let Some(stop) = access::bookmarks_item_of(request.target_node)
            .and_then(|index| self.bookmarks_items.get(index))
            .and_then(|item| item.stop.clone())
        else {
            return Task::none();
        };
        eprintln!(
            "preck-shell: an assistive tool asked {:?} of {stop:?} on the bookmarks page",
            request.action
        );
        match request.action {
            AccessAction::Click => self.bookmarks_act(stop),
            _ => {
                if self.bookmarks.stops().contains(&stop) {
                    self.bookmarks.focus = stop;
                }
                let moved = self.set_focus(Focus::Page);
                Task::batch([moved, self.bookmarks_changed()])
            },
        }
    }

    /// Down and Up in the address field while the suggestions are open (section 7.1 of the
    /// address field's specification): the highlight moves, the text does not change.
    fn move_suggestion(&mut self, down: bool) -> Task<Message> {
        let Some((rows, highlighted)) = self.suggestions.as_mut() else {
            return Task::none();
        };
        let count = rows.len();
        *highlighted = match (*highlighted, down) {
            (None, true) => Some(0),
            (Some(row), true) if row + 1 < count => Some(row + 1),
            (Some(0) | None, false) | (Some(_), true) => None,
            (Some(row), false) => Some(row - 1),
        };
        Task::none()
    }

    /// A row of the suggestions was chosen with the pointer or an assistive tool: its page is
    /// opened in this tab, and the keyboard is in the page (section 7.2).
    fn open_suggestion(&mut self, index: usize) -> Task<Message> {
        let Some((rows, _)) = self.suggestions.take() else {
            return Task::none();
        };
        let Some(row) = rows.get(index) else {
            return Task::none();
        };
        self.tabs.active_mut().address = row.url.clone();
        let opened = self.submit_address();
        Task::batch([opened, self.set_focus(Focus::Page)])
    }
}

/// What Iced has to do when the keyboard goes to a control: the address field is Iced's own and
/// is given the keyboard (with all its text selected, as in a browser), and from any other control
/// the keyboard is taken from it, so that typing goes nowhere it should not.
fn focus_task(focus: Focus) -> Task<Message> {
    match focus {
        Focus::Address => Task::batch([
            operation::focus(ADDRESS_ID),
            operation::select_all(ADDRESS_ID),
        ]),
        // The field of the find bar is Iced's too: the text of the last time is selected, so that
        // typing replaces it (rule FP6).
        Focus::Find => Task::batch([
            operation::focus(find::FIELD_ID),
            operation::select_all(find::FIELD_ID),
        ]),
        Focus::Tab(_) |
        Focus::Button(_) |
        Focus::Site |
        Focus::Star |
        Focus::Heading |
        Focus::Panel(_) |
        Focus::Stop(_) |
        Focus::Line(_) |
        Focus::Blocked |
        Focus::Notification |
        Focus::Downloads |
        Focus::Download(_) |
        Focus::Question(_) |
        Focus::Page => widget::operate(widget::operation::focusable::unfocus::<Message>()),
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.downloads.stop_all();
        self.print_stats();
    }
}

/// Writes the two test pages to a new temporary directory. Returns the directory (it is deleted
/// when dropped) and the address of each page.
fn write_test_pages() -> std::io::Result<(TempDir, Url, Url)> {
    let directory = tempfile::Builder::new()
        .prefix("preck-shell-check")
        .tempdir()?;
    let write = |name: &str, contents: &str| -> std::io::Result<Url> {
        let path = directory.path().join(name);
        std::fs::write(&path, contents)?;
        Url::from_file_path(&path)
            .map_err(|()| std::io::Error::other("no file address for the path"))
    };
    let one = write("one.html", PAGE_ONE)?;
    let two = write("two.html", PAGE_TWO)?;
    Ok((directory, one, two))
}

fn save_screenshot(path: &Path, screenshot: &Screenshot) -> Result<String, String> {
    let (width, height) = (screenshot.size.width, screenshot.size.height);
    let pixels = image::RgbaImage::from_raw(width, height, screenshot.rgba.to_vec())
        .ok_or_else(|| "the screenshot has the wrong number of bytes".to_string())?;
    pixels.save(path).map_err(|error| {
        format!(
            "the screenshot could not be saved to {}: {error}",
            path.display()
        )
    })?;
    Ok(format!(
        "a screenshot of the window, {width}x{height} pixels, is in {}",
        path.display()
    ))
}
