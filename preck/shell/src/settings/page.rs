// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The settings page as a machine that takes one key at a time (section 10 of
//! `docs/design/ux/settings.md`: rules EO1 to EO8, and the rules of sections 5 to 9 that say what
//! a key does). It holds what is shown, where the keyboard is, and the question that is open, and
//! it knows nothing of Iced: the window draws what it says and passes its keys and clicks to it,
//! and the tests press keys as a person does.

use super::fixed::{ChecksView, Updates, checks_view};
use super::keys::Keymap;
use super::profile::{Context, Profile, change, choose_mode};
use super::reset::plan;
use super::search::{self, Found};
use super::tree::{Back, Cat, Control, Kind, MODE_SETTINGS, Mode, Thing, shown_things, thing};
use super::{place, towns};
use crate::strings::settings as words;

/// A place where Tab stops (rule EO2).
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Stop {
    Search,
    /// The button that shows what can send something (rule EF11).
    Filter,
    /// The list of categories: one stop (rule EO3).
    Categories,
    /// "Put all settings back", under the list of categories.
    PutAllBack,
    /// "Undo", after a putting back (rule ER8).
    Undo,
    /// A thing of the page, by name: a setting, a list, a button or a line.
    Thing(&'static str),
    /// "Put back" beside the mark of a setting (rule EE9).
    PutBack(&'static str),
    /// "Put all settings back" again, under the results of a search for it (rule EF8).
    FoundButton,
    /// The box of a question.
    Box,
    Cancel,
    Yes,
    /// "Done", in the view of section 9.
    Done,
}

/// A key, as the page takes it (section 10.1).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Key {
    Tab,
    ShiftTab,
    Up,
    Down,
    AltDown,
    Space,
    Enter,
    Escape,
    /// Ctrl+F: focus to the search field (a judgement of the specification).
    CtrlF,
}

/// Where the page was opened from (rule EL7).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum OpenAt {
    /// From the menu or by its key: on General, with the keyboard in the search field.
    Menu,
    /// "Change mode" and "Settings for all sites" of the site button's panel.
    ChangeMode,
    /// "Open settings", shown when blocking is off for all sites or not working.
    OpenSettings,
    /// The place, as the button beside the site button opens it (rule LQ3 of
    /// `docs/design/location.md`): Privacy and protection, with the keyboard on the place.
    Place,
}

/// What a button of a list is (rule EO3).
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ListButton {
    /// "Remove" on a row.
    Remove(usize),
    Add,
    RemoveAll,
    /// "Change" beside a key of a command, by the number of the command and of the key.
    KeyChange(usize, usize),
    KeyRemove(usize, usize),
    KeyAdd(usize),
    KeyPutBack(usize),
    /// "Use it here instead" and "Cancel", while the row says that the keys belong to another command.
    KeyUse(usize),
    KeyCancel(usize),
}

/// The facts of the system and of the build that the page states.
#[derive(Clone, Debug, Default)]
pub struct Facts {
    /// The version that is running (rule EB1).
    pub version: String,
    /// The folder for downloads, for this account.
    pub folder: String,
    /// Whether this is the default browser, when the system says.
    pub default_browser: Option<bool>,
    /// The date of the blocking lists, when they have one.
    pub lists_date: Option<String>,
    /// Settings opened from a private window (rule EL8).
    pub private: bool,
    /// The lines of the file that is not used (rule EA2).
    pub file_lines: Vec<String>,
    /// Lines at the top of the page that this build adds (follow-up 18 of the specification).
    pub notices: Vec<String>,
}

/// A question that holds the keyboard until it is answered (rule EO6).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Question {
    pub heading: String,
    /// The lines under the heading.
    pub lines: Vec<String>,
    /// The rows of the question of rule ER4, each with what it sets going (rule ER5).
    pub rows: Vec<(String, Option<String>)>,
    /// The box of rule ER6, and whether it is ticked.
    pub box_label: Option<&'static str>,
    pub ticked: bool,
    /// The lines under the rows and the box.
    pub notes: Vec<String>,
    pub yes: String,
    from: Stop,
    from_on: Option<String>,
    what: Answer,
}

#[derive(Clone, Debug, Eq, PartialEq)]
enum Answer {
    /// Put everything back.
    Reset,
    /// Change the profile to this one.
    Apply(Box<Profile>, Vec<String>),
    /// Empty a list.
    RemoveAll(&'static str),
}

/// The field that "Add a site" opens (rule EP5).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct AddField {
    pub text: String,
    /// "... is not the name of a site", under the field.
    pub bad: Option<String>,
}

/// The field that the button of the place opens (issues #373 and #374, rule LP2 of
/// `docs/design/location.md`).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct PlaceField {
    pub text: String,
    /// The line under the field: what was typed was refused (`place_bad`, `place_beyond`), or no
    /// town of the list begins as it does (`place_none_found`).
    pub bad: Option<String>,
    /// The towns of the list whose names begin as the text does, the largest first, at most
    /// [`towns::MOST_SHOWN`], as the list shows them. A name that is typed and not picked
    /// chooses nothing (rule LP2).
    pub matches: Vec<String>,
    /// The one of them that the arrow keys are on, which Enter picks.
    pub chosen: Option<usize>,
}

/// A row that waits for new keys (rule EK2).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Waiting {
    /// The number of the command in the list of commands.
    pub command: usize,
    /// The key that is being changed, if one is.
    pub replacing: Option<String>,
    /// What the row says when keys were refused or belong to another command.
    pub line: Option<String>,
    /// Keys that belong to another command, waiting for "Use it here instead".
    pub pending: Option<String>,
}

pub struct Page {
    pub context: Context,
    pub keymap: Keymap,
    pub profile: Profile,
    pub facts: Facts,
    pub cat: Cat,
    /// What is typed in the search field (rule EF1).
    pub text: String,
    /// The button of rule EF11 is pressed.
    pub leaves: bool,
    pub focus: Stop,
    /// The value that a list that opens, or the two modes, are on (rule EO4).
    pub on: Option<String>,
    /// A list that opens is open.
    pub open: bool,
    /// The button of a list that has the keyboard.
    pub inside: usize,
    pub question: Option<Question>,
    /// What "Undo" gives back (rule ER8).
    pub undo: Option<Profile>,
    /// What was said, without moving the keyboard (rule ED5).
    pub said: Vec<String>,
    /// The line beside "Put all settings back" (rules ER7, ER8).
    pub reset_line: Option<String>,
    /// Lines under a thing, after an act (rules EP5, EP6): the thing, the line.
    pub after_act: Vec<(&'static str, String)>,
    pub adding: Option<AddField>,
    /// The field of the place, while it is open.
    pub placing: Option<PlaceField>,
    pub waiting: Option<Waiting>,
    /// The view of section 9: two switches, once.
    pub new_view: bool,
    /// Buttons of the page that the window has to carry out: the thing, by name.
    pub pressed: Vec<&'static str>,
    /// Counts every change of the profile, so that the window can write it and apply it.
    pub revision: u64,
}

impl Page {
    /// Opens the page (rule EL3, EL7).
    pub fn open(
        context: Context,
        keymap: Keymap,
        profile: Profile,
        facts: Facts,
        at: OpenAt,
    ) -> Page {
        let (cat, focus) = match at {
            OpenAt::Menu => (Cat::General, Stop::Search),
            OpenAt::ChangeMode => (Cat::Privacy, Stop::Thing("protection.mode")),
            OpenAt::OpenSettings => (Cat::Privacy, Stop::Thing("blocking.enabled")),
            OpenAt::Place => (Cat::Privacy, Stop::Thing(place::ID)),
        };
        let mut page = Page {
            context,
            keymap,
            profile,
            facts,
            cat,
            text: String::new(),
            leaves: false,
            focus,
            on: None,
            open: false,
            inside: 0,
            question: None,
            undo: None,
            said: Vec::new(),
            reset_line: None,
            after_act: Vec::new(),
            adding: None,
            placing: None,
            waiting: None,
            new_view: false,
            pressed: Vec::new(),
            revision: 0,
        };
        // A place that the build does not show falls back to the first stop.
        if !page.stops().contains(&page.focus) {
            page.focus = Stop::Search;
        }
        page.land();
        page
    }

