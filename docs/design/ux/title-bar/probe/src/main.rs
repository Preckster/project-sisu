// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Probe: can Iced, as published, put the row of tabs in the title bar on Windows and keep what
//! Windows gives a title bar for free?
//!
//! ```text
//! title-bar-probe --mode system|iced|frame|bare|full [--exit-after SECONDS]
//! ```
//!
//! The modes are the answers that are possible without changing Iced:
//!
//! - `system`: Windows' own title bar, with the row of tabs below it. What the browser has
//!   today (issue #55), and the baseline: what "for free" means.
//! - `iced`: no title bar (`decorations: false`), and the row of tabs drawn at the top with
//!   nothing but what Iced offers: a drag, a double click, the system menu and the three
//!   buttons are Iced's own `window::` tasks, and the edges are narrow strips that start a
//!   resize.
//! - `frame`: no title bar either, and the same row, but the window is subclassed (`frame.rs`)
//!   so that Windows is *told* what each part of the row is (`WM_NCHITTEST`): the empty part
//!   of the row is the caption, the three buttons are the caption buttons, the edges are the
//!   window's edges. Windows then does the dragging, the double click, the system menu and the
//!   snap layouts itself. This mode also asks the window manager of Windows for a one pixel frame
//!   (`DwmExtendFrameIntoClientArea`), which gives a window with no title bar its shadow.
//! - `bare`: as `frame`, without that call.
//! - `full`: as `frame`, and the subclass shows the system menu itself on a right click on the
//!   empty part of the bar (what `frame` was found not to do).
//!
//! In every mode the row has the same look and the same sizes (`frame.rs`: `BAR_HEIGHT` and the
//! rest), one tab that counts its presses, and, under the row, a page that says what Windows told
//! the program about colours (a high-contrast theme). Every line the probe prints starts with
//! `title-bar-probe:`. `docs/design/ux/title-bar.md` says what was found.

mod frame;

use std::time::{Duration, Instant};

use iced::mouse::Interaction;
use iced::widget::space;
use iced::widget::{button, column, container, mouse_area, row, stack, text};
use iced::window::Direction;
use iced::{
    Background, Border, Color, Element, Fill, Length, Padding, Size, Subscription, Task, Theme,
    window,
};

use crate::frame::{BAR_HEIGHT, BUTTON_WIDTH, EDGE};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Mode {
    System,
    Iced,
    Frame,
    Bare,
    Full,
}

impl Mode {
    fn name(self) -> &'static str {
        match self {
            Mode::System => "system",
            Mode::Iced => "iced",
            Mode::Frame => "frame",
            Mode::Bare => "bare",
            Mode::Full => "full",
        }
    }
}

#[derive(Clone, Copy)]
struct Options {
    mode: Mode,
    exit_after: Option<Duration>,
}

#[derive(Clone, Debug)]
enum Message {
    Window(Option<window::Id>),
    Installed(Result<String, String>),
    Tick(Instant),
    TabPressed,
    Drag,
    ToggleMaximise,
    SystemMenu,
    Minimise,
    Close,
    Resize(Direction),
}

/// The colours of the row and the page.
struct Palette {
    bar: Color,
    bar_text: Color,
    tab: Color,
    tab_text: Color,
    page: Color,
    page_text: Color,
    hover: Color,
    hover_text: Color,
    close_hover: Color,
}

impl Palette {
    fn normal() -> Palette {
        Palette {
            bar: Color::from_rgb8(0xde, 0xe1, 0xe6),
            bar_text: Color::from_rgb8(0x20, 0x21, 0x24),
            tab: Color::WHITE,
            tab_text: Color::from_rgb8(0x20, 0x21, 0x24),
            page: Color::WHITE,
            page_text: Color::from_rgb8(0x20, 0x21, 0x24),
            hover: Color::from_rgb8(0xc8, 0xcb, 0xd0),
            hover_text: Color::from_rgb8(0x20, 0x21, 0x24),
            close_hover: Color::from_rgb8(0xe8, 0x11, 0x23),
        }
    }

