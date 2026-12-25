// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The first-run screen (`docs/design/first-run.md`): which view is shown, what the keys do,
//! what is written when it is finished, and what a screen reader is given. Nothing here knows of
//! Iced or of the engine; `first_run_view.rs` draws it and `first_run_window.rs` runs it.
//!
//! The screen runs as a program of its own, before the window (rule FR2): the program that was
//! started writes nothing, starts no engine and sends nothing until that one has ended with a
//! mode ([`exit_code`]).

use std::io;
use std::path::Path;
use std::time::Duration;

use accesskit::{Action, Node, NodeId, Role, Toggled, TreeId, TreeInfo, TreeUpdate};
use serde_json::{Value, json};

use crate::data_folder::{self, Opened};
use crate::settings::profile::{Context, choose_mode};
use crate::settings::store::Store;
use crate::settings::tree::Mode;
use crate::settings::window as settings_window;
use crate::strings::{self, first_run as words, legal};

/// Whether a normal start shows the screen. It does not while the legal wording is still to be
/// written (rule FN9): `--first-run` asks for it. `etc/ci/check_legal_texts.py` reads this line
/// and fails a release build that has it on while a marked place is left.
pub const SHOWN_BY_DEFAULT: bool = false;

/// The record in the profile (rule FR9).
pub const RECORD_FILE: &str = "first-run.json";

/// The option that the program adds when it starts itself to show the screen.
pub const SCREEN_OPTION: &str = "--first-run-screen";

/// Whether the profile has a record of a finished screen.
pub fn is_finished(folder: &Path) -> bool {
    std::fs::read_to_string(folder.join(RECORD_FILE))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
        .is_some_and(|record| {
            record["entries"]
                .as_array()
                .is_some_and(|entries| !entries.is_empty())
        })
}

/// The exit code of the screen's program. Every other code, and 0, is "nothing was finished".
pub fn exit_code(mode: Mode) -> u8 {
    match mode {
        Mode::UserFriendly => 10,
        Mode::PrivacyFirst => 11,
    }
}

pub fn mode_of_exit(code: i32) -> Option<Mode> {
    Mode::ALL
        .into_iter()
        .find(|mode| i32::from(exit_code(*mode)) == code)
}

/// The one write (rule FR5): the mode's settings and the record, in a folder that no other
/// window uses.
pub fn finish(folder: &Path, mode: Mode, context: &Context, date: &str) -> io::Result<()> {
    let Opened::Use(_held) = data_folder::open(folder, None, Duration::ZERO) else {
        return Err(io::Error::other("the folder cannot be used"));
    };
    let store = Store::new(folder);
    let opened = store.open(context);
    if let Some(why) = opened.unreadable {
        return Err(io::Error::other(why));
    }
    store.write(&choose_mode(&opened.profile, mode).after)?;
    let record = json!({
        "form": 1,
        "mode": mode.id(),
        "entries": [{
            "terms": legal::TERMS_ID,
            "privacy": legal::PRIVACY_ID,
            "date": date,
            "by": "browser",
        }],
    });
    // Written beside and renamed, so that half a record is never taken for one.
    let temporary = folder.join(format!("{RECORD_FILE}.new"));
    std::fs::write(&temporary, format!("{record}\n"))?;
    std::fs::rename(&temporary, folder.join(RECORD_FILE))
}

/// Whether this build opens pages without encryption differently in the two modes. Until it
/// does, no sentence and no row says so (rules FM5 and FP4).
pub fn https_only_is_built() -> bool {
    settings_window::SHOWN.contains(&"connections.https_only")
}

/// The sentences under a mode's name, the warning of "Privacy first" apart (rule FM4).
pub fn description(mode: Mode, https_only: bool) -> String {
    let (first, second) = match mode {
        Mode::UserFriendly => (words::UF_KEEPS, words::UF_HTTP),
        Mode::PrivacyFirst => (words::PF_DELETES, words::PF_HTTP),
    };
    if https_only {
        format!("{first} {second}")
    } else {
        first.to_owned()
    }
}