    /// The view of section 9 (rule EU3): "Two new settings", with the two switches and "Done".
    pub fn open_two_new_settings(
        context: Context,
        keymap: Keymap,
        profile: Profile,
        facts: Facts,
    ) -> Page {
        let mut page = Page::open(context, keymap, profile, facts, OpenAt::Menu);
        page.new_view = true;
        page.focus = page.stops().first().copied().unwrap_or(Stop::Done);
        page.land();
        page
    }

    // ---------- what is shown ----------

    /// The value in force of a setting.
    pub fn value(&self, id: &str) -> String {
        self.profile.in_force(&self.context, id)
    }

    /// What a search found, for the text that is typed.
    pub fn found(&self) -> Found {
        search::search(&self.context, &self.keymap, &self.profile, &self.text)
    }

    /// The things that the page shows now, in the order of the page: the results of a search, the
    /// ones that can send something, a category, or the two switches of section 9.
    pub fn shown(&self) -> Vec<&'static Thing> {
        if self.new_view {
            return super::tree::CHECKS
                .into_iter()
                .map(thing)
                .filter(|thing| self.profile.shown(&self.context, thing))
                .collect();
        }
        if !self.text.trim().is_empty() {
            return self.found().found;
        }
        if self.leaves {
            return search::can_leave(&self.context, &self.profile);
        }
        shown_things()
            .filter(|thing| thing.cat == self.cat && self.profile.shown(&self.context, thing))
            .collect()
    }

    /// Whether a setting carries the mark "Changed by you" (rule EE9).
    pub fn is_changed(&self, thing: &Thing) -> bool {
        self.profile
            .changed_by_you(&self.context)
            .iter()
            .any(|changed| changed.id == thing.id)
    }

    /// Whether the file fixes a setting.
    pub fn is_fixed(&self, id: &str) -> bool {
        self.profile.fixed.contains_key(id)
    }

    /// What About and the switch for the lists show (rule EA4).
    pub fn checks(&self) -> ChecksView {
        checks_view(&self.context, &self.profile)
    }

