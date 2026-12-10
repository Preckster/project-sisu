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

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicI32, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

use dpi::PhysicalSize;
use iced::advanced::image::Handle;
use iced::futures::channel::mpsc::{self, UnboundedReceiver, UnboundedSender};
use iced::futures::{SinkExt, Stream, StreamExt};
use iced::widget::{Stack, button, column, container, operation, row, text, text_input, tooltip};
use iced::window::{self, Screenshot};
use iced::{Element, Fill, Size, Subscription, Task, Theme, event, exit, keyboard, mouse};
use tempfile::TempDir;
use url::Url;

use crate::address::{is_unencrypted, parse_address};
use crate::check::{Action, PAGE_ONE, PAGE_TWO, Script};
use crate::cli::Options;
use crate::commands::{Command, Key, Shortcut};
use crate::engine::{Engine, PageButton, PageWheel};
use crate::look;
use crate::page_view::{PageEvent, PageView};
use crate::stats::Stats;
use crate::strings;
use crate::tab::Tabs;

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

/// Reads a key press as a shortcut, if it is one the window knows. It is given every key press,
/// whether a widget used it or not: Ctrl+L must work while the cursor is in the field, and
/// Escape is what ends editing it.
fn shortcut_of(event: iced::Event, _status: event::Status, _window: window::Id) -> Option<Message> {
    let iced::Event::Keyboard(keyboard::Event::KeyPressed { key, modifiers, .. }) = event else {
        return None;
    };
    let key = match key.as_ref() {
        keyboard::Key::Named(keyboard::key::Named::ArrowLeft) => Key::Left,
        keyboard::Key::Named(keyboard::key::Named::ArrowRight) => Key::Right,
        keyboard::Key::Named(keyboard::key::Named::Enter) => Key::Enter,
        keyboard::Key::Named(keyboard::key::Named::Escape) => Key::Escape,
        keyboard::Key::Named(keyboard::key::Named::F5) => Key::F5,
        keyboard::Key::Named(keyboard::key::Named::F6) => Key::F6,
        keyboard::Key::Character(text) => {
            let mut letters = text.chars();
            match (letters.next(), letters.next()) {
                (Some(letter), None) => Key::Char(letter.to_ascii_lowercase()),
                _ => return None,
            }
        },
        _ => return None,
    };
    Some(Message::Key(Shortcut {
        ctrl: modifiers.control(),
        alt: modifiers.alt(),
        key,
    }))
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
    if !WAKE_PENDING.swap(true, Ordering::SeqCst)
        && let Some(sender) = WAKE_SENDER.get()
    {
        let _ = sender.unbounded_send(());
    }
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
    /// Time passes, while the self-check runs.
    Tick,
    AddressEdited(String),
    /// A button, a key or the self-check asks for a command.
    Command(Command),
    /// A key was pressed that may be a shortcut.
    Key(Shortcut),
    Page(PageEvent),
    /// Physical pixels to a logical one.
    Scale(f32),
    Screenshot(Screenshot),
}

struct App {
    options: Options,
    engine: Option<Engine>,
    /// Why there is no engine, if there is none.
    problem: Option<String>,
    /// The tabs of the window: one, for now. The page, its address and the message about the
    /// address belong to the tab.
    tabs: Tabs,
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
    script: Option<Script>,
    screenshot_path: Option<PathBuf>,
    /// The timing of redraws of the window, which `--stats` runs after the self-check.
    bench: Option<Bench>,
    started: Instant,
    stats: Stats,
    stats_printed: bool,
    /// Keeps the self-check's test pages until the window closes.
    _pages: Option<TempDir>,
}

/// Opens the window and runs until it is closed. Returns when the window is gone.
pub fn run(options: Options) -> iced::Result {
    let (width, height) = options.size;
    iced::application(move || App::boot(options.clone()), App::update, App::view)
        .title(App::title)
        .subscription(App::subscription)
        .theme(|_: &App| Theme::Light)
        .window_size(Size::new(width as f32, height as f32))
        .run()
}