    /// What a program that follows the system's colours does when Windows has a high-contrast
    /// theme on: the window's, the button's and the highlight's colours, and no others.
    fn contrast(rgb: [[u8; 3]; 6]) -> Palette {
        let colour = |index: usize| Color::from_rgb8(rgb[index][0], rgb[index][1], rgb[index][2]);
        let (window, window_text, face, face_text, highlight, highlight_text) = (
            colour(0),
            colour(1),
            colour(2),
            colour(3),
            colour(4),
            colour(5),
        );
        Palette {
            bar: face,
            bar_text: face_text,
            tab: window,
            tab_text: window_text,
            page: window,
            page_text: window_text,
            hover: highlight,
            hover_text: highlight_text,
            close_hover: highlight,
        }
    }
}

struct App {
    options: Options,
    started: Instant,
    window: Option<window::Id>,
    tab_presses: u32,
    generation: u32,
    contrast: bool,
    rgb: [[u8; 3]; 6],
    attached: String,
}

impl App {
    fn new(options: Options) -> (App, Task<Message>) {
        (
            App {
                options,
                started: Instant::now(),
                window: None,
                tab_presses: 0,
                generation: 0,
                contrast: false,
                rgb: [[0; 3]; 6],
                attached: "not yet".to_owned(),
            },
            window::oldest().map(Message::Window),
        )
    }

    fn custom_frame(&self) -> bool {
        matches!(self.options.mode, Mode::Frame | Mode::Bare | Mode::Full)
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        // Windows' own system menu, a drag, a resize: the window's id is needed for all of them.
        let id = self.window;
        match message {
            Message::Window(found) => {
                self.window = found;
                let Some(id) = found else {
                    return Task::none();
                };
                // The subclass is attached from inside the window's own thread, as the adapter
                // for UI Automation is in the browser.
                let custom_frame = self.custom_frame();
                let dwm = matches!(self.options.mode, Mode::Frame | Mode::Full);
                let own_menu = self.options.mode == Mode::Full;
                return window::run(id, move |window| {
                    frame::install(window, custom_frame, dwm, own_menu)
                })
                .map(Message::Installed);
            },
            Message::Installed(result) => {
                self.attached = match result {
                    Ok(text) => text,
                    Err(text) => format!("failed: {text}"),
                };
                println!("title-bar-probe: {}", self.attached);
            },
            Message::Tick(now) => {
                let (contrast, generation, rgb) = frame::system_colours();
                if generation != self.generation {
                    self.generation = generation;
                    self.contrast = contrast;
                    self.rgb = rgb;
                    println!(
                        "title-bar-probe: colours read (reading {generation}): high contrast {}, window {:?}, window text {:?}, button face {:?}, highlight {:?}",
                        if contrast { "on" } else { "off" },
                        rgb[0],
                        rgb[1],
                        rgb[2],
                        rgb[4]
                    );
                }
                if let Some(limit) = self.options.exit_after
                    && now.duration_since(self.started) > limit
                {
                    return iced::exit();
                }
            },
            Message::TabPressed => {
                self.tab_presses += 1;
                println!(
                    "title-bar-probe: the tab was pressed ({} so far)",
                    self.tab_presses
                );
            },
            Message::Drag => {
                println!("title-bar-probe: Iced was asked to drag the window");
                if let Some(id) = id {
                    return window::drag(id);
                }
            },
            Message::ToggleMaximise => {
                println!("title-bar-probe: Iced was asked to maximise or restore the window");
                if let Some(id) = id {
                    return window::toggle_maximize(id);
                }
            },
            Message::SystemMenu => {
                println!("title-bar-probe: Iced was asked to show the system menu");
                if let Some(id) = id {
                    return window::show_system_menu(id);
                }
            },
            Message::Minimise => {
                println!("title-bar-probe: Iced was asked to minimise the window");
                if let Some(id) = id {
                    return window::minimize(id, true);
                }
            },
            Message::Close => {
                println!("title-bar-probe: Iced was asked to close the window");
                if let Some(id) = id {
                    return window::close(id);
                }
            },
            Message::Resize(direction) => {
                println!("title-bar-probe: Iced was asked to resize the window: {direction:?}");
                if let Some(id) = id {
                    return window::drag_resize(id, direction);
                }
            },
        }
        Task::none()
    }

