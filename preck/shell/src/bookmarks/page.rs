// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The bookmarks, and the page that shows them as a machine that takes one key at a time (rules
//! BK5 to BK8 of `docs/design/ux/bookmarks.md`). It knows nothing of Iced or of the engine, so
//! the page test needs neither: it presses the keys the window passes on and reads what the
//! window would draw ([`super::describe`]).
//!
//! The window holds one of these from the start, whether or not a tab shows the page: it is what
//! the star, the command and the address field's suggestions ask.

use unicode_segmentation::UnicodeSegmentation;

use super::model::{Bookmarks, Item, Path, Removed, can_keep, name_for};
use crate::strings::bookmarks as words;

/// A place the keyboard can be on the page.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum Stop {
    Search,
    NewFolder,
    /// The buttons that open the form of import and of export (rule BK13).
    Import,
    Export,
    /// The fields and buttons of that form: where the file is, the button that does it, and the
    /// one that leaves the form.
    File,
    /// The button of the form of import that opens the system's file window (rule BK13): the
    /// place that is chosen there is put in the field.
    Choose,
    Go,
    Leave,
    /// The button that takes back the last deletion.
    Undo,
    /// The name of a kept page: pressing it opens the page.
    Open(Path),
    Edit(Path),
    Delete(Path),
    /// The fields and buttons of the form that edits a row.
    Name,
    Address,
    Folder,
    Save,
    Cancel,
}

/// The keys the page takes. Text arrives through [`Page::text`] and [`Page::backspace`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Key {
    Tab,
    ShiftTab,
    Space,
    Enter,
    Escape,
    Up,
    Down,
}

/// How the page is opened.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum OpenAt {
    /// From the menu, the command or the address field: on the search field.
    Top,
    /// From the star of a page that is kept (rule BK3): with the edit form of that bookmark open.
    Edit(Path),
    /// From the welcome page, which asked to bring bookmarks in from a file: with the form of
    /// import open.
    Import,
}

/// What happened when a page was kept.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Kept {
    /// It is new, and kept at this place.
    New(Path),
    /// It was kept already, at this place. Nothing was added (rule BK3).
    Already(Path),
    /// It is not a page that is kept (rule BK4).
    Refused,
}

/// The form of an open edit (rule BK6).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Editing {
    pub path: Path,
    pub name: String,
    pub address: String,
    /// The folder it will be in: the top is the empty path.
    pub folder: Path,
    /// Why Save refused, in words.
    pub error: Option<String>,
}

/// Which way a file goes.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    Import,
    Export,
}

/// The form of import or of export (rule BK13): where the file is, or is to be, and why the
/// last try failed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Transfer {
    pub mode: Mode,
    pub file: String,
    pub error: Option<String>,
}

/// What the page asks the window to do with a file: the place is as it was typed.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Request {
    Import(String),
    Export(String),
}

/// A row of the list: where the item is, how far in it is drawn, and, for a result of a search,
/// the folders it is in.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Row {
    pub path: Path,
    pub indent: usize,
    pub in_folders: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Page {
    pub bookmarks: Bookmarks,
    pub search: String,
    pub focus: Stop,
    pub editing: Option<Editing>,
    /// The form of import or of export, when it is open (rule BK13).
    pub transfer: Option<Transfer>,
    /// The last deletion, which Undo takes back (rule BK7).
    pub removed: Option<Removed>,
    /// The line under the heading: what was just done.
    pub line: Option<String>,
    /// Why the file could not be read, if it could not (rule BK9): nothing is kept then.
    pub unreadable: Option<String>,
    /// Whether the system's file window is open, asked for by [`Stop::Choose`] and not yet
    /// answered by [`Page::chosen`]: a second press asks for nothing more.
    pub choosing: bool,
    changed: bool,
    open: Option<String>,
    request: Option<Request>,
    choose: bool,
}

impl Page {
    pub fn new(bookmarks: Bookmarks, unreadable: Option<String>) -> Page {
        Page {
            bookmarks,
            search: String::new(),
            focus: Stop::Search,
            editing: None,
            transfer: None,
            removed: None,
            line: None,
            unreadable,
            choosing: false,
            changed: false,
            open: None,
            request: None,
            choose: false,
        }
    }