impl App {
    fn boot(options: Options) -> (App, Task<Message>) {
        let (sender, receiver) = mpsc::unbounded();
        let _ = WAKE_SENDER.set(sender);
        if let Ok(mut slot) = WAKE_RECEIVER.lock() {
            *slot = Some(receiver);
        }

        let mut app = App {
            engine: None,
            problem: None,
            tabs: Tabs::default(),
            demo_panel: false,
            frame: None,
            frames: 0,
            redraws: 0,
            scale: 1.0,
            page_size: None,
            script: None,
            screenshot_path: None,
            bench: None,
            started: Instant::now(),
            stats: Stats::default(),
            stats_printed: false,
            _pages: None,
            options,
        };

        let start = app.choose_start_page();
        let size = PhysicalSize::new(
            app.options.size.0,
            app.options
                .size
                .1
                .saturating_sub(look::CHROME_HEIGHT)
                .max(1),
        );
        match Engine::new(wake, size, 1.0, start) {
            Ok(engine) => app.engine = Some(engine),
            Err(error) => {
                eprintln!("preck-shell: {error}");
                app.problem = Some(error.to_string());
                if app.script.is_some() {
                    EXIT_CODE.store(1, Ordering::Relaxed);
                    return (app, exit());
                }
            },
        }
        (app, Task::none())
    }