    fn palette(&self) -> Palette {
        if self.contrast {
            Palette::contrast(self.rgb)
        } else {
            Palette::normal()
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let palette = self.palette();
        let mode = self.options.mode;

        let tab = container(
            button(text("New tab").color(palette.tab_text))
                .on_press(Message::TabPressed)
                .width(200)
                .height(BAR_HEIGHT - 8.0)
                .style({
                    let (background, border_colour) = (palette.tab, palette.tab_text);
                    move |_theme, _status| button::Style {
                        background: Some(Background::Color(background)),
                        text_color: border_colour,
                        border: Border {
                            color: border_colour,
                            width: 1.0,
                            radius: 6.0.into(),
                        },
                        ..button::Style::default()
                    }
                }),
        )
        .padding(Padding {
            top: 8.0,
            right: 0.0,
            bottom: 0.0,
            left: 8.0,
        });

        let blank: Element<'_, Message> = space().width(Fill).height(Fill).into();
        let blank = match mode {
            Mode::Iced => mouse_area(blank)
                .on_press(Message::Drag)
                .on_double_click(Message::ToggleMaximise)
                .on_right_press(Message::SystemMenu)
                .into(),
            _ => blank,
        };

        let mut bar = row![tab, blank].height(BAR_HEIGHT);
        let hover = frame::hover();
        for (number, label, message) in [
            (1, "-", Message::Minimise),
            (2, "[]", Message::ToggleMaximise),
            (3, "x", Message::Close),
        ] {
            let hovered = hover == number;
            let (background, foreground) = match (hovered, number) {
                (true, 3) => (Some(palette.close_hover), palette.hover_text),
                (true, _) => (Some(palette.hover), palette.hover_text),
                (false, _) => (None, palette.bar_text),
            };
            let face = container(text(label).color(foreground))
                .center_x(BUTTON_WIDTH)
                .center_y(BAR_HEIGHT)
                .style(move |_theme| container::Style {
                    background: background.map(Background::Color),
                    ..container::Style::default()
                });
            bar = match mode {
                // Drawn by the probe and pressed through Windows' own messages.
                Mode::Frame | Mode::Bare | Mode::Full => bar.push(face),
                // Iced's own buttons, which send the window's tasks.
                Mode::Iced => bar.push(
                    button(text(label).color(palette.bar_text))
                        .on_press(message)
                        .width(BUTTON_WIDTH)
                        .height(BAR_HEIGHT)
                        .style({
                            let (face, text_colour, hover) =
                                (palette.bar, palette.bar_text, palette.hover);
                            move |_theme, status| button::Style {
                                background: Some(Background::Color(match status {
                                    button::Status::Hovered | button::Status::Pressed => hover,
                                    _ => face,
                                })),
                                text_color: text_colour,
                                border: Border::default(),
                                ..button::Style::default()
                            }
                        }),
                ),
                Mode::System => bar,
            };
        }
        let bar = container(bar).width(Fill).height(BAR_HEIGHT).style({
            let (background, text_colour) = (palette.bar, palette.bar_text);
            move |_theme| container::Style {
                background: Some(Background::Color(background)),
                text_color: Some(text_colour),
                ..container::Style::default()
            }
        });

        let (on, _, rgb) = frame::system_colours();
        let page = container(
            column![
                text(format!("Mode: {}", self.options.mode.name())).size(24),
                text(format!("Subclass: {}", self.attached)),
                text(format!("The tab was pressed {} times.", self.tab_presses)),
                text(format!(
                    "Windows says: high contrast {}. Window colour {:02x}{:02x}{:02x}, text {:02x}{:02x}{:02x}.",
                    if on { "on" } else { "off" },
                    rgb[0][0],
                    rgb[0][1],
                    rgb[0][2],
                    rgb[1][0],
                    rgb[1][1],
                    rgb[1][2],
                )),
            ]
            .spacing(8),
        )
        .padding(16)
        .width(Fill)
        .height(Fill)
        .style({
            let (background, text_colour) = (palette.page, palette.page_text);
            move |_theme| container::Style {
                background: Some(Background::Color(background)),
                text_color: Some(text_colour),
                ..container::Style::default()
            }
        });

        let content: Element<'_, Message> = column![bar, page].into();
        if mode != Mode::Iced {
            return content;
        }

        // With nothing but Iced, a window with no frame has no edges to take hold of. These
        // strips are put over the window and start the system's resize.
        let strip = |width: Length, height: Length, direction: Direction, look: Interaction| {
            mouse_area(space().width(width).height(height))
                .on_press(Message::Resize(direction))
                .interaction(look)
        };
        let edge = EDGE;
        let right = row![
            space().width(Fill),
            strip(
                edge.into(),
                Fill,
                Direction::East,
                Interaction::ResizingHorizontally
            )
        ];
        let bottom = column![
            space().height(Fill),
            strip(
                Fill,
                edge.into(),
                Direction::South,
                Interaction::ResizingVertically
            )
        ];
        let corner = column![
            space().height(Fill),
            row![
                space().width(Fill),
                strip(
                    (edge * 2.0).into(),
                    (edge * 2.0).into(),
                    Direction::SouthEast,
                    Interaction::ResizingDiagonallyDown
                )
            ]
        ];
        stack![content, right, bottom, corner].into()
    }

    fn subscription(&self) -> Subscription<Message> {
        // The window is woken often enough to draw what Windows' own messages changed (which
        // caption button the mouse is over, the colours of a high-contrast theme).
        iced::time::every(Duration::from_millis(100)).map(Message::Tick)
    }
}

fn options() -> Result<Options, String> {
    let mut options = Options {
        mode: Mode::System,
        exit_after: None,
    };
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--mode" => {
                options.mode = match args.next().as_deref() {
                    Some("system") => Mode::System,
                    Some("iced") => Mode::Iced,
                    Some("frame") => Mode::Frame,
                    Some("bare") => Mode::Bare,
                    Some("full") => Mode::Full,
                    other => {
                        return Err(format!("--mode takes system, iced or frame, not {other:?}"));
                    },
                };
            },
            "--exit-after" => {
                let seconds: u64 = args
                    .next()
                    .and_then(|text| text.parse().ok())
                    .ok_or("--exit-after takes a number of seconds")?;
                options.exit_after = Some(Duration::from_secs(seconds));
            },
            other => return Err(format!("unknown argument {other:?}")),
        }
    }
    Ok(options)
}

fn main() -> iced::Result {
    let options = match options() {
        Ok(options) => options,
        Err(message) => {
            eprintln!("title-bar-probe: {message}");
            std::process::exit(2);
        },
    };
    let mode = options.mode;
    println!(
        "title-bar-probe: started, process {}, mode {}; Iced 0.14.0 as published",
        std::process::id(),
        mode.name()
    );
    iced::application(move || App::new(options), App::update, App::view)
        .title(move |_: &App| format!("Title bar probe ({})", mode.name()))
        .subscription(App::subscription)
        .theme(|_: &App| Theme::Light)
        .window(window::Settings {
            size: Size::new(900.0, 600.0),
            decorations: mode == Mode::System,
            ..window::Settings::default()
        })
        .run()
}