/// The rows of the comparison: the setting, and its value in each mode.
pub fn comparison(https_only: bool) -> Vec<[&'static str; 3]> {
    let mut rows = vec![[words::CMP_CLOSE, words::CMP_CLOSE_UF, words::CMP_CLOSE_PF]];
    if https_only {
        rows.push([words::CMP_HTTP, words::CMP_HTTP_UF, words::CMP_HTTP_PF]);
    }
    rows.push([
        words::CMP_MAKERS,
        words::CMP_MAKERS_BOTH,
        words::CMP_MAKERS_BOTH,
    ]);
    rows
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum View {
    Terms1,
    FullPrivacy,
    FullTerms,
    Protection,
    Comparison,
}

/// What can have the keyboard.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Stop {
    /// Where a view opens (rule FK2). Tab does not come back to it.
    Heading,
    ShowPrivacy,
    ShowTerms,
    /// A full text, or the comparison: the region that scrolls.
    Region,
    /// The group of the two modes: one stop.
    Modes,
    Compare,
    Quit,
    Accept,
    Back,
    Start,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Key {
    Tab,
    ShiftTab,
    Enter,
    Space,
    /// Down or Right.
    Next,
    /// Up or Left.
    Previous,
    Escape,
}

/// What Up and Down do (section 10.1).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Arrow {
    /// Scroll what is shown by so many lines.
    Scroll(i8),
    Key(Key),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    Stay,
    Quit,
    Finish(Mode),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Screen {
    pub view: View,
    pub focus: Stop,
    pub mode: Option<Mode>,
    /// The line above the buttons: what is missing, or that the profile was not written.
    pub line: Option<String>,
}

impl Default for Screen {
    fn default() -> Self {
        Screen {
            view: View::Terms1,
            focus: Stop::Heading,
            mode: None,
            line: None,
        }
    }
}

impl Screen {
    /// The stops of the view, in the order of Tab (section 10.2).
    pub fn order(&self) -> &'static [Stop] {
        match self.view {
            View::Terms1 => &[Stop::ShowPrivacy, Stop::ShowTerms, Stop::Quit, Stop::Accept],
            View::FullPrivacy | View::FullTerms | View::Comparison => &[Stop::Region, Stop::Back],
            View::Protection => &[
                Stop::Modes,
                Stop::Compare,
                Stop::Quit,
                Stop::Back,
                Stop::Start,
            ],
        }
    }

    /// Whether the view is a full text or the comparison, which scroll.
    pub fn scrolls(&self) -> bool {
        matches!(
            self.view,
            View::FullPrivacy | View::FullTerms | View::Comparison
        )
    }

    /// Up and Down scroll a view that scrolls; on a step they move between the two modes.
    pub fn arrow(&self, down: bool) -> Arrow {
        match (self.scrolls(), down) {
            (true, true) => Arrow::Scroll(1),
            (true, false) => Arrow::Scroll(-1),
            (false, true) => Arrow::Key(Key::Next),
            (false, false) => Arrow::Key(Key::Previous),
        }
    }

    fn go(&mut self, view: View, focus: Stop) {
        self.view = view;
        self.focus = focus;
        self.line = None;
    }

    fn choose(&mut self, mode: Mode) {
        self.mode = Some(mode);
        self.line = None;
    }

    /// A press of a control, by the pointer, a key or an assistive tool.
    pub fn press(&mut self, stop: Stop) -> Outcome {
        if !self.order().contains(&stop) {
            return Outcome::Stay;
        }
        self.focus = stop;
        match stop {
            Stop::ShowPrivacy => self.go(View::FullPrivacy, Stop::Heading),
            Stop::ShowTerms => self.go(View::FullTerms, Stop::Heading),
            Stop::Quit => return Outcome::Quit,
            Stop::Accept => self.go(View::Protection, Stop::Heading),
            Stop::Compare => self.go(View::Comparison, Stop::Heading),
            Stop::Back => self.back(),
            Stop::Start => match self.mode {
                Some(mode) => return Outcome::Finish(mode),
                None => {
                    self.line = Some(words::NO_CHOICE.to_owned());
                    self.focus = Stop::Modes;
                },
            },
            Stop::Heading | Stop::Region | Stop::Modes => {},
        }
        Outcome::Stay
    }

    /// A press on one of the two modes.
    pub fn press_mode(&mut self, mode: Mode) {
        if self.view == View::Protection {
            self.focus = Stop::Modes;
            self.choose(mode);
        }
    }

    fn back(&mut self) {
        match self.view {
            View::Terms1 => {},
            View::FullPrivacy => self.go(View::Terms1, Stop::ShowPrivacy),
            View::FullTerms => self.go(View::Terms1, Stop::ShowTerms),
            View::Comparison => self.go(View::Protection, Stop::Compare),
            View::Protection => self.go(View::Terms1, Stop::Heading),
        }
    }

    pub fn key(&mut self, key: Key) -> Outcome {
        let order = self.order();
        let at = order.iter().position(|stop| *stop == self.focus);
        match key {
            Key::Tab => self.focus = order[at.map_or(0, |at| (at + 1) % order.len())],
            Key::ShiftTab => {
                let last = order.len() - 1;
                self.focus = order[at.map_or(last, |at| at.checked_sub(1).unwrap_or(last))];
            },
            Key::Space if self.focus == Stop::Modes => {
                self.choose(self.mode.unwrap_or(Mode::UserFriendly));
            },
            Key::Enter | Key::Space => return self.press(self.focus),
            // With nothing chosen the keyboard is on the first, so either arrow goes to the
            // second.
            Key::Next | Key::Previous if self.focus == Stop::Modes => {
                self.choose(self.mode.map_or(Mode::PrivacyFirst, Mode::other));
            },
            Key::Next | Key::Previous => {},
            // On a step it neither quits nor accepts.
            Key::Escape => {
                if self.scrolls() {
                    self.back();
                }
            },
        }
        Outcome::Stay
    }

    /// The words at the top of the view.
    pub fn heading(&self) -> &'static str {
        match self.view {
            View::Terms1 => words::TITLE,
            View::FullPrivacy => words::PRIVACY_HEADING,
            View::FullTerms => words::TERMS_HEADING,
            View::Protection => words::MODE_HEADING,
            View::Comparison => words::COMPARE_HEADING,
        }
    }
}