    /// Whether anything is written: not when the file could not be read.
    pub fn can_write(&self) -> bool {
        self.unreadable.is_none()
    }

    /// Shows the page afresh, as it is when a tab goes to it.
    pub fn open(&mut self, at: OpenAt) {
        self.search.clear();
        self.editing = None;
        self.transfer = None;
        self.removed = None;
        self.line = None;
        self.focus = Stop::Search;
        match at {
            OpenAt::Top => {},
            OpenAt::Edit(path) => self.start_edit(&path),
            OpenAt::Import => self.start_transfer(Mode::Import),
        }
    }

    /// The address of the page that was pressed, once.
    pub fn take_open(&mut self) -> Option<String> {
        self.open.take()
    }

    /// What the page asked of the window to do with a file, once ([`super::transfer::run`]).
    pub fn take_request(&mut self) -> Option<Request> {
        self.request.take()
    }

    /// Whether the page asked for the system's file window since the last call, once. The window
    /// opens it and answers with [`Page::chosen`], whatever the person did there.
    pub fn take_choose(&mut self) -> bool {
        std::mem::take(&mut self.choose)
    }

    /// The system's file window was closed. With a place, it is put in the field of the form and
    /// the keyboard goes to the button that imports it, so that Enter does it; the place is
    /// still there to be edited. Without one (the person closed the window, or the system has
    /// none) nothing changes: the field and what was typed in it stay.
    pub fn chosen(&mut self, place: Option<&str>) {
        self.choosing = false;
        let Some(place) = place else {
            return;
        };
        if let Some(transfer) = &mut self.transfer &&
            transfer.mode == Mode::Import
        {
            transfer.file = place.to_owned();
            transfer.error = None;
            self.focus = Stop::Go;
        }
    }

