// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Second probe: the toolbar of the first probe, on a fork of Iced that has accessibility
//! built into its widgets (plushie-iced 0.8.4, with its `a11y` feature).
//!
//! There is no accessibility code in this file. Whatever UI Automation finds in the window,
//! the fork put there. The only things said for a screen reader's sake are the two `label`
//! calls on the buttons that show a sign instead of a word.
//!
//! Every line the probe prints starts with `fork-probe:`. docs/design/accessibility-route.md
//! says what was found.

use iced::widget::{button, column, row, text, text_input};
use iced::{Center, Element, Size, window};

#[derive(Clone, Debug)]
enum Message {
    Back,
    Forward,
    Reload,
    AddressEdited(String),
    AddressSubmitted,
}

struct App {
    address: String,
    status: String,
    /// The addresses that were shown, oldest first, and which of them is shown now.
    history: Vec<String>,
    position: usize,
}

impl App {
    fn new() -> App {
        let history = vec![
            "https://example.org/first".to_owned(),
            "https://example.org/second".to_owned(),
        ];
        App {
            address: history[1].clone(),
            status: format!("Showing {}", history[1]),
            history,
            position: 1,
        }
    }

    fn show(&mut self, position: usize, how: &str) {
        self.position = position;
        self.address = self.history[position].clone();
        self.status = format!("{how} {}", self.address);
    }

    fn update(&mut self, message: Message) {
        match message {
            Message::Back => {
                println!("fork-probe: Back was pressed");
                self.show(self.position - 1, "Went back to");
            },
            Message::Forward => {
                println!("fork-probe: Forward was pressed");
                self.show(self.position + 1, "Went forward to");
            },
            Message::Reload => {
                println!("fork-probe: Reload was pressed");
                self.show(self.position, "Loaded again");
            },
            Message::AddressEdited(address) => {
                println!("fork-probe: the address field now holds: {address}");
                self.address = address;
            },
            Message::AddressSubmitted => {
                println!("fork-probe: the address was submitted: {}", self.address);
                self.history.truncate(self.position + 1);
                self.history.push(self.address.clone());
                self.show(self.history.len() - 1, "Showing");
            },
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let can_go_back = self.position > 0;
        let can_go_forward = self.position + 1 < self.history.len();
        let name = self.history[self.position]
            .rsplit('/')
            .next()
            .unwrap_or_default();

        column![
            row![
                button(text("<"))
                    .label("Back")
                    .on_press_maybe(can_go_back.then_some(Message::Back)),
                button(text(">"))
                    .label("Forward")
                    .on_press_maybe(can_go_forward.then_some(Message::Forward)),
                button(text("Reload")).on_press(Message::Reload),
                // The fork names a text field after its placeholder.
                text_input("Address", &self.address)
                    .on_input(Message::AddressEdited)
                    .on_submit(Message::AddressSubmitted),
            ]
            .spacing(8)
            .padding(6)
            .align_y(Center),
            text(&self.status).size(14),
            text(format!("The {name} page")).size(30),
            text("This text stands in for a page."),
        ]
        .into()
    }
}

fn main() -> iced::Result {
    println!(
        "fork-probe: started, process {}; plushie-iced 0.8.4 with its a11y feature",
        std::process::id()
    );
    iced::application(App::new, App::update, App::view)
        .title("Accessibility probe on the fork")
        .window(window::Settings {
            size: Size::new(900.0, 600.0),
            ..window::Settings::default()
        })
        .run()
}