/// The title of the window (rule FL1).
pub fn title() -> String {
    strings::window_title(Some(words::TITLE))
}

pub const WINDOW: NodeId = NodeId(1);
const HEADING: NodeId = NodeId(2);
const REGION: NodeId = NodeId(3);
const MODES: NodeId = NodeId(4);
const MODE: [NodeId; 2] = [NodeId(5), NodeId(6)];
const LINE: NodeId = NodeId(7);

fn node_of(screen: &Screen, stop: Stop) -> NodeId {
    match stop {
        Stop::Heading => HEADING,
        Stop::Region => REGION,
        // The mode that the arrows are on: the chosen one, or else the first.
        Stop::Modes => MODE[usize::from(screen.mode == Some(Mode::PrivacyFirst))],
        Stop::ShowPrivacy => NodeId(10),
        Stop::ShowTerms => NodeId(11),
        Stop::Compare => NodeId(12),
        Stop::Quit => NodeId(13),
        Stop::Accept => NodeId(14),
        Stop::Back => NodeId(15),
        Stop::Start => NodeId(16),
    }
}

/// What an assistive tool asks to press: a button, or a mode.
pub fn target_of(screen: &Screen, node: NodeId) -> Option<Result<Stop, Mode>> {
    if let Some(at) = MODE.iter().position(|mode| *mode == node) {
        return Some(Err(Mode::ALL[at]));
    }
    screen
        .order()
        .iter()
        .chain([&Stop::Heading])
        .find(|stop| node_of(screen, **stop) == node)
        .map(|stop| Ok(*stop))
}