    /// Decides which page to open, and sets up the script if there is one.
    fn choose_start_page(&mut self) -> Url {
        if self.options.check {
            match write_test_pages() {
                Ok((directory, one, two)) => {
                    self.script = Some(Script::check(
                        one.to_string(),
                        two.to_string(),
                        self.options.screenshot.clone(),
                    ));
                    self._pages = Some(directory);
                    self.tabs.active_mut().address = one.to_string();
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

        let blank = Url::parse("about:blank").expect("a fixed address");
        let Some(typed) = self.options.address.clone() else {
            if let Some(path) = self.options.screenshot.clone() {
                self.script = Some(Script::screenshot_only(path));
            }
            return blank;
        };
        match parse_address(&typed) {
            Ok(url) => {
                self.tabs.active_mut().address = url.to_string();
                if let Some(path) = self.options.screenshot.clone() {
                    self.script = Some(Script::screenshot_only(path));
                }
                url
            },
            Err(error) => {
                eprintln!("preck-shell: {typed:?}: {error}");
                let tab = self.tabs.active_mut();
                tab.address = typed;
                tab.notice = Some(error.to_string());
                blank
            },
        }
    }

    fn title(&self) -> String {
        strings::window_title(self.tabs.active().page.title.as_deref())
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
        if self.script.is_some() {
            // The script is looked at once for every picture the window draws, which also gives
            // the time-out something to count with.
            subscriptions.push(window::frames().map(|_| Message::Tick));
        }
        Subscription::batch(subscriptions)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Wake => {
                // Cleared first: a wake-up that arrives while the engine works starts another round.
                WAKE_PENDING.store(false, Ordering::SeqCst);
                self.pump()
            },
            Message::Tick => {
                self.redraws += 1;
                self.pump()
            },
            Message::AddressEdited(typed) => {
                let tab = self.tabs.active_mut();
                tab.address = typed;
                tab.address_edited = true;
                tab.notice = None;
                Task::none()
            },
            Message::Command(command) => self.run(command),
            Message::Key(shortcut) => match Command::for_shortcut(shortcut) {
                // Enter is the address field's own: it sends the command when the field has the
                // focus, and does nothing anywhere else.
                Some(Command::GoToAddress) | None => Task::none(),
                Some(command) => self.run(command),
            },
            Message::Page(event) => self.page_event(event),
            Message::Scale(scale) => {
                if scale > 0.0 {
                    self.scale = scale;
                    self.apply_size();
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
                self.perform(action)
            },
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let tab = self.tabs.active();
        let engine_running = self.engine.is_some();

        // The row where tabs will go. It is its own part of the layout, so that moving it into the
        // title bar later is a change to this one row. It shows the one tab there is.
        let tab_row = row(self.tabs.iter().map(|tab| -> Element<'_, Message> {
            container(text(tab.label(strings::NO_TITLE)).size(look::SMALL_TEXT))
                .padding([4.0, look::GAP * 2.0])
                .style(container::bordered_box)
                .into()
        }))
        .spacing(look::GAP);

        let toolbar = row![
            command_button(Command::Back, tab.page.can_go_back),
            command_button(Command::Forward, tab.page.can_go_forward),
            command_button(Command::Reload, engine_running),
            text_input(strings::ADDRESS_PLACEHOLDER, &tab.address)
                .id(ADDRESS_ID)
                .on_input(Message::AddressEdited)
                .on_submit(Message::Command(Command::GoToAddress))
                .size(look::TEXT)
                .padding(look::GAP),
        ]
        .spacing(look::GAP)
        .align_y(iced::Center);
        let toolbar = if is_unencrypted(&tab.address) {
            toolbar.push(text(strings::NOT_ENCRYPTED).size(look::SMALL_TEXT))
        } else {
            toolbar
        };

        // What the window has to say about the page. It is drawn over the page, in its corner, by
        // Iced: the page is a picture inside Iced's own drawing, so anything of the interface
        // can cover it.
        let status = if self.demo_panel {
            Some(strings::OVERLAY_DEMO.to_string())
        } else if let Some(problem) = &self.problem {
            Some(problem.clone())
        } else if let Some(notice) = &tab.notice {
            Some(notice.clone())
        } else if self.engine.as_ref().is_some_and(Engine::is_loading) {
            Some(strings::LOADING.to_string())
        } else {
            None
        };
        let mut page = Stack::new()
            .push(PageView::new(self.frame.as_ref(), Message::Page))
            .width(Fill)
            .height(Fill);
        if let Some(status) = status {
            page = page.push(
                container(
                    container(text(status).size(look::SMALL_TEXT))
                        .padding(look::PANEL_PADDING)
                        .style(container::rounded_box),
                )
                .padding(look::GAP)
                .align_left(Fill)
                .align_bottom(Fill),
            );
        }

        column![tab_row, toolbar, page]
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

        if let Some(frame) = engine.take_frame() {
            let started = Instant::now();
            let (width, height, timing) = (frame.width, frame.height, frame.timing);
            self.frame = Some(Handle::from_rgba(width, height, frame.rgba));
            self.frames += 1;
            self.stats.record(timing, started.elapsed(), width, height);
        }

        let page = engine.page();
        let tab = self.tabs.active_mut();
        if page.url != tab.page.url
            && let Some(url) = &page.url
        {
            tab.address = url.clone();
            tab.address_edited = false;
            tab.notice = None;
        }
        tab.page = page;

        if self.script.is_some() && self.started.elapsed() > CHECK_TIMEOUT {
            let waiting_for = self.script.as_ref().map_or("nothing", Script::waiting_for);
            return self.perform(Action::Finish(Err(format!(
                "timed out after {} s, waiting for {waiting_for}",
                CHECK_TIMEOUT.as_secs()
            ))));
        }
        let Some(script) = self.script.as_mut() else {
            return Task::none();
        };
        match script.poll(&self.tabs.active().page, self.frames, self.redraws) {
            Some(action) => self.perform(action),
            None => Task::none(),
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
            Action::Screenshot(path) => {
                self.screenshot_path = Some(path);
                screenshot_task()
            },
            Action::Finish(result) => {
                if let Some(script) = &self.script {
                    for line in script.report() {
                        println!("ok: {line}");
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
        if ended.is_some()
            && let Some(started) = bench.started.take()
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
            Command::GoToAddress => self.submit_address(),
            Command::FocusAddress => {
                return Task::batch([
                    operation::focus(ADDRESS_ID),
                    operation::select_all(ADDRESS_ID),
                ]);
            },
            Command::Cancel => {
                let tab = self.tabs.active_mut();
                if tab.address_edited || tab.notice.is_some() {
                    tab.restore_address();
                }
            },
        }
        Task::none()
    }

    fn submit_address(&mut self) {
        let tab = self.tabs.active_mut();
        match parse_address(&tab.address) {
            Ok(url) => {
                tab.notice = None;
                tab.address = url.to_string();
                tab.address_edited = false;
                if let Some(engine) = &self.engine {
                    engine.load(url);
                }
            },
            Err(error) => tab.notice = Some(error.to_string()),
        }
    }

    fn page_event(&mut self, event: PageEvent) -> Task<Message> {
        let scale = self.scale;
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
            },
            PageEvent::Wheel { delta, point } => {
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
        let width = (size.width * self.scale).round().max(1.0) as u32;
        let height = (size.height * self.scale).round().max(1.0) as u32;
        engine.resize(PhysicalSize::new(width, height), self.scale);
    }

    fn print_stats(&mut self) {
        if self.options.stats && !self.stats_printed {
            self.stats_printed = true;
            print!("{}", self.stats.report());
        }
    }
}

/// A button that sends a command, with the command's label and key in its tooltip.
fn command_button(command: Command, enabled: bool) -> Element<'static, Message> {
    tooltip(
        button(text(command.label()).size(look::TEXT))
            .height(look::TARGET)
            .on_press_maybe(enabled.then_some(Message::Command(command))),
        container(text(command.hint()).size(look::SMALL_TEXT))
            .padding(look::GAP)
            .style(container::rounded_box),
        tooltip::Position::Bottom,
    )
    .into()
}

impl Drop for App {
    fn drop(&mut self) {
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
