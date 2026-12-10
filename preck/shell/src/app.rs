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
use iced::widget::{button, column, row, text, text_input};
use iced::window::{self, Screenshot};
use iced::{Element, Fill, Size, Subscription, Task, Theme, exit, mouse};
use tempfile::TempDir;
use url::Url;

use crate::address::parse_address;
use crate::check::{Action, PAGE_ONE, PAGE_TWO, Script};
use crate::cli::Options;
use crate::engine::{Engine, PageButton, PageWheel};
use crate::page::PageState;
use crate::page_view::{PageEvent, PageView};
use crate::stats::Stats;

/// How long the self-check may take before it counts as failed.
const CHECK_TIMEOUT: Duration = Duration::from_secs(120);

/// The height that the address bar and the status line take from the window, used only to guess
/// the size of the page before the window has reported the real one.
const CHROME_HEIGHT: u32 = 90;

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
    AddressSubmitted,
    Back,
    Forward,
    Reload,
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
    /// What is in the address bar.
    address: String,
    /// A message for the status line: an address that was refused.
    notice: Option<String>,
    page: PageState,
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
            address: String::new(),
            notice: None,
            page: PageState::default(),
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
            app.options.size.1.saturating_sub(CHROME_HEIGHT).max(1),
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
                    self.address = one.to_string();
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
                self.address = url.to_string();
                if let Some(path) = self.options.screenshot.clone() {
                    self.script = Some(Script::screenshot_only(path));
                }
                url
            },
            Err(error) => {
                eprintln!("preck-shell: {typed:?}: {error}");
                self.address = typed;
                self.notice = Some(error.to_string());
                blank
            },
        }
    }

    fn title(&self) -> String {
        match self.page.title.as_deref() {
            Some(title) if !title.is_empty() => format!("{title} - Preck"),
            _ => "Preck".to_string(),
        }
    }

    fn subscription(&self) -> Subscription<Message> {
        let mut subscriptions = vec![
            Subscription::run(wake_messages),
            window::events().filter_map(|(_, event)| match event {
                window::Event::Rescaled(scale) => Some(Message::Scale(scale)),
                _ => None,
            }),
        ];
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
                self.address = typed;
                self.notice = None;
                Task::none()
            },
            Message::AddressSubmitted => {
                self.submit_address();
                Task::none()
            },
            Message::Back => {
                if let Some(engine) = &self.engine {
                    engine.go_back();
                }
                Task::none()
            },
            Message::Forward => {
                if let Some(engine) = &self.engine {
                    engine.go_forward();
                }
                Task::none()
            },
            Message::Reload => {
                if let Some(engine) = &self.engine {
                    engine.reload();
                }
                Task::none()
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
        let engine_running = self.engine.is_some();
        let toolbar = row![
            button("Back").on_press_maybe(self.page.can_go_back.then_some(Message::Back)),
            button("Forward").on_press_maybe(self.page.can_go_forward.then_some(Message::Forward)),
            button("Reload").on_press_maybe(engine_running.then_some(Message::Reload)),
            text_input("Type an address, then press Enter", &self.address)
                .on_input(Message::AddressEdited)
                .on_submit(Message::AddressSubmitted)
                .padding(6),
        ]
        .spacing(6)
        .align_y(iced::Center);

        let status = if let Some(problem) = &self.problem {
            problem.clone()
        } else if let Some(notice) = &self.notice {
            notice.clone()
        } else if self.engine.as_ref().is_some_and(Engine::is_loading) {
            "Loading...".to_string()
        } else {
            String::new()
        };

        column![
            toolbar,
            PageView::new(self.frame.as_ref(), Message::Page),
            text(status).size(13),
        ]
        .spacing(6)
        .padding(6)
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
        if page.url != self.page.url
            && let Some(url) = &page.url
        {
            self.address = url.clone();
            self.notice = None;
        }
        self.page = page;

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
        match script.poll(&self.page, self.frames, self.redraws) {
            Some(action) => self.perform(action),
            None => Task::none(),
        }
    }

    /// Does what the script asks.
    fn perform(&mut self, action: Action) -> Task<Message> {
        match action {
            Action::TypeAddress(typed) => {
                self.address = typed;
                self.submit_address();
                Task::none()
            },
            Action::Back => {
                if let Some(engine) = &self.engine {
                    engine.go_back();
                }
                Task::none()
            },
            Action::Forward => {
                if let Some(engine) = &self.engine {
                    engine.go_forward();
                }
                Task::none()
            },
            Action::Reload => {
                if let Some(engine) = &self.engine {
                    engine.reload();
                }
                Task::none()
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

    fn submit_address(&mut self) {
        match parse_address(&self.address) {
            Ok(url) => {
                self.notice = None;
                self.address = url.to_string();
                if let Some(engine) = &self.engine {
                    engine.load(url);
                }
            },
            Err(error) => self.notice = Some(error.to_string()),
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