/// The tree of the window (section 11).
pub fn tree(screen: &Screen, https_only: bool) -> TreeUpdate {
    struct Nodes {
        nodes: Vec<(NodeId, Node)>,
        children: Vec<NodeId>,
    }
    impl Nodes {
        fn add(&mut self, id: NodeId, node: Node) {
            self.children.push(id);
            self.nodes.push((id, node));
        }
        fn words(&mut self, id: u64, role: Role, text: &str) {
            let mut node = Node::new(role);
            if role == Role::Label {
                node.set_value(text);
            } else {
                node.set_label(text);
            }
            self.add(NodeId(id), node);
        }
    }
    let button = |name: &str, description: Option<&str>| {
        let mut node = Node::new(Role::Button);
        node.set_label(name);
        if let Some(description) = description {
            node.set_description(description);
        }
        node.add_action(Action::Click);
        node.add_action(Action::Focus);
        node
    };
    let push = |into: &mut Nodes, stop: Stop, name: &str, description: Option<&str>| {
        into.add(node_of(screen, stop), button(name, description));
    };
    let mut into = Nodes {
        nodes: Vec::new(),
        children: Vec::new(),
    };
    let mut heading = Node::new(Role::Heading);
    heading.set_label(screen.heading());
    heading.set_level(1);
    match screen.view {
        View::Terms1 => heading.set_description(words::STEP_1),
        View::Protection => heading.set_description(words::STEP_2),
        _ => {},
    }
    heading.add_action(Action::Focus);
    into.add(HEADING, heading);
    match screen.view {
        View::Terms1 => {
            into.words(20, Role::Heading, words::PRIVACY_HEADING);
            push(&mut into, Stop::ShowPrivacy, words::SHOW_PRIVACY_NAME, None);
            into.words(21, Role::Label, legal::PRIVACY_SHORT);
            into.words(22, Role::Heading, words::TERMS_HEADING);
            push(&mut into, Stop::ShowTerms, words::SHOW_TERMS_NAME, None);
            into.words(23, Role::Label, legal::TERMS_SHORT);
            into.words(24, Role::Label, legal::ACCEPT_MEANING);
            push(&mut into, Stop::Quit, words::QUIT, Some(words::QUIT_NOTE));
            push(
                &mut into,
                Stop::Accept,
                words::ACCEPT,
                Some(legal::ACCEPT_MEANING),
            );
        },
        View::FullPrivacy | View::FullTerms => {
            let (id, text) = if screen.view == View::FullPrivacy {
                (legal::PRIVACY_ID, legal::PRIVACY_FULL)
            } else {
                (legal::TERMS_ID, legal::TERMS_FULL)
            };
            into.words(25, Role::Label, &format!("{}{id}", words::VERSION));
            let mut region = Node::new(Role::Document);
            region.set_label(screen.heading());
            region.set_value(text);
            region.add_action(Action::Focus);
            into.add(REGION, region);
            push(&mut into, Stop::Back, words::BACK, None);
        },
        View::Protection => {
            let mut group = Node::new(Role::RadioGroup);
            group.set_label(words::MODE_GROUP);
            group.set_children(MODE.to_vec());
            into.add(MODES, group);
            for (at, mode) in Mode::ALL.into_iter().enumerate() {
                let mut radio = Node::new(Role::RadioButton);
                radio.set_label(mode.name());
                let mut says = description(mode, https_only);
                if mode == Mode::PrivacyFirst {
                    says = format!("{says} {}", words::PF_WARNING);
                }
                radio.set_description(says);
                radio.set_toggled(if screen.mode == Some(mode) {
                    Toggled::True
                } else {
                    Toggled::False
                });
                radio.add_action(Action::Click);
                radio.add_action(Action::Focus);
                into.nodes.push((MODE[at], radio));
            }
            push(&mut into, Stop::Compare, words::COMPARE, None);
            if let Some(line) = &screen.line {
                let mut alert = Node::new(Role::Alert);
                alert.set_value(line.as_str());
                into.add(LINE, alert);
            }
            push(&mut into, Stop::Quit, words::QUIT, Some(words::QUIT_NOTE));
            push(&mut into, Stop::Back, words::BACK, None);
            push(&mut into, Stop::Start, words::START, None);
        },
        View::Comparison => {
            let mut table = Node::new(Role::Table);
            table.set_label(words::COMPARE_HEADING);
            table.add_action(Action::Focus);
            let header = [
                words::COMPARE_SETTING,
                Mode::UserFriendly.name(),
                Mode::PrivacyFirst.name(),
            ];
            let mut rows = Vec::new();
            for (at, cells) in std::iter::once(header)
                .chain(comparison(https_only))
                .enumerate()
            {
                let row_id = NodeId(100 + 10 * at as u64);
                let mut row = Node::new(Role::Row);
                let mut ids = Vec::new();
                for (column, value) in cells.into_iter().enumerate() {
                    let id = NodeId(row_id.0 + 1 + column as u64);
                    let mut cell = Node::new(if at == 0 {
                        Role::ColumnHeader
                    } else {
                        Role::Cell
                    });
                    cell.set_label(value);
                    into.nodes.push((id, cell));
                    ids.push(id);
                }
                row.set_children(ids);
                into.nodes.push((row_id, row));
                rows.push(row_id);
            }
            table.set_children(rows);
            into.add(REGION, table);
            push(&mut into, Stop::Back, words::BACK, None);
        },
    }
    let mut window = Node::new(Role::Window);
    window.set_label(title());
    window.set_children(into.children);
    into.nodes.push((WINDOW, window));
    TreeUpdate {
        nodes: into.nodes,
        tree: Some(TreeInfo {
            root: WINDOW,
            toolkit_name: Some("preck-shell on Iced".to_owned()),
            toolkit_version: Some("0.14".to_owned()),
        }),
        tree_id: TreeId::ROOT,
        focus: node_of(screen, screen.focus),
    }
}

#[cfg(test)]
mod tests;