    /// Whether the bookmarks changed since this was last asked, so that they are written.
    pub fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.changed)
    }

    /// Keeps a page (rule BK2), or says that it was kept already (rule BK3).
    pub fn keep(&mut self, title: Option<&str>, address: &str, now: u64) -> Kept {
        if !can_keep(address) {
            return Kept::Refused;
        }
        if let Some(path) = self.bookmarks.find_page(address) {
            return Kept::Already(path);
        }
        let name = name_for(title, address);
        let Some(path) = self.bookmarks.add_link(&[], &name, address, now) else {
            return Kept::Refused;
        };
        self.line = Some(words::kept(&name));
        self.changed = true;
        Kept::New(path)
    }

    /// The path of the page that is kept at this address, if one is.
    pub fn kept_at(&self, address: &str) -> Option<Path> {
        self.bookmarks.find_page(address)
    }

    /// The rows of the list, in the order of reading: every item with its folder around it, or,
    /// with something typed in the search field, the pages found, flat (rule BK8).
    pub fn rows(&self) -> Vec<Row> {
        if !self.search.trim().is_empty() {
            return self
                .bookmarks
                .search(&self.search)
                .into_iter()
                .map(|found| Row {
                    path: found.path,
                    indent: 0,
                    in_folders: found.folders,
                })
                .collect();
        }
        self.bookmarks
            .walk()
            .into_iter()
            .map(|(path, depth, _)| Row {
                path,
                indent: depth,
                in_folders: Vec::new(),
            })
            .collect()
    }

    /// Every stop of the keyboard, in the order of Tab.
    pub fn stops(&self) -> Vec<Stop> {
        let mut stops = vec![Stop::Search, Stop::NewFolder, Stop::Import, Stop::Export];
        if let Some(transfer) = &self.transfer {
            stops.push(Stop::File);
            if transfer.mode == Mode::Import {
                stops.push(Stop::Choose);
            }
            stops.extend([Stop::Go, Stop::Leave]);
        }
        if self.removed.is_some() {
            stops.push(Stop::Undo);
        }
        for row in self.rows() {
            let is_link = matches!(self.bookmarks.get(&row.path), Some(Item::Link(_)));
            if is_link {
                stops.push(Stop::Open(row.path.clone()));
            }
            stops.push(Stop::Edit(row.path.clone()));
            stops.push(Stop::Delete(row.path.clone()));
            if let Some(editing) = &self.editing &&
                editing.path == row.path
            {
                stops.push(Stop::Name);
                if is_link {
                    stops.push(Stop::Address);
                }
                stops.extend([Stop::Folder, Stop::Save, Stop::Cancel]);
            }
        }
        stops
    }

    /// Puts the keyboard on a stop, or on the search field if the stop is not there.
    fn go_to(&mut self, stop: Stop) {
        self.focus = if self.stops().contains(&stop) {
            stop
        } else {
            Stop::Search
        };
    }

    /// One key. Returns whether the page used it; Escape that it did not use is the window's.
    pub fn press(&mut self, key: Key) -> bool {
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
                self.focus = order[next].clone();
                true
            },
            Key::Up | Key::Down => {
                self.arrow(key == Key::Down);
                true
            },
            Key::Escape => {
                if let Some(editing) = self.editing.take() {
                    self.go_to(Stop::Edit(editing.path));
                    true
                } else if self.transfer.is_some() {
                    self.leave_transfer();
                    true
                } else if self.focus == Stop::Search && !self.search.is_empty() {
                    self.search.clear();
                    true
                } else {
                    false
                }
            },
            Key::Enter => match self.focus.clone() {
                Stop::Search => true,
                Stop::Name | Stop::Address => {
                    self.save();
                    true
                },
                Stop::File => {
                    self.submit_transfer();
                    true
                },
                stop => {
                    self.activate(stop);
                    true
                },
            },
            Key::Space => match self.focus.clone() {
                Stop::Search | Stop::Name | Stop::Address | Stop::File => {
                    self.text(" ");
                    true
                },
                stop => {
                    self.activate(stop);
                    true
                },
            },
        }
    }

    /// Up and Down move between the names of the pages, and from the search field to the first
    /// of them.
    fn arrow(&mut self, down: bool) {
        let opens: Vec<Stop> = self
            .stops()
            .into_iter()
            .filter(|stop| matches!(stop, Stop::Open(_)))
            .collect();
        let at = opens.iter().position(|stop| *stop == self.focus);
        let next = match (at, down) {
            (Some(at), true) => opens.get(at + 1).cloned(),
            (Some(0), false) => Some(Stop::Search),
            (Some(at), false) => opens.get(at - 1).cloned(),
            (None, true) if matches!(self.focus, Stop::Search | Stop::NewFolder) => {
                opens.first().cloned()
            },
            _ => None,
        };
        if let Some(stop) = next {
            self.focus = stop;
        }
    }

    /// Text typed with the keyboard on a field. Control characters are dropped.
    pub fn text(&mut self, typed: &str) {
        let typed: String = typed.chars().filter(|c| !c.is_control()).collect();
        if typed.is_empty() {
            return;
        }
        match self.focus {
            Stop::Search => {
                self.search.push_str(&typed);
                // The form that was open is not among the results any more, perhaps.
                self.editing = None;
            },
            Stop::Name => {
                if let Some(editing) = &mut self.editing {
                    editing.name.push_str(&typed);
                    editing.error = None;
                }
            },
            Stop::Address => {
                if let Some(editing) = &mut self.editing {
                    editing.address.push_str(&typed);
                    editing.error = None;
                }
            },
            Stop::File => {
                if let Some(transfer) = &mut self.transfer {
                    transfer.file.push_str(&typed);
                    transfer.error = None;
                }
            },
            _ => {},
        }
    }

    /// Backspace in a field: takes away the last character as a person sees it.
    pub fn backspace(&mut self) {
        let field = match self.focus {
            Stop::Search => Some(&mut self.search),
            Stop::Name => self.editing.as_mut().map(|editing| &mut editing.name),
            Stop::Address => self.editing.as_mut().map(|editing| &mut editing.address),
            Stop::File => self.transfer.as_mut().map(|transfer| &mut transfer.file),
            _ => None,
        };
        if let Some(field) = field &&
            let Some((start, _)) = field.grapheme_indices(true).next_back()
        {
            field.truncate(start);
        }
    }

    /// A click, or a press on a control of the interface: the keyboard goes to the stop, and a
    /// button is pressed.
    pub fn click(&mut self, stop: Stop) {
        if !self.stops().contains(&stop) {
            return;
        }
        self.focus = stop.clone();
        self.activate(stop);
    }

    /// Presses the stop: nothing for a field.
    fn activate(&mut self, stop: Stop) {
        match stop {
            Stop::Search | Stop::Name | Stop::Address | Stop::File => {},
            Stop::NewFolder => self.new_folder(),
            Stop::Import => self.start_transfer(Mode::Import),
            Stop::Export => self.start_transfer(Mode::Export),
            Stop::Choose => {
                if !self.choosing {
                    self.choosing = true;
                    self.choose = true;
                }
            },
            Stop::Go => self.submit_transfer(),
            Stop::Leave => self.leave_transfer(),
            Stop::Undo => self.undo(),
            Stop::Open(path) => {
                if let Some(Item::Link(link)) = self.bookmarks.get(&path) {
                    self.open = Some(link.url.clone());
                }
            },
            Stop::Edit(path) => self.start_edit(&path),
            Stop::Delete(path) => self.delete(&path),
            Stop::Folder => self.next_folder(),
            Stop::Save => self.save(),
            Stop::Cancel => {
                if let Some(editing) = self.editing.take() {
                    self.go_to(Stop::Edit(editing.path));
                }
            },
        }
    }

    /// Opens the form of an item (rule BK6).
    pub fn start_edit(&mut self, path: &[usize]) {
        let Some(item) = self.bookmarks.get(path) else {
            return;
        };
        let (name, address) = match item {
            Item::Link(link) => (link.title.clone(), link.url.clone()),
            Item::Folder(folder) => (folder.name.clone(), String::new()),
        };
        self.transfer = None;
        self.editing = Some(Editing {
            path: path.to_vec(),
            name,
            address,
            folder: path[..path.len() - 1].to_vec(),
            error: None,
        });
        // A result of a search is shown flat, so the form is where the row is.
        self.go_to(Stop::Name);
    }

    /// Opens the form of import or of export (rule BK13). Import is refused while the file of
    /// bookmarks cannot be read, because nothing would be kept; export is refused when there is
    /// nothing to export.
    fn start_transfer(&mut self, mode: Mode) {
        if self.transfer.as_ref().is_some_and(|open| open.mode == mode) {
            self.focus = Stop::File;
            return;
        }
        let refused = match mode {
            Mode::Import if !self.can_write() => Some(words::CANNOT_IMPORT),
            Mode::Export if self.bookmarks.is_empty() => Some(words::NOTHING_TO_EXPORT),
            _ => None,
        };
        if let Some(why) = refused {
            self.transfer = None;
            self.line = Some(why.to_owned());
            return;
        }
        let file = match mode {
            Mode::Import => String::new(),
            Mode::Export => super::transfer::default_export_path().display().to_string(),
        };
        self.editing = None;
        self.line = None;
        self.transfer = Some(Transfer {
            mode,
            file,
            error: None,
        });
        self.focus = Stop::File;
    }

    /// Leaves the form of import or of export, with the keyboard on the button that opened it.
    fn leave_transfer(&mut self) {
        if let Some(transfer) = self.transfer.take() {
            self.go_to(match transfer.mode {
                Mode::Import => Stop::Import,
                Mode::Export => Stop::Export,
            });
        }
    }

    /// Asks for the file to be read or written; [`super::transfer::run`] does it.
    fn submit_transfer(&mut self) {
        let Some(transfer) = &self.transfer else {
            return;
        };
        self.request = Some(match transfer.mode {
            Mode::Import => Request::Import(transfer.file.clone()),
            Mode::Export => Request::Export(transfer.file.clone()),
        });
    }

    /// The file could not be used: the form stays, with the reason (rule BK13).
    pub fn transfer_failed(&mut self, why: &str) {
        if let Some(transfer) = &mut self.transfer {
            transfer.error = Some(why.to_owned());
        }
    }

    /// A file was read: what is in it is put at the end of the top level in a folder of its
    /// own, which is never merged into what is kept, so that Delete and Undo take it back.
    pub fn imported(&mut self, folder: Item, links: usize, skipped: usize) {
        let name = folder.name().to_owned();
        self.bookmarks.items.push(folder);
        let path = vec![self.bookmarks.items.len() - 1];
        self.transfer = None;
        self.search.clear();
        self.removed = None;
        self.changed = true;
        self.line = Some(words::imported(links, &name, skipped));
        self.go_to(Stop::Edit(path));
    }

    /// The bookmarks were written to a file.
    pub fn exported(&mut self, place: &str) {
        self.transfer = None;
        self.line = Some(words::exported(self.bookmarks.count(), place));
        self.go_to(Stop::Export);
    }

    fn new_folder(&mut self) {
        let Some(path) = self
            .bookmarks
            .add_folder(&[], words::NEW_FOLDER_NAME, super::now())
        else {
            return;
        };
        self.search.clear();
        self.changed = true;
        self.removed = None;
        self.line = None;
        self.start_edit(&path);
    }

    fn delete(&mut self, path: &[usize]) {
        let Some(item) = self.bookmarks.get(path) else {
            return;
        };
        let name = item.name().to_owned();
        let with = matches!(item, Item::Folder(_)).then(|| item.links());
        let Some(removed) = self.bookmarks.remove(path) else {
            return;
        };
        self.removed = Some(removed);
        self.line = Some(words::deleted(&name, with));
        self.editing = None;
        self.changed = true;
        self.go_to(Stop::Undo);
    }

    fn undo(&mut self) {
        let Some(removed) = self.removed.take() else {
            return;
        };
        let path = self.bookmarks.restore(removed);
        self.line = None;
        self.changed = true;
        // With a search going, the item may not be among the results: the keyboard is then on
        // the search field.
        self.go_to(Stop::Edit(path));
    }

    /// The places the open form can put its item in: the top, and every folder that is not the
    /// item itself or inside it.
    fn folder_choices(&self, editing: &Editing) -> Vec<Path> {
        let mut choices: Vec<Path> = vec![Vec::new()];
        for (path, _) in self.bookmarks.folders() {
            if !path.starts_with(&editing.path) {
                choices.push(path);
            }
        }
        choices
    }

    /// The folder button of the form goes to the next place (rule BK6).
    fn next_folder(&mut self) {
        let Some(editing) = self.editing.clone() else {
            return;
        };
        let choices = self.folder_choices(&editing);
        let at = choices
            .iter()
            .position(|path| *path == editing.folder)
            .unwrap_or(0);
        if let Some(editing) = &mut self.editing {
            editing.folder = choices[(at + 1) % choices.len()].clone();
        }
    }

    /// What the folder button says: the names of the folders on the way to the chosen one, and
    /// its own.
    pub fn folder_names(&self, folder: &[usize]) -> Vec<String> {
        self.bookmarks.folder_path_names(folder)
    }

    /// Saves the form (rule BK6): the name, the address of a page, and the folder.
    fn save(&mut self) {
        let Some(editing) = self.editing.clone() else {
            return;
        };
        let name = editing.name.trim().to_owned();
        let refuse = |page: &mut Page, why: &str| {
            if let Some(open) = &mut page.editing {
                open.error = Some(why.to_owned());
            }
        };
        if name.is_empty() {
            refuse(self, words::NO_NAME);
            return;
        }
        let is_link = matches!(self.bookmarks.get(&editing.path), Some(Item::Link(_)));
        if is_link && !can_keep(&editing.address) {
            refuse(self, words::REFUSED);
            return;
        }
        match self.bookmarks.get_mut(&editing.path) {
            Some(Item::Link(link)) => {
                link.title = name;
                link.url = editing.address.trim().to_owned();
            },
            Some(Item::Folder(folder)) => folder.name = name,
            None => return,
        }
        let mut path = editing.path.clone();
        if editing.folder != path[..path.len() - 1] &&
            let Some(moved) = self.bookmarks.move_to(&path, &editing.folder)
        {
            path = moved;
        }
        self.editing = None;
        self.line = None;
        self.changed = true;
        self.go_to(Stop::Edit(path));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page() -> Page {
        let mut bookmarks = Bookmarks::default();
        bookmarks.add_link(&[], "The Rust Book", "https://doc.rust-lang.org/book/", 1);
        let folder = bookmarks.add_folder(&[], "Reading", 2).unwrap();
        bookmarks.add_link(&folder, "Example Domain", "https://example.org/", 3);
        Page::new(bookmarks, None)
    }

    fn type_into(page: &mut Page, text: &str) {
        for c in text.chars() {
            page.text(&c.to_string());
        }
    }

    fn tab_to(page: &mut Page, stop: Stop) {
        for _ in 0..40 {
            if page.focus == stop {
                return;
            }
            page.press(Key::Tab);
        }
        panic!("Tab never reached {stop:?}, it is on {:?}", page.focus);
    }

    #[test]
    fn a_page_is_kept_once_and_named_by_its_title_or_its_address() {
        let mut page = Page::new(Bookmarks::default(), None);
        assert_eq!(
            page.keep(Some("A page"), "https://a.test/x", 5),
            Kept::New(vec![0])
        );
        assert!(page.take_changed());
        assert_eq!(page.line.as_deref(), Some("Bookmark kept: A page"));
        assert_eq!(
            page.keep(Some("Other"), "https://a.test/x#part", 6),
            Kept::Already(vec![0])
        );
        assert!(!page.take_changed());
        assert_eq!(page.keep(None, "https://b.test/", 7), Kept::New(vec![1]));
        assert_eq!(
            page.bookmarks.get(&[1]).map(Item::name),
            Some("https://b.test/")
        );
        assert_eq!(page.keep(Some("x"), "about:blank", 8), Kept::Refused);
    }

    #[test]
    fn tab_goes_round_the_stops_and_the_name_of_a_page_opens_it() {
        let mut page = page();
        assert_eq!(page.focus, Stop::Search);
        let stops = page.stops();
        assert_eq!(stops[..2], [Stop::Search, Stop::NewFolder]);
        // A folder has no name to open; a page has.
        assert!(stops.contains(&Stop::Open(vec![0])));
        assert!(!stops.contains(&Stop::Open(vec![1])));
        assert!(stops.contains(&Stop::Open(vec![1, 0])));
        page.press(Key::ShiftTab);
        assert_eq!(page.focus, stops.last().cloned().unwrap());
        tab_to(&mut page, Stop::Open(vec![1, 0]));
        assert!(page.press(Key::Enter));
        assert_eq!(page.take_open().as_deref(), Some("https://example.org/"));
        assert_eq!(page.take_open(), None);
    }

    #[test]
    fn up_and_down_go_from_name_to_name() {
        let mut page = page();
        page.press(Key::Down);
        assert_eq!(page.focus, Stop::Open(vec![0]));
        page.press(Key::Down);
        assert_eq!(page.focus, Stop::Open(vec![1, 0]));
        page.press(Key::Down);
        assert_eq!(page.focus, Stop::Open(vec![1, 0]));
        page.press(Key::Up);
        page.press(Key::Up);
        assert_eq!(page.focus, Stop::Search);
    }

    #[test]
    fn typing_in_the_search_field_finds_pages_and_escape_clears_it() {
        let mut page = page();
        type_into(&mut page, "exam xyz");
        assert!(page.rows().is_empty());
        page.backspace();
        page.backspace();
        page.backspace();
        type_into(&mut page, "domain");
        assert_eq!(page.search, "exam domain");
        let rows = page.rows();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].path, vec![1, 0]);
        assert_eq!(rows[0].in_folders, ["Reading"]);
        assert!(page.press(Key::Escape));
        assert_eq!(page.search, "");
        // Escape with nothing to do is the window's.
        assert!(!page.press(Key::Escape));
    }

    #[test]
    fn editing_a_name_and_an_address_is_kept_and_a_bad_address_is_refused() {
        let mut page = page();
        page.click(Stop::Edit(vec![0]));
        assert_eq!(page.focus, Stop::Name);
        // Backspace takes whole characters.
        for _ in 0.."The Rust Book".chars().count() {
            page.backspace();
        }
        type_into(&mut page, "Rust, the book");
        page.press(Key::Tab);
        assert_eq!(page.focus, Stop::Address);
        for _ in 0..40 {
            page.backspace();
        }
        type_into(&mut page, "ftp://example.org/");
        page.press(Key::Enter);
        // The form stays, with the reason.
        assert_eq!(
            page.editing.as_ref().and_then(|e| e.error.as_deref()),
            Some(words::REFUSED)
        );
        for _ in 0..40 {
            page.backspace();
        }
        type_into(&mut page, "https://doc.rust-lang.org/book/ch01-00.html");
        assert_eq!(page.editing.as_ref().unwrap().error, None);
        page.press(Key::Enter);
        assert!(page.editing.is_none());
        assert_eq!(page.focus, Stop::Edit(vec![0]));
        assert!(page.take_changed());
        let Some(Item::Link(link)) = page.bookmarks.get(&[0]) else {
            panic!("a link");
        };
        assert_eq!(link.title, "Rust, the book");
        assert_eq!(link.url, "https://doc.rust-lang.org/book/ch01-00.html");
    }

    #[test]
    fn an_empty_name_is_refused_and_escape_leaves_the_form() {
        let mut page = page();
        page.click(Stop::Edit(vec![0]));
        for _ in 0..40 {
            page.backspace();
        }
        page.press(Key::Enter);
        assert_eq!(
            page.editing.as_ref().and_then(|e| e.error.as_deref()),
            Some(words::NO_NAME)
        );
        assert!(page.press(Key::Escape));
        assert!(page.editing.is_none());
        assert_eq!(page.focus, Stop::Edit(vec![0]));
        assert!(!page.take_changed());
        assert_eq!(
            page.bookmarks.get(&[0]).map(Item::name),
            Some("The Rust Book")
        );
    }

    #[test]
    fn the_folder_button_moves_a_page_and_never_a_folder_into_itself() {
        let mut page = page();
        page.click(Stop::Edit(vec![0]));
        tab_to(&mut page, Stop::Folder);
        // The top is where it is; the next place is "Reading".
        page.press(Key::Enter);
        assert_eq!(page.editing.as_ref().unwrap().folder, vec![1]);
        page.press(Key::Tab);
        assert_eq!(page.focus, Stop::Save);
        page.press(Key::Enter);
        assert_eq!(page.bookmarks.items.len(), 1);
        let Some(Item::Folder(folder)) = page.bookmarks.get(&[0]) else {
            panic!("the folder is first now");
        };
        assert_eq!(folder.items.len(), 2);
        assert_eq!(page.focus, Stop::Edit(vec![0, 1]));
        // The folder's own form offers the top only.
        page.click(Stop::Edit(vec![0]));
        tab_to(&mut page, Stop::Folder);
        page.press(Key::Enter);
        assert_eq!(page.editing.as_ref().unwrap().folder, Vec::<usize>::new());
    }

    #[test]
    fn delete_takes_it_away_at_once_and_undo_puts_it_back() {
        let mut page = page();
        page.click(Stop::Delete(vec![1, 0]));
        assert_eq!(page.bookmarks.count(), 1);
        assert_eq!(page.line.as_deref(), Some("Deleted: Example Domain"));
        assert_eq!(page.focus, Stop::Undo);
        assert!(page.take_changed());
        page.press(Key::Enter);
        assert_eq!(page.bookmarks.count(), 2);
        assert_eq!(page.line, None);
        assert_eq!(page.focus, Stop::Edit(vec![1, 0]));
        // A folder takes its pages with it, and says how many.
        page.click(Stop::Delete(vec![1]));
        assert_eq!(
            page.line.as_deref(),
            Some("Deleted: Reading and 1 bookmark")
        );
        assert_eq!(page.bookmarks.count(), 1);
        page.click(Stop::Undo);
        assert_eq!(page.bookmarks.count(), 2);
    }

    #[test]
    fn a_new_folder_opens_its_form_and_leaving_the_page_forgets_the_line() {
        let mut page = page();
        page.click(Stop::NewFolder);
        assert_eq!(page.focus, Stop::Name);
        assert_eq!(page.bookmarks.items.len(), 3);
        for _ in 0..20 {
            page.backspace();
        }
        type_into(&mut page, "Later");
        page.press(Key::Enter);
        assert_eq!(page.bookmarks.get(&[2]).map(Item::name), Some("Later"));
        page.click(Stop::Delete(vec![2]));
        assert!(page.removed.is_some());
        page.open(OpenAt::Top);
        assert!(page.removed.is_none() && page.line.is_none());
        assert_eq!(page.focus, Stop::Search);
        // Opened from the star: the form of that bookmark is open (rule BK3).
        page.open(OpenAt::Edit(vec![0]));
        assert_eq!(page.focus, Stop::Name);
        assert_eq!(page.editing.as_ref().unwrap().name, "The Rust Book");
    }

    #[test]
    fn a_page_that_could_not_be_read_is_not_written() {
        let page = Page::new(Bookmarks::default(), Some("it is damaged".to_owned()));
        assert!(!page.can_write());
    }
}