    /// The lines under a thing, beside its sentence (rules EE1, EE9, EA4, EP5, EP6).
    pub fn lines_of(&self, thing: &Thing) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        for line in thing.always {
            if self.context.build.says(line) {
                lines.push((*line).to_owned());
            }
        }
        if thing.id == "protection.mode" {
            for (id, line) in &self.after_act {
                if *id == thing.id {
                    lines.push(line.clone());
                }
            }
            return lines;
        }
        if self.is_fixed(thing.id) {
            lines.push(words::FIXED_LINE.to_owned());
        }
        if thing.is_check() && self.value(thing.id) == "off" {
            let managed = thing.id == "updates.automatic" &&
                self.profile.fixed.get(thing.id).map(String::as_str) == Some("off");
            // Where "Check now" is not on the page, the line that speaks of it would point at
            // nothing, and the line of rule EA4 stands in its place (rule EE10).
            let check_now = self
                .profile
                .shown(&self.context, super::tree::thing("check now"));
            if managed || (thing.id == "updates.automatic" && !check_now) {
                lines.push(words::FIXED_NO_CHECK.to_owned());
            } else if thing.id == "updates.automatic" {
                lines.push(words::UPDATES_OFF.to_owned());
            } else if let Some(date) = &self.facts.lists_date {
                lines.push(words::fill(words::LISTS_DATE, &[("date", date)]));
                lines.push(words::fill(words::LISTS_OFF, &[("date", date)]));
            }
        }
        if thing.id == "blocking.update_lists" &&
            self.value(thing.id) == "on" &&
            let Some(date) = &self.facts.lists_date
        {
            lines.push(words::fill(words::LISTS_DATE, &[("date", date)]));
        }
        if thing.id == "site_data.keep_for_sites" && self.value("site_data.clear_on_close") != "on"
        {
            lines.push(words::KEEP_UNUSED.to_owned());
        }
        for (id, line) in &self.after_act {
            if *id == thing.id {
                lines.push(line.clone());
            }
        }
        lines
    }

    /// The rows of a list of sites or of answers, as they are written (rule EP5). While a search
    /// is on, the rows that match are shown, and all of them if none does (rule EF5).
    pub fn rows_of(&self, id: &str) -> Vec<String> {
        let all: Vec<String> = match id {
            "site_data.keep_for_sites" => self.profile.lists.keep.clone(),
            "blocking.off_for_sites" => self.profile.lists.off_sites.clone(),
            _ => self
                .profile
                .lists
                .answers
                .iter()
                .map(|answer| format!("{}   {}   {}", answer.host, answer.what, answer.state))
                .collect(),
        };
        self.matching(all)
    }

    fn matching(&self, rows: Vec<String>) -> Vec<String> {
        let typed = search::words_of(&self.text);
        if typed.is_empty() {
            return rows;
        }
        let matched: Vec<String> = rows
            .iter()
            .filter(|row| {
                let found = search::words_of(row);
                typed.iter().all(|word| {
                    found
                        .iter()
                        .any(|candidate| candidate.starts_with(word.as_str()))
                })
            })
            .cloned()
            .collect();
        if matched.is_empty() { rows } else { matched }
    }

    /// The buttons of a list, in the order of reading (rule EO3).
    pub fn buttons_of(&self, id: &str) -> Vec<ListButton> {
        let mut buttons = Vec::new();
        match id {
            "keys.changed" => {
                for (index, command) in self.keymap.commands.iter().enumerate() {
                    let keys = self.keymap.keys_of(&self.profile, &command.name);
                    if !command.fixed {
                        for key in 0..keys.len() {
                            buttons.push(ListButton::KeyChange(index, key));
                            buttons.push(ListButton::KeyRemove(index, key));
                        }
                        buttons.push(ListButton::KeyAdd(index));
                    }
                    if self.profile.keys.contains_key(&command.name) {
                        buttons.push(ListButton::KeyPutBack(index));
                    }
                    if self
                        .waiting
                        .as_ref()
                        .is_some_and(|w| w.command == index && w.pending.is_some())
                    {
                        buttons.push(ListButton::KeyUse(index));
                        buttons.push(ListButton::KeyCancel(index));
                    }
                }
            },
            _ => {
                let rows = self.rows_of(id).len();
                for row in 0..rows {
                    buttons.push(ListButton::Remove(row));
                }
                if id == "site_data.keep_for_sites" {
                    buttons.push(ListButton::Add);
                }
                if rows > 0 {
                    buttons.push(ListButton::RemoveAll);
                }
            },
        }
        buttons
    }

    // ---------- where Tab stops ----------

    /// Rule EO2: the places where Tab stops, in order, for what the page shows. A question holds
    /// the keyboard (rule EO6).
    pub fn stops(&self) -> Vec<Stop> {
        if let Some(question) = &self.question {
            let mut stops = Vec::new();
            if question.box_label.is_some() {
                stops.push(Stop::Box);
            }
            stops.push(Stop::Cancel);
            stops.push(Stop::Yes);
            return stops;
        }
        let mut stops: Vec<Stop> = Vec::new();
        if self.new_view {
            for thing in self.shown() {
                stops.push(Stop::Thing(thing.id));
                if self.is_changed(thing) {
                    stops.push(Stop::PutBack(thing.id));
                }
            }
            stops.push(Stop::Done);
            return stops;
        }
        stops.extend([
            Stop::Search,
            Stop::Filter,
            Stop::Categories,
            Stop::PutAllBack,
        ]);
        if self.undo.is_some() {
            stops.push(Stop::Undo);
        }
        for thing in self.shown() {
            stops.push(Stop::Thing(thing.id));
            if thing.is_setting() && self.is_changed(thing) {
                stops.push(Stop::PutBack(thing.id));
            }
        }
        if !self.text.trim().is_empty() && self.found().button {
            stops.push(Stop::FoundButton);
        }
        stops
    }

    /// Whether this thing's keyboard stop is a list that opens.
    fn is_choice(&self, id: &str) -> bool {
        let thing = thing(id);
        thing.control == Control::Choice && !self.context.values_of(thing).is_empty()
    }

    fn is_list(&self, id: &str) -> bool {
        matches!(thing(id).control, Control::List | Control::Keys)
    }

    /// Where the keyboard has just arrived: a list that opens, or the modes, is on its value in
    /// force (rule EO4); a list of buttons is on its first.
    fn land(&mut self) {
        self.open = false;
        self.inside = 0;
        self.on = match self.focus {
            Stop::Thing(id) if self.is_choice(id) => Some(self.value(id)),
            _ => None,
        };
    }

    fn set_focus(&mut self, focus: Stop) {
        // The field of the place is open only while the keyboard is on the place.
        if focus != Stop::Thing(place::ID) {
            self.placing = None;
        }
        self.focus = focus;
        self.land();
    }

    // ---------- typing ----------

    /// Rule EF1: the search, as each letter is typed. It sends nothing and keeps nothing (rule
    /// EF12). The line of rule EF5 is said.
    pub fn type_search(&mut self, text: &str) {
        self.text = text.to_owned();
        self.leaves = false;
        self.said = Vec::new();
        if text.trim().is_empty() {
            return;
        }
        let result = self.found();
        if let Some(line) = result.line {
            self.said.push(line);
        }
        for sentence in result.none {
            self.said.push(sentence.to_owned());
        }
    }

    /// The text of the field that "Add a site" opened.
    pub fn type_site(&mut self, text: &str) {
        if let Some(field) = &mut self.adding {
            field.text = text.to_owned();
            field.bad = None;
        }
    }

    /// The text of the field of the place, which the button of the place opened (rule LP2). The
    /// towns whose names begin as it does are looked for in the list that is in the build, which
    /// sends nothing anywhere (rule LO2), and when none does and a letter was typed the line says
    /// so.
    pub fn type_place(&mut self, text: &str) {
        if let Some(field) = &mut self.placing {
            field.text = text.to_owned();
            field.matches = towns::list()
                .find(text, towns::MOST_SHOWN)
                .into_iter()
                .map(|town| town.shown().to_owned())
                .collect();
            field.chosen = None;
            field.bad = (field.matches.is_empty() && text.chars().any(char::is_alphabetic))
                .then(|| crate::strings::location::PLACE_NONE_FOUND.to_owned());
        }
    }

    /// Rule EF11: the button that shows what can send something.
    pub fn show_leaves(&mut self) {
        self.text.clear();
        self.leaves = !self.leaves;
        self.said = Vec::new();
    }

    /// Whether the page is waiting for new keys, which no other key may do anything for (rule
    /// EK2).
    pub fn is_waiting_for_keys(&self) -> bool {
        self.waiting.is_some()
    }

    // ---------- keys ----------

    /// One key (section 10.1). Returns whether the page used it; Escape that it did not use is
    /// the window's own.
    pub fn press(&mut self, key: Key) -> bool {
        self.said.clear();
        if self.waiting.is_some() && key != Key::Escape {
            return true;
        }
        match key {
            Key::Tab | Key::ShiftTab => {
                let order = self.stops();
                let at = order
                    .iter()
                    .position(|stop| *stop == self.focus)
                    .unwrap_or(0);
                let next = if key == Key::Tab {
                    (at + 1) % order.len()
                } else {
                    (at + order.len() - 1) % order.len()
                };
                if let Some(stop) = order.get(next) {
                    self.set_focus(*stop);
                }
                true
            },
            Key::Up | Key::Down => {
                self.arrow(key == Key::Down);
                true
            },
            Key::AltDown => {
                if let Stop::Thing(id) = self.focus &&
                    self.question.is_none() &&
                    id != "protection.mode" &&
                    self.is_choice(id)
                {
                    self.open = true;
                }
                true
            },
            Key::Escape => self.escape(),
            Key::CtrlF => {
                if self.question.is_none() && !self.new_view {
                    self.set_focus(Stop::Search);
                }
                true
            },
            Key::Space | Key::Enter => {
                self.activate();
                true
            },
        }
    }

    fn arrow(&mut self, down: bool) {
        if self.question.is_some() {
            return;
        }
        match self.focus {
            Stop::Categories if self.text.trim().is_empty() => {
                // Rule EO3: looking changes nothing.
                let at = self.cat.index();
                let count = Cat::ALL.len();
                let next = if down {
                    (at + 1) % count
                } else {
                    (at + count - 1) % count
                };
                self.cat = Cat::ALL[next];
                self.leaves = false;
            },
            Stop::Thing("protection.mode") => {
                // Rule EO4: an arrow moves to the other mode and does not choose it.
                let now = self
                    .on
                    .clone()
                    .and_then(|id| Mode::from_id(&id))
                    .unwrap_or(self.profile.mode);
                self.on = Some(now.other().id().to_owned());
            },
            Stop::Thing(id) if self.is_choice(id) => {
                if !self.open {
                    return;
                }
                let values = self.context.values_of(thing(id));
                let at = values
                    .iter()
                    .position(|(stored, _)| Some(stored) == self.on.as_ref())
                    .unwrap_or(0);
                let count = values.len();
                let next = if down {
                    (at + 1) % count
                } else {
                    (at + count - 1) % count
                };
                self.on = values.get(next).map(|(stored, _)| stored.clone());
            },
            Stop::Thing(id) if self.is_list(id) => {
                let count = self.buttons_of(id).len();
                if count > 0 {
                    self.inside = if down {
                        (self.inside + 1).min(count - 1)
                    } else {
                        self.inside.saturating_sub(1)
                    };
                }
            },
            // The towns that the field of the place found: down goes onto the first and then on,
            // and up goes back, and off the first it leaves them (rule LP2).
            Stop::Thing(id) if id == place::ID => {
                if let Some(field) = &mut self.placing {
                    let count = field.matches.len();
                    field.chosen = match (field.chosen, down) {
                        (_, _) if count == 0 => None,
                        (None, true) => Some(0),
                        (Some(at), true) => Some((at + 1).min(count - 1)),
                        (Some(0) | None, false) => None,
                        (Some(at), false) => Some(at - 1),
                    };
                }
            },
            _ => {},
        }
    }

    fn escape(&mut self) -> bool {
        if self.question.is_some() {
            self.cancel_question();
            return true;
        }
        if self.waiting.take().is_some() ||
            self.adding.take().is_some() ||
            self.placing.take().is_some() ||
            self.open
        {
            self.open = false;
            if let Stop::Thing(id) = self.focus &&
                self.is_choice(id)
            {
                self.on = Some(self.value(id));
            }
            return true;
        }
        if !self.text.is_empty() {
            // Rule EF9: Escape clears the search and puts focus in the field.
            self.text.clear();
            self.set_focus(Stop::Search);
            return true;
        }
        false
    }

    fn activate(&mut self) {
        if self.question.is_some() {
            match self.focus {
                Stop::Box => {
                    if let Some(question) = &mut self.question {
                        question.ticked = !question.ticked;
                    }
                },
                Stop::Cancel => self.cancel_question(),
                _ => self.answer_question(),
            }
            return;
        }
        match self.focus {
            Stop::Search | Stop::Categories | Stop::Box | Stop::Cancel | Stop::Yes => {},
            Stop::Filter => self.show_leaves(),
            Stop::PutAllBack | Stop::FoundButton => self.ask_to_put_all_back(),
            Stop::Undo => {
                if let Some(before) = self.undo.take() {
                    self.profile = before;
                    self.revision += 1;
                    self.set_focus(Stop::PutAllBack);
                    self.reset_line = None;
                    self.said = vec![words::RESET_UNDONE.to_owned()];
                }
            },
            Stop::Done => {
                self.new_view = false;
                self.profile.made.asked = true;
                self.revision += 1;
                self.cat = Cat::General;
                self.set_focus(Stop::Search);
            },
            Stop::PutBack(id) => self.put_back_one(id),
            Stop::Thing(id) => self.activate_thing(id),
        }
    }

    fn activate_thing(&mut self, id: &'static str) {
        let target = thing(id);
        if id == "protection.mode" {
            let to = self
                .on
                .clone()
                .unwrap_or_else(|| self.profile.mode.id().to_owned());
            self.change_setting(id, &to, Stop::Thing(id));
            return;
        }
        match target.control {
            Control::Switch => {
                let now = self.value(id);
                let Some(next) = super::profile::other_value(&self.context, target, &now) else {
                    return;
                };
                self.change_setting(id, &next, Stop::Thing(id));
            },
            Control::Choice => {
                if self.context.values_of(target).is_empty() {
                    return;
                }
                if self.open {
                    let value = self.on.clone().unwrap_or_else(|| self.value(id));
                    self.open = false;
                    self.change_setting(id, &value, Stop::Thing(id));
                } else {
                    self.open = true;
                }
            },
            Control::List | Control::Keys => {
                let buttons = self.buttons_of(id);
                if let Some(button) = buttons.get(self.inside).cloned() {
                    self.press_list_button(id, button);
                }
            },
            Control::Place => {
                // The button opens the field, and while it is open it keeps what was typed.
                if self.placing.is_some() {
                    self.keep_place();
                } else {
                    self.placing = Some(PlaceField::default());
                }
            },
            Control::Button | Control::Folder | Control::Line => {
                if target.kind != Kind::Line || id == "default browser" {
                    self.pressed.push(id);
                }
            },
        }
    }

    /// A setting is changed where it stands (rule EE5).
    fn change_setting(&mut self, id: &'static str, value: &str, from: Stop) {
        let result = change(&self.context, &self.profile, id, value);
        if !result.ok {
            self.said = result.said;
            self.on = if self.is_choice(id) {
                Some(self.value(id))
            } else {
                None
            };
            return;
        }
        if result.asks {
            let heading = result.heading.unwrap_or(words::Q_CLOSE_HEADING).to_owned();
            self.question = Some(Question {
                heading,
                lines: result.lines,
                rows: Vec::new(),
                box_label: None,
                ticked: false,
                notes: Vec::new(),
                yes: result.yes.to_owned(),
                from,
                // Rule EO6: after "Cancel" the keyboard is on the value in force.
                from_on: if self.is_choice(id) {
                    Some(self.value(id))
                } else {
                    None
                },
                what: Answer::Apply(Box::new(result.after), result.said),
            });
            self.set_focus_keeping(Stop::Cancel);
            return;
        }
        self.apply(result.after, result.said, id);
    }

    /// Sets the profile after a change, as rules ER8 and EE5 say.
    fn apply(&mut self, after: Profile, said: Vec<String>, id: &'static str) {
        if after != self.profile {
            // Rule ER8: "Undo" stays until another setting is changed.
            self.undo = None;
            self.reset_line = None;
            self.revision += 1;
        }
        self.profile = after;
        self.said = said;
        if id == "protection.mode" {
            self.after_act.retain(|(other, _)| *other != id);
            let line = if self.profile.mode == Mode::PrivacyFirst {
                words::MODE_PF_ON
            } else {
                words::MODE_UF_ON
            };
            if self.said.is_empty() {
                self.said = vec![line.to_owned(), words::MODE_PAGES.to_owned()];
            }
            self.after_act.push((id, line.to_owned()));
            self.after_act.push((id, words::MODE_PAGES.to_owned()));
        }
        if id == "blocking.enabled" {
            self.after_act.retain(|(other, _)| *other != id);
            self.after_act.push((id, words::PAGES_LINE.to_owned()));
        }
        self.on = if self.is_choice(id) {
            Some(self.value(id))
        } else {
            None
        };
        if id == "protection.mode" {
            self.on = Some(self.profile.mode.id().to_owned());
        }
    }

    fn set_focus_keeping(&mut self, focus: Stop) {
        self.focus = focus;
        self.open = false;
    }

    fn put_back_one(&mut self, id: &'static str) {
        let target = thing(id);
        let usual = self
            .profile
            .usual(&self.context, target)
            .unwrap_or_default();
        self.change_setting(id, &usual, Stop::Thing(id));
        if self.question.is_none() {
            self.set_focus(Stop::Thing(id));
        }
        if id == place::ID && self.question.is_none() && usual.is_empty() {
            self.said = vec![crate::strings::location::PLACE_GONE.to_owned()];
        }
    }

    // ---------- the question ----------

    fn cancel_question(&mut self) {
        if let Some(question) = self.question.take() {
            self.focus = question.from;
            self.on = question.from_on;
            self.open = false;
        }
    }

    fn answer_question(&mut self) {
        let Some(question) = self.question.take() else {
            return;
        };
        self.focus = question.from;
        self.on = question.from_on.clone();
        self.open = false;
        match question.what {
            Answer::Reset => {
                let done = plan(&self.context, &self.profile, question.ticked);
                if done.rows.is_empty() {
                    // The question listed nothing and the box was left as it was.
                    self.said = vec![words::RESET_NONE_DONE.to_owned()];
                    self.reset_line = Some(words::RESET_NONE_DONE.to_owned());
                } else {
                    self.undo = Some(self.profile.clone());
                    self.profile = done.after;
                    self.revision += 1;
                    self.said = vec![words::RESET_DONE.to_owned()];
                    self.reset_line = Some(words::RESET_DONE.to_owned());
                }
            },
            Answer::Apply(after, said) => {
                let id: &'static str = match question.from {
                    Stop::Thing(id) | Stop::PutBack(id) => id,
                    _ => "",
                };
                self.apply(*after, said, id);
                if let Stop::Thing(id) = self.focus {
                    self.on = if id == "protection.mode" {
                        Some(self.profile.mode.id().to_owned())
                    } else if self.is_choice(id) {
                        Some(self.value(id))
                    } else {
                        None
                    };
                }
            },
            Answer::RemoveAll(id) => {
                match id {
                    "site_data.keep_for_sites" => self.profile.lists.keep.clear(),
                    "blocking.off_for_sites" => self.profile.lists.off_sites.clear(),
                    _ => self.profile.lists.answers.clear(),
                }
                self.undo = None;
                self.revision += 1;
                self.inside = 0;
                if id == "blocking.off_for_sites" {
                    self.after_act.retain(|(other, _)| *other != id);
                    self.after_act.push((id, words::PAGES_LINE.to_owned()));
                }
            },
        }
        // Rule EO6: after "Put all back" has put something back, "Undo" is the next stop; the
        // keyboard is where the question was asked.
    }

    /// Rule ER4: asks what putting everything back would do, or says that there is nothing to
    /// put back (rule ER7).
    fn ask_to_put_all_back(&mut self) {
        let todo = plan(&self.context, &self.profile, false);
        if !todo.asks {
            let line = words::RESET_NOTHING.to_owned();
            self.said = vec![line.clone()];
            self.reset_line = Some(line);
            return;
        }
        let from = self.focus;
        let mut rows: Vec<(String, Option<String>)> = Vec::new();
        for row in &todo.rows {
            let under = todo
                .under
                .iter()
                .find(|(of, _)| of == row)
                .map(|(_, warning)| warning.clone());
            rows.push((row.clone(), under));
        }
        let heading_line = if todo.rows.is_empty() {
            words::RESET_Q_NONE
        } else {
            words::RESET_Q_CHANGES
        };
        self.question = Some(Question {
            heading: words::RESET_Q_HEADING.to_owned(),
            lines: vec![heading_line.to_owned()],
            rows,
            box_label: todo.box_shown.then_some(words::RESET_BOX),
            ticked: false,
            notes: todo.notes,
            yes: words::RESET_YES.to_owned(),
            from,
            from_on: None,
            what: Answer::Reset,
        });
        self.set_focus_keeping(Stop::Cancel);
    }

    // ---------- the lists ----------

    fn press_list_button(&mut self, id: &'static str, button: ListButton) {
        match button {
            ListButton::Remove(row) => {
                let rows = self.rows_of(id);
                let Some(text) = rows.get(row).cloned() else {
                    return;
                };
                self.remove_row(id, &text);
            },
            ListButton::Add => self.adding = Some(AddField::default()),
            ListButton::RemoveAll => {
                let n = self.rows_of(id).len().to_string();
                let (heading, body) = match id {
                    "site_data.keep_for_sites" => {
                        (words::Q_KEEP_ALL_HEADING, words::Q_KEEP_ALL_BODY)
                    },
                    "blocking.off_for_sites" => {
                        (words::Q_OFFSITES_ALL_HEADING, words::Q_OFFSITES_ALL_BODY)
                    },
                    _ => (words::Q_ANSWERS_ALL_HEADING, words::Q_ANSWERS_ALL_BODY),
                };
                self.question = Some(Question {
                    heading: words::fill(heading, &[("n", &n)]),
                    lines: vec![body.to_owned()],
                    rows: Vec::new(),
                    box_label: None,
                    ticked: false,
                    notes: Vec::new(),
                    yes: words::REMOVE_ALL.to_owned(),
                    from: Stop::Thing(id),
                    from_on: None,
                    what: Answer::RemoveAll(id),
                });
                self.set_focus_keeping(Stop::Cancel);
            },
            ListButton::KeyChange(command, key) => {
                let name = self.keymap.commands[command].name.clone();
                let replacing = self.keymap.keys_of(&self.profile, &name).get(key).cloned();
                self.waiting = Some(Waiting {
                    command,
                    replacing,
                    line: Some(words::KEY_PRESS.to_owned()),
                    pending: None,
                });
            },
            ListButton::KeyAdd(command) => {
                self.waiting = Some(Waiting {
                    command,
                    replacing: None,
                    line: Some(words::KEY_PRESS.to_owned()),
                    pending: None,
                });
            },
            ListButton::KeyRemove(command, key) => {
                let name = self.keymap.commands[command].name.clone();
                let keys = self.keymap.keys_of(&self.profile, &name);
                if let Some(keys) = keys.get(key) {
                    let result = self.keymap.remove_key(&self.profile, &name, keys);
                    if result.ok {
                        self.set_profile(result.profile);
                    } else {
                        self.said = result.line.into_iter().collect();
                    }
                }
            },
            ListButton::KeyPutBack(command) => {
                let name = self.keymap.commands[command].name.clone();
                let mut next = self.profile.clone();
                next.keys.remove(&name);
                self.set_profile(next);
            },
            ListButton::KeyUse(command) => {
                if let Some(waiting) = self.waiting.take() &&
                    let Some(keys) = waiting.pending
                {
                    let name = self.keymap.commands[command].name.clone();
                    let result = self.keymap.give_key(&self.profile, &name, &keys, true);
                    if result.ok {
                        self.set_profile(result.profile);
                    }
                }
            },
            ListButton::KeyCancel(_) => {
                self.waiting = None;
            },
        }
        // The list may have changed under the keyboard.
        let count = self.buttons_of(id).len();
        if count > 0 && self.inside >= count {
            self.inside = count - 1;
        }
    }

    fn set_profile(&mut self, next: Profile) {
        if next != self.profile {
            self.undo = None;
            self.reset_line = None;
            self.revision += 1;
        }
        self.profile = next;
    }

    fn remove_row(&mut self, id: &'static str, row_text: &str) {
        let mut next = self.profile.clone();
        match id {
            "site_data.keep_for_sites" => {
                next.lists.keep.retain(|site| site != row_text);
                if self.value("site_data.clear_on_close") == "on" {
                    // Rule EP5: it does not ask, and says at once what will follow.
                    let line = words::fill(words::KEEP_REMOVED, &[("site", row_text)]);
                    self.said = vec![line.clone()];
                    self.after_act.retain(|(other, _)| *other != id);
                    self.after_act.push((id, line));
                }
            },
            "blocking.off_for_sites" => {
                next.lists.off_sites.retain(|site| site != row_text);
                self.after_act.retain(|(other, _)| *other != id);
                self.after_act.push((id, words::PAGES_LINE.to_owned()));
            },
            _ => {
                let mut taken = false;
                next.lists.answers.retain(|answer| {
                    let text = format!("{}   {}   {}", answer.host, answer.what, answer.state);
                    if !taken && text == row_text {
                        taken = true;
                        false
                    } else {
                        true
                    }
                });
            },
        }
        self.set_profile(next);
    }

    /// What the field of the place does when it is used (issues #373 and #374): the town that the
    /// arrow keys are on is picked; otherwise coordinates that can be read are kept as they are
    /// shown (rule LP2), and what cannot be read is refused whole with its line under the field,
    /// what was typed left in it. A name that was typed and not picked chooses nothing: with
    /// towns found, Enter puts the arrow keys on the first of them, and with none found the line
    /// says so.
    fn keep_place(&mut self) {
        let Some(field) = &mut self.placing else {
            return;
        };
        if let Some(at) = field.chosen {
            self.pick_town(at);
            return;
        }
        match place::read(&field.text) {
            Ok(kept) => {
                self.placing = None;
                let text = kept.text().to_owned();
                self.keep_place_as(&text);
            },
            Err(place::Refusal::NotCoordinates) if !field.matches.is_empty() => {
                field.chosen = Some(0);
            },
            Err(place::Refusal::NotCoordinates) if field.text.chars().any(char::is_alphabetic) => {
                field.bad = Some(crate::strings::location::PLACE_NONE_FOUND.to_owned());
            },
            Err(refusal) => field.bad = Some(refusal.line().to_owned()),
        }
    }

    /// The place is kept as `text`, which is a place that `place::is_kept` accepts, and what was
    /// kept is said without moving the keyboard.
    fn keep_place_as(&mut self, text: &str) {
        self.change_setting(place::ID, text, Stop::Thing(place::ID));
        if self.profile.in_force(&self.context, place::ID) == text {
            self.said = vec![words::fill(
                crate::strings::location::PLACE_NOW,
                &[("place", text)],
            )];
        }
    }

    /// A town of the list that the field found is picked, by Enter or by a click (rule LP2): it
    /// is kept under the name that the list shows it under.
    fn pick_town(&mut self, at: usize) {
        let Some(shown) = self
            .placing
            .as_ref()
            .and_then(|field| field.matches.get(at))
            .cloned()
        else {
            return;
        };
        self.placing = None;
        self.keep_place_as(&shown);
    }

    /// A click on a town that the field of the place found.
    pub fn click_town(&mut self, at: usize) {
        if self.question.is_some() || self.placing.is_none() {
            return;
        }
        self.said.clear();
        self.set_focus(Stop::Thing(place::ID));
        self.pick_town(at);
    }

    /// What the field of "Add a site" does when Enter is pressed in it (rule EP5): a site name or
    /// an address is read as the name of its site.
    pub fn add_site(&mut self) {
        let Some(field) = &mut self.adding else {
            return;
        };
        match site_name(&field.text) {
            Some(site) => {
                self.adding = None;
                if !self.profile.lists.keep.contains(&site) {
                    let mut next = self.profile.clone();
                    next.lists.keep.push(site);
                    self.set_profile(next);
                }
            },
            None => {
                field.bad = Some(words::fill(words::ADD_BAD, &[("text", field.text.trim())]));
            },
        }
    }

    /// Keys that were pressed while a row waits for them (rule EK2). `keys` is written as the
    /// commands table writes it: `Ctrl+L`.
    pub fn capture_keys(&mut self, keys: &str) {
        let Some(waiting) = self.waiting.clone() else {
            return;
        };
        let name = self.keymap.commands[waiting.command].name.clone();
        let mut base = self.profile.clone();
        if let Some(old) = &waiting.replacing {
            let result = self.keymap.remove_key(&base, &name, old);
            if result.ok {
                base = result.profile;
            }
        }
        let result = self.keymap.give_key(&base, &name, keys, false);
        if result.ok {
            self.waiting = None;
            self.set_profile(result.profile);
        } else if result.asks {
            if let Some(waiting) = &mut self.waiting {
                waiting.line = result.line;
                waiting.pending = Some(keys.to_owned());
            }
        } else if let Some(waiting) = &mut self.waiting {
            waiting.line = result.line;
            waiting.pending = None;
        }
    }

    // ---------- pointer ----------

    /// A click on a stop: the keyboard goes there, and a button is pressed (rule EO8).
    pub fn click(&mut self, stop: Stop) {
        if !self.stops().contains(&stop) {
            return;
        }
        self.said.clear();
        if self.focus != stop {
            self.set_focus(stop);
        }
        match stop {
            Stop::Search | Stop::Categories => {},
            _ => self.activate(),
        }
    }

    /// The keyboard is put on a stop from outside, as an assistive tool does: nothing is pressed.
    pub fn focus_stop(&mut self, stop: Stop) {
        if self.stops().contains(&stop) && self.focus != stop {
            self.said.clear();
            self.set_focus(stop);
        }
    }

    /// A click on a category.
    pub fn show_category(&mut self, cat: Cat) {
        if self.question.is_some() {
            return;
        }
        self.cat = cat;
        self.leaves = false;
        self.text.clear();
        self.set_focus(Stop::Categories);
    }

    /// A click on a value in a list that opens, or on one of the two modes.
    pub fn choose(&mut self, id: &'static str, value: &str) {
        if self.question.is_some() {
            return;
        }
        self.said.clear();
        self.set_focus(Stop::Thing(id));
        self.change_setting(id, value, Stop::Thing(id));
    }

    /// A click on a button inside a list.
    pub fn click_list_button(&mut self, id: &'static str, button: ListButton) {
        if self.question.is_some() {
            return;
        }
        self.said.clear();
        let buttons = self.buttons_of(id);
        self.set_focus(Stop::Thing(id));
        if let Some(at) = buttons.iter().position(|candidate| *candidate == button) {
            self.inside = at;
            self.press_list_button(id, button);
        }
    }

    /// What the window has to do for the buttons that were pressed, which it takes.
    pub fn take_pressed(&mut self) -> Vec<&'static str> {
        std::mem::take(&mut self.pressed)
    }

    /// Whether `Mode` settings are on the page: a test of the build (rule FP4 of the first-run
    /// screen).
    pub fn shows_mode_settings(&self) -> bool {
        MODE_SETTINGS
            .iter()
            .any(|id| self.profile.shown(&self.context, thing(id)))
    }

    /// The name of the mode that is on.
    pub fn mode(&self) -> Mode {
        self.profile.mode
    }

    /// The things of the profile that ask to be put back by themselves.
    pub fn puts_back_by_itself(&self, thing: &Thing) -> bool {
        thing.back != Back::Nothing && self.is_changed(thing)
    }

    /// The mode that a change of mode would give, for a drawing of the question.
    pub fn mode_change_preview(&self, to: Mode) -> super::profile::ModeChange {
        choose_mode(&self.profile, to)
    }

    /// The text of the version line (rule EB1).
    pub fn version_line(&self) -> String {
        words::fill(words::ABOUT_VERSION, &[("version", &self.facts.version)])
    }

    /// How the switch for updates stands, for About.
    pub fn updates_stand(&self) -> Updates {
        self.checks().updates
    }
}

/// Reads a site name or an address as the name of its site (rule EP5): `example.org`, or an
/// address that starts with a scheme and has a path after the name, gives `example.org`.
pub fn site_name(text: &str) -> Option<String> {
    let text = text.trim();
    if text.is_empty() || text.chars().any(char::is_whitespace) {
        return None;
    }
    let address = if text.contains("://") {
        text.to_owned()
    } else {
        format!("https://{text}/")
    };
    let site = crate::site::site_key(&address)?;
    site.contains('.').then_some(site)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::fixed::{apply, read_file};

    fn page(profile: Profile, at: OpenAt) -> Page {
        let context = Context::model();
        Page::open(context, Keymap::model(), profile, Facts::default(), at)
    }

    fn fresh() -> Profile {
        Profile::new(&Context::model())
    }

    fn keys(page: &mut Page, presses: &[&str]) {
        for press in presses {
            if let Some(text) = press.strip_prefix("type:") {
                page.type_search(text);
                continue;
            }
            let key = match *press {
                "Tab" => Key::Tab,
                "Shift+Tab" => Key::ShiftTab,
                "Up" => Key::Up,
                "Down" => Key::Down,
                "Space" => Key::Space,
                "Enter" => Key::Enter,
                "Escape" => Key::Escape,
                other => panic!("no such key: {other}"),
            };
            page.press(key);
        }
    }

    fn at(mut page: Page, stop: Stop) -> Page {
        page.set_focus(stop);
        page
    }

    fn said(page: &Page, line: &str) -> bool {
        page.said.iter().any(|said| said == line)
    }

    fn theme(page: &Page) -> String {
        page.value("appearance.theme")
    }

    /// The rows of the table of section 10.3, as runs of keys on the page.
    #[test]
    fn row_1_opened_from_the_menu_in_privacy_first() {
        let mut p = page(fresh().in_mode(Mode::PrivacyFirst), OpenAt::Menu);
        keys(&mut p, &["Tab", "Tab", "Down", "Tab", "Tab"]);
        assert_eq!(p.focus, Stop::Thing("protection.mode"));
        assert_eq!(p.on.as_deref(), Some("privacy-first"));
        assert_eq!(p.cat, Cat::Privacy);
        assert_eq!(p.mode(), Mode::PrivacyFirst);
    }

    #[test]
    fn rows_2_and_3_an_arrow_moves_to_the_other_mode_and_space_chooses_it() {
        let mut p = page(fresh().in_mode(Mode::PrivacyFirst), OpenAt::ChangeMode);
        keys(&mut p, &["Up"]);
        assert_eq!(p.focus, Stop::Thing("protection.mode"));
        assert_eq!(p.on.as_deref(), Some("user-friendly"));
        assert_eq!(p.mode(), Mode::PrivacyFirst);
        keys(&mut p, &["Space"]);
        assert_eq!(p.mode(), Mode::UserFriendly);
        assert_eq!(p.on.as_deref(), Some("user-friendly"));
        assert!(said(&p, words::MODE_UF_ON));
        assert!(p.question.is_none());
    }

    #[test]
    fn rows_4_5_and_6_a_switch_to_privacy_first_asks_first() {
        let start = || page(fresh(), OpenAt::ChangeMode);
        let mut p = start();
        keys(&mut p, &["Down", "Space"]);
        assert_eq!(p.focus, Stop::Cancel);
        assert!(p.question.is_some());
        assert_eq!(p.mode(), Mode::UserFriendly);
        assert_eq!(
            p.question.as_ref().map(|q| q.heading.as_str()),
            Some("Switch to Privacy first?")
        );
        // Escape is "Cancel": nothing changed, and the keyboard is back on the mode that is on.
        let mut p = start();
        keys(&mut p, &["Down", "Space", "Escape"]);
        assert_eq!(p.focus, Stop::Thing("protection.mode"));
        assert_eq!(p.on.as_deref(), Some("user-friendly"));
        assert_eq!(p.mode(), Mode::UserFriendly);
        // The answer that switches.
        let mut p = start();
        keys(&mut p, &["Down", "Space", "Tab", "Enter"]);
        assert_eq!(p.focus, Stop::Thing("protection.mode"));
        assert_eq!(p.mode(), Mode::PrivacyFirst);
        assert!(said(&p, words::MODE_PF_ON));
    }

    #[test]
    fn rows_7_and_8_a_setting_is_changed_where_the_search_shows_it() {
        let mut p = page(fresh(), OpenAt::Menu);
        keys(
            &mut p,
            &[
                "type:dark",
                "Tab",
                "Tab",
                "Tab",
                "Tab",
                "Space",
                "Down",
                "Down",
                "Enter",
            ],
        );
        assert_eq!(p.focus, Stop::Thing("appearance.theme"));
        assert_eq!(p.on.as_deref(), Some("dark"));
        assert_eq!(theme(&p), "dark");
        assert_eq!(p.mode(), Mode::UserFriendly);
        // Escape clears the search, and focus goes to the field (rule EF9).
        let mut p = page(fresh(), OpenAt::Menu);
        keys(&mut p, &["type:dark", "Tab", "Tab", "Tab", "Tab", "Escape"]);
        assert_eq!(p.focus, Stop::Search);
        assert_eq!(p.text, "");
        assert_eq!(p.mode(), Mode::UserFriendly);
    }

    #[test]
    fn rows_9_to_12_putting_everything_back() {
        // Nothing has been changed: no question.
        let mut p = at(page(fresh(), OpenAt::Menu), Stop::PutAllBack);
        keys(&mut p, &["Enter"]);
        assert_eq!(p.focus, Stop::PutAllBack);
        assert!(said(&p, words::RESET_NOTHING));
        assert!(p.question.is_none());
        let changed =
            || fresh().with_own(&[("appearance.theme", "dark"), ("search.suggestions", "on")]);
        // A question, with focus on "Cancel".
        let mut p = at(page(changed(), OpenAt::Menu), Stop::PutAllBack);
        keys(&mut p, &["Enter"]);
        assert_eq!(p.focus, Stop::Cancel);
        assert!(p.question.is_some());
        assert_eq!(theme(&p), "dark");
        // Put back; the keyboard is where the question was asked.
        let mut p = at(page(changed(), OpenAt::Menu), Stop::PutAllBack);
        keys(&mut p, &["Enter", "Tab", "Enter"]);
        assert_eq!(p.focus, Stop::PutAllBack);
        assert_eq!(theme(&p), "system");
        assert!(said(&p, words::RESET_DONE));
        // "Undo" is the next stop, and gives back what was there.
        keys(&mut p, &["Tab", "Enter"]);
        assert_eq!(p.focus, Stop::PutAllBack);
        assert_eq!(theme(&p), "dark");
        assert!(said(&p, words::RESET_UNDONE));
        assert!(p.undo.is_none());
    }

    #[test]
    fn rows_13_and_14_deleting_at_close_turned_on_by_hand_asks_first() {
        let start = || {
            at(
                page(fresh(), OpenAt::ChangeMode),
                Stop::Thing("site_data.clear_on_close"),
            )
        };
        let mut p = start();
        keys(&mut p, &["Space", "Down", "Enter"]);
        assert_eq!(p.focus, Stop::Cancel);
        assert!(p.question.is_some());
        assert_eq!(p.mode(), Mode::UserFriendly);
        assert_eq!(p.value("site_data.clear_on_close"), "off");
        assert_eq!(
            p.question.as_ref().map(|q| q.heading.as_str()),
            Some(words::Q_CLOSE_HEADING)
        );
        let mut p = start();
        keys(&mut p, &["Space", "Down", "Enter", "Tab", "Enter"]);
        assert_eq!(p.focus, Stop::Thing("site_data.clear_on_close"));
        assert_eq!(p.on.as_deref(), Some("on"));
        assert_eq!(p.value("site_data.clear_on_close"), "on");
        assert_eq!(p.mode(), Mode::UserFriendly);
        // The setting then carries the mark "Changed by you".
        assert!(p.is_changed(thing("site_data.clear_on_close")));
    }

    #[test]
    fn row_15_a_fixed_switch_takes_the_keyboard_does_not_change_and_says_why() {
        let context = Context::model();
        let mut profile = fresh();
        apply(
            &mut profile,
            &read_file(Some(r#"{"blocking.update_lists": "off"}"#), false),
        );
        let mut p = Page::open(
            context,
            Keymap::model(),
            profile,
            Facts::default(),
            OpenAt::OpenSettings,
        );
        assert_eq!(p.focus, Stop::Thing("blocking.enabled"));
        keys(&mut p, &["Tab", "Tab", "Space"]);
        assert_eq!(p.focus, Stop::Thing("blocking.update_lists"));
        assert_eq!(p.value("blocking.update_lists"), "off");
        assert!(said(&p, words::FIXED_LINE));
    }

    #[test]
    fn rows_16_and_17_escape_and_enter_on_cancel_put_nothing_back_and_leave_nothing_to_undo() {
        let changed =
            || fresh().with_own(&[("appearance.theme", "dark"), ("search.suggestions", "on")]);
        for presses in [["Enter", "Escape"], ["Enter", "Enter"]] {
            let mut p = at(page(changed(), OpenAt::Menu), Stop::PutAllBack);
            keys(&mut p, &presses);
            assert_eq!(p.focus, Stop::PutAllBack);
            assert_eq!(theme(&p), "dark");
            assert!(p.undo.is_none());
        }
    }

    #[test]
    fn row_18_a_change_after_putting_back_takes_undo_away() {
        let changed =
            fresh().with_own(&[("appearance.theme", "dark"), ("search.suggestions", "on")]);
        let mut p = at(page(changed, OpenAt::Menu), Stop::PutAllBack);
        // The first General setting that is a switch of this build's tree is the new tab page's:
        // six stops after "Put all settings back" and "Undo" (default browser and downloads too).
        keys(
            &mut p,
            &[
                "Enter",
                "Tab",
                "Enter",
                "Tab",
                "Tab",
                "Tab",
                "Tab",
                "Tab",
                "Tab",
                "Space",
                "Shift+Tab",
                "Shift+Tab",
                "Shift+Tab",
                "Shift+Tab",
                "Shift+Tab",
            ],
        );
        assert_eq!(p.focus, Stop::PutAllBack);
        assert_eq!(theme(&p), "system");
        assert!(p.undo.is_none());
        assert_eq!(p.value("new_tab.blocked_count"), "off");
    }

    #[test]
    fn the_tab_order_of_general_is_that_of_section_10_2() {
        let p = page(fresh(), OpenAt::Menu);
        assert_eq!(
            p.stops(),
            [
                Stop::Search,
                Stop::Filter,
                Stop::Categories,
                Stop::PutAllBack,
                Stop::Thing("startup.open"),
                Stop::Thing("default browser"),
                Stop::Thing("downloads.folder"),
                Stop::Thing("downloads.ask"),
                Stop::Thing("new_tab.blocked_count"),
            ]
        );
    }

    #[test]
    fn a_question_holds_the_keyboard_and_tab_goes_round_inside_it() {
        let mut p = at(
            page(
                fresh().with_own(&[("accessibility.zoom", "150")]),
                OpenAt::Menu,
            ),
            Stop::PutAllBack,
        );
        keys(&mut p, &["Enter"]);
        // The question has a box (rule ER6): the box, "Cancel" where focus starts, the answer.
        assert_eq!(p.stops(), [Stop::Box, Stop::Cancel, Stop::Yes]);
        assert_eq!(p.focus, Stop::Cancel);
        keys(&mut p, &["Tab", "Tab"]);
        assert_eq!(p.focus, Stop::Box);
        keys(&mut p, &["Space"]);
        assert!(p.question.as_ref().is_some_and(|q| q.ticked));
        keys(&mut p, &["Tab", "Tab", "Enter"]);
        assert_eq!(p.focus, Stop::PutAllBack);
        assert_eq!(p.value("accessibility.zoom"), "100");
        assert!(said(&p, words::RESET_DONE));
    }

    #[test]
    fn a_setting_that_differs_carries_the_mark_and_a_put_back_button_that_follows_it() {
        let mut p = page(
            fresh().with_own(&[("appearance.theme", "dark")]),
            OpenAt::Menu,
        );
        p.show_category(Cat::Appearance);
        assert!(p.stops().windows(2).any(|pair| pair ==
            [
                Stop::Thing("appearance.theme"),
                Stop::PutBack("appearance.theme")
            ]));
        p.click(Stop::PutBack("appearance.theme"));
        assert_eq!(theme(&p), "system");
        assert_eq!(p.focus, Stop::Thing("appearance.theme"));
        assert!(!p.stops().contains(&Stop::PutBack("appearance.theme")));
    }

    #[test]
    fn a_fixed_setting_has_neither_the_mark_nor_put_back_and_stays_a_stop() {
        let mut profile = fresh().with_own(&[("blocking.update_lists", "on")]);
        apply(
            &mut profile,
            &read_file(Some(r#"{"blocking.update_lists": "off"}"#), false),
        );
        let p = page(profile, OpenAt::OpenSettings);
        assert!(p.stops().contains(&Stop::Thing("blocking.update_lists")));
        assert!(!p.stops().contains(&Stop::PutBack("blocking.update_lists")));
        assert!(
            p.lines_of(thing("blocking.update_lists"))
                .contains(&words::FIXED_LINE.to_owned())
        );
    }

    #[test]
    fn searching_finds_a_setting_by_a_word_of_its_description_and_the_page_says_how_many() {
        let mut p = page(fresh(), OpenAt::Menu);
        p.type_search("ip");
        assert_eq!(
            p.said.first().map(String::as_str),
            Some("4 settings match \"ip\".")
        );
        assert_eq!(p.shown().len(), 4);
        p.type_search("language");
        assert_eq!(
            p.said,
            [
                "No setting matches \"language\".",
                "This browser is in English only for now, so it has no language setting."
            ]
        );
    }

    #[test]
    fn the_button_that_shows_what_can_send_something_shows_eighteen() {
        let mut p = page(fresh(), OpenAt::Menu);
        p.set_focus(Stop::Filter);
        keys(&mut p, &["Enter"]);
        assert_eq!(p.shown().len(), 18);
        keys(&mut p, &["Enter"]);
        assert_ne!(p.shown().len(), 18);
    }

    #[test]
    fn a_list_removes_a_row_at_once_and_asks_before_it_removes_all() {
        let mut profile = fresh();
        profile.lists.off_sites = vec!["example.net".into(), "example.org".into()];
        let mut p = at(
            page(profile, OpenAt::OpenSettings),
            Stop::Thing("blocking.off_for_sites"),
        );
        // Remove, row 1: nothing asked.
        keys(&mut p, &["Enter"]);
        assert_eq!(p.profile.lists.off_sites, ["example.org"]);
        assert!(p.question.is_none());
        let mut profile = fresh();
        profile.lists.off_sites = vec!["a.example".into(), "b.example".into()];
        let mut p = at(
            page(profile, OpenAt::OpenSettings),
            Stop::Thing("blocking.off_for_sites"),
        );
        // The buttons are "Remove", "Remove", "Remove all": Down twice, then Enter.
        keys(&mut p, &["Down", "Down", "Enter"]);
        assert_eq!(p.focus, Stop::Cancel);
        assert_eq!(
            p.question
                .as_ref()
                .map(|q| q.heading.clone())
                .unwrap_or_default(),
            "Remove all 2 sites from \"Sites where blocking is off\"?"
        );
        keys(&mut p, &["Tab", "Enter"]);
        assert!(p.profile.lists.off_sites.is_empty());
        assert_eq!(p.focus, Stop::Thing("blocking.off_for_sites"));
    }

    #[test]
    fn a_site_is_added_by_its_name_or_its_address() {
        assert_eq!(site_name("example.org").as_deref(), Some("example.org"));
        assert_eq!(
            site_name("https://www.example.org/a?b").as_deref(),
            Some("example.org")
        );
        assert_eq!(
            site_name(" news.example.org "),
            Some("example.org".to_owned())
        );
        for bad in ["", "nonsense", "two words", "http://"] {
            assert_eq!(site_name(bad), None, "{bad:?}");
        }
        let mut p = at(
            page(fresh(), OpenAt::ChangeMode),
            Stop::Thing("site_data.keep_for_sites"),
        );
        keys(&mut p, &["Enter"]);
        assert!(p.adding.is_some());
        p.type_site("not a site");
        p.add_site();
        assert_eq!(
            p.adding.as_ref().and_then(|f| f.bad.clone()).as_deref(),
            Some("\"not a site\" is not the name of a site.")
        );
        p.type_site("https://shop.example.net/cart");
        p.add_site();
        assert_eq!(p.profile.lists.keep, ["example.net"]);
        assert!(p.adding.is_none());
    }

    #[test]
    fn a_key_is_changed_by_pressing_it_and_no_other_key_does_anything_meanwhile() {
        let mut p = at(page(fresh(), OpenAt::Menu), Stop::Thing("keys.changed"));
        p.cat = Cat::Keyboard;
        // The first command has "Change" and "Remove" for its key, then "Add a key".
        keys(&mut p, &["Enter"]);
        assert!(p.is_waiting_for_keys());
        keys(&mut p, &["Tab", "Down", "Enter"]);
        assert!(p.is_waiting_for_keys());
        p.capture_keys("Ctrl+B");
        assert!(!p.is_waiting_for_keys());
        assert_eq!(p.keymap.keys_of(&p.profile, "navigation.back"), ["Ctrl+B"]);
        assert_eq!(p.profile.keys.len(), 1);
        // Escape leaves a row that waits.
        keys(&mut p, &["Enter"]);
        assert!(p.is_waiting_for_keys());
        keys(&mut p, &["Escape"]);
        assert!(!p.is_waiting_for_keys());
    }

    #[test]
    fn keys_that_belong_to_another_command_are_taken_only_when_asked() {
        let mut p = at(page(fresh(), OpenAt::Menu), Stop::Thing("keys.changed"));
        p.cat = Cat::Keyboard;
        let new_tab = p
            .keymap
            .commands
            .iter()
            .position(|c| c.name == "tab.new")
            .unwrap();
        p.click_list_button("keys.changed", ListButton::KeyAdd(new_tab));
        p.capture_keys("Ctrl+L");
        assert!(p.is_waiting_for_keys());
        assert_eq!(
            p.waiting.as_ref().and_then(|w| w.line.clone()).as_deref(),
            Some("Ctrl+L is used by \"Go to the address\".")
        );
        assert_eq!(p.profile.keys.len(), 0);
        p.click_list_button("keys.changed", ListButton::KeyUse(new_tab));
        assert!(!p.is_waiting_for_keys());
        assert_eq!(
            p.keymap.keys_of(&p.profile, "tab.new"),
            ["Ctrl+T", "Ctrl+L"]
        );
        assert_eq!(p.keymap.keys_of(&p.profile, "address.focus"), ["Alt+D"]);
    }

    #[test]
    fn the_two_new_settings_are_shown_once_with_both_switches_off_and_done_ends_the_view() {
        let context = Context::model();
        let profile = Profile::new(&context).older();
        let mut p =
            Page::open_two_new_settings(context, Keymap::model(), profile, Facts::default());
        assert_eq!(
            p.stops(),
            [
                Stop::Thing("updates.automatic"),
                Stop::Thing("blocking.update_lists"),
                Stop::Done
            ]
        );
        assert_eq!(p.value("updates.automatic"), "off");
        assert_eq!(p.value("blocking.update_lists"), "off");
        keys(&mut p, &["Tab", "Tab", "Enter"]);
        assert!(!p.new_view);
        assert_eq!(p.cat, Cat::General);
        assert!(p.profile.made.asked);
    }

    #[test]
    fn settings_opened_by_the_site_button_land_on_the_place_of_rule_el7() {
        let p = page(fresh(), OpenAt::ChangeMode);
        assert_eq!(
            (p.cat, p.focus),
            (Cat::Privacy, Stop::Thing("protection.mode"))
        );
        let p = page(fresh(), OpenAt::OpenSettings);
        assert_eq!(
            (p.cat, p.focus),
            (Cat::Privacy, Stop::Thing("blocking.enabled"))
        );
        let p = page(fresh(), OpenAt::Menu);
        assert_eq!((p.cat, p.focus), (Cat::General, Stop::Search));
    }

    #[test]
    fn a_build_that_does_not_show_a_thing_has_no_stop_for_it() {
        let mut context = Context::model();
        context.build = crate::settings::tree::Build::only(&["appearance.theme", "startup.open"]);
        let p = Page::open(
            context,
            Keymap::model(),
            fresh(),
            Facts::default(),
            OpenAt::Menu,
        );
        assert_eq!(
            p.stops(),
            [
                Stop::Search,
                Stop::Filter,
                Stop::Categories,
                Stop::PutAllBack,
                Stop::Thing("startup.open")
            ]
        );
        // And it is not found.
        let mut p = p;
        p.type_search("zoom");
        assert!(p.shown().is_empty());
    }
}
