// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The accessibility tree of the window, built from plain data.
//!
//! Iced tells the system nothing about what is in its window, so a screen reader finds a window
//! with a title bar and nothing else. Here the window describes itself: [`State`] holds what the
//! window shows, [`Layout`] holds where each part is, and [`build`] makes from the two the tree
//! that AccessKit hands to the system (`bridge.rs` is the join). Names and roles are not read
//! from Iced, which has none. They come from the same places the window draws its words from:
//! [`Command::label`] for the buttons, [`strings`] for the rest, and the roles of
//! [`strings::CONTROLS`].
//!
//! Nothing here knows about Iced or about Windows, so the tests need neither, and the tree is
//! checked with AccessKit's own reader, the library every adapter reads a tree with.
//! `docs/design/accessibility-route.md`, section 5.3, calls this piece 2.
//!
//! The address field is a text field to a screen reader (piece 4): its value is the address, its
//! text is in runs the reader can walk by character and by word, and it reports where its caret
//! is and what is selected ([`State::caret`]). A reader can also put the caret somewhere and set
//! the whole value, and says so by the actions `SetTextSelection` and `SetValue`. What Iced's text
//! field keeps to itself is read out of it by `watch.rs`; how a character is counted is
//! `field.rs`.
//!
//! What is *not* here yet, because it is another piece of work (issues of their own):
//!
//! * where each character of the address is on screen (a magnifier that follows the caret
//!   needs it; Iced does not say, see `docs/shell.md`).
//!
//! The page (piece 5, issue #119) is here. [`PAGE`] is a group named "Page". Once an assistive
//! tool has asked for the tree, and the engine has been told to build the page's own tree
//! (`State::page_tree`), the node [`PAGE_GRAFT`] below it is where that tree hangs: it is
//! *grafted* there, in AccessKit's word, and an assistive tool finds the page's headings and
//! links inside the window's own tree. Until then the group has nothing in it. `page_tree.rs`
//! reads the joined trees.
//!
//! Keyboard focus is piece 3 and is here: the tree says which control has the keyboard (the one of
//! [`State::focus`], found by [`node_of`]), and every control that can take it says so, by the
//! action `Focus`. `focus.rs` moves the keyboard; this file only reports it.

use std::collections::HashMap;

use accesskit::{
    Action, Affine, Live, Node, NodeId, Rect, Role, TextPosition, TextSelection, Toggled, TreeId,
    TreeInfo, TreeUpdate,
};

use crate::bookmarks::describe::{Item as BookmarkItem, Kind as BookmarkKind};
use crate::commands::Command;
use crate::download_page::{Bar as DownloadBar, Screen as DownloadScreen, Stop as DownloadStop};
use crate::field::{self, Caret};
use crate::find::Facts as FindFacts;
use crate::focus::{Focus, QuestionStop};
use crate::history::describe::Item as HistoryItem;
use crate::notice::{Row as LineRow, Screen};
use crate::notification::Shown as NotificationCard;
use crate::panel::{Control, Panel, Row, View};
use crate::permission::{Answer, Question};
use crate::report_page::{Screen as ReportScreen, Stop as ReportStop};
use crate::settings::describe::{Item as SettingsItem, Kind as SettingsKind};
use crate::site_button::Button;
use crate::strings::{
    self, Control as Kind, broken as strings_broken, downloads as strings_downloads,
    find as strings_find, permission as strings_permission,
};
use crate::zoom::Indicator as ZoomIndicator;

/// The window itself: the root of the tree.
pub const WINDOW: NodeId = NodeId(1);
pub const TAB_LIST: NodeId = NodeId(2);
pub const TOOLBAR: NodeId = NodeId(3);
pub const BACK: NodeId = NodeId(10);
pub const FORWARD: NodeId = NodeId(11);
pub const RELOAD: NodeId = NodeId(12);
pub const ADDRESS: NodeId = NodeId(13);
/// The site button, at the left end of the address field (`docs/design/ux/site-button.md`, rule
/// SB1): its name, its description and whether its panel is open are all that is said of it. The
/// words "Not secure" and the number beside its shape are part of it (rule SA3), not nodes.
pub const SITE_BUTTON: NodeId = NodeId(14);
/// The button at the end of the row of tabs, which opens a tab: a child of the list of tabs.
pub const NEW_TAB: NodeId = NodeId(15);
/// The find bar (`docs/design/ux/find-and-zoom.md`, rule FP3): a group between the toolbar and the
/// page that holds its field, the count and three buttons; and the zoom indicator, a button
/// inside the address field (rule PZ5).
pub const FIND_BAR: NodeId = NodeId(20);
pub const FIND_FIELD: NodeId = NodeId(21);
const FIND_COUNT: NodeId = NodeId(22);
const FIND_COUNT_TEXT: NodeId = NodeId(23);
pub const FIND_PREVIOUS: NodeId = NodeId(24);
pub const FIND_NEXT: NodeId = NodeId(25);
pub const FIND_CLOSE: NodeId = NodeId(26);
pub const ZOOM: NodeId = NodeId(27);
/// The area of the window where the page is: a group named "Page". The page's own tree hangs
/// below it, at [`PAGE_GRAFT`], when there is one.
pub const PAGE: NodeId = NodeId(30);
/// Holds the graft. It is hidden while the window shows one of its own pages instead of a page
/// of the web, so that the engine's blank page behind it is not offered to anyone.
pub const PAGE_HOLDER: NodeId = NodeId(31);
/// The node that the engine's tree of the page is grafted onto (`State::page_tree`). It has no
/// children of its own: AccessKit puts the page's root in its place.
pub const PAGE_GRAFT: NodeId = NodeId(32);
pub const STATUS: NodeId = NodeId(40);
pub const STATUS_TEXT: NodeId = NodeId(41);
/// The line under the toolbar (`notice.rs`): a status that holds its sentence, its buttons and,
/// after "Copy the address" was pressed, "Copied." (rule NA3 of `docs/design/ux/broken-site.md`).
pub const LINE: NodeId = NodeId(60);
pub const LINE_TEXT: NodeId = NodeId(61);
pub const LINE_COPIED: NodeId = NodeId(62);
/// The page of ours for a failed load, a certificate warning or the page that asks: a document
/// named by its heading (rules NA2 and NA5).
pub const OURS: NodeId = NodeId(70);
/// The buttons of the line, `LINE_BUTTON + the number of the button`.
const LINE_BUTTON: u64 = 100_000;
/// The buttons of the page of ours, `OURS_BUTTON + the number of the button`.
const OURS_BUTTON: u64 = 200_000;
/// The sentences of the page of ours and what stands under its buttons, in the order they are
/// drawn: `OURS_TEXT + the number of the text`.
const OURS_TEXT: u64 = 300_000;
/// The report page (`report_page.rs`): a document named by its heading. Its stops (the group of
/// choices, the field, the ticks, the report's text and the buttons) have the nodes of
/// [`ours_button_node`], by their number, since the keyboard goes through the stops of a page of
/// the window's own in the same way (`Focus::Stop`).
pub const REPORT: NodeId = NodeId(80);
/// The group of choices "What goes wrong?" and the group of ticks "Add to the report" are the
/// stops' own nodes; the choices are nodes of their own, `REPORT_RADIO + the number of the choice`.
const REPORT_RADIO: u64 = 600_000;
/// The sentences of the report page, `REPORT_TEXT + the number of the sentence`.
const REPORT_TEXT: u64 = 700_000;
/// The group that holds the ticks, "Add to the report".
const REPORT_ADD: NodeId = NodeId(81);
/// "Copied. Nothing was sent.", a status.
const REPORT_COPIED: NodeId = NodeId(82);
const REPORT_COPIED_TEXT: NodeId = NodeId(83);
/// The panel of the site button, and the heading in it that has the keyboard when it opens (rules
/// SA4 and SK1).
pub const PANEL: NodeId = NodeId(50);
pub const PANEL_HEADING: NodeId = NodeId(51);
/// The question that a site's request brings up (`docs/design/ux/permission-prompts.md`, section
/// 12): a dialog named by its label, that is not modal; the alert that says it opened without
/// moving the keyboard (rule PS1); the sentence, where the keyboard lands (rule PK3); and the label
/// after a blocked request, a button beside the site button (rule PS6).
pub const QUESTION: NodeId = NodeId(90);
pub const QUESTION_ALERT: NodeId = NodeId(91);
pub const QUESTION_SENTENCE: NodeId = NodeId(92);
pub const BLOCKED: NodeId = NodeId(93);
/// The card that shows a notification a page was allowed to show (`notification.rs`): a dialog
/// named by its first line, the alert that says it appeared, the title, the text, the count of
/// those waiting, and the button that closes it.
pub const NOTIFICATION: NodeId = NodeId(94);
const NOTIFICATION_ALERT: NodeId = NodeId(95);
const NOTIFICATION_TITLE: NodeId = NodeId(96);
const NOTIFICATION_BODY: NodeId = NodeId(97);
const NOTIFICATION_WAITING: NodeId = NodeId(98);
pub const NOTIFICATION_CLOSE: NodeId = NodeId(99);
/// The downloads button, after the address field (rule DL5 of `docs/design/ux/downloads.md`), and
/// what hangs from it. The panel is a dialog with a list of rows, "Show all downloads" and "Clear
/// the list"; the page `about:downloads` is a document with the same list. The rows of each are
/// numbered from their own base, and the buttons of the panel are `DOWNLOAD_PANEL_STOP + the
/// number of the stop`; the buttons of the page are the nodes of [`ours_button_node`], since the
/// keyboard goes through the stops of a page of the window's own in the same way (`Focus::Stop`).
pub const DOWNLOADS_BUTTON: NodeId = NodeId(18);
pub const DOWNLOADS_PANEL: NodeId = NodeId(84);
const DOWNLOADS_PANEL_LIST: NodeId = NodeId(85);
pub const DOWNLOADS_PAGE: NodeId = NodeId(86);
const DOWNLOADS_PAGE_LIST: NodeId = NodeId(87);
const DOWNLOADS_PANEL_EMPTY: NodeId = NodeId(88);
const DOWNLOADS_PAGE_EMPTY: NodeId = NodeId(89);
const DOWNLOAD_PANEL_ROW: u64 = 800_000;
const DOWNLOAD_PANEL_TEXT: u64 = 810_000;
const DOWNLOAD_PANEL_STOP: u64 = 820_000;
const DOWNLOAD_PAGE_ROW: u64 = 830_000;
const DOWNLOAD_PAGE_TEXT: u64 = 840_000;
/// The three answers, `QUESTION_ANSWER + the number of the answer`, and the lines under the
/// sentence, `QUESTION_TEXT + the number of the line`.
const QUESTION_ANSWER: u64 = 400_000;
const QUESTION_TEXT: u64 = 410_000;
/// The nodes of the panel's controls: one for each [`Control`], so that a request from an
/// assistive tool names the control whatever the panel shows now.
const PANEL_CONTROL: u64 = 3000;
/// The rows of the list behind "Show" are the controls `Site(index)`, from this one on.
const PANEL_SITE: u64 = 3100;
/// The other nodes of the panel (its text, its groups, the addresses of the list) are numbered
/// from this one, in the order they are drawn.
const PANEL_OTHER: u64 = 5000;
/// The items of the settings page are the nodes from this one on: `SETTINGS_FIRST + the place of
/// the item in the list that `settings/describe.rs` makes`.
pub const SETTINGS_FIRST: u64 = 20_000;
/// The items of the bookmarks page are the nodes from this one on: `BOOKMARKS_FIRST + the place
/// of the item in the list that `bookmarks/describe.rs` makes`.
pub const BOOKMARKS_FIRST: u64 = 50_000;
/// The items of the history page are the nodes from this one on: `HISTORY_FIRST + the place of
/// the item in the list that `history/describe.rs` makes`.
pub const HISTORY_FIRST: u64 = 900_000;
/// The rows of the address field's suggestions: `SUGGESTION_FIRST + the number of the row`.
pub const SUGGESTION_FIRST: u64 = 60_000;
/// The star in the address field (`docs/design/ux/bookmarks.md`, rule BK1), and the list of
/// suggestions under it (rule BK11).
pub const STAR: NodeId = NodeId(16);
pub const SUGGESTIONS: NodeId = NodeId(17);
/// The tabs are the nodes from this one on: `TAB_FIRST + the number of the tab`.
pub const TAB_FIRST: u64 = 100;
/// The text of the address field is in nodes of its own, from this one on: one for every
/// [`RUN`] characters.
pub const ADDRESS_TEXT: u64 = 1000;
/// AccessKit numbers the words of a run of text with one byte, so a run holds at most 255
/// characters. An address can be longer; it is cut into runs of this many.
pub const RUN: usize = 200;

/// The node of the control that has the keyboard. A button that has none (which `focus.rs` never
/// gives the keyboard to) falls back to the window.
pub fn node_of(focus: Focus) -> NodeId {
    match focus {
        Focus::Tab(index) => NodeId(TAB_FIRST + index as u64),
        Focus::Button(command) => button_node(command).unwrap_or(WINDOW),
        Focus::Site => SITE_BUTTON,
        Focus::Address => ADDRESS,
        Focus::Star => STAR,
        Focus::Find => FIND_FIELD,
        Focus::Page | Focus::Stop(_) => PAGE,
        Focus::Line(index) => line_button_node(index),
        Focus::Heading => PANEL_HEADING,
        Focus::Panel(control) => control_node(control),
        Focus::Blocked => BLOCKED,
        Focus::Notification => NOTIFICATION_CLOSE,
        Focus::Downloads => DOWNLOADS_BUTTON,
        Focus::Download(index) => download_panel_stop_node(index),
        Focus::Question(QuestionStop::Sentence) => QUESTION_SENTENCE,
        Focus::Question(QuestionStop::Answer(answer)) => answer_node(answer),
    }
}

/// The node of one of the three answers of the question.
pub fn answer_node(answer: Answer) -> NodeId {
    let index = Answer::ALL
        .iter()
        .position(|candidate| *candidate == answer)
        .unwrap_or(0);
    NodeId(QUESTION_ANSWER + index as u64)
}

/// The answer that a node stands for, if it is one of the three.
pub fn answer_of(node: NodeId) -> Option<Answer> {
    let index = usize::try_from(node.0.checked_sub(QUESTION_ANSWER)?).ok()?;
    Answer::ALL.get(index).copied()
}

/// The node of the button of the line with this number.
pub fn line_button_node(index: usize) -> NodeId {
    NodeId(LINE_BUTTON + index as u64)
}

/// The node of the button of the page of ours with this number.
pub fn ours_button_node(index: usize) -> NodeId {
    NodeId(OURS_BUTTON + index as u64)
}

/// The node of the stop with this number of the open downloads panel.
pub fn download_panel_stop_node(index: usize) -> NodeId {
    NodeId(DOWNLOAD_PANEL_STOP + index as u64)
}

/// The number of the stop of the downloads panel that a node stands for, if it is one.
pub fn download_panel_stop_of(node: NodeId) -> Option<usize> {
    let index = node.0.checked_sub(DOWNLOAD_PANEL_STOP)?;
    (index < DOWNLOAD_PAGE_ROW - DOWNLOAD_PANEL_STOP)
        .then(|| usize::try_from(index).ok())
        .flatten()
}

/// The number of the button of the line that a node stands for, if it is one.
pub fn line_button_of(node: NodeId) -> Option<usize> {
    let index = node.0.checked_sub(LINE_BUTTON)?;
    (index < OURS_BUTTON - LINE_BUTTON)
        .then(|| usize::try_from(index).ok())
        .flatten()
}

/// The number of the button of the page of ours that a node stands for, if it is one.
pub fn ours_button_of(node: NodeId) -> Option<usize> {
    let index = node.0.checked_sub(OURS_BUTTON)?;
    (index < OURS_TEXT - OURS_BUTTON)
        .then(|| usize::try_from(index).ok())
        .flatten()
}

/// The number of the choice of the report page that a node stands for, if it is one.
pub fn report_radio_of(node: NodeId) -> Option<usize> {
    let index = node.0.checked_sub(REPORT_RADIO)?;
    (index < REPORT_TEXT - REPORT_RADIO)
        .then(|| usize::try_from(index).ok())
        .flatten()
}

/// The node of a control of the panel.
pub fn control_node(control: Control) -> NodeId {
    NodeId(match control {
        Control::Switch => PANEL_CONTROL,
        Control::Show => PANEL_CONTROL + 1,
        Control::Reload => PANEL_CONTROL + 2,
        Control::StepOne => PANEL_CONTROL + 3,
        Control::StepTwo => PANEL_CONTROL + 7,
        Control::Back => PANEL_CONTROL + 4,
        Control::CopyList => PANEL_CONTROL + 5,
        Control::UpdateList => PANEL_CONTROL + 6,
        Control::Site(index) => PANEL_SITE + index as u64,
        // The rows of what the site may do (rules PL3 and PL4), one pair for each kind.
        Control::Remove(kind) => PANEL_CONTROL + 10 + kind_number(kind),
        Control::Ask(kind) => PANEL_CONTROL + 20 + kind_number(kind),
        Control::ChoosePlace => PANEL_CONTROL + 8,
    })
}

/// The place of a kind in the order of the panel's rows.
fn kind_number(kind: crate::permission::Kind) -> u64 {
    crate::permission::Kind::ALL
        .iter()
        .position(|candidate| *candidate == kind)
        .unwrap_or(0) as u64
}

/// The kind with this place, if there is one.
fn kind_at(number: u64) -> Option<crate::permission::Kind> {
    crate::permission::Kind::ALL
        .get(usize::try_from(number).ok()?)
        .copied()
}

/// The control of the panel that a node stands for, if it is one.
pub fn control_of(node: NodeId) -> Option<Control> {
    let id = node.0;
    if (PANEL_SITE..PANEL_OTHER).contains(&id) {
        return Some(Control::Site(usize::try_from(id - PANEL_SITE).ok()?));
    }
    match id.checked_sub(PANEL_CONTROL)? {
        0 => Some(Control::Switch),
        1 => Some(Control::Show),
        2 => Some(Control::Reload),
        3 => Some(Control::StepOne),
        7 => Some(Control::StepTwo),
        8 => Some(Control::ChoosePlace),
        4 => Some(Control::Back),
        5 => Some(Control::CopyList),
        6 => Some(Control::UpdateList),
        number @ 10..=19 => kind_at(number - 10).map(Control::Remove),
        number @ 20..=29 => kind_at(number - 20).map(Control::Ask),
        _ => None,
    }
}

/// The control that a node stands for, if the node is one that can take the keyboard. An
/// assistive tool that asks for the keyboard to be put on a node (the action `Focus`) is
/// answered with this.
pub fn focus_of(node: NodeId, tabs: usize) -> Option<Focus> {
    if node == ADDRESS {
        return Some(Focus::Address);
    }
    if node == SITE_BUTTON {
        return Some(Focus::Site);
    }
    if node == STAR {
        return Some(Focus::Star);
    }
    if node == FIND_FIELD {
        return Some(Focus::Find);
    }
    if node == PAGE {
        return Some(Focus::Page);
    }
    if node == PANEL_HEADING {
        return Some(Focus::Heading);
    }
    if node == BLOCKED {
        return Some(Focus::Blocked);
    }
    if node == NOTIFICATION_CLOSE {
        return Some(Focus::Notification);
    }
    if node == DOWNLOADS_BUTTON {
        return Some(Focus::Downloads);
    }
    if let Some(index) = download_panel_stop_of(node) {
        return Some(Focus::Download(index));
    }
    if node == QUESTION_SENTENCE {
        return Some(Focus::Question(QuestionStop::Sentence));
    }
    if let Some(answer) = answer_of(node) {
        return Some(Focus::Question(QuestionStop::Answer(answer)));
    }
    if let Some(control) = control_of(node) {
        return Some(Focus::Panel(control));
    }
    if let Some(index) = line_button_of(node) {
        return Some(Focus::Line(index));
    }
    // A choice of the report page: the keyboard goes to the group, which is the first stop.
    if report_radio_of(node).is_some() {
        return Some(Focus::Stop(0));
    }
    if let Some(index) = ours_button_of(node) {
        return Some(Focus::Stop(index));
    }
    if let Some(command) = command_of(node) {
        return Some(Focus::Button(command));
    }
    node.0
        .checked_sub(TAB_FIRST)
        .and_then(|index| usize::try_from(index).ok())
        .filter(|index| *index < tabs && node.0 < ADDRESS_TEXT)
        .map(Focus::Tab)
}

/// The buttons of the toolbar, in the order they are drawn. Each is sent by one [`Command`].
pub const BUTTONS: [Command; 3] = [Command::Back, Command::Forward, Command::Reload];

/// The node of the button that sends a command. A command with no button of its own (it is a
/// key, or the address field's, or the site button's, which has a node of its own) has none. The
/// match is complete on purpose: a command that is added must be given a place here, or the
/// program does not compile.
pub fn button_node(command: Command) -> Option<NodeId> {
    match command {
        Command::Back => Some(BACK),
        Command::Forward => Some(FORWARD),
        Command::Reload => Some(RELOAD),
        Command::NewTab => Some(NEW_TAB),
        Command::FindPrevious => Some(FIND_PREVIOUS),
        Command::FindNext => Some(FIND_NEXT),
        Command::FindClose => Some(FIND_CLOSE),
        Command::ZoomReset => Some(ZOOM),
        Command::GoToAddress |
        Command::FocusAddress |
        Command::Cancel |
        Command::NextControl |
        Command::PreviousControl |
        Command::SwitchPane |
        Command::PressFocused |
        Command::ShowSiteInformation |
        Command::ToggleBlocking |
        Command::OpenSettings |
        Command::BookmarkPage |
        Command::ShowBookmarks |
        Command::ShowHistory |
        Command::ClearBrowsingData |
        Command::CloseTab |
        Command::NextTab |
        Command::PreviousTab |
        Command::ReopenTab |
        Command::MoveTabLeft |
        Command::MoveTabRight |
        Command::GoToTab(_) |
        Command::OpenDownloads |
        Command::GoToLastTab |
        Command::Find |
        Command::ZoomIn |
        Command::ZoomOut => None,
    }
}

/// The command that a button's node sends, if the node is a button.
pub fn command_of(node: NodeId) -> Option<Command> {
    BUTTONS
        .into_iter()
        .chain([
            Command::NewTab,
            Command::FindPrevious,
            Command::FindNext,
            Command::FindClose,
            Command::ZoomReset,
        ])
        .find(|command| button_node(*command) == Some(node))
}

/// A part of the window whose place on screen the tree reports.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Part {
    /// The tab with this number.
    Tab(usize),
    Toolbar,
    /// A button of the toolbar.
    Button(Command),
    /// The site button, the number and the words beside its shape included.
    Site,
    Address,
    Page,
    /// The panel over the page's corner. It is there only while it has something to say.
    Status,
    /// The panel of the site button, its heading, and a control of it.
    Panel,
    PanelHeading,
    PanelControl(Control),
    /// The item with this number of the settings page's list. Only the items that are drawn as
    /// widgets have a place of their own.
    Settings(usize),
    /// The star in the address field.
    Star,
    /// The find bar, its field, and one of its buttons; the zoom indicator in the address field.
    Find,
    FindField,
    FindButton(Command),
    Zoom,
    /// The item with this number of the bookmarks page's list, as for the settings page.
    Bookmarks(usize),
    /// The item with this number of the history page's list, as for the bookmarks page.
    History(usize),
    /// The list of suggestions under the address field, and its row with this number.
    Suggestions,
    Suggestion(usize),
    /// The line under the toolbar, and its button with this number.
    Line,
    LineButton(usize),
    /// The question that a site's request brought up, its sentence and one of its answers, and
    /// the label that stands beside the site button while it is open or after a blocked request.
    Question,
    QuestionSentence,
    QuestionAnswer(Answer),
    Blocked,
    /// The card that shows a notification, and its button that closes it.
    Notification,
    NotificationClose,
    /// The downloads button, and its panel with one of its buttons by its number among the
    /// panel's stops; the page of downloads with one of its buttons by its number among the
    /// page's stops.
    Downloads,
    DownloadsPanel,
    DownloadsPanelStop(usize),
    DownloadsPage,
    DownloadsPageStop(usize),
    /// The page of ours for a failed load, and its button with this number.
    Ours,
    OursButton(usize),
}

/// Where the parts are, in Iced's logical pixels from the top left of the window's content.
#[derive(Clone, Debug, PartialEq)]
pub struct Layout {
    /// Physical pixels to a logical one.
    pub scale: f64,
    pub parts: HashMap<Part, Rect>,
}

impl Default for Layout {
    fn default() -> Self {
        Layout {
            scale: 1.0,
            parts: HashMap::new(),
        }
    }
}

/// The tree of the page that the engine builds for an assistive tool, as far as the window's own
/// tree is concerned (issue #119).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct PageTree {
    /// The id the engine gave the page's tree: the window's tree hangs it from [`PAGE_GRAFT`].
    pub id: TreeId,
    /// Whether the engine has sent the first tree of the page. The keyboard cannot be put on
    /// the graft before: AccessKit stops the program when it is asked for a focus that is not
    /// there.
    pub sent: bool,
    /// Whether a page of the web is what the window shows, and not one of its own pages.
    pub shown: bool,
}

/// The settings page, when a tab shows it: the list of what it holds, and the item that has the
/// keyboard (`settings/describe.rs`). The tree of the page is made from this list, as the page
/// is drawn from it (rules ED1 to ED6 of the specification).
#[derive(Clone, Debug, PartialEq)]
pub struct SettingsTree {
    pub items: Vec<SettingsItem>,
    pub keyboard: Option<usize>,
}

/// The node of an item of the settings page.
pub fn settings_node(index: usize) -> NodeId {
    NodeId(SETTINGS_FIRST + index as u64)
}

/// The item of the settings page that a node stands for, if it is one.
pub fn settings_item_of(node: NodeId) -> Option<usize> {
    node.0
        .checked_sub(SETTINGS_FIRST)
        .and_then(|index| usize::try_from(index).ok())
}

/// The bookmarks page, when a tab shows it: the list of what it holds, and the item that has the
/// keyboard (`bookmarks/describe.rs`), as for the settings page.
#[derive(Clone, Debug, PartialEq)]
pub struct BookmarksTree {
    pub items: Vec<BookmarkItem>,
    pub keyboard: Option<usize>,
}

/// The node of an item of the bookmarks page.
pub fn bookmarks_node(index: usize) -> NodeId {
    NodeId(BOOKMARKS_FIRST + index as u64)
}

/// The item of the bookmarks page that a node stands for, if it is one.
pub fn bookmarks_item_of(node: NodeId) -> Option<usize> {
    node.0
        .checked_sub(BOOKMARKS_FIRST)
        .filter(|index| *index < SUGGESTION_FIRST - BOOKMARKS_FIRST)
        .and_then(|index| usize::try_from(index).ok())
}

/// The node of a row of the suggestions.
pub fn suggestion_node(index: usize) -> NodeId {
    NodeId(SUGGESTION_FIRST + index as u64)
}

/// The history page, when a tab shows it: the list of what it holds, and the item that has the
/// keyboard (`history/describe.rs`), as for the bookmarks page.
#[derive(Clone, Debug, PartialEq)]
pub struct HistoryTree {
    pub items: Vec<HistoryItem>,
    pub keyboard: Option<usize>,
}

/// The node of an item of the history page.
pub fn history_node(index: usize) -> NodeId {
    NodeId(HISTORY_FIRST + index as u64)
}

/// The item of the history page that a node stands for, if it is one.
pub fn history_item_of(node: NodeId) -> Option<usize> {
    node.0
        .checked_sub(HISTORY_FIRST)
        .filter(|index| *index < 10_000)
        .and_then(|index| usize::try_from(index).ok())
}

/// The row of the suggestions that a node stands for, if it is one.
pub fn suggestion_of(node: NodeId) -> Option<usize> {
    node.0
        .checked_sub(SUGGESTION_FIRST)
        .filter(|index| *index < 1000)
        .and_then(|index| usize::try_from(index).ok())
}

/// The star of the address field: whether it can be pressed (the page is of a kind that is kept)
/// and whether the page is kept (rule BK1).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Star {
    pub available: bool,
    pub kept: bool,
}

impl Star {
    /// The name of the star: it changes with the page being kept, and never with its being
    /// available (rule BK1); what it cannot do is in its description.
    pub fn name(self) -> &'static str {
        if self.kept {
            strings::bookmarks::STAR_EDIT
        } else {
            strings::bookmarks::STAR_ADD
        }
    }
}

/// The suggestions under the address field while they are open (rule BK11): the name of each
/// row, and the one that is highlighted.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SuggestionList {
    pub rows: Vec<String>,
    pub highlighted: Option<usize>,
}

/// What the window shows, as far as the tree is concerned.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    /// The star in the address field.
    pub star: Star,
    /// The find bar, while it is open (`docs/design/ux/find-and-zoom.md`, rule FP3).
    pub find: Option<FindFacts>,
    /// The zoom indicator in the address field, while the page is not at the default (rule PZ5).
    pub zoom: Option<ZoomIndicator>,
    /// The suggestions under the address field, while they are open.
    pub suggestions: Option<SuggestionList>,
    /// The bookmarks page, while a tab shows it.
    pub bookmarks: Option<BookmarksTree>,
    /// The history page, while a tab shows it.
    pub history: Option<HistoryTree>,
    /// The title of the window.
    pub title: String,
    /// The label of each tab, and the number of the active one.
    pub tabs: Vec<String>,
    pub active_tab: usize,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    /// Whether there is an engine to reload with.
    pub can_reload: bool,
    pub address: String,
    /// Where the caret of the address field is, and what is selected. `None` until the window
    /// has asked its field. It is a count of characters as `field.rs` counts them, and is kept
    /// inside the address when the tree is made.
    pub caret: Option<Caret>,
    /// What the site button shows and says: its shape, the number and the words beside it, and
    /// its description.
    pub site: Button,
    /// The panel of the site button, while it is open.
    pub panel: Option<Panel>,
    /// What the panel over the page says, if it is shown.
    pub status: Option<String>,
    /// The line under the toolbar, if one is shown (`notice.rs`).
    pub line: Option<LineRow>,
    /// The page of ours that stands in the place of the engine's page for a load that failed, if
    /// one is shown (`notice.rs`). Its buttons are the stops of the page.
    pub ours: Option<Screen>,
    /// The report page, if the tab shows it (`report_page.rs`). Its stops are the stops of the
    /// page.
    pub report: Option<ReportScreen>,
    /// How many stops the page has when it is one of the window's own pages (`start_page.rs`):
    /// the keyboard goes through them where it goes through the page. None on a page of the web.
    pub page_stops: usize,
    /// The control that has the keyboard. It is always one that the window has: see
    /// [`Focus::settled`].
    pub focus: Focus,
    /// The page's own tree, once an assistive tool has asked for it. `None` for as long as none
    /// has: the engine builds nothing for nobody.
    pub page_tree: Option<PageTree>,
    /// The settings page, while a tab shows it.
    pub settings: Option<SettingsTree>,
    /// The question that a site's request brought up, while it is open and its tab is shown
    /// (`permission/question.rs`).
    pub question: Option<Question>,
    /// The label that stands beside the site button after a blocked request that followed a
    /// click or key press: "Location blocked" (rule PA6), or, for a page that was told that no
    /// place is chosen, "No place chosen" (rule LQ3 of `docs/design/location.md`), which opens
    /// Settings. Not while a question is open.
    pub blocked: Option<String>,
    /// The notification that a page was allowed to show, while one is shown
    /// (`notification.rs`).
    pub notification: Option<NotificationCard>,
    /// The downloads button, once the window has had a download, and its panel while it is open
    /// (`download_page.rs`).
    pub downloads: Option<DownloadBar>,
    /// The page of downloads, while the tab shows it. Its stops are the stops of the page.
    pub downloads_page: Option<DownloadScreen>,
}

impl State {
    /// Whether the button of a command can be pressed now.
    pub fn enabled(&self, command: Command) -> bool {
        match command {
            Command::Back => self.can_go_back,
            Command::Forward => self.can_go_forward,
            Command::Reload => self.can_reload,
            Command::NewTab => true,
            Command::GoToAddress |
            Command::FocusAddress |
            Command::Cancel |
            Command::NextControl |
            Command::PreviousControl |
            Command::SwitchPane |
            Command::PressFocused |
            Command::ShowSiteInformation |
            Command::ToggleBlocking |
            Command::OpenSettings |
            Command::BookmarkPage |
            Command::ShowBookmarks |
            Command::ShowHistory |
            Command::ClearBrowsingData |
            Command::CloseTab |
            Command::NextTab |
            Command::PreviousTab |
            Command::ReopenTab |
            Command::MoveTabLeft |
            Command::MoveTabRight |
            Command::GoToTab(_) |
            Command::OpenDownloads |
            Command::GoToLastTab |
            Command::Find |
            Command::ZoomIn |
            Command::ZoomOut => false,
            // The buttons of the find bar are there while it is open: the two that step have
            // something to step through when there is text in the field.
            Command::FindNext | Command::FindPrevious => self
                .find
                .as_ref()
                .is_some_and(|find| !find.query.is_empty()),
            Command::FindClose => self.find.is_some(),
            Command::ZoomReset => self.zoom.is_some(),
        }
    }
}

/// The accessibility role that AccessKit has for a role of the window's own table.
pub fn role_of(role: strings::Role) -> Role {
    match role {
        strings::Role::Button => Role::Button,
        strings::Role::TextField => Role::TextInput,
        strings::Role::Tab => Role::Tab,
        strings::Role::Status => Role::Status,
        strings::Role::Group => Role::Group,
    }
}

/// The role that a control of the table has, looked up by its name.
fn role_named(name: &str) -> Role {
    strings::CONTROLS
        .iter()
        .find(|control: &&Kind| control.name == name)
        .map_or(Role::GenericContainer, |control| role_of(control.role))
}

/// The tree of the window.
///
/// The window's tree is the only one so far. When the page is joined on (piece 5) there will be
/// more of them, which must follow this one; that is why the join takes a list of updates, with
/// the window's first.
pub fn build(state: &State, layout: &Layout) -> TreeUpdate {
    let mut window = Node::new(Role::Window);
    window.set_label(state.title.clone());
    // Everything below is in Iced's logical pixels; the window is in physical ones.
    if layout.scale != 1.0 {
        window.set_transform(Affine::scale(layout.scale));
    }
    let mut window_children = vec![TAB_LIST, TOOLBAR];
    if state.suggestions.is_some() {
        window_children.push(SUGGESTIONS);
    }
    // The line stands between the toolbar and the page, and the page of ours is the page's
    // neighbour, where the engine's page is hidden (rule NA2 of the broken-site specification).
    if state.line.is_some() {
        window_children.push(LINE);
    }
    // The find bar is the next row, between the line and the page (rule FP2).
    if state.find.is_some() {
        window_children.push(FIND_BAR);
    }
    window_children.push(PAGE);
    if state.ours.is_some() {
        window_children.push(OURS);
    }
    if state.report.is_some() {
        window_children.push(REPORT);
    }
    if state.downloads_page.is_some() {
        window_children.push(DOWNLOADS_PAGE);
    }
    window_children.push(STATUS);
    if state.panel.is_some() {
        window_children.push(PANEL);
    }
    if state
        .downloads
        .as_ref()
        .is_some_and(|bar| bar.panel.is_some())
    {
        window_children.push(DOWNLOADS_PANEL);
    }
    if state.question.is_some() {
        window_children.push(QUESTION);
    }
    if state.notification.is_some() {
        window_children.push(NOTIFICATION);
    }
    window.set_children(window_children);
    let mut nodes = vec![(WINDOW, window)];

    // The row of tabs. The name of each tab is the words drawn on it.
    let mut tab_list = Node::new(Role::TabList);
    tab_list.set_label(strings::TABS);
    // The size of the set is the list's, and the place of each tab in it is the tab's, counted
    // from zero (the adapters add one), as for the categories of the settings.
    tab_list.set_size_of_set(state.tabs.len());
    let tab_nodes: Vec<NodeId> = (0..state.tabs.len())
        .map(|index| NodeId(TAB_FIRST + index as u64))
        .collect();
    // The button that opens a tab is the last child of the list: it is at the end of the row.
    tab_list.set_children(
        tab_nodes
            .iter()
            .copied()
            .chain([NEW_TAB])
            .collect::<Vec<_>>(),
    );
    // The row of tabs is where its tabs are, from the first one's left edge to the last one's
    // right edge, and the button after them; Iced's row has no place of its own to ask for.
    let tab_places: Vec<Rect> = (0..state.tabs.len())
        .filter_map(|index| layout.parts.get(&Part::Tab(index)).copied())
        .chain(layout.parts.get(&Part::Button(Command::NewTab)).copied())
        .collect();
    if let Some(first) = tab_places.first() {
        tab_list.set_bounds(tab_places.iter().fold(*first, |row, tab| row.union(*tab)));
    }
    nodes.push((TAB_LIST, tab_list));
    let mut new_tab = Node::new(Role::Button);
    new_tab.set_label(Command::NewTab.label());
    set_bounds(&mut new_tab, layout, Part::Button(Command::NewTab));
    new_tab.add_action(Action::Click);
    new_tab.add_action(Action::Focus);
    nodes.push((NEW_TAB, new_tab));
    for (index, (id, label)) in tab_nodes.into_iter().zip(&state.tabs).enumerate() {
        let mut tab = Node::new(role_named(strings::TAB));
        tab.set_label(label.clone());
        tab.set_selected(index == state.active_tab);
        tab.set_position_in_set(index);
        set_bounds(&mut tab, layout, Part::Tab(index));
        // A tab can take the keyboard (Tab moves to it), and says so. Choosing it, as a screen
        // reader does with the SelectionItem pattern, shows it (rule TB6).
        tab.add_action(Action::Focus);
        tab.add_action(Action::Click);
        nodes.push((id, tab));
    }

    // The toolbar: the buttons, then the site button, then the address field (rule SB1 and the
    // order of section 9.1).
    let mut toolbar = Node::new(Role::Toolbar);
    toolbar.set_label(strings::NAVIGATION);
    set_bounds(&mut toolbar, layout, Part::Toolbar);
    let toolbar_children: Vec<NodeId> = BUTTONS
        .into_iter()
        .filter_map(button_node)
        .chain([SITE_BUTTON])
        .chain(state.blocked.is_some().then_some(BLOCKED))
        .chain([ADDRESS])
        .chain(state.zoom.map(|_| ZOOM))
        .chain([STAR])
        .chain(state.downloads.is_some().then_some(DOWNLOADS_BUTTON))
        .collect();
    toolbar.set_children(toolbar_children);
    nodes.push((TOOLBAR, toolbar));

    // The zoom indicator (rule PZ5): a button that is there while the page is not at the
    // default, named for the zoom and saying what pressing it does.
    if let Some(indicator) = state.zoom {
        let mut zoom = Node::new(Role::Button);
        zoom.set_label(indicator.name());
        zoom.set_description(indicator.description());
        zoom.add_action(Action::Click);
        zoom.add_action(Action::Focus);
        set_bounds(&mut zoom, layout, Part::Zoom);
        nodes.push((ZOOM, zoom));
    }

    // The star (rule BK1): a button named for what it does now. A page that is not kept by
    // the browser has a disabled star, which says why.
    let mut star = Node::new(Role::Button);
    star.set_label(state.star.name());
    set_bounds(&mut star, layout, Part::Star);
    if state.star.available {
        star.add_action(Action::Click);
        star.add_action(Action::Focus);
    } else {
        star.set_disabled();
        star.set_description(strings::bookmarks::STAR_NONE);
    }
    nodes.push((STAR, star));

    for command in BUTTONS {
        let Some(id) = button_node(command) else {
            continue;
        };
        let mut button = Node::new(role_named(command.label()));
        button.set_label(command.label());
        set_bounds(&mut button, layout, Part::Button(command));
        if state.enabled(command) {
            // A button that can be pressed can also take the keyboard. One that cannot is
            // disabled, and is skipped by Tab, as a browser skips it.
            button.add_action(Action::Click);
            button.add_action(Action::Focus);
        } else {
            button.set_disabled();
        }
        nodes.push((id, button));
    }

    // The site button (rules SA1 and SA3). Its name never changes; what it knows is in its
    // description, and the number and the words beside its shape are in the description and in
    // no node of their own. It says whether its panel is open.
    let mut site = Node::new(Role::Button);
    site.set_label(strings::BUTTON_NAME);
    if !state.site.description.is_empty() {
        site.set_description(state.site.description.clone());
    }
    site.set_expanded(state.panel.is_some());
    site.add_action(Action::Expand);
    site.add_action(Action::Collapse);
    site.add_action(Action::Click);
    site.add_action(Action::Focus);
    set_bounds(&mut site, layout, Part::Site);
    nodes.push((SITE_BUTTON, site));

    // The address field: its value, its text, the caret and the selection, and what a screen
    // reader may do to it. It can take the keyboard, have its whole value replaced (as a person
    // does by selecting everything and typing), and have its caret and selection moved.
    let characters = field::characters(&state.address);
    let runs = text_runs(&state.address, &characters);
    let mut address = Node::new(role_named(strings::ADDRESS));
    address.set_label(strings::ADDRESS);
    address.set_value(state.address.clone());
    address.set_placeholder(strings::ADDRESS_PLACEHOLDER);
    address.add_action(Action::Focus);
    address.add_action(Action::SetValue);
    address.add_action(Action::SetTextSelection);
    if let Some(caret) = state.caret {
        let caret = caret.within(characters.len());
        address.set_text_selection(TextSelection {
            anchor: text_position(caret.anchor, characters.len()),
            focus: text_position(caret.focus, characters.len()),
        });
    }
    set_bounds(&mut address, layout, Part::Address);
    address.set_children(
        (0..runs.len())
            .map(|index| NodeId(ADDRESS_TEXT + index as u64))
            .collect::<Vec<_>>(),
    );
    nodes.push((ADDRESS, address));
    for (index, mut run) in runs.into_iter().enumerate() {
        // Where each character is drawn is not known yet, so a run has the place of the whole
        // field.
        set_bounds(&mut run, layout, Part::Address);
        nodes.push((NodeId(ADDRESS_TEXT + index as u64), run));
    }

    // The page. A group named for what it is, with nothing in it until an assistive tool has
    // asked for the page's tree. Then the tree hangs below it (piece 5, issue #119).
    let mut page = Node::new(role_named(strings::PAGE));
    page.set_label(strings::PAGE);
    set_bounds(&mut page, layout, Part::Page);
    page.add_action(Action::Focus);
    let mut page_children = Vec::new();
    if state.page_tree.is_some() {
        page_children.push(PAGE_HOLDER);
    }
    if state.settings.is_some() {
        page_children.push(settings_node(0));
    }
    if state.bookmarks.is_some() {
        page_children.push(bookmarks_node(0));
    }
    if state.history.is_some() {
        page_children.push(history_node(0));
    }
    if !page_children.is_empty() {
        page.set_children(page_children);
    }
    nodes.push((PAGE, page));
    if let Some(settings) = &state.settings {
        settings_nodes(settings, layout, &mut nodes);
    }
    if let Some(bookmarks) = &state.bookmarks {
        bookmarks_nodes(bookmarks, layout, &mut nodes);
    }
    if let Some(history) = &state.history {
        page_nodes(
            &history.items,
            HISTORY_FIRST,
            Part::History,
            layout,
            &mut nodes,
        );
    }
    if let Some(list) = &state.suggestions {
        suggestion_nodes(list, layout, &mut nodes);
    }
    if let Some(tree) = state.page_tree {
        let mut holder = Node::new(Role::GenericContainer);
        if !tree.shown {
            holder.set_hidden();
        }
        holder.set_children(vec![PAGE_GRAFT]);
        nodes.push((PAGE_HOLDER, holder));
        let mut graft = Node::new(Role::GenericContainer);
        graft.set_tree_id(tree.id);
        nodes.push((PAGE_GRAFT, graft));
    }

    // The status line. A polite live region: a screen reader says its text aloud when it
    // changes, without the person having to go and look. The text is a child, because that is
    // what readers announce when a live region changes.
    let mut status = Node::new(role_named(strings::STATUS));
    status.set_label(strings::STATUS);
    status.set_live(Live::Polite);
    set_bounds(&mut status, layout, Part::Status);
    match &state.status {
        Some(text) => {
            status.set_children(vec![STATUS_TEXT]);
            let mut message = Node::new(Role::Label);
            message.set_value(text.clone());
            set_bounds(&mut message, layout, Part::Status);
            nodes.push((STATUS, status));
            nodes.push((STATUS_TEXT, message));
        },
        None => nodes.push((STATUS, status)),
    }

    if let Some(panel) = &state.panel {
        panel_nodes(panel, layout, &mut nodes);
    }
    question_nodes(state, layout, &mut nodes);
    notification_nodes(state, layout, &mut nodes);
    downloads_nodes(state, layout, &mut nodes);
    notice_nodes(state, layout, &mut nodes);
    find_nodes(state, layout, &mut nodes);
    report_nodes(state, layout, &mut nodes);

    TreeUpdate {
        nodes,
        tree: Some(TreeInfo {
            root: WINDOW,
            toolkit_name: Some("preck-shell on Iced".to_owned()),
            toolkit_version: Some("0.14".to_owned()),
        }),
        tree_id: TreeId::ROOT,
        // The keyboard is where the window's own idea of it says. A control that has gone (a
        // button that has just been disabled) is replaced first, so the node always exists.
        // When the page has it and the page's tree has been sent, it is on the graft, which
        // is how a reader finds it on the node of the page that has it.
        focus: keyboard_node(state),
    }
}

/// The nodes of the settings page: one for each item of the list, in the order it is read, put
/// inside the item above that stands one step less far in. The names and the types are those of
/// section 13 of its specification: a document named "Settings"; a text field named "Search
/// settings"; a list named "Categories" whose entries say their place and whether they are the
/// one shown; a switch whose name never says on or off; a group of two modes of which one is
/// chosen; a list that opens; and a dialog for a question (rules ED1 to ED6).
fn settings_nodes(settings: &SettingsTree, layout: &Layout, nodes: &mut Vec<(NodeId, Node)>) {
    let items = &settings.items;
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); items.len()];
    let mut open: Vec<(u8, usize)> = Vec::new();
    for (index, item) in items.iter().enumerate() {
        while open.last().is_some_and(|(depth, _)| *depth >= item.depth) {
            open.pop();
        }
        if let Some((_, parent)) = open.last() {
            children[*parent].push(index);
        }
        open.push((item.depth, index));
    }

    // Where each item is, so that a screen reader's focus rectangle and a magnifier's tracking
    // land on it. An item drawn as a widget has the place the survey found for it. One that is
    // not drawn (the list of categories, a group) has the place of the items in it, and the
    // document the place of the page. Anything left has the place of the page.
    let page = layout.parts.get(&Part::Page).copied();
    let mut places: Vec<Option<Rect>> = vec![None; items.len()];
    for index in (0..items.len()).rev() {
        let own = layout.parts.get(&Part::Settings(index)).copied();
        let within = children[index]
            .iter()
            .filter_map(|child| places[*child])
            .reduce(|a, b| Rect {
                x0: a.x0.min(b.x0),
                y0: a.y0.min(b.y0),
                x1: a.x1.max(b.x1),
                y1: a.y1.max(b.y1),
            });
        places[index] = if matches!(items[index].kind, SettingsKind::Document) {
            page
        } else {
            own.or(within).or(page)
        };
    }

    for (index, item) in items.iter().enumerate() {
        let mut node = settings_item_node(item);
        if !item.description.is_empty() {
            node.set_description(item.description.join(" "));
        }
        if !children[index].is_empty() {
            node.set_children(
                children[index]
                    .iter()
                    .map(|child| settings_node(*child))
                    .collect::<Vec<_>>(),
            );
        }
        // AccessKit counts places from zero (the adapters add one) and reads the size of the set
        // from the item that holds the set, not from each member (the list of categories).
        if let Some((place, _)) = item.place {
            node.set_position_in_set(place.saturating_sub(1));
        }
        if let Some((_, of)) = children[index].iter().find_map(|child| items[*child].place) {
            node.set_size_of_set(of);
        }
        if let Some(rect) = places[index] {
            node.set_bounds(rect);
        }
        if item.stop.is_some() {
            node.add_action(Action::Focus);
            if !matches!(item.kind, SettingsKind::Search | SettingsKind::Field) {
                node.add_action(Action::Click);
            }
        }
        nodes.push((settings_node(index), node));
    }
}

fn settings_item_node(item: &SettingsItem) -> Node {
    let named = |role: Role| {
        let mut node = Node::new(role);
        node.set_label(item.name.clone());
        node
    };
    match item.kind {
        SettingsKind::Document => named(Role::Document),
        SettingsKind::Heading(level) => {
            let mut node = named(Role::Heading);
            node.set_level(usize::from(level));
            node
        },
        SettingsKind::Text => {
            let mut node = Node::new(Role::Label);
            node.set_value(item.name.clone());
            node
        },
        SettingsKind::Status => {
            let mut node = Node::new(Role::Label);
            node.set_value(item.name.clone());
            node.set_live(Live::Polite);
            node
        },
        SettingsKind::Search => {
            let mut node = named(Role::SearchInput);
            node.set_value(item.value.clone());
            node
        },
        SettingsKind::Field => {
            let mut node = named(Role::TextInput);
            node.set_value(item.value.clone());
            node
        },
        SettingsKind::Button => named(Role::Button),
        SettingsKind::Categories => named(Role::List),
        SettingsKind::Category { selected } => {
            let mut node = named(Role::ListItem);
            node.set_selected(selected);
            node
        },
        SettingsKind::Switch { on } => {
            let mut node = named(Role::Switch);
            node.set_toggled(Toggled::from(on));
            node
        },
        SettingsKind::Choice { open } => {
            let mut node = named(Role::ComboBox);
            node.set_value(item.value.clone());
            node.set_expanded(open);
            node
        },
        SettingsKind::Option { current, .. } => {
            let mut node = named(Role::ListBoxOption);
            node.set_selected(current);
            node
        },
        SettingsKind::ModeGroup => named(Role::RadioGroup),
        SettingsKind::Mode { chosen, .. } => {
            let mut node = named(Role::RadioButton);
            node.set_toggled(Toggled::from(chosen));
            node
        },
        SettingsKind::List => named(Role::List),
        SettingsKind::Row => named(Role::ListItem),
        SettingsKind::CheckBox { ticked } => {
            let mut node = named(Role::CheckBox);
            node.set_toggled(Toggled::from(ticked));
            node
        },
        SettingsKind::Dialog => named(Role::Dialog),
        SettingsKind::Group => named(Role::Group),
    }
}

/// The nodes of the bookmarks page: one for each item of the list, in the order it is read, put
/// inside the item above that stands one step less far in (section 3 of
/// `docs/design/ux/bookmarks.md`), as for the settings page.
fn bookmarks_nodes(tree: &BookmarksTree, layout: &Layout, nodes: &mut Vec<(NodeId, Node)>) {
    page_nodes(&tree.items, BOOKMARKS_FIRST, Part::Bookmarks, layout, nodes);
}

/// What the tree needs of an item of a page of the window's own that is a list: the bookmarks
/// page and the history page are both made of items like these.
trait PageItem {
    fn depth(&self) -> u8;
    fn kind(&self) -> BookmarkKind;
    fn name(&self) -> &str;
    fn value(&self) -> &str;
    fn description(&self) -> &[String];
    fn place(&self) -> Option<(usize, usize)>;
    fn has_stop(&self) -> bool;
    /// Whether a choice is chosen or a box ticked (the history page's form).
    fn checked(&self) -> bool {
        false
    }
}

impl PageItem for BookmarkItem {
    fn depth(&self) -> u8 {
        self.depth
    }
    fn kind(&self) -> BookmarkKind {
        self.kind
    }
    fn name(&self) -> &str {
        &self.name
    }
    fn value(&self) -> &str {
        &self.value
    }
    fn description(&self) -> &[String] {
        &self.description
    }
    fn place(&self) -> Option<(usize, usize)> {
        self.place
    }
    fn has_stop(&self) -> bool {
        self.stop.is_some()
    }
}

impl PageItem for HistoryItem {
    fn depth(&self) -> u8 {
        self.depth
    }
    fn kind(&self) -> BookmarkKind {
        self.kind
    }
    fn name(&self) -> &str {
        &self.name
    }
    fn value(&self) -> &str {
        &self.value
    }
    fn description(&self) -> &[String] {
        &self.description
    }
    fn place(&self) -> Option<(usize, usize)> {
        self.place
    }
    fn has_stop(&self) -> bool {
        self.stop.is_some()
    }
    fn checked(&self) -> bool {
        self.checked
    }
}

/// The nodes of a list page: the nodes are numbered from `first`, and the place of an item that
/// the window found is `part(its number)`.
fn page_nodes<I: PageItem>(
    items: &[I],
    first: u64,
    part: fn(usize) -> Part,
    layout: &Layout,
    nodes: &mut Vec<(NodeId, Node)>,
) {
    let node_of = |index: usize| NodeId(first + index as u64);
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); items.len()];
    let mut open: Vec<(u8, usize)> = Vec::new();
    for (index, item) in items.iter().enumerate() {
        while open.last().is_some_and(|(depth, _)| *depth >= item.depth()) {
            open.pop();
        }
        if let Some((_, parent)) = open.last() {
            children[*parent].push(index);
        }
        open.push((item.depth(), index));
    }
    let page = layout.parts.get(&Part::Page).copied();
    let mut places: Vec<Option<Rect>> = vec![None; items.len()];
    for index in (0..items.len()).rev() {
        let own = layout.parts.get(&part(index)).copied();
        let within = children[index]
            .iter()
            .filter_map(|child| places[*child])
            .reduce(|a, b| a.union(b));
        places[index] = if matches!(items[index].kind(), BookmarkKind::Document) {
            page
        } else {
            own.or(within).or(page)
        };
    }
    for (index, item) in items.iter().enumerate() {
        let mut node = page_item_node(item);
        if !item.description().is_empty() {
            node.set_description(item.description().join(" "));
        }
        if !children[index].is_empty() {
            node.set_children(
                children[index]
                    .iter()
                    .map(|child| node_of(*child))
                    .collect::<Vec<_>>(),
            );
        }
        if let Some((place, _)) = item.place() {
            node.set_position_in_set(place.saturating_sub(1));
        }
        if let Some((_, of)) = children[index]
            .iter()
            .find_map(|child| items[*child].place())
        {
            node.set_size_of_set(of);
        }
        if let Some(rect) = places[index] {
            node.set_bounds(rect);
        }
        if item.has_stop() {
            node.add_action(Action::Focus);
            if !matches!(item.kind(), BookmarkKind::Search | BookmarkKind::Field) {
                node.add_action(Action::Click);
            }
        }
        nodes.push((node_of(index), node));
    }
}

fn page_item_node(item: &impl PageItem) -> Node {
    let named = |role: Role| {
        let mut node = Node::new(role);
        node.set_label(item.name().to_owned());
        node
    };
    match item.kind() {
        BookmarkKind::Document => named(Role::Document),
        BookmarkKind::Heading => {
            let mut node = named(Role::Heading);
            node.set_level(1);
            node
        },
        BookmarkKind::Text | BookmarkKind::Name => {
            let mut node = Node::new(Role::Label);
            node.set_value(item.name().to_owned());
            node
        },
        BookmarkKind::Status => {
            let mut node = Node::new(Role::Label);
            node.set_value(item.name().to_owned());
            node.set_live(Live::Polite);
            node
        },
        BookmarkKind::Search => {
            let mut node = named(Role::SearchInput);
            node.set_value(item.value().to_owned());
            node
        },
        BookmarkKind::Field => {
            let mut node = named(Role::TextInput);
            node.set_value(item.value().to_owned());
            node
        },
        BookmarkKind::Button => named(Role::Button),
        BookmarkKind::Radio | BookmarkKind::Check => {
            let mut node = named(if item.kind() == BookmarkKind::Radio {
                Role::RadioButton
            } else {
                Role::CheckBox
            });
            node.set_toggled(Toggled::from(item.checked()));
            node
        },
        BookmarkKind::List => named(Role::List),
        BookmarkKind::Row => named(Role::ListItem),
        BookmarkKind::Group => named(Role::Group),
    }
}

/// The list of suggestions under the address field (rule BK11): a list box named
/// "Suggestions", and an option for each row, named as rule A4 of the address field says.
fn suggestion_nodes(list: &SuggestionList, layout: &Layout, nodes: &mut Vec<(NodeId, Node)>) {
    let mut node = Node::new(Role::ListBox);
    node.set_label(strings::bookmarks::SUGGESTIONS);
    node.set_children(
        (0..list.rows.len())
            .map(suggestion_node)
            .collect::<Vec<_>>(),
    );
    node.set_size_of_set(list.rows.len());
    set_bounds(&mut node, layout, Part::Suggestions);
    nodes.push((SUGGESTIONS, node));
    for (index, name) in list.rows.iter().enumerate() {
        let mut row = Node::new(Role::ListBoxOption);
        row.set_label(name.clone());
        row.set_position_in_set(index);
        row.set_size_of_set(list.rows.len());
        row.set_selected(list.highlighted == Some(index));
        row.add_action(Action::Click);
        set_bounds(&mut row, layout, Part::Suggestion(index));
        nodes.push((suggestion_node(index), row));
    }
}

/// The nodes of the question that a site's request brought up, and of the label that stands beside
/// the site button after a blocked request (section 12 of
/// `docs/design/ux/permission-prompts.md`, rules PS1 to PS3 and PS6).
///
/// The question is a dialog that is not modal, named by its label, described by its sentence and
/// its last line. An alert inside it says the sentence and how to reach it when it opens, and the
/// keyboard does not move (rule PS1). The sentence is a group that can hold the keyboard (rule PK3).
/// Each answer is a button named by the word that is drawn, whose description is what it remembers
/// (rule PS3). The label after a blocked request is a button.
fn question_nodes(state: &State, layout: &Layout, nodes: &mut Vec<(NodeId, Node)>) {
    if let Some(question) = &state.question {
        let mut dialog = Node::new(Role::Dialog);
        dialog.set_label(question.label);
        dialog.set_description(question.description());
        set_bounds(&mut dialog, layout, Part::Question);
        let mut children = vec![QUESTION_ALERT, QUESTION_SENTENCE];

        let mut alert = Node::new(Role::Alert);
        alert.set_label(question.said_when_opened());
        alert.set_live(Live::Assertive);
        set_bounds(&mut alert, layout, Part::Question);
        nodes.push((QUESTION_ALERT, alert));

        let mut sentence = Node::new(Role::Group);
        sentence.set_label(question.sentence().to_owned());
        sentence.add_action(Action::Focus);
        set_bounds(&mut sentence, layout, Part::QuestionSentence);
        nodes.push((QUESTION_SENTENCE, sentence));

        for (index, line) in question.lines.iter().enumerate().skip(1) {
            let id = NodeId(QUESTION_TEXT + index as u64);
            let mut text = Node::new(Role::Label);
            text.set_value(line.clone());
            set_bounds(&mut text, layout, Part::Question);
            nodes.push((id, text));
            children.push(id);
        }
        for answer in Answer::ALL {
            let id = answer_node(answer);
            let mut button = Node::new(Role::Button);
            button.set_label(answer.words());
            button.set_description(question.tip(answer));
            button.add_action(Action::Click);
            button.add_action(Action::Focus);
            set_bounds(&mut button, layout, Part::QuestionAnswer(answer));
            nodes.push((id, button));
            children.push(id);
        }
        dialog.set_children(children);
        nodes.push((QUESTION, dialog));
    }
    if let Some(label) = &state.blocked {
        let mut button = Node::new(Role::Button);
        button.set_label(label.clone());
        // "No place chosen" opens Settings at the place (rule LQ3 of `docs/design/location.md`);
        // the label after a blocked request opens Site information (rule PS6).
        button.set_description(if label == crate::strings::location::NO_PLACE_LABEL {
            strings_permission::OPENS_SETTINGS_AT_PLACE
        } else {
            strings_permission::OPENS_SITE_INFORMATION
        });
        button.add_action(Action::Click);
        button.add_action(Action::Focus);
        set_bounds(&mut button, layout, Part::Blocked);
        nodes.push((BLOCKED, button));
    }
}

/// The nodes of the card that shows a notification that a page was allowed to show (issue #333,
/// section 15.1 of `docs/design/ux/permission-prompts.md`).
///
/// Like the question, the card is a dialog that is not modal, named by its first line, which is the
/// window's own and names the host. An alert inside it says the host and the title when the card
/// appears, and the keyboard does not move. The title, the text and the count of those waiting are
/// text. "Close" is a button, named by what it closes, and can take the keyboard.
fn notification_nodes(state: &State, layout: &Layout, nodes: &mut Vec<(NodeId, Node)>) {
    let Some(card) = &state.notification else {
        return;
    };
    let mut dialog = Node::new(Role::Dialog);
    dialog.set_label(card.label());
    dialog.set_description(card.description());
    set_bounds(&mut dialog, layout, Part::Notification);
    let mut children = vec![NOTIFICATION_ALERT, NOTIFICATION_TITLE];

    let mut alert = Node::new(Role::Alert);
    alert.set_label(card.said_when_shown());
    alert.set_live(Live::Assertive);
    set_bounds(&mut alert, layout, Part::Notification);
    nodes.push((NOTIFICATION_ALERT, alert));

    let mut title = Node::new(Role::Label);
    title.set_value(card.title.clone());
    set_bounds(&mut title, layout, Part::Notification);
    nodes.push((NOTIFICATION_TITLE, title));

    if !card.body.is_empty() {
        let mut body = Node::new(Role::Label);
        body.set_value(card.body.clone());
        set_bounds(&mut body, layout, Part::Notification);
        nodes.push((NOTIFICATION_BODY, body));
        children.push(NOTIFICATION_BODY);
    }
    if let Some(waiting) = card.waiting_line() {
        let mut line = Node::new(Role::Label);
        line.set_value(waiting);
        set_bounds(&mut line, layout, Part::Notification);
        nodes.push((NOTIFICATION_WAITING, line));
        children.push(NOTIFICATION_WAITING);
    }

    let mut close = Node::new(Role::Button);
    close.set_label(card.close_name());
    close.add_action(Action::Click);
    close.add_action(Action::Focus);
    set_bounds(&mut close, layout, Part::NotificationClose);
    nodes.push((NOTIFICATION_CLOSE, close));
    children.push(NOTIFICATION_CLOSE);

    dialog.set_children(children);
    nodes.push((NOTIFICATION, dialog));
}

/// Where the nodes of a list of downloads are numbered from, and which parts of the window give
/// them their places: one for the panel and one for the page.
struct DownloadIds {
    list: NodeId,
    empty: NodeId,
    row: u64,
    text: u64,
    stop: fn(usize) -> NodeId,
    whole: Part,
    stop_part: fn(usize) -> Part,
}

/// The nodes of the rows of a list of downloads, and of the buttons after them ("Show all
/// downloads", "Clear the list"). Answers the children of whatever holds the list.
fn download_list(
    screen: &DownloadScreen,
    layout: &Layout,
    nodes: &mut Vec<(NodeId, Node)>,
    ids: &DownloadIds,
) -> Vec<NodeId> {
    let stops = screen.stops();
    let mut children = Vec::new();
    let mut stop_at = 0;
    if let Some(words) = screen.empty_words() {
        let mut empty = Node::new(Role::Label);
        empty.set_value(words);
        set_bounds(&mut empty, layout, ids.whole);
        nodes.push((ids.empty, empty));
        children.push(ids.empty);
    } else {
        let mut list = Node::new(Role::List);
        list.set_label(strings_downloads::LIST_NAME);
        list.set_size_of_set(screen.rows.len());
        set_bounds(&mut list, layout, ids.whole);
        let mut rows = Vec::new();
        for (index, row) in screen.rows.iter().enumerate() {
            let row_id = NodeId(ids.row + index as u64);
            let text_id = NodeId(ids.text + index as u64);
            let mut item = Node::new(Role::ListItem);
            item.set_label(row.name.clone());
            item.set_description(row.description());
            item.set_position_in_set(index);
            set_bounds(&mut item, layout, ids.whole);
            let mut text = Node::new(Role::Label);
            text.set_value(row.description());
            set_bounds(&mut text, layout, ids.whole);
            nodes.push((text_id, text));
            let mut kids = vec![text_id];
            for button in 0..row.buttons.len() {
                let id = (ids.stop)(stop_at);
                let mut node = Node::new(Role::Button);
                node.set_label(screen.name_of(DownloadStop::Row { row: index, button }));
                node.add_action(Action::Click);
                node.add_action(Action::Focus);
                set_bounds(&mut node, layout, (ids.stop_part)(stop_at));
                nodes.push((id, node));
                kids.push(id);
                stop_at += 1;
            }
            item.set_children(kids);
            nodes.push((row_id, item));
            rows.push(row_id);
        }
        list.set_children(rows);
        nodes.push((ids.list, list));
        children.push(ids.list);
    }
    // The buttons that are not a row's.
    for stop in stops.iter().skip(stop_at) {
        let id = (ids.stop)(stop_at);
        let mut node = Node::new(Role::Button);
        node.set_label(screen.name_of(*stop));
        node.add_action(Action::Click);
        node.add_action(Action::Focus);
        set_bounds(&mut node, layout, (ids.stop_part)(stop_at));
        nodes.push((id, node));
        children.push(id);
        stop_at += 1;
    }
    children
}

/// The nodes of the downloads button, of its panel while it is open, and of the page of
/// downloads while a tab shows it (rules DL5 to DL8 of `docs/design/ux/downloads.md`). The panel
/// is a dialog, and the page a document, named "Downloads"; each holds the same list, made from
/// the same data that the window draws it from.
fn downloads_nodes(state: &State, layout: &Layout, nodes: &mut Vec<(NodeId, Node)>) {
    if let Some(bar) = &state.downloads {
        let mut button = Node::new(Role::Button);
        button.set_label(bar.name.clone());
        button.set_expanded(bar.panel.is_some());
        button.add_action(Action::Expand);
        button.add_action(Action::Collapse);
        button.add_action(Action::Click);
        button.add_action(Action::Focus);
        set_bounds(&mut button, layout, Part::Downloads);
        nodes.push((DOWNLOADS_BUTTON, button));
        if let Some(screen) = &bar.panel {
            let mut dialog = Node::new(Role::Dialog);
            dialog.set_label(screen.heading());
            set_bounds(&mut dialog, layout, Part::DownloadsPanel);
            let children = download_list(
                screen,
                layout,
                nodes,
                &DownloadIds {
                    list: DOWNLOADS_PANEL_LIST,
                    empty: DOWNLOADS_PANEL_EMPTY,
                    row: DOWNLOAD_PANEL_ROW,
                    text: DOWNLOAD_PANEL_TEXT,
                    stop: download_panel_stop_node,
                    whole: Part::DownloadsPanel,
                    stop_part: Part::DownloadsPanelStop,
                },
            );
            dialog.set_children(children);
            nodes.push((DOWNLOADS_PANEL, dialog));
        }
    }
    if let Some(screen) = &state.downloads_page {
        let mut document = Node::new(Role::Document);
        document.set_label(screen.heading());
        set_bounds(&mut document, layout, Part::DownloadsPage);
        let children = download_list(
            screen,
            layout,
            nodes,
            &DownloadIds {
                list: DOWNLOADS_PAGE_LIST,
                empty: DOWNLOADS_PAGE_EMPTY,
                row: DOWNLOAD_PAGE_ROW,
                text: DOWNLOAD_PAGE_TEXT,
                stop: ours_button_node,
                whole: Part::DownloadsPage,
                stop_part: Part::DownloadsPageStop,
            },
        );
        document.set_children(children);
        nodes.push((DOWNLOADS_PAGE, document));
    }
}

/// The nodes of the panel of the site button (rules SA4, SA5, SA8 and SA9): a dialog named "Site
/// information", whose description is the first line about the connection and the sentence about
/// blocking; the heading, which has the keyboard when the panel opens; and a group for each
/// section, named as the specification names them. The rows are made from the same data the
/// window draws them from, so that what is drawn and what is said cannot differ.
fn panel_nodes(panel: &Panel, layout: &Layout, nodes: &mut Vec<(NodeId, Node)>) {
    let mut next = PANEL_OTHER;
    let mut fresh = || {
        next += 1;
        NodeId(next)
    };

    let mut dialog = Node::new(Role::Dialog);
    dialog.set_label(strings::BUTTON_NAME);
    dialog.set_description(panel.description.clone());
    set_bounds(&mut dialog, layout, Part::Panel);
    let mut children = vec![PANEL_HEADING];

    // Rule SK1: the heading is where the keyboard is when the panel opens, and where a screen
    // reader should start reading. It is not a control, and it can take the keyboard.
    let mut heading = Node::new(Role::Heading);
    heading.set_label(panel.heading.clone());
    heading.set_level(1);
    heading.add_action(Action::Focus);
    set_bounds(&mut heading, layout, Part::PanelHeading);
    nodes.push((PANEL_HEADING, heading));
    for line in &panel.under_heading {
        let id = fresh();
        let mut text = Node::new(Role::Label);
        text.set_value(line.clone());
        set_bounds(&mut text, layout, Part::Panel);
        nodes.push((id, text));
        children.push(id);
    }

    for section in &panel.sections {
        let group_id = fresh();
        // Rule SA9: the list behind "Show" is a list; every other section is a group.
        let mut group = Node::new(match panel.view {
            View::List => Role::List,
            View::Main => Role::Group,
        });
        group.set_label(section.name.clone());
        if let Some(description) = &section.description {
            group.set_description(description.clone());
        }
        set_bounds(&mut group, layout, Part::Panel);
        let mut rows = Vec::new();
        for row in &section.rows {
            let (id, node) = match row {
                Row::Text(text) => {
                    let mut node = Node::new(Role::Label);
                    node.set_value(text.clone());
                    set_bounds(&mut node, layout, Part::Panel);
                    (fresh(), node)
                },
                Row::Title(title) => {
                    let mut node = Node::new(Role::Heading);
                    node.set_label(title.clone());
                    node.set_level(2);
                    set_bounds(&mut node, layout, Part::Panel);
                    (fresh(), node)
                },
                Row::Switch {
                    label,
                    on,
                    description,
                } => {
                    // Rule SA8: the switch has its own type, the name never changes, and its
                    // state is on or off. The words drawn in it are its state, not its name.
                    let mut node = Node::new(Role::Switch);
                    node.set_label(*label);
                    node.set_description(description.clone());
                    node.set_toggled(Toggled::from(*on));
                    node.add_action(Action::Click);
                    node.add_action(Action::Focus);
                    set_bounds(&mut node, layout, Part::PanelControl(Control::Switch));
                    (control_node(Control::Switch), node)
                },
                Row::Button {
                    control,
                    name,
                    description,
                    expanded,
                    ..
                } => {
                    let mut node = Node::new(Role::Button);
                    node.set_label(name.clone());
                    if let Some(description) = description {
                        node.set_description(description.clone());
                    }
                    if let Some(expanded) = expanded {
                        node.set_expanded(*expanded);
                        node.add_action(Action::Expand);
                        node.add_action(Action::Collapse);
                    }
                    node.add_action(Action::Click);
                    node.add_action(Action::Focus);
                    set_bounds(&mut node, layout, Part::PanelControl(*control));
                    (control_node(*control), node)
                },
                Row::Address {
                    kind,
                    address,
                    times,
                } => {
                    let mut node = Node::new(Role::ListItem);
                    let mut name = format!("{kind}, {address}");
                    if let Some(times) = times {
                        name.push_str(&format!(", {times}"));
                    }
                    node.set_label(name);
                    set_bounds(&mut node, layout, Part::Panel);
                    (fresh(), node)
                },
            };
            rows.push(id);
            nodes.push((id, node));
        }
        group.set_children(rows);
        nodes.push((group_id, group));
        children.push(group_id);
    }
    dialog.set_children(children);
    nodes.push((PANEL, dialog));
}

/// The nodes of the line under the toolbar and of the page of ours, when the window shows them
/// (rules NA1 to NA3 and NA5 of `docs/design/ux/broken-site.md`).
///
/// The line is a status, a polite live region: a screen reader says its sentence when it
/// appears, and the keyboard does not move. Its buttons are named by their words, and "Close" by
/// the longer name that says what it closes. The page of ours is a document named by its
/// heading, whose description is its sentences; its sentences are also text inside it, so that
/// a person who reads the page rather than tabbing through it finds them, and its buttons are
/// buttons. "Details" and "More" say whether they are open.
fn notice_nodes(state: &State, layout: &Layout, nodes: &mut Vec<(NodeId, Node)>) {
    if let Some(row) = &state.line {
        let mut line = Node::new(Role::Status);
        line.set_label(strings::LINE_REGION);
        line.set_live(Live::Polite);
        set_bounds(&mut line, layout, Part::Line);
        let mut children = vec![LINE_TEXT];
        let mut text = Node::new(Role::Label);
        text.set_value(row.sentence.clone());
        set_bounds(&mut text, layout, Part::Line);
        nodes.push((LINE_TEXT, text));
        for (index, button) in row.buttons.iter().enumerate() {
            let id = line_button_node(index);
            let mut node = Node::new(Role::Button);
            node.set_label(button.name());
            node.add_action(Action::Click);
            node.add_action(Action::Focus);
            set_bounds(&mut node, layout, Part::LineButton(index));
            nodes.push((id, node));
            children.push(id);
        }
        if let Some(copied) = row.status() {
            let mut node = Node::new(Role::Label);
            node.set_value(copied);
            set_bounds(&mut node, layout, Part::Line);
            nodes.push((LINE_COPIED, node));
            children.push(LINE_COPIED);
        }
        line.set_children(children);
        nodes.push((LINE, line));
    }

    if let Some(screen) = &state.ours {
        let mut document = Node::new(Role::Document);
        document.set_label(screen.heading.clone());
        document.set_description(screen.description());
        set_bounds(&mut document, layout, Part::Ours);
        let mut children = Vec::new();
        let mut text_id = OURS_TEXT;
        let mut text = |nodes: &mut Vec<(NodeId, Node)>, words: &str| -> NodeId {
            let id = NodeId(text_id);
            text_id += 1;
            let mut node = Node::new(Role::Label);
            node.set_value(words);
            set_bounds(&mut node, layout, Part::Ours);
            nodes.push((id, node));
            id
        };
        for sentence in &screen.sentences {
            children.push(text(nodes, sentence));
        }
        for (index, action) in screen.buttons.iter().enumerate() {
            let id = ours_button_node(index);
            let mut node = Node::new(Role::Button);
            node.set_label(action.words());
            node.add_action(Action::Click);
            node.add_action(Action::Focus);
            if action.is_toggle() {
                node.set_expanded(screen.open);
                node.add_action(Action::Expand);
                node.add_action(Action::Collapse);
                if let Some(description) = screen.toggle_description() {
                    node.set_description(description);
                }
            }
            set_bounds(&mut node, layout, Part::OursButton(index));
            nodes.push((id, node));
            children.push(id);
        }
        for words in &screen.under {
            children.push(text(nodes, words));
        }
        document.set_children(children);
        nodes.push((OURS, document));
    }
}

/// The nodes of the report page (rules NA1 to NA4 and NA5 of `docs/design/ux/broken-site.md`, and
/// the table of its section 13): a document named by its heading, whose description is its
/// sentences; the group of choices "What goes wrong?", each choice a radio button; the field
/// "Describe it, if you like"; the group of ticks "Add to the report", each a check box; the
/// report's text, a read-only field whose value is the report; the buttons; and the status
/// "Copied. Nothing was sent." once "Copy the report" was pressed. The stops are the nodes of
/// [`ours_button_node`], by their number.
fn report_nodes(state: &State, layout: &Layout, nodes: &mut Vec<(NodeId, Node)>) {
    let Some(screen) = &state.report else {
        return;
    };
    let mut document = Node::new(Role::Document);
    document.set_label(screen.heading);
    document.set_description(screen.description_of_page());
    set_bounds(&mut document, layout, Part::Ours);
    let mut children = Vec::new();
    for (at, sentence) in screen.sentences.iter().enumerate() {
        let id = NodeId(REPORT_TEXT + at as u64);
        let mut node = Node::new(Role::Label);
        node.set_value(sentence.clone());
        set_bounds(&mut node, layout, Part::Ours);
        nodes.push((id, node));
        children.push(id);
    }
    let mut ticks = Vec::new();
    for (index, stop) in screen.stops.iter().enumerate() {
        let id = ours_button_node(index);
        let part = Part::OursButton(index);
        match *stop {
            ReportStop::Problems => {
                let mut group = Node::new(Role::RadioGroup);
                group.set_label(strings_broken::REP_PROBLEM);
                group.add_action(Action::Focus);
                set_bounds(&mut group, layout, part);
                let mut choices = Vec::new();
                for (at, (problem, chosen)) in screen.problems.iter().enumerate() {
                    let choice = NodeId(REPORT_RADIO + at as u64);
                    let mut radio = Node::new(Role::RadioButton);
                    radio.set_label(problem.words());
                    radio.set_toggled(Toggled::from(*chosen));
                    radio.add_action(Action::Click);
                    radio.add_action(Action::Focus);
                    set_bounds(&mut radio, layout, part);
                    nodes.push((choice, radio));
                    choices.push(choice);
                }
                group.set_children(choices);
                nodes.push((id, group));
                children.push(id);
            },
            ReportStop::Describe => {
                let mut field = Node::new(Role::TextInput);
                field.set_label(strings_broken::REP_DESCRIBE);
                field.set_description(strings_broken::REP_DESCRIBE_NOTE);
                field.set_value(screen.description.clone());
                field.add_action(Action::Focus);
                field.add_action(Action::SetValue);
                set_bounds(&mut field, layout, part);
                nodes.push((id, field));
                children.push(id);
            },
            ReportStop::Tick(tick) => {
                let chosen = screen
                    .ticks
                    .iter()
                    .any(|(set, ticked)| *set == tick && *ticked);
                let mut node = Node::new(Role::CheckBox);
                node.set_label(tick.words());
                node.set_toggled(Toggled::from(chosen));
                node.add_action(Action::Click);
                node.add_action(Action::Focus);
                set_bounds(&mut node, layout, part);
                nodes.push((id, node));
                ticks.push(id);
            },
            ReportStop::Text => {
                // The group of ticks comes before the report's text in the tree, as on the page.
                if !ticks.is_empty() {
                    let mut group = Node::new(Role::Group);
                    group.set_label(strings_broken::REP_ADD);
                    group.set_children(std::mem::take(&mut ticks));
                    set_bounds(&mut group, layout, Part::Ours);
                    nodes.push((REPORT_ADD, group));
                    children.push(REPORT_ADD);
                }
                // A read-only field: its value is the report, and a change of it is not
                // announced (NA4).
                let mut field = Node::new(Role::MultilineTextInput);
                field.set_label(strings_broken::REP_TEXT);
                field.set_description(strings_broken::REP_TEXT_NOTE);
                field.set_read_only();
                field.set_value(screen.text.clone());
                field.add_action(Action::Focus);
                set_bounds(&mut field, layout, part);
                nodes.push((id, field));
                children.push(id);
            },
            ReportStop::Copy | ReportStop::Form | ReportStop::List | ReportStop::Private => {
                let mut button = Node::new(Role::Button);
                button.set_label(ReportScreen::button_words(*stop).unwrap_or_default());
                if let Some(note) = screen.note_of(*stop) {
                    button.set_description(note);
                }
                button.add_action(Action::Click);
                button.add_action(Action::Focus);
                set_bounds(&mut button, layout, part);
                nodes.push((id, button));
                children.push(id);
                if *stop == ReportStop::Copy && screen.copied {
                    // A status that is spoken, once (NA3).
                    let mut status = Node::new(Role::Status);
                    status.set_live(Live::Polite);
                    status.set_children(vec![REPORT_COPIED_TEXT]);
                    set_bounds(&mut status, layout, Part::Ours);
                    let mut text = Node::new(Role::Label);
                    text.set_value(strings_broken::REP_COPIED);
                    set_bounds(&mut text, layout, Part::Ours);
                    nodes.push((REPORT_COPIED, status));
                    nodes.push((REPORT_COPIED_TEXT, text));
                    children.push(REPORT_COPIED);
                }
            },
        }
    }
    document.set_children(children);
    nodes.push((REPORT, document));
}

/// The node that has the keyboard in the window's tree: the control's own, or, when the page has
/// it and the page's tree is there to hold it, the node the page's tree hangs from, so that a
/// reader finds the keyboard on the element of the page that has it.
fn keyboard_node(state: &State) -> NodeId {
    let focus = state.focus.settled(state);
    // On the settings page the keyboard is on the item that has it, which a reader finds by name.
    if focus == Focus::Page &&
        let Some(settings) = &state.settings &&
        let Some(index) = settings.keyboard
    {
        return settings_node(index);
    }
    if focus == Focus::Page &&
        let Some(bookmarks) = &state.bookmarks &&
        let Some(index) = bookmarks.keyboard
    {
        return bookmarks_node(index);
    }
    if focus == Focus::Page &&
        let Some(history) = &state.history &&
        let Some(index) = history.keyboard
    {
        return history_node(index);
    }
    // A stop of the page of ours is one of its buttons, and a stop of the report page is one of
    // its controls.
    if let Focus::Stop(index) = focus &&
        (state
            .ours
            .as_ref()
            .is_some_and(|screen| index < screen.buttons.len()) ||
            state
                .report
                .as_ref()
                .is_some_and(|screen| index < screen.stops.len()))
    {
        return ours_button_node(index);
    }
    match state.page_tree {
        Some(tree) if focus == Focus::Page && tree.shown && tree.sent => PAGE_GRAFT,
        _ => node_of(focus),
    }
}

fn set_bounds(node: &mut Node, layout: &Layout, part: Part) {
    if let Some(rect) = layout.parts.get(&part) {
        node.set_bounds(*rect);
    }
}

/// The find bar (rule FP3 of `docs/design/ux/find-and-zoom.md`): a group named "Find in page"
/// that holds the field, the count (a polite status, so that a screen reader says "2 of 3" when
/// it changes, with the text a child as for the line) and the buttons "Previous match", "Next
/// match" and "Close find bar".
fn find_nodes(state: &State, layout: &Layout, nodes: &mut Vec<(NodeId, Node)>) {
    let Some(find) = &state.find else {
        return;
    };
    let mut bar = Node::new(Role::Group);
    bar.set_label(strings_find::BAR);
    set_bounds(&mut bar, layout, Part::Find);
    bar.set_children(vec![
        FIND_FIELD,
        FIND_COUNT,
        FIND_PREVIOUS,
        FIND_NEXT,
        FIND_CLOSE,
    ]);
    nodes.push((FIND_BAR, bar));

    let mut field = Node::new(Role::TextInput);
    field.set_label(strings_find::FIELD);
    field.set_value(find.query.clone());
    field.set_placeholder(strings_find::PLACEHOLDER);
    field.add_action(Action::Focus);
    set_bounds(&mut field, layout, Part::FindField);
    nodes.push((FIND_FIELD, field));

    let mut count = Node::new(Role::Status);
    count.set_label(strings_find::COUNT);
    count.set_live(Live::Polite);
    set_bounds(&mut count, layout, Part::Find);
    if !find.count.is_empty() {
        count.set_children(vec![FIND_COUNT_TEXT]);
        let mut text = Node::new(Role::Label);
        text.set_value(find.count.clone());
        set_bounds(&mut text, layout, Part::Find);
        nodes.push((FIND_COUNT_TEXT, text));
    }
    nodes.push((FIND_COUNT, count));

    for command in [Command::FindPrevious, Command::FindNext, Command::FindClose] {
        let Some(id) = button_node(command) else {
            continue;
        };
        let mut button = Node::new(Role::Button);
        button.set_label(command.label());
        set_bounds(&mut button, layout, Part::FindButton(command));
        if state.enabled(command) {
            button.add_action(Action::Click);
            button.add_action(Action::Focus);
        } else {
            button.set_disabled();
        }
        nodes.push((id, button));
    }
}

/// The text of a field as AccessKit wants it: runs of text, each with the length of every
/// character and with where its words start. There is always at least one run, an empty one for
/// an empty field.
fn text_runs(text: &str, characters: &[u8]) -> Vec<Node> {
    let mut runs = Vec::new();
    let mut offset = 0;
    let mut previous: Option<char> = None;
    for lengths in characters.chunks(RUN) {
        let bytes: usize = lengths.iter().map(|length| usize::from(*length)).sum();
        let value = text.get(offset..offset + bytes).unwrap_or_default();
        offset += bytes;

        // A word starts after a space or after one of the marks that divide an address.
        let divides = |character: char| character.is_whitespace() || "/.:?&=#".contains(character);
        let mut word_starts = Vec::new();
        let mut at = 0;
        for (index, length) in lengths.iter().enumerate() {
            let character = value.get(at..at + usize::from(*length)).unwrap_or_default();
            at += usize::from(*length);
            let starts = match previous {
                None => true,
                Some(before) => divides(before) && !character.starts_with(divides),
            };
            if starts {
                word_starts.push(index as u8);
            }
            previous = character.chars().last().or(previous);
        }

        let mut run = Node::new(Role::TextRun);
        run.set_value(value);
        run.set_character_lengths(lengths.to_vec());
        run.set_word_starts(word_starts);
        runs.push(run);
    }
    if runs.is_empty() {
        let mut run = Node::new(Role::TextRun);
        run.set_value("");
        run.set_character_lengths(Vec::new());
        run.set_word_starts(Vec::new());
        runs.push(run);
    }
    runs
}

/// The place of the `character`th character of a field of `length` characters, as the run it is
/// in and its number within that run. The place after the last character is in the last run.
pub fn text_position(character: usize, length: usize) -> TextPosition {
    let character = character.min(length);
    let last_run = length.saturating_sub(1) / RUN;
    let run = (character / RUN).min(last_run);
    TextPosition {
        node: NodeId(ADDRESS_TEXT + run as u64),
        character_index: character - run * RUN,
    }
}

/// The number of the character that `position` is at, counted from the start of the field, if
/// the position is in the address field's text.
pub fn character_of(position: TextPosition) -> Option<usize> {
    let run = usize::try_from(position.node.0.checked_sub(ADDRESS_TEXT)?).ok()?;
    Some(run * RUN + position.character_index)
}

/// The caret and selection that an assistive tool asked for, if both ends are in the address
/// field's text. They are kept inside the text of `length` characters.
pub fn caret_asked(selection: TextSelection, length: usize) -> Option<Caret> {
    Some(
        Caret {
            anchor: character_of(selection.anchor)?,
            focus: character_of(selection.focus)?,
        }
        .within(length),
    )
}

/// The controls of [`strings::CONTROLS`] that the tree has no node for, by name: no node of the
/// control's role, or, for a control whose name is fixed, none with that name. The self-check
/// of the window runs this on the tree of the live window, and so do the tests.
pub fn missing_controls(update: &TreeUpdate) -> Vec<&'static str> {
    strings::CONTROLS
        .iter()
        .filter(|control| {
            let role = role_of(control.role);
            !update.nodes.iter().any(|(_, node)| {
                node.role() == role &&
                    node.label().is_some_and(|label| {
                        // A tab is named for the words on it, not for its kind.
                        !label.is_empty() &&
                            (control.role == strings::Role::Tab || label == control.name)
                    })
            })
        })
        .map(|control| control.name)
        .collect()
}

/// The tree as indented text, one node to a line: the name and the role of each. For the
/// self-check's report and for messages when a test fails.
pub fn outline(update: &TreeUpdate) -> String {
    let nodes: HashMap<NodeId, &Node> = update.nodes.iter().map(|(id, node)| (*id, node)).collect();
    let mut out = String::new();
    if let Some(info) = &update.tree {
        outline_node(&nodes, info.root, 0, &mut out);
    }
    out
}

fn outline_node(nodes: &HashMap<NodeId, &Node>, id: NodeId, depth: usize, out: &mut String) {
    let Some(node) = nodes.get(&id) else {
        return;
    };
    out.push_str(&"  ".repeat(depth));
    out.push_str(&format!("{:?}", node.role()));
    if let Some(label) = node.label() {
        out.push_str(&format!(" {label:?}"));
    }
    if let Some(value) = node.value() {
        out.push_str(&format!(" value={value:?}"));
    }
    if node.is_disabled() {
        out.push_str(" (disabled)");
    }
    out.push('\n');
    for child in node.children() {
        outline_node(nodes, *child, depth + 1, out);
    }
}

#[cfg(test)]
mod tests {
    use accesskit_consumer::{NodeRef, Tree, TreeChangeHandler};

    use super::*;
    use crate::broken::line;
    use crate::broken::memory::Memory;
    use crate::notice;
    use crate::page::LoadFailure;
    use crate::panel::Facts;
    use crate::site::Connection;
    use crate::site_button::Blocking;

    struct NoChanges;

    impl TreeChangeHandler for NoChanges {
        fn node_added(&mut self, _node: &NodeRef) {}
        fn node_updated(&mut self, _old: &NodeRef, _new: &NodeRef) {}
        fn focus_moved(&mut self, _old: Option<&NodeRef>, _new: Option<&NodeRef>) {}
        fn node_removed(&mut self, _node: &NodeRef) {}
    }

    fn state() -> State {
        State {
            title: "Page one - Preck".to_owned(),
            tabs: vec!["Page one".to_owned()],
            active_tab: 0,
            can_go_back: true,
            can_go_forward: false,
            can_reload: true,
            address: "http://example.org/".to_owned(),
            caret: None,
            site: crate::site_button::button(Connection::NotEncrypted, Some(Blocking::On), 3),
            panel: None,
            status: Some("Loading...".to_owned()),
            line: None,
            ours: None,
            report: None,
            page_stops: 0,
            focus: Focus::Page,
            page_tree: None,
            settings: None,
            question: None,
            blocked: None,
            notification: None,
            downloads: None,
            downloads_page: None,
            star: Star::default(),
            find: None,
            zoom: None,
            suggestions: None,
            bookmarks: None,
            history: None,
        }
    }

    fn layout() -> Layout {
        let rect = |x0: f64, y0: f64, x1: f64, y1: f64| Rect { x0, y0, x1, y1 };
        Layout {
            scale: 1.5,
            parts: HashMap::from([
                (Part::Tab(0), rect(6.0, 6.0, 120.0, 30.0)),
                (Part::Toolbar, rect(6.0, 36.0, 900.0, 76.0)),
                (Part::Button(Command::Back), rect(6.0, 40.0, 60.0, 72.0)),
                (
                    Part::Button(Command::Forward),
                    rect(66.0, 40.0, 140.0, 72.0),
                ),
                (
                    Part::Button(Command::Reload),
                    rect(146.0, 40.0, 210.0, 72.0),
                ),
                (Part::Site, rect(216.0, 40.0, 340.0, 72.0)),
                (Part::Address, rect(346.0, 40.0, 780.0, 72.0)),
                (Part::Page, rect(6.0, 82.0, 900.0, 600.0)),
                (Part::Status, rect(12.0, 560.0, 200.0, 590.0)),
            ]),
        }
    }

    /// Feeds the update to AccessKit's own reader, as an adapter would. It panics on a tree it
    /// cannot accept.
    fn read(state: &State, layout: &Layout) -> Tree {
        Tree::new(build(state, layout), true)
    }

    /// Every node under `node`, as (role, name, value). A name is what the system calls it:
    /// the value, for a piece of text, and the label for anything else.
    fn walk(node: NodeRef, found: &mut Vec<(Role, Option<String>, Option<String>)>) {
        let name = if node.label_comes_from_value() {
            node.value()
        } else {
            node.label()
        };
        found.push((node.role(), name, node.value()));
        for child in node.children() {
            walk(child, found);
        }
    }

    fn everything(state: &State) -> Vec<(Role, Option<String>, Option<String>)> {
        let tree = read(state, &layout());
        let mut found = Vec::new();
        walk(tree.state().root(), &mut found);
        found
    }

    fn named(found: &[(Role, Option<String>, Option<String>)], role: Role, name: &str) -> bool {
        found
            .iter()
            .any(|(r, n, _)| *r == role && n.as_deref() == Some(name))
    }

    #[test]
    fn every_control_of_the_table_has_a_node_with_its_role() {
        let found = everything(&state());
        for control in strings::CONTROLS {
            let role = role_of(control.role);
            // A tab is named for the words on it, and the table names the kind.
            if control.role == strings::Role::Tab {
                assert!(
                    found.iter().any(|(r, n, _)| *r == role && n.is_some()),
                    "no node of role {role:?} for {control:?}"
                );
            } else {
                assert!(
                    named(&found, role, control.name),
                    "no node named {:?} of role {role:?} for {control:?}\n{}",
                    control.name,
                    outline(&build(&state(), &layout()))
                );
            }
        }
        let update = build(&state(), &layout());
        assert_eq!(
            missing_controls(&update),
            Vec::<&str>::new(),
            "{}",
            outline(&update)
        );
    }

    #[test]
    fn a_tree_that_lacks_a_control_is_noticed() {
        let mut state = state();
        state.tabs.clear();
        assert_eq!(missing_controls(&build(&state, &layout())), [strings::TAB]);
        // Whatever the layout, the controls are there: the places are only for magnifiers.
        let update = build(&State::default(), &Layout::default());
        assert_eq!(missing_controls(&update), [strings::TAB]);
    }

    #[test]
    fn every_button_has_the_name_of_its_command() {
        let found = everything(&state());
        for command in BUTTONS {
            assert!(
                named(&found, Role::Button, command.label()),
                "no button named {:?}",
                command.label()
            );
        }
    }

    #[test]
    fn every_command_has_a_button_or_says_it_has_none() {
        // The commands with no button of the toolbar are the keys, the address field's own Enter,
        // and the two of the site button, which has a node of its own.
        let without: Vec<Command> = Command::ALL
            .into_iter()
            .filter(|command| button_node(*command).is_none())
            .collect();
        assert_eq!(
            without,
            [
                Command::GoToAddress,
                Command::FocusAddress,
                Command::Cancel,
                Command::NextControl,
                Command::PreviousControl,
                Command::SwitchPane,
                Command::PressFocused,
                Command::ShowSiteInformation,
                Command::ToggleBlocking,
                Command::OpenSettings,
                Command::BookmarkPage,
                Command::ShowBookmarks,
                Command::ShowHistory,
                Command::ClearBrowsingData,
                Command::CloseTab,
                Command::NextTab,
                Command::PreviousTab,
                Command::ReopenTab,
                Command::MoveTabLeft,
                Command::MoveTabRight,
                Command::GoToTab(1),
                Command::GoToTab(2),
                Command::GoToTab(3),
                Command::GoToTab(4),
                Command::GoToTab(5),
                Command::GoToTab(6),
                Command::GoToTab(7),
                Command::GoToTab(8),
                Command::GoToLastTab,
                Command::Find,
                Command::ZoomIn,
                Command::ZoomOut,
                Command::OpenDownloads
            ]
        );
        for command in Command::ALL {
            assert_eq!(
                button_node(command).is_some(),
                BUTTONS.contains(&command) ||
                    [
                        Command::NewTab,
                        Command::FindPrevious,
                        Command::FindNext,
                        Command::FindClose,
                        Command::ZoomReset
                    ]
                    .contains(&command),
                "{command:?}"
            );
        }
    }

    #[test]
    fn a_node_finds_its_command_and_only_a_button_does() {
        for command in BUTTONS {
            let node = button_node(command).expect("a button");
            assert_eq!(command_of(node), Some(command));
        }
        for command in [
            Command::FindPrevious,
            Command::FindNext,
            Command::FindClose,
            Command::ZoomReset,
        ] {
            let node = button_node(command).expect("a button");
            assert_eq!(command_of(node), Some(command));
            assert_eq!(focus_of(node, 1), Some(Focus::Button(command)));
        }
        assert_eq!(focus_of(FIND_FIELD, 1), Some(Focus::Find));
        assert_eq!(node_of(Focus::Find), FIND_FIELD);
        assert_eq!(command_of(ADDRESS), None);
        assert_eq!(command_of(PAGE), None);
    }

    /// A page of the web with the find bar open and the page zoomed to 150%
    /// (`docs/design/ux/find-and-zoom.md`, rules FP3 and PZ5).
    fn find_state() -> State {
        State {
            title: "Find page - Preck".to_owned(),
            tabs: vec!["Find page".to_owned()],
            address: "http://127.0.0.1:8733/find.html".to_owned(),
            focus: Focus::Find,
            find: Some(FindFacts {
                query: "needle".to_owned(),
                count: "2 of 3".to_owned(),
            }),
            zoom: Some(ZoomIndicator {
                percent: 150,
                default_percent: 100,
            }),
            ..plain_state()
        }
    }

    #[test]
    fn the_find_bar_and_the_zoom_indicator_are_in_the_tree() {
        let update = build(&find_state(), &Layout::default());
        let text = uia_lines(&update);
        let expected = include_str!("../uia-expected-find-tree.txt")
            .lines()
            .filter(|line| !line.trim_start().starts_with('#') && !line.trim().is_empty())
            .map(|line| format!("{line}\n"))
            .collect::<String>();
        assert_eq!(
            text, expected,
            "the tree of the find bar differs from preck/shell/uia-expected-find-tree.txt; \
             this is what the tree says:\n{text}"
        );
        // The zoom button says what it does, the field has the keyboard, and the count is a
        // polite status.
        let found = build(&find_state(), &Layout::default());
        let zoom = node_named(&found, Role::Button, "Zoom 150%");
        assert_eq!(zoom.description(), Some("Press to go back to 100%"));
        assert_eq!(keyboard_node(&find_state()), FIND_FIELD);
        let count = node_named(&found, Role::Status, strings_find::COUNT);
        assert_eq!(count.live(), Some(Live::Polite));
        // With no text typed there is nothing to count and the steps cannot be pressed.
        let mut empty = find_state();
        empty.find = Some(FindFacts::default());
        let tree = build(&empty, &Layout::default());
        assert!(node_named(&tree, Role::Button, strings_find::NEXT).is_disabled());
        assert!(!node_named(&tree, Role::Button, strings_find::CLOSE).is_disabled());
        assert_eq!(
            Focus::order(&empty)
                .into_iter()
                .filter(|focus| matches!(focus, Focus::Find | Focus::Button(_)))
                .collect::<Vec<_>>(),
            [
                Focus::Button(Command::NewTab),
                Focus::Button(Command::ZoomReset),
                Focus::Find,
                Focus::Button(Command::FindClose),
            ]
        );
        // Closed again, neither is in the tree.
        let none = build(&plain_state(), &Layout::default());
        assert!(
            none.nodes
                .iter()
                .all(|(id, _)| *id != FIND_BAR && *id != ZOOM)
        );
    }

    #[test]
    fn the_address_field_has_its_name_and_its_text() {
        let tree = read(&state(), &layout());
        let tree_state = tree.state();
        let address = tree_state
            .node_by_tree_local_id(ADDRESS, TreeId::ROOT)
            .expect("the address field");
        assert_eq!(address.role(), Role::TextInput);
        assert_eq!(address.label().as_deref(), Some("Address"));
        assert_eq!(address.value().as_deref(), Some("http://example.org/"));
        assert!(address.supports_text_ranges());
        assert_eq!(address.document_range().text(), "http://example.org/");
    }

    #[test]
    fn a_long_address_is_cut_into_runs() {
        // 450 characters, some of them two bytes long.
        let mut state = state();
        state.address = "é/".repeat(225);
        let tree = read(&state, &layout());
        let tree_state = tree.state();
        let address = tree_state
            .node_by_tree_local_id(ADDRESS, TreeId::ROOT)
            .expect("the address field");
        assert_eq!(address.children().count(), 3);
        assert_eq!(address.document_range().text(), state.address);
    }

    #[test]
    fn an_empty_address_is_still_a_field() {
        let mut state = state();
        state.address = String::new();
        let tree = read(&state, &layout());
        let tree_state = tree.state();
        let address = tree_state
            .node_by_tree_local_id(ADDRESS, TreeId::ROOT)
            .expect("the address field");
        assert_eq!(address.document_range().text(), "");
    }

    #[test]
    fn a_button_that_cannot_be_used_is_disabled_and_the_others_can_be_pressed() {
        let tree = read(&state(), &layout());
        let tree_state = tree.state();
        let node = |id| {
            tree_state
                .node_by_tree_local_id(id, TreeId::ROOT)
                .expect("a button")
        };
        assert!(!node(BACK).is_disabled());
        assert!(node(BACK).data().supports_action(Action::Click));
        assert!(node(FORWARD).is_disabled());
        assert!(!node(FORWARD).data().supports_action(Action::Click));
        assert!(node(RELOAD).data().supports_action(Action::Click));
    }

    /// The node of the update with this role and name.
    fn node_named<'a>(update: &'a TreeUpdate, role: Role, name: &str) -> &'a Node {
        &update
            .nodes
            .iter()
            .find(|(_, node)| node.role() == role && node.label() == Some(name))
            .unwrap_or_else(|| panic!("no {role:?} named {name:?}\n{}", outline(update)))
            .1
    }

    fn open_panel(state: &mut State, view: View, count: u32) {
        let page = Facts {
            address: "https://www.example.org/guide/start",
            connection: Connection::Encrypted,
            blocking: Some(Blocking::On),
            count,
            waiting: None,
            view,
            list: None,
            open: &[],
        };
        state.panel = Some(Panel::new(&page));
    }

    #[test]
    fn the_site_button_has_its_name_and_its_description_and_nothing_beside_it() {
        // Rules SA1 and SA3: the name never changes; the words "Not secure" and the number are
        // part of the button, and in no node of their own.
        let state = state();
        let update = build(&state, &layout());
        let button = node_named(&update, Role::Button, "Site information");
        assert_eq!(
            button.description(),
            Some(
                "Not secure. The connection to this site is not encrypted. Blocking is on. 3 requests blocked on this page."
            )
        );
        assert_eq!(button.is_expanded(), Some(false));
        assert!(button.supports_action(Action::Click));
        assert!(button.supports_action(Action::Focus));
        for (_, node) in &update.nodes {
            assert!(
                node.value() != Some(strings::NOT_SECURE) && node.label() != Some("Not secure"),
                "the words are not an element of their own"
            );
        }
        // The toolbar's order: Back, Forward, Reload, the site button, the address field, the star.
        let toolbar = update
            .nodes
            .iter()
            .find(|(id, _)| *id == TOOLBAR)
            .expect("the toolbar");
        assert_eq!(
            toolbar.1.children(),
            [BACK, FORWARD, RELOAD, SITE_BUTTON, ADDRESS, STAR]
        );
        // Whatever the page, the tree is one AccessKit's reader accepts.
        read(&state, &layout());
    }

    #[test]
    fn the_site_button_says_when_its_panel_is_open() {
        let mut state = state();
        open_panel(&mut state, View::Main, 11);
        let update = build(&state, &layout());
        assert_eq!(
            node_named(&update, Role::Button, "Site information").is_expanded(),
            Some(true)
        );
    }

    #[test]
    fn the_panel_is_a_dialog_with_a_heading_groups_and_a_switch() {
        let mut state = state();
        open_panel(&mut state, View::Main, 11);
        state.focus = Focus::Heading;
        let update = build(&state, &layout());
        // Rule SA4: a dialog named "Site information", described by the first line about the
        // connection and the sentence about blocking.
        let dialog = node_named(&update, Role::Dialog, "Site information");
        assert_eq!(
            dialog.description(),
            Some("The connection is encrypted. Blocking is on. 11 requests blocked on this page.")
        );
        // The heading is the site name, has the keyboard, and the window's tree says so.
        assert_eq!(
            node_named(&update, Role::Heading, "example.org").label(),
            Some("example.org")
        );
        assert_eq!(update.focus, PANEL_HEADING);
        for group in [
            "Connection",
            "Blocking",
            "What this site may do",
            "Site not working?",
        ] {
            node_named(&update, Role::Group, group);
        }
        // Rule SA8: the switch has its own type, a name that does not change, and a state.
        let switch = node_named(&update, Role::Switch, "Block ads and trackers on this site");
        assert_eq!(switch.toggled(), Some(Toggled::True));
        assert_eq!(
            switch.description(),
            Some("Changing this reloads the page.")
        );
        // Rule SA5: "Show" is named for the word that is drawn, and the sentence beside it is its
        // description.
        let show = node_named(&update, Role::Button, "Show what was blocked");
        assert_eq!(show.description(), Some("11 requests blocked on this page"));
        // The window's tree and the panel's are one tree that the reader accepts, with the
        // keyboard on each control in turn.
        for control in state.panel.as_ref().expect("a panel").controls() {
            state.focus = Focus::Panel(control);
            assert_eq!(build(&state, &layout()).focus, control_node(control));
            read(&state, &layout());
        }
    }

    #[test]
    fn the_list_of_what_was_blocked_is_a_list_of_buttons_and_items() {
        use preck_blocker::policy::Cause;
        use preck_blocker::{Answer, RequestKind};

        use crate::counter::Counter;
        let mut counter = Counter::new();
        for _ in 0..3 {
            counter.answered(
                Cause::Page,
                Answer::Stop,
                RequestKind::Image,
                "https://tracker.example/pixel.gif?n=1",
            );
        }
        let list = counter.list();
        let open = [0];
        let page = Facts {
            address: "https://example.org/",
            connection: Connection::Encrypted,
            blocking: Some(Blocking::On),
            count: counter.count(),
            waiting: None,
            view: View::List,
            list: Some(&list),
            open: &open,
        };
        let mut state = state();
        state.panel = Some(Panel::new(&page));
        let update = build(&state, &layout());
        // Rule SA9.
        let list_node = node_named(&update, Role::List, "Blocked on this page");
        assert_eq!(
            list_node.description(),
            Some("3 requests to 1 site were blocked on this page.")
        );
        let site = node_named(&update, Role::Button, "tracker.example, 3 requests");
        assert_eq!(site.is_expanded(), Some(true));
        node_named(
            &update,
            Role::ListItem,
            "image, https://tracker.example/pixel.gif?n=1, 3 times",
        );
        read(&state, &layout());
    }

    #[test]
    fn a_control_of_the_panel_and_its_node_stand_for_each_other() {
        for control in [
            Control::Switch,
            Control::Show,
            Control::Reload,
            Control::StepOne,
            Control::Back,
            Control::CopyList,
            Control::UpdateList,
            Control::Site(0),
            Control::Site(7),
        ] {
            assert_eq!(control_of(control_node(control)), Some(control));
            assert_eq!(
                focus_of(control_node(control), 1),
                Some(Focus::Panel(control))
            );
        }
        assert_eq!(focus_of(SITE_BUTTON, 1), Some(Focus::Site));
        assert_eq!(focus_of(PANEL_HEADING, 1), Some(Focus::Heading));
        // The dialog is not a control, and the nodes of the address field's text are not either.
        assert_eq!(control_of(PANEL), None);
        assert_eq!(control_of(NodeId(ADDRESS_TEXT)), None);
    }

    #[test]
    fn the_status_is_a_live_region_with_its_text() {
        let mut state = state();
        let tree = read(&state, &layout());
        let tree_state = tree.state();
        let status = tree_state
            .node_by_tree_local_id(STATUS, TreeId::ROOT)
            .expect("the status line");
        assert_eq!(status.role(), Role::Status);
        assert_eq!(status.label().as_deref(), Some("Status"));
        assert_eq!(status.live(), Live::Polite);
        assert!(named(&everything(&state), Role::Label, "Loading..."));

        // With nothing to say, the line is still there, and says nothing.
        state.status = None;
        let found = everything(&state);
        assert!(named(&found, Role::Status, "Status"));
        assert!(!named(&found, Role::Label, "Loading..."));
    }

    #[test]
    fn every_tab_is_named_for_its_words_and_the_active_one_is_selected() {
        let mut state = state();
        state.tabs = vec!["Page one".to_owned(), "New tab".to_owned()];
        state.active_tab = 1;
        let tree = read(&state, &layout());
        let tree_state = tree.state();
        let first = tree_state
            .node_by_tree_local_id(NodeId(TAB_FIRST), TreeId::ROOT)
            .expect("the first tab");
        let second = tree_state
            .node_by_tree_local_id(NodeId(TAB_FIRST + 1), TreeId::ROOT)
            .expect("the second tab");
        assert_eq!(first.role(), Role::Tab);
        assert_eq!(first.label().as_deref(), Some("Page one"));
        assert_eq!(first.is_selected(), Some(false));
        assert_eq!(second.label().as_deref(), Some("New tab"));
        assert_eq!(second.is_selected(), Some(true));
    }

    #[test]
    fn the_row_of_tabs_is_where_its_tabs_are() {
        let mut state = state();
        state.tabs = vec!["Page one".to_owned(), "New tab".to_owned()];
        let mut layout = layout();
        layout.scale = 1.0;
        layout.parts.insert(
            Part::Tab(1),
            Rect {
                x0: 126.0,
                y0: 6.0,
                x1: 200.0,
                y1: 30.0,
            },
        );
        let tree = read(&state, &layout);
        let tree_state = tree.state();
        let row = tree_state
            .node_by_tree_local_id(TAB_LIST, TreeId::ROOT)
            .expect("the row of tabs");
        assert_eq!(
            row.bounding_box(),
            Some(Rect {
                x0: 6.0,
                y0: 6.0,
                x1: 200.0,
                y1: 30.0
            })
        );
    }

    #[test]
    fn every_node_that_a_person_meets_has_a_name() {
        // The words of the window, in a tree with every optional part present.
        let tree = read(&state(), &layout());
        fn check(node: NodeRef) {
            let needs_a_name = !matches!(
                node.role(),
                Role::TextRun | Role::Label | Role::GenericContainer
            );
            if needs_a_name {
                let name = node.label().unwrap_or_default();
                assert!(!name.is_empty(), "a {:?} has no name", node.role());
            }
            for child in node.children() {
                check(child);
            }
        }
        check(tree.state().root());
    }

    #[test]
    fn the_window_has_its_title_and_the_controls_are_in_the_order_they_are_drawn() {
        let tree = read(&state(), &layout());
        let root = tree.state().root();
        assert_eq!(root.role(), Role::Window);
        assert_eq!(root.label().as_deref(), Some("Page one - Preck"));
        let roles: Vec<Role> = root.children().map(|child| child.role()).collect();
        assert_eq!(
            roles,
            [Role::TabList, Role::Toolbar, Role::Group, Role::Status]
        );
        let toolbar = root.children().nth(1).expect("the toolbar");
        let toolbar_roles: Vec<Role> = toolbar.children().map(|child| child.role()).collect();
        assert_eq!(
            toolbar_roles,
            [
                Role::Button,
                Role::Button,
                Role::Button,
                Role::Button,
                Role::TextInput,
                Role::Button
            ]
        );
    }

    #[test]
    fn a_control_is_where_the_window_draws_it() {
        let tree = read(&state(), &layout());
        let tree_state = tree.state();
        let back = tree_state
            .node_by_tree_local_id(BACK, TreeId::ROOT)
            .expect("the Back button");
        // Logical (6, 40) to (60, 72), at one and a half physical pixels to a logical one.
        assert_eq!(
            back.bounding_box(),
            Some(Rect {
                x0: 9.0,
                y0: 60.0,
                x1: 90.0,
                y1: 108.0
            })
        );
    }

    #[test]
    fn a_second_tree_is_accepted_after_a_change() {
        let mut state = state();
        let mut tree = read(&state, &layout());
        state.address = "https://example.com/two".to_owned();
        state.status = None;
        state.can_go_forward = true;
        tree.update_and_process_changes(build(&state, &layout()), &mut NoChanges);
        let mut found = Vec::new();
        walk(tree.state().root(), &mut found);
        assert!(found.iter().any(|(role, _, value)| {
            *role == Role::TextInput && value.as_deref() == Some("https://example.com/two")
        }));
    }

    #[test]
    fn the_tree_says_where_the_keyboard_is() {
        // A window opens with the keyboard on the page.
        let tree = read(&state(), &layout());
        let focus = tree.state().focus().expect("a focused node");
        assert_eq!(focus.role(), Role::Group);
        assert_eq!(focus.label().as_deref(), Some("Page"));
    }

    /// The node that the tree reports as having the keyboard, with its name.
    fn focused(state: &State) -> (NodeId, Option<String>) {
        let tree = read(state, &layout());
        let tree_state = tree.state();
        let node = tree_state.focus().expect("a focused node");
        assert!(node.is_focused());
        (node.locate().0, node.label())
    }

    #[test]
    fn the_node_that_has_the_keyboard_follows_the_control_that_has_it() {
        let mut state = state();
        state.tabs = vec!["Page one".to_owned(), "New tab".to_owned()];
        state.can_go_forward = true;
        let expected = [
            (Focus::Tab(0), "Page one"),
            (Focus::Tab(1), "New tab"),
            (Focus::Button(Command::NewTab), "Open a new tab"),
            (Focus::Button(Command::Back), "Back"),
            (Focus::Button(Command::Forward), "Forward"),
            (Focus::Button(Command::Reload), "Reload"),
            (Focus::Site, "Site information"),
            (Focus::Address, "Address"),
            (Focus::Page, "Page"),
        ];
        // Every control that Tab visits is there, and each is reported as the one that has the
        // keyboard when it has it.
        assert_eq!(
            Focus::order(&state),
            expected.map(|(focus, _)| focus).to_vec()
        );
        for (focus, name) in expected {
            state.focus = focus;
            let (node, label) = focused(&state);
            assert_eq!(node, node_of(focus), "{focus:?}");
            assert_eq!(label.as_deref(), Some(name), "{focus:?}");
            assert_eq!(focus_of(node, state.tabs.len()), Some(focus));
        }
    }

    #[test]
    fn every_control_that_can_take_the_keyboard_says_so() {
        let mut state = state();
        state.can_go_forward = true;
        let tree = read(&state, &layout());
        let tree_state = tree.state();
        for focus in Focus::order(&state) {
            let node = tree_state
                .node_by_tree_local_id(node_of(focus), TreeId::ROOT)
                .expect("a node");
            assert!(node.data().supports_action(Action::Focus), "{focus:?}");
        }
        // A button that cannot be pressed does not, and Tab does not stop there.
        state.can_go_forward = false;
        let tree = read(&state, &layout());
        let tree_state = tree.state();
        let forward = tree_state
            .node_by_tree_local_id(FORWARD, TreeId::ROOT)
            .expect("the Forward button");
        assert!(!forward.data().supports_action(Action::Focus));
        assert!(!Focus::order(&state).contains(&Focus::Button(Command::Forward)));
    }

    #[test]
    fn a_node_that_is_not_a_control_does_not_take_the_keyboard() {
        for node in [WINDOW, TAB_LIST, TOOLBAR, STATUS, STATUS_TEXT, PANEL] {
            assert_eq!(focus_of(node, 1), None, "{node:?}");
        }
        assert_eq!(focus_of(NodeId(ADDRESS_TEXT), 1), None);
        // The second tab is not there in a window that has one.
        assert_eq!(focus_of(NodeId(TAB_FIRST + 1), 1), None);
    }

    #[test]
    fn the_keyboard_is_never_reported_on_a_node_that_is_not_there() {
        // A button that was disabled while it had the keyboard: the tree reports the control
        // that took its place, and AccessKit's own reader accepts the tree.
        let mut state = state();
        state.can_go_back = false;
        state.focus = Focus::Button(Command::Back);
        assert_eq!(focused(&state).0, ADDRESS);
        // And a tab that has gone.
        state.focus = Focus::Tab(7);
        assert_eq!(focused(&state).0, NodeId(TAB_FIRST));
    }

    #[test]
    fn the_keyboard_moving_makes_a_tree_that_a_second_update_accepts() {
        let mut state = state();
        let mut tree = read(&state, &layout());
        for focus in Focus::order(&state) {
            state.focus = focus;
            tree.update_and_process_changes(build(&state, &layout()), &mut NoChanges);
            let tree_state = tree.state();
            assert_eq!(
                tree_state.focus().expect("a focused node").locate().0,
                node_of(focus)
            );
        }
    }

    /// The text that the tree says is selected in the address field, and whether the selection
    /// is only a caret. `None` if the tree reports no caret.
    fn selected(state: &State) -> Option<(String, bool)> {
        let tree = read(state, &layout());
        let tree_state = tree.state();
        let address = tree_state
            .node_by_tree_local_id(ADDRESS, TreeId::ROOT)
            .expect("the address field");
        let range = address.text_selection()?;
        Some((range.text(), range.is_degenerate()))
    }

    /// The characters before the focus of the selection, which is where the caret is.
    fn caret_after(state: &State) -> Option<String> {
        let tree = read(state, &layout());
        let tree_state = tree.state();
        let address = tree_state
            .node_by_tree_local_id(ADDRESS, TreeId::ROOT)
            .expect("the address field");
        let focus = address.text_selection_focus()?;
        let mut range = address.document_range();
        range.set_end(focus);
        Some(range.text())
    }

    #[test]
    fn the_address_field_says_where_its_caret_is_and_what_is_selected() {
        let mut state = state();
        // No caret known yet: the tree has none.
        assert_eq!(selected(&state), None);

        state.address = "https://example.org/third".to_owned();
        state.caret = Some(Caret {
            anchor: 8,
            focus: 15,
        });
        assert_eq!(selected(&state), Some(("example".to_owned(), false)));
        assert_eq!(caret_after(&state).as_deref(), Some("https://example"));

        // Only a caret, after the twentieth character.
        state.caret = Some(Caret::at(20));
        assert_eq!(selected(&state), Some((String::new(), true)));
        assert_eq!(caret_after(&state).as_deref(), Some("https://example.org/"));

        // Everything selected, as when the keyboard arrives in the field.
        state.caret = Some(Caret {
            anchor: 0,
            focus: 25,
        });
        assert_eq!(selected(&state).map(|(text, _)| text), Some(state.address));
    }

    #[test]
    fn a_caret_at_the_end_or_in_an_empty_field_is_somewhere_a_reader_can_find() {
        let mut state = state();
        state.caret = Some(Caret::at(19));
        assert_eq!(caret_after(&state).as_deref(), Some("http://example.org/"));
        state.address = String::new();
        state.caret = Some(Caret::at(0));
        assert_eq!(selected(&state), Some((String::new(), true)));
        // A caret that is further than the text (the text was shortened under it) is brought
        // back to the end, and AccessKit's reader accepts the tree.
        state.address = "ab".to_owned();
        state.caret = Some(Caret::at(40));
        assert_eq!(caret_after(&state).as_deref(), Some("ab"));
    }

    #[test]
    fn the_caret_is_found_in_a_long_address_that_is_in_several_runs() {
        let mut state = state();
        // 450 characters, some of them two bytes long: three runs.
        state.address = "é/".repeat(225);
        for place in [0, 199, 200, 201, 399, 400, 449, 450] {
            state.caret = Some(Caret::at(place));
            let before = caret_after(&state).expect("a caret");
            assert_eq!(field::length(&before), place, "caret at {place}");
        }
        state.caret = Some(Caret {
            anchor: 449,
            focus: 450,
        });
        assert_eq!(selected(&state), Some(("/".to_owned(), false)));
        // A selection that goes from the first run to the last.
        state.caret = Some(Caret {
            anchor: 150,
            focus: 420,
        });
        let (text, _) = selected(&state).expect("a selection");
        assert_eq!(field::length(&text), 270);
    }

    #[test]
    fn an_accent_does_not_count_as_a_character_of_its_own() {
        let mut state = state();
        // "e", an accent, "x", "y": three characters, the first of three bytes.
        state.address = "e\u{301}xy".to_owned();
        state.caret = Some(Caret {
            anchor: 0,
            focus: 1,
        });
        assert_eq!(selected(&state), Some(("e\u{301}".to_owned(), false)));
        state.caret = Some(Caret::at(2));
        assert_eq!(caret_after(&state).as_deref(), Some("e\u{301}x"));
    }

    #[test]
    fn a_caret_that_goes_backwards_is_kept_as_it_was() {
        // The end that moves is before the end that stays, as after Shift+Left.
        let mut state = state();
        state.address = "https://example.org/third".to_owned();
        state.caret = Some(Caret {
            anchor: 15,
            focus: 8,
        });
        let tree = read(&state, &layout());
        let tree_state = tree.state();
        let address = tree_state
            .node_by_tree_local_id(ADDRESS, TreeId::ROOT)
            .expect("the address field");
        let anchor = address.text_selection_anchor().expect("an anchor");
        let focus = address.text_selection_focus().expect("a focus");
        assert_eq!(
            (
                anchor.to_global_utf16_index(),
                focus.to_global_utf16_index()
            ),
            (15, 8)
        );
    }

    #[test]
    fn the_address_field_can_be_changed_from_outside_and_says_so() {
        let tree = read(&state(), &layout());
        let tree_state = tree.state();
        let address = tree_state
            .node_by_tree_local_id(ADDRESS, TreeId::ROOT)
            .expect("the address field");
        let data = address.data();
        for action in [Action::Focus, Action::SetValue, Action::SetTextSelection] {
            assert!(data.supports_action(action), "{action:?}");
        }
        // The page and the buttons cannot be typed into.
        let page = tree_state
            .node_by_tree_local_id(PAGE, TreeId::ROOT)
            .expect("the page");
        assert!(!page.data().supports_action(Action::SetValue));
    }

    #[test]
    fn a_place_in_the_text_is_turned_into_a_character_number_and_back() {
        for (length, character) in [
            (0, 0),
            (5, 3),
            (200, 200),
            (201, 200),
            (450, 449),
            (450, 450),
        ] {
            let position = text_position(character, length);
            assert_eq!(
                character_of(position),
                Some(character),
                "{character}/{length}"
            );
        }
        // A place after the end is the end.
        assert_eq!(character_of(text_position(99, 5)), Some(5));
        // A place that is not in the address field's text is none.
        let elsewhere = TextPosition {
            node: PAGE,
            character_index: 0,
        };
        assert_eq!(character_of(elsewhere), None);
        let selection = TextSelection {
            anchor: elsewhere,
            focus: text_position(1, 5),
        };
        assert_eq!(caret_asked(selection, 5), None);
        let selection = TextSelection {
            anchor: text_position(8, 25),
            focus: text_position(15, 25),
        };
        assert_eq!(
            caret_asked(selection, 25),
            Some(Caret {
                anchor: 8,
                focus: 15
            })
        );
        // And one that asks for more than there is.
        assert_eq!(
            caret_asked(selection, 10),
            Some(Caret {
                anchor: 8,
                focus: 10
            })
        );
    }

    #[test]
    fn with_no_page_tree_the_page_group_is_empty() {
        let tree = read(&state(), &layout());
        let tree_state = tree.state();
        let page = tree_state
            .node_by_tree_local_id(PAGE, TreeId::ROOT)
            .expect("the page");
        assert_eq!(page.role(), Role::Group);
        assert_eq!(page.children().count(), 0);
        assert!(
            tree_state
                .node_by_tree_local_id(PAGE_GRAFT, TreeId::ROOT)
                .is_none()
        );
    }

    fn page_tree(sent: bool, shown: bool) -> Option<PageTree> {
        Some(PageTree {
            id: TreeId(accesskit::Uuid::from_bytes([9; 16])),
            sent,
            shown,
        })
    }

    #[test]
    fn a_page_tree_hangs_from_the_graft_below_the_page_group() {
        let mut state = state();
        state.page_tree = page_tree(false, true);
        let tree = read(&state, &layout());
        let tree_state = tree.state();
        let graft = tree_state
            .node_by_tree_local_id(PAGE_GRAFT, TreeId::ROOT)
            .expect("the graft");
        assert!(graft.is_graft());
        assert_eq!(
            graft.data().tree_id(),
            page_tree(false, true).map(|tree| tree.id)
        );
        let page = tree_state
            .node_by_tree_local_id(PAGE, TreeId::ROOT)
            .expect("the page");
        assert_eq!(page.role(), Role::Group);
        assert_eq!(page.label().as_deref(), Some("Page"));
        // Windows' own controls stay where they were, and the page is still the third.
        let roles: Vec<Role> = tree_state
            .root()
            .children()
            .map(|child| child.role())
            .collect();
        assert_eq!(
            roles,
            [Role::TabList, Role::Toolbar, Role::Group, Role::Status]
        );
        // The graft exists before the page's first tree: the engine's trees may follow at once.
        assert_eq!(
            missing_controls(&build(&state, &layout())),
            Vec::<&str>::new()
        );
    }

    #[test]
    fn the_keyboard_goes_to_the_graft_only_when_the_page_has_it_and_its_tree_is_there() {
        let mut state = state();
        // The page's tree is asked for but has not arrived: the keyboard stays on the group.
        state.page_tree = page_tree(false, true);
        assert_eq!(focused(&state).0, PAGE);
        // Arrived: AccessKit would stop the program if the keyboard were on a graft with no tree,
        // which is why it was not put there before. Here nothing of the page is in the reader,
        // so the reader's focus is the graft's place; what matters is the id in the update.
        state.page_tree = page_tree(true, true);
        assert_eq!(build(&state, &layout()).focus, PAGE_GRAFT);
        // A window's own page is what is shown: the engine's blank page behind it has nothing
        // to give the keyboard to.
        state.page_tree = page_tree(true, false);
        assert_eq!(build(&state, &layout()).focus, PAGE);
        // Another control has it: it stays there.
        state.page_tree = page_tree(true, true);
        state.focus = Focus::Address;
        assert_eq!(build(&state, &layout()).focus, ADDRESS);
    }

    #[test]
    fn the_graft_is_hidden_while_the_window_shows_one_of_its_own_pages() {
        let mut state = state();
        state.page_tree = page_tree(true, false);
        let tree = read(&state, &layout());
        let holder = tree
            .state()
            .node_by_tree_local_id(PAGE_HOLDER, TreeId::ROOT)
            .expect("the holder");
        assert!(holder.is_hidden());
        state.page_tree = page_tree(true, true);
        // The keyboard is not on the page here: AccessKit stops at a focused graft whose tree it
        // has not been given, and this test gives it none.
        state.focus = Focus::Address;
        let tree = read(&state, &layout());
        let holder = tree
            .state()
            .node_by_tree_local_id(PAGE_HOLDER, TreeId::ROOT)
            .expect("the holder");
        assert!(!holder.is_hidden());
    }

    #[test]
    fn the_tree_with_a_caret_is_one_a_second_update_accepts() {
        let mut state = state();
        let mut tree = read(&state, &layout());
        state.address = "https://example.org/third".to_owned();
        for caret in [
            Caret::at(25),
            Caret::at(0),
            Caret {
                anchor: 8,
                focus: 15,
            },
        ] {
            state.caret = Some(caret);
            tree.update_and_process_changes(build(&state, &layout()), &mut NoChanges);
        }
        state.address = "x".to_owned();
        tree.update_and_process_changes(build(&state, &layout()), &mut NoChanges);
    }

    // ---------- the page of settings (issue #285) ----------

    /// What UI Automation calls the type of a role (`accesskit_windows`, `control_type`), for the
    /// roles that the window and the page of settings use.
    fn uia_type(role: Role) -> &'static str {
        match role {
            Role::Window => "Window",
            Role::TabList => "Tab",
            Role::Tab => "TabItem",
            Role::Toolbar => "ToolBar",
            Role::Button | Role::Switch => "Button",
            Role::TextInput | Role::SearchInput => "Edit",
            Role::Group | Role::RadioGroup | Role::GenericContainer => "Group",
            Role::Status => "StatusBar",
            Role::Document => "Document",
            Role::Label | Role::Heading => "Text",
            Role::List => "List",
            Role::ListItem | Role::ListBoxOption => "ListItem",
            Role::ComboBox => "ComboBox",
            Role::RadioButton => "RadioButton",
            Role::CheckBox => "CheckBox",
            Role::Dialog => "Window",
            Role::Alert => "Text",
            other => panic!("no UI Automation type for {other:?} in this test"),
        }
    }

    /// The tree as `preck/shell/uia-expected-settings-tree.txt` writes it: the type that UI
    /// Automation gives each node, its name (for a label, its text), and for the address field its
    /// value, two spaces of indentation for each step in.
    fn uia_lines(update: &TreeUpdate) -> String {
        let nodes: HashMap<NodeId, &Node> =
            update.nodes.iter().map(|(id, node)| (*id, node)).collect();
        fn walk(nodes: &HashMap<NodeId, &Node>, id: NodeId, depth: usize, out: &mut String) {
            let Some(node) = nodes.get(&id) else {
                return;
            };
            // The runs of text of the address field are the field's own text, and UI Automation
            // gives the field no children for them.
            if node.is_hidden() || node.role() == Role::TextRun {
                return;
            }
            let name = if node.role() == Role::Label {
                node.value().unwrap_or_default()
            } else {
                node.label().unwrap_or_default()
            };
            out.push_str(&"  ".repeat(depth));
            out.push_str(&format!("{} {name:?}", uia_type(node.role())));
            if node.role() == Role::TextInput {
                out.push_str(&format!(" value={:?}", node.value().unwrap_or_default()));
            }
            out.push('\n');
            for child in node.children() {
                walk(nodes, *child, depth + 1, out);
            }
        }
        let mut out = String::new();
        if let Some(info) = &update.tree {
            walk(&nodes, info.root, 0, &mut out);
        }
        out
    }

    /// The window as the Windows run starts it: `preck-shell.exe --profile FOLDER about:settings`,
    /// with no lists, and so with the line that says that nothing is blocked.
    fn settings_state() -> State {
        use crate::settings::describe::{describe, has_keyboard};
        use crate::settings::keys::Keymap;
        use crate::settings::page::{Facts, OpenAt, Page};
        use crate::settings::profile::Profile;
        use crate::settings::window;
        let context = window::context();
        let facts = Facts {
            version: "0.1.0".to_owned(),
            notices: vec![strings::settings::BLOCKER_NOT_STARTED.to_owned()],
            ..Facts::default()
        };
        let _ = Keymap::model();
        let page = Page::open(
            context.clone(),
            window::keymap(),
            Profile::new(&context),
            facts,
            OpenAt::Menu,
        );
        let items = describe(&page);
        let keyboard = items.iter().position(|item| has_keyboard(&page, item));
        State {
            title: "Settings - Preck".to_owned(),
            tabs: vec!["Settings".to_owned()],
            active_tab: 0,
            can_go_back: false,
            can_go_forward: false,
            can_reload: false,
            address: "about:settings".to_owned(),
            caret: None,
            site: crate::site_button::button(Connection::NotEncrypted, None, 0),
            panel: None,
            status: None,
            line: None,
            ours: None,
            report: None,
            page_stops: 0,
            focus: Focus::Page,
            page_tree: None,
            settings: Some(SettingsTree { items, keyboard }),
            question: None,
            blocked: None,
            notification: None,
            downloads: None,
            downloads_page: None,
            star: Star::default(),
            find: None,
            zoom: None,
            suggestions: None,
            bookmarks: None,
            history: None,
        }
    }

    #[test]
    fn the_page_of_settings_is_a_document_in_the_page_group_with_its_categories_and_controls() {
        let update = build(&settings_state(), &Layout::default());
        let text = uia_lines(&update);
        // What the Windows run compares with what UI Automation reports of the window
        // (`preck/shell/uia-expected-settings-tree.txt`, issue #285).
        let expected = include_str!("../uia-expected-settings-tree.txt")
            .lines()
            .filter(|line| !line.trim_start().starts_with('#') && !line.trim().is_empty())
            .map(|line| format!("{line}\n"))
            .collect::<String>();
        assert_eq!(
            text, expected,
            "the tree of the page of settings differs from preck/shell/uia-expected-settings-tree.txt; \
             this is what the tree says:\n{text}"
        );
    }

    /// A window with nothing on its page, to build the states of the tests of bookmarks from.
    fn plain_state() -> State {
        State {
            settings: None,
            ..settings_state()
        }
    }

    /// The window as the Windows run starts it for the page of bookmarks, with a new profile
    /// folder: no bookmarks yet (`preck-shell.exe --profile FOLDER about:bookmarks`, issue #345).
    fn bookmarks_state() -> State {
        use crate::bookmarks::describe::{describe, keyboard_index};
        use crate::bookmarks::model::Bookmarks;
        use crate::bookmarks::page::Page;
        let page = Page::new(Bookmarks::default(), None);
        let items = describe(&page);
        let keyboard = keyboard_index(&page, &items);
        State {
            title: "Bookmarks - Preck".to_owned(),
            tabs: vec!["Bookmarks".to_owned()],
            address: "about:bookmarks".to_owned(),
            focus: Focus::Page,
            bookmarks: Some(BookmarksTree { items, keyboard }),
            ..plain_state()
        }
    }

    #[test]
    fn the_page_of_bookmarks_is_a_document_in_the_page_group_with_its_search_and_its_list() {
        let update = build(&bookmarks_state(), &Layout::default());
        let text = uia_lines(&update);
        // What the Windows run compares with what UI Automation reports of the window
        // (`preck/shell/uia-expected-bookmarks-tree.txt`, issue #345).
        let expected = include_str!("../uia-expected-bookmarks-tree.txt")
            .lines()
            .filter(|line| !line.trim_start().starts_with('#') && !line.trim().is_empty())
            .map(|line| format!("{line}\n"))
            .collect::<String>();
        assert_eq!(
            text, expected,
            "the tree of the page of bookmarks differs from preck/shell/uia-expected-bookmarks-tree.txt; \
             this is what the tree says:\n{text}"
        );
    }

    /// The window as the Windows run starts it for the page of history, with a profile folder
    /// that has no list yet (`preck-shell.exe --profile FOLDER about:history`, issue #358).
    fn history_state() -> State {
        use crate::history::describe::{describe, keyboard_index};
        use crate::history::page::Page;
        let page = Page::new(Default::default(), None);
        let items = describe(&page);
        let keyboard = keyboard_index(&page, &items);
        State {
            title: "History - Preck".to_owned(),
            tabs: vec!["History".to_owned()],
            address: "about:history".to_owned(),
            focus: Focus::Page,
            history: Some(HistoryTree { items, keyboard }),
            ..plain_state()
        }
    }

    #[test]
    fn the_page_of_history_is_a_document_in_the_page_group_with_its_search_and_its_list() {
        let update = build(&history_state(), &Layout::default());
        let text = uia_lines(&update);
        // What the Windows run compares with what UI Automation reports of the window
        // (`preck/shell/uia-expected-history-tree.txt`, issue #358).
        let expected = include_str!("../uia-expected-history-tree.txt")
            .lines()
            .filter(|line| !line.trim_start().starts_with('#') && !line.trim().is_empty())
            .map(|line| format!("{line}\n"))
            .collect::<String>();
        assert_eq!(
            text, expected,
            "the tree of the page of history differs from preck/shell/uia-expected-history-tree.txt; \
             this is what the tree says:\n{text}"
        );
    }

    /// A page of the web that is kept has a star that says it can be edited, and one that is not
    /// kept says it can be added; a page that cannot be kept has a star that is not pressable.
    #[test]
    fn the_star_is_named_for_what_it_does_and_is_off_for_a_page_that_cannot_be_kept() {
        let mut state = State {
            address: "https://example.org/".to_owned(),
            star: Star {
                available: true,
                kept: false,
            },
            ..plain_state()
        };
        let add = build(&state, &Layout::default());
        assert!(!node_named(&add, Role::Button, strings::bookmarks::STAR_ADD).is_disabled());
        state.star.kept = true;
        let edit = build(&state, &Layout::default());
        assert!(!node_named(&edit, Role::Button, strings::bookmarks::STAR_EDIT).is_disabled());
        state.star = Star::default();
        let none = build(&state, &Layout::default());
        let star = node_named(&none, Role::Button, strings::bookmarks::STAR_ADD);
        assert!(star.is_disabled());
        assert_eq!(star.description(), Some(strings::bookmarks::STAR_NONE));
    }

    /// The window as the Windows run starts it for the question: a page of a server on the
    /// loopback address, with a note in the profile that an allowance for the location was taken
    /// back, and the question opened from the panel's row (`Show the question`).
    fn question_state() -> State {
        State {
            title: "Question page - Preck".to_owned(),
            tabs: vec!["Question page".to_owned()],
            address: "http://127.0.0.1:8731/question.html".to_owned(),
            site: crate::site_button::button(Connection::ThisComputer, Some(Blocking::On), 0),
            question: Some(Question::new(
                &[crate::permission::Kind::Notifications],
                "127.0.0.1:8731",
                false,
                Some(8),
            )),
            focus: Focus::Question(QuestionStop::Sentence),
            status: None,
            ..state()
        }
    }

    #[test]
    fn the_question_for_the_location_has_the_second_line_that_names_the_place_or_says_none() {
        // The tree that the Windows run compares with the window for the question for the
        // location, with no place chosen (rule LQ2): the second line is a text of the dialog,
        // between the sentence and the line of an allowance that was taken back.
        let state = State {
            address: "http://127.0.0.1:8731/question.html".to_owned(),
            question: Some(Question::new(
                &[crate::permission::Kind::Location],
                "127.0.0.1:8731",
                false,
                Some(8),
            )),
            ..question_state()
        };
        let text = uia_lines(&build(&state, &Layout::default()));
        let expected = include_str!("../uia-expected-location-question-tree.txt")
            .lines()
            .filter(|line| !line.trim_start().starts_with('#') && !line.trim().is_empty())
            .map(|line| format!("{line}\n"))
            .collect::<String>();
        assert_eq!(
            text, expected,
            "the tree of the question for the location differs from \
             preck/shell/uia-expected-location-question-tree.txt; this is what the tree \
             says:\n{text}"
        );

        // With a place (rule LQ1) the line names it, and it is the second line of the dialog.
        let state = State {
            question: Some(Question::for_place(
                &[crate::permission::Kind::Location],
                "127.0.0.1:8731",
                false,
                None,
                Some("Tampere, Finland"),
            )),
            ..state
        };
        let text = uia_lines(&build(&state, &Layout::default()));
        assert!(
            text.contains(
                "    Text \"It will be told the place you chose: Tampere, Finland. You can \
                 change the place in Settings.\"\n"
            ),
            "{text}"
        );
        assert!(!text.contains("You have not chosen a place yet."), "{text}");
    }

    #[test]
    fn the_label_for_a_missing_place_stands_in_the_tree_as_the_windows_run_reads_it() {
        // Rule LQ3: a page that is allowed to know the location was told that no position is
        // available because no place is chosen. What the Windows run compares with the window
        // is preck/shell/uia-expected-no-place-tree.txt.
        let state = State {
            title: "Location page - Preck".to_owned(),
            tabs: vec!["Location page".to_owned()],
            address: "http://127.0.0.1:8731/location.html".to_owned(),
            site: crate::site_button::button(Connection::ThisComputer, Some(Blocking::On), 0),
            blocked: Some("No place chosen".to_owned()),
            status: None,
            ..state()
        };
        let text = uia_lines(&build(&state, &Layout::default()));
        let expected = include_str!("../uia-expected-no-place-tree.txt")
            .lines()
            .filter(|line| !line.trim_start().starts_with('#') && !line.trim().is_empty())
            .map(|line| format!("{line}\n"))
            .collect::<String>();
        assert_eq!(
            text, expected,
            "the tree of the label for a missing place differs from \
             preck/shell/uia-expected-no-place-tree.txt; this is what the tree says:\n{text}"
        );
    }

    #[test]
    fn the_question_is_a_dialog_with_its_alert_its_sentence_and_three_answers() {
        // Section 12 of docs/design/ux/permission-prompts.md, as UI Automation reports it. What
        // the Windows run compares with the window is preck/shell/uia-expected-question-tree.txt.
        let update = build(&question_state(), &Layout::default());
        let text = uia_lines(&update);
        let expected = include_str!("../uia-expected-question-tree.txt")
            .lines()
            .filter(|line| !line.trim_start().starts_with('#') && !line.trim().is_empty())
            .map(|line| format!("{line}\n"))
            .collect::<String>();
        assert_eq!(
            text, expected,
            "the tree of the question differs from preck/shell/uia-expected-question-tree.txt; \
             this is what the tree says:\n{text}"
        );
        let nodes: HashMap<NodeId, &Node> =
            update.nodes.iter().map(|(id, node)| (*id, node)).collect();
        // Rule PS2: the question is a dialog, named by its label, described by the sentence and
        // the last line.
        let dialog = nodes[&QUESTION];
        assert_eq!(dialog.role(), Role::Dialog);
        assert_eq!(dialog.label(), Some("Show notifications?"));
        assert_eq!(
            dialog.description(),
            Some(
                "127.0.0.1:8731 wants to show you notifications. You can change your answer later, \
                 in Site information."
            )
        );
        // Rule PS1: the alert says the sentence and how to reach the question, and is announced.
        let alert = nodes[&QUESTION_ALERT];
        assert_eq!(alert.role(), Role::Alert);
        assert_eq!(alert.live(), Some(Live::Assertive));
        assert_eq!(
            alert.label(),
            Some("127.0.0.1:8731 wants to show you notifications. Press F6 to answer.")
        );
        // Rule PS3: each answer is named by the word drawn and described by what it remembers.
        for (answer, tip) in [
            (
                Answer::Block,
                "Refuses this now and on later visits, until you change it.",
            ),
            (
                Answer::Once,
                "Allows this in this tab, until you close the tab or leave 127.0.0.1:8731.",
            ),
            (
                Answer::Always,
                "Allows this now and on later visits. It is taken back if it is not used for 8 weeks.",
            ),
        ] {
            let button = nodes[&answer_node(answer)];
            assert_eq!(button.role(), Role::Button);
            assert_eq!(button.label(), Some(answer.words()));
            assert_eq!(button.description(), Some(tip));
        }
        // The keyboard is on the sentence, which is not a control (rule PK3), and the three
        // answers are not marked as the one that answers (rule PQ11).
        assert_eq!(update.focus, QUESTION_SENTENCE);
        assert!(!nodes[&QUESTION_SENTENCE].supports_action(Action::Click));
        for answer in Answer::ALL {
            assert!(nodes[&answer_node(answer)].supports_action(Action::Click));
            assert!(!nodes[&answer_node(answer)].is_selected().unwrap_or(false));
        }
    }

    /// The window as the Windows run starts it for a notification: a page of a server on the
    /// loopback address that was allowed to show notifications (a profile with an "Always allow"
    /// for it) and shows one when it loads.
    fn notification_state() -> State {
        State {
            title: "Notification page - Preck".to_owned(),
            tabs: vec!["Notification page".to_owned()],
            address: "http://127.0.0.1:8731/notification.html".to_owned(),
            site: crate::site_button::button(Connection::ThisComputer, Some(Blocking::On), 0),
            notification: Some(NotificationCard {
                host: "127.0.0.1:8731".to_owned(),
                title: "Notification shown".to_owned(),
                body: "The page was allowed to show this.".to_owned(),
                waiting: 0,
            }),
            focus: Focus::Page,
            status: None,
            ..state()
        }
    }

    /// The window as the Windows run reads it after a file came from the loopback server: the
    /// button after the address field, and the page of downloads with the one row.
    fn downloads_state(panel: bool, page: bool) -> State {
        use crate::download::{Entry, State as Row};
        use crate::download_list::List;
        use crate::download_page::{Bar, Screen};

        let mut list = List::in_memory();
        list.add(Entry {
            id: 0,
            name: "download-sample.bin".to_owned(),
            folder: "/tmp".to_owned(),
            url: "http://127.0.0.1:8732/download-sample.bin".to_owned(),
            ask_url: String::new(),
            host: "127.0.0.1:8732".to_owned(),
            state: Row::Finished,
            received: 56,
            total: Some(56),
            accepts_ranges: false,
            validator: None,
            referrer: None,
            repeatable: true,
            started: 0,
        });
        let screen = Screen::page(&list);
        State {
            title: "Downloads - Preck".to_owned(),
            tabs: vec!["Downloads".to_owned()],
            address: "about:downloads".to_owned(),
            status: None,
            page_stops: if page { screen.stops().len() } else { 0 },
            downloads: Bar::of(&list, panel),
            downloads_page: page.then_some(screen),
            focus: Focus::Page,
            ..state()
        }
    }

    #[test]
    fn the_page_of_downloads_is_a_document_with_the_row_its_buttons_and_the_one_that_clears() {
        // What the Windows run compares with the window is
        // preck/shell/uia-expected-tree-downloads.txt: the same file, read here as UI Automation
        // would name each control.
        let update = build(&downloads_state(false, true), &Layout::default());
        let text = uia_lines(&update);
        let expected = include_str!("../uia-expected-tree-downloads.txt")
            .lines()
            .filter(|line| !line.trim_start().starts_with('#') && !line.trim().is_empty())
            .map(|line| format!("{line}\n"))
            .collect::<String>();
        // The address field holds `about:downloads` there, as it does in the file, and the
        // tab is named for the page.
        assert_eq!(
            text, expected,
            "the tree of the page of downloads differs from preck/shell/uia-expected-tree-downloads.txt; \
             this is what the tree says:\n{text}"
        );
        // The keyboard reaches each button of the page: they are the stops of a page of ours.
        let stops = crate::download_page::Screen::page(&{
            let mut list = crate::download_list::List::in_memory();
            list.add(crate::download::Entry {
                id: 0,
                name: "a".to_owned(),
                folder: "/tmp".to_owned(),
                url: "http://example.org/a".to_owned(),
                ask_url: String::new(),
                host: "example.org".to_owned(),
                state: crate::download::State::Finished,
                received: 1,
                total: Some(1),
                accepts_ranges: false,
                validator: None,
                referrer: None,
                repeatable: true,
                started: 0,
            });
            list
        })
        .stops()
        .len();
        assert_eq!(stops, 4, "Open, Show in folder, Remove, Clear the list");
        assert_eq!(ours_button_of(ours_button_node(3)), Some(3));
    }

    #[test]
    fn the_downloads_button_and_its_panel_are_a_button_that_expands_and_a_dialog_with_a_list() {
        // Without the panel: a button after the address field that can be opened.
        let closed = build(&downloads_state(false, false), &Layout::default());
        let button = node_named(&closed, Role::Button, "Downloads");
        assert!(button.supports_action(Action::Click));
        assert!(button.supports_action(Action::Focus));
        assert_eq!(button.is_expanded(), Some(false));
        assert!(
            !closed
                .nodes
                .iter()
                .any(|(_, node)| node.role() == Role::Dialog && node.label() == Some("Downloads")),
            "no panel while it is shut"
        );
        // With it: a dialog named for the button, holding the list, the buttons of the row named
        // for what they do and to which file, then "Show all downloads" and "Clear the list".
        let open = build(&downloads_state(true, false), &Layout::default());
        assert_eq!(
            node_named(&open, Role::Button, "Downloads").is_expanded(),
            Some(true)
        );
        let text = uia_lines(&open);
        for line in [
            "Window \"Downloads\"",
            "List \"Downloads\"",
            "ListItem \"download-sample.bin\"",
            "Text \"56 B, finished. From 127.0.0.1:8732\"",
            "Button \"Open: download-sample.bin\"",
            "Button \"Show in folder: download-sample.bin\"",
            "Button \"Remove from the list: download-sample.bin\"",
            "Button \"Show all downloads\"",
            "Button \"Clear the list\"",
        ] {
            assert!(text.contains(line), "{line} is not in\n{text}");
        }
        // The keyboard is on the panel's buttons by their number, and on the button.
        assert_eq!(focus_of(DOWNLOADS_BUTTON, 1), Some(Focus::Downloads));
        assert_eq!(node_of(Focus::Downloads), DOWNLOADS_BUTTON);
        for index in 0..5 {
            assert_eq!(
                focus_of(download_panel_stop_node(index), 1),
                Some(Focus::Download(index))
            );
            assert_eq!(
                node_of(Focus::Download(index)),
                download_panel_stop_node(index)
            );
            assert_eq!(
                download_panel_stop_of(download_panel_stop_node(index)),
                Some(index)
            );
        }
        assert_eq!(download_panel_stop_of(ours_button_node(0)), None);
    }

    #[test]
    fn a_notification_is_a_dialog_with_its_alert_its_title_its_text_and_a_close_button() {
        // Section 15.1 of docs/design/ux/permission-prompts.md, as UI Automation reports it. What
        // the Windows run compares with the window is preck/shell/uia-expected-notification-tree.txt.
        let update = build(&notification_state(), &Layout::default());
        let text = uia_lines(&update);
        let expected = include_str!("../uia-expected-notification-tree.txt")
            .lines()
            .filter(|line| !line.trim_start().starts_with('#') && !line.trim().is_empty())
            .map(|line| format!("{line}\n"))
            .collect::<String>();
        assert_eq!(
            text, expected,
            "the tree of the notification differs from preck/shell/uia-expected-notification-tree.txt; \
             this is what the tree says:\n{text}"
        );
        let nodes: HashMap<NodeId, &Node> =
            update.nodes.iter().map(|(id, node)| (*id, node)).collect();
        let dialog = nodes[&NOTIFICATION];
        assert_eq!(dialog.role(), Role::Dialog);
        assert_eq!(dialog.label(), Some("Notification from 127.0.0.1:8731"));
        assert_eq!(
            dialog.description(),
            Some("Notification shown The page was allowed to show this.")
        );
        // The alert is announced and the keyboard does not move to the card.
        let alert = nodes[&NOTIFICATION_ALERT];
        assert_eq!(alert.role(), Role::Alert);
        assert_eq!(alert.live(), Some(Live::Assertive));
        assert_eq!(
            alert.label(),
            Some("127.0.0.1:8731 shows a notification: Notification shown")
        );
        assert_eq!(update.focus, PAGE);
        // Close is a button that takes the keyboard, and is named by what it closes; the words
        // that are drawn on it are at the start of its name.
        let close = nodes[&NOTIFICATION_CLOSE];
        assert_eq!(close.role(), Role::Button);
        assert!(close.supports_action(Action::Click));
        assert!(close.supports_action(Action::Focus));
        assert!(
            close
                .label()
                .is_some_and(|name| name.starts_with(strings_permission::N_CLOSE)),
            "the name of the button begins with the word on it"
        );
        assert_eq!(focus_of(NOTIFICATION_CLOSE, 1), Some(Focus::Notification));
        assert_eq!(node_of(Focus::Notification), NOTIFICATION_CLOSE);
    }

    #[test]
    fn the_keyboard_on_the_close_button_of_a_notification_is_reported_on_its_node() {
        let state = State {
            focus: Focus::Notification,
            ..notification_state()
        };
        assert_eq!(build(&state, &Layout::default()).focus, NOTIFICATION_CLOSE);
    }

    #[test]
    fn a_notification_with_others_waiting_says_how_many_and_with_no_text_has_no_line_for_it() {
        let state = State {
            notification: Some(NotificationCard {
                host: "example.org".to_owned(),
                title: "Title".to_owned(),
                body: String::new(),
                waiting: 2,
            }),
            ..notification_state()
        };
        let text = uia_lines(&build(&state, &Layout::default()));
        assert!(
            text.contains("Text \"2 more notifications are waiting.\""),
            "{text}"
        );
        assert!(!text.contains("The page was allowed"), "{text}");
        assert_eq!(text.matches("Text \"Title\"").count(), 1, "{text}");
    }

    #[test]
    fn the_label_after_a_blocked_request_is_a_button_beside_the_site_button() {
        // Rule PS6 and the table of section 12: a button named by its words, described "Opens
        // Site information.", between the site button and the address field.
        let state = State {
            blocked: Some("Location blocked".to_owned()),
            ..state()
        };
        let update = build(&state, &Layout::default());
        let text = uia_lines(&update);
        let names: Vec<&str> = text.lines().map(str::trim).collect();
        let site = names
            .iter()
            .position(|line| *line == "Button \"Site information\"")
            .expect("the site button");
        assert_eq!(names[site + 1], "Button \"Location blocked\"");
        assert!(names[site + 2].starts_with("Edit \"Address\""));
        let nodes: HashMap<NodeId, &Node> =
            update.nodes.iter().map(|(id, node)| (*id, node)).collect();
        assert_eq!(
            nodes[&BLOCKED].description(),
            Some("Opens Site information.")
        );
    }

    /// Rule LQ3: the label for a place that is missing stands where the other label stands, and
    /// says that it opens Settings at the place.
    #[test]
    fn the_label_for_a_missing_place_is_a_button_that_opens_settings_at_the_place() {
        let state = State {
            blocked: Some("No place chosen".to_owned()),
            ..state()
        };
        let update = build(&state, &Layout::default());
        let text = uia_lines(&update);
        let names: Vec<&str> = text.lines().map(str::trim).collect();
        let site = names
            .iter()
            .position(|line| *line == "Button \"Site information\"")
            .expect("the site button");
        assert_eq!(names[site + 1], "Button \"No place chosen\"");
        assert!(names[site + 2].starts_with("Edit \"Address\""));
        let nodes: HashMap<NodeId, &Node> =
            update.nodes.iter().map(|(id, node)| (*id, node)).collect();
        assert_eq!(
            nodes[&BLOCKED].description(),
            Some("Opens Settings at the place.")
        );
    }

    /// The tree of the page of settings with a place for the page, and one for every item that
    /// is drawn as a widget (what the survey finds), as the window gives them.
    fn settings_update_with_places() -> (State, TreeUpdate) {
        let state = settings_state();
        let mut layout = Layout::default();
        layout
            .parts
            .insert(Part::Page, Rect::new(6.0, 82.0, 906.0, 682.0));
        let items = &state.settings.as_ref().expect("a page of settings").items;
        for (index, item) in items.iter().enumerate() {
            let drawn = !matches!(
                item.kind,
                SettingsKind::Document |
                    SettingsKind::Categories |
                    SettingsKind::Dialog |
                    SettingsKind::Group
            );
            if drawn {
                let top = 100.0 + 30.0 * index as f64;
                layout.parts.insert(
                    Part::Settings(index),
                    Rect::new(20.0, top, 300.0, top + 24.0),
                );
            }
        }
        let update = build(&state, &layout);
        (state, update)
    }

    #[test]
    fn the_categories_say_their_place_as_accesskit_and_the_adapters_read_it() {
        // AccessKit counts places from zero and the adapters add one; the size of the set is
        // read from the list that holds the set, not from each member (issue #285, rule ED1).
        let (_, update) = settings_update_with_places();
        let nodes: HashMap<NodeId, &Node> =
            update.nodes.iter().map(|(id, node)| (*id, node)).collect();
        let list = nodes
            .values()
            .find(|node| node.role() == Role::List && node.label() == Some("Categories"))
            .expect("the list of categories");
        assert_eq!(list.size_of_set(), Some(7));
        let places: Vec<(Option<&str>, Option<usize>, Option<usize>)> = list
            .children()
            .iter()
            .map(|child| {
                let node = nodes[child];
                (node.label(), node.position_in_set(), node.size_of_set())
            })
            .collect();
        assert_eq!(places.len(), 7);
        for (index, (name, place, size)) in places.iter().enumerate() {
            assert_eq!(*place, Some(index), "the place of {name:?}");
            assert_eq!(*size, None, "a member does not carry the size of the set");
        }
        assert_eq!(places[0].0, Some("General"));
        assert_eq!(places[6].0, Some("About"));
    }

    #[test]
    fn every_item_of_the_page_of_settings_has_a_place_on_the_screen() {
        // Narrator's focus rectangle and Magnifier's tracking follow the node that has the
        // keyboard: a node with no place sends them to the corner of the screen.
        let (state, update) = settings_update_with_places();
        let first = settings_node(0).0;
        let count = state.settings.as_ref().expect("a page").items.len() as u64;
        let mut seen = 0;
        for (id, node) in &update.nodes {
            if id.0 >= first && id.0 < first + count {
                seen += 1;
                let bounds = node
                    .bounds()
                    .unwrap_or_else(|| panic!("{:?} {:?} has no place", node.role(), node.label()));
                assert!(
                    bounds.width() > 0.0 && bounds.height() > 0.0,
                    "{:?} {:?} has an empty place",
                    node.role(),
                    node.label()
                );
            }
        }
        assert_eq!(seen, count);
        // The item that has the keyboard has the place that the survey found for it.
        let keyboard = state
            .settings
            .as_ref()
            .and_then(|settings| settings.keyboard)
            .expect("an item has the keyboard");
        let (_, focused) = update
            .nodes
            .iter()
            .find(|(id, _)| *id == settings_node(keyboard))
            .expect("the node");
        assert_eq!(
            focused.bounds().map(|rect| rect.y0),
            Some(100.0 + 30.0 * keyboard as f64)
        );
    }

    // The line under the toolbar and the pages of ours (issue #291).

    fn failure(kind: crate::page::LoadFailureKind, address: &str, reason: &str) -> LoadFailure {
        LoadFailure {
            kind,
            reason: reason.to_owned(),
            address: address.to_owned(),
        }
    }

    fn row(buttons: &[line::Button], copied: bool) -> LineRow {
        LineRow {
            sentence: "This browser cannot open ftp addresses.".to_owned(),
            buttons: buttons.to_vec(),
            copied,
        }
    }

    fn page_of_ours(failure: &LoadFailure, bare: bool, open: bool) -> State {
        let screen = notice::screen_for(failure, bare, &Memory::default(), open);
        State {
            title: format!("{} - Preck", screen.heading),
            tabs: vec![screen.heading.clone()],
            page_stops: screen.buttons.len(),
            focus: if screen.buttons.is_empty() {
                Focus::Page
            } else {
                Focus::Stop(0)
            },
            ours: Some(screen),
            status: None,
            page_tree: page_tree(true, false),
            ..state()
        }
    }

    const CONNECT: &str = "client error (Connect)";

    /// A node below another, as (role, name, value, description).
    type Child = (Role, Option<String>, Option<String>, Option<String>);

    /// The nodes below a node.
    fn children_of(tree: &Tree, id: NodeId) -> Vec<Child> {
        let tree_state = tree.state();
        let node = tree_state
            .node_by_tree_local_id(id, TreeId::ROOT)
            .expect("a node");
        node.children()
            .map(|child| {
                let name = if child.label_comes_from_value() {
                    child.value()
                } else {
                    child.label()
                };
                (child.role(), name, child.value(), child.description())
            })
            .collect()
    }

    #[test]
    fn the_line_is_a_status_between_the_toolbar_and_the_page() {
        let mut state = state();
        state.line = Some(row(&[line::Button::Copy, line::Button::Close], false));
        let tree = read(&state, &layout());
        let roles: Vec<Role> = tree
            .state()
            .root()
            .children()
            .map(|child| child.role())
            .collect();
        assert_eq!(
            roles,
            [
                Role::TabList,
                Role::Toolbar,
                Role::Status,
                Role::Group,
                Role::Status
            ]
        );
        let update = build(&state, &layout());
        let line_node = node_named(&update, Role::Status, "Message");
        assert_eq!(line_node.live(), Some(Live::Polite));
        // The sentence as text, then the buttons; "Close" is named for what it closes.
        let found = children_of(&tree, LINE);
        assert_eq!(
            found
                .iter()
                .map(|(role, name, ..)| (*role, name.as_deref()))
                .collect::<Vec<_>>(),
            [
                (Role::Label, Some("This browser cannot open ftp addresses.")),
                (Role::Button, Some("Copy the address")),
                (Role::Button, Some("Close this message")),
            ]
        );
        let tree_state = tree.state();
        for index in 0..2 {
            let button = tree_state
                .node_by_tree_local_id(line_button_node(index), TreeId::ROOT)
                .expect("a button of the line");
            assert!(button.data().supports_action(Action::Click));
            assert!(button.data().supports_action(Action::Focus));
        }
    }

    #[test]
    fn the_line_says_copied_after_the_address_was_copied() {
        let mut state = state();
        state.line = Some(row(&[line::Button::Copy, line::Button::Close], true));
        let tree = read(&state, &layout());
        let found = children_of(&tree, LINE);
        assert_eq!(found.len(), 4);
        assert_eq!(found[3].0, Role::Label);
        assert_eq!(found[3].1.as_deref(), Some("Copied."));
        // The plain line has no "Copy the address".
        state.line = Some(row(&[line::Button::Close], false));
        let found = children_of(&read(&state, &layout()), LINE);
        assert_eq!(found.len(), 2);
        assert_eq!(found[1].1.as_deref(), Some("Close this message"));
    }

    #[test]
    fn the_line_does_not_take_the_keyboard_and_its_buttons_can_have_it() {
        let mut state = state();
        state.line = Some(row(&[line::Button::Copy, line::Button::Close], false));
        // The keyboard is still on the page when the line appears.
        assert_eq!(focused(&state).0, PAGE);
        state.focus = Focus::Line(1);
        let (node, name) = focused(&state);
        assert_eq!(node, line_button_node(1));
        assert_eq!(name.as_deref(), Some("Close this message"));
        assert_eq!(focus_of(node, 1), Some(Focus::Line(1)));
        assert_eq!(focus_of(line_button_node(0), 1), Some(Focus::Line(0)));
    }

    #[test]
    fn a_page_for_a_failed_load_is_a_document_named_by_its_heading() {
        let state = page_of_ours(
            &failure(
                crate::page::LoadFailureKind::Error,
                "https://example.org/",
                CONNECT,
            ),
            false,
            false,
        );
        let screen = state.ours.clone().expect("a page");
        let tree = read(&state, &layout());
        let roles: Vec<Role> = tree
            .state()
            .root()
            .children()
            .map(|child| child.role())
            .collect();
        assert_eq!(
            roles,
            [
                Role::TabList,
                Role::Toolbar,
                Role::Group,
                Role::Document,
                Role::Status
            ]
        );
        let tree_state = tree.state();
        let document = tree_state
            .node_by_tree_local_id(OURS, TreeId::ROOT)
            .expect("the document");
        assert_eq!(
            document.label().as_deref(),
            Some("This page could not be loaded")
        );
        // The sentences are its description (NA2), and also text inside it.
        assert_eq!(
            document.description().as_deref(),
            Some(screen.description().as_str())
        );
        let found = children_of(&tree, OURS);
        assert_eq!(
            found.iter().map(|(role, ..)| *role).collect::<Vec<_>>(),
            [
                Role::Label,
                Role::Label,
                Role::Button,
                Role::Button,
                Role::Button
            ]
        );
        assert_eq!(found[0].1.as_deref(), Some(screen.sentences[0].as_str()));
        assert_eq!(found[2].1.as_deref(), Some("Try again"));
        assert_eq!(found[3].1.as_deref(), Some("Report this site"));
        assert_eq!(found[4].1.as_deref(), Some("Details"));
        // "Details" says that it is closed, and the engine's words are not in the tree.
        let details = tree_state
            .node_by_tree_local_id(ours_button_node(2), TreeId::ROOT)
            .expect("Details");
        assert_eq!(details.data().is_expanded(), Some(false));
        assert!(
            !outline(&build(&state, &layout())).contains(CONNECT),
            "the engine's words are behind Details"
        );
        // The keyboard is on the first button (NK2), and the heading is the tab's name (NA5).
        let (node, name) = focused(&state);
        assert_eq!(node, ours_button_node(0));
        assert_eq!(name.as_deref(), Some("Try again"));
        assert_eq!(
            tree_state
                .node_by_tree_local_id(NodeId(TAB_FIRST), TreeId::ROOT)
                .expect("the tab")
                .label()
                .as_deref(),
            Some("This page could not be loaded")
        );
    }

    #[test]
    fn details_opened_puts_the_engines_words_in_the_page_as_text() {
        let state = page_of_ours(
            &failure(
                crate::page::LoadFailureKind::Error,
                "https://example.org/",
                CONNECT,
            ),
            false,
            true,
        );
        let tree = read(&state, &layout());
        let found = children_of(&tree, OURS);
        let texts: Vec<&str> = found
            .iter()
            .filter(|(role, ..)| *role == Role::Label)
            .filter_map(|(_, name, ..)| name.as_deref())
            .collect();
        assert_eq!(texts.len(), 4);
        assert_eq!(
            texts[2],
            "What the browser's engine reported, in its own words:"
        );
        assert_eq!(texts[3], CONNECT);
        let tree_state = tree.state();
        let details = tree_state
            .node_by_tree_local_id(ours_button_node(2), TreeId::ROOT)
            .expect("Details");
        assert_eq!(details.data().is_expanded(), Some(true));
        assert!(details.data().supports_action(Action::Expand));
        assert!(details.description().is_some());
    }

    #[test]
    fn the_page_for_a_port_with_no_button_has_the_keyboard_itself() {
        let mut state = page_of_ours(
            &failure(
                crate::page::LoadFailureKind::Error,
                "http://127.0.0.1:25/",
                "Request attempted on bad port",
            ),
            false,
            false,
        );
        let document = |state: &State| {
            let tree = read(state, &layout());
            let tree_state = tree.state();
            tree_state
                .node_by_tree_local_id(OURS, TreeId::ROOT)
                .expect("the document")
                .label()
        };
        assert_eq!(
            document(&state).as_deref(),
            Some("This address cannot be opened")
        );
        // With the engine's words (as the engine gives them) "Details" is the one button.
        assert_eq!(state.ours.as_ref().expect("a page").buttons.len(), 1);
        // With no button at all, the page is where the keyboard is (NK2).
        if let Some(screen) = state.ours.as_mut() {
            screen.buttons.clear();
        }
        state.page_stops = 0;
        state.focus = Focus::Page;
        assert_eq!(focused(&state).0, PAGE);
    }

    #[test]
    fn the_certificate_warning_closed_and_open() {
        let failure = failure(
            crate::page::LoadFailureKind::Certificate,
            "https://expired.example/",
            "invalid peer certificate: Expired",
        );
        let closed = page_of_ours(&failure, false, false);
        let tree = read(&closed, &layout());
        let found = children_of(&tree, OURS);
        let names: Vec<&str> = found
            .iter()
            .filter_map(|(_, name, ..)| name.as_deref())
            .collect();
        assert_eq!(
            names[3..],
            ["Go back", "Try again", "More", "Report this site"],
            "three sentences, then the buttons"
        );
        let tree_state = tree.state();
        let document = tree_state
            .node_by_tree_local_id(OURS, TreeId::ROOT)
            .expect("the document");
        assert_eq!(
            document.label().as_deref(),
            Some("This browser could not check that this is really expired.example")
        );
        assert!(
            document
                .description()
                .is_some_and(|text| text.ends_with("Nothing of yours has been sent to it."))
        );
        // The keyboard is on "Go back" (NC2).
        assert_eq!(focused(&closed).1.as_deref(), Some("Go back"));
        let more = tree_state
            .node_by_tree_local_id(ours_button_node(2), TreeId::ROOT)
            .expect("More");
        assert_eq!(more.data().is_expanded(), Some(false));

        let open = page_of_ours(&failure, false, true);
        let tree = read(&open, &layout());
        let tree_state = tree.state();
        let more = tree_state
            .node_by_tree_local_id(ours_button_node(2), TreeId::ROOT)
            .expect("More");
        assert_eq!(more.data().is_expanded(), Some(true));
        let found = children_of(&tree, OURS);
        let texts: Vec<&str> = found
            .iter()
            .filter(|(role, ..)| *role == Role::Label)
            .filter_map(|(_, name, ..)| name.as_deref())
            .collect();
        assert_eq!(
            texts[3..],
            [
                "What the browser's engine reported, in its own words:",
                "invalid peer certificate: Expired",
                "If expired.example opens without a warning in another browser on this computer, report the site."
            ]
        );
        // There is no button that goes on; the report is a button of the page.
        let outline = outline(&build(&open, &layout()));
        assert!(!outline.contains("anyway"), "{outline}");
        assert!(outline.contains("Report this site"), "{outline}");
        assert!(!outline.contains("Allow certificate"), "{outline}");
    }

    #[test]
    fn the_page_that_asks_is_a_document_with_three_buttons() {
        let state = page_of_ours(
            &failure(
                crate::page::LoadFailureKind::Error,
                "https://nothing.example/",
                CONNECT,
            ),
            true,
            false,
        );
        let tree = read(&state, &layout());
        let tree_state = tree.state();
        let document = tree_state
            .node_by_tree_local_id(OURS, TreeId::ROOT)
            .expect("the document");
        assert_eq!(
            document.label().as_deref(),
            Some("nothing.example could not be reached with encryption")
        );
        let found = children_of(&tree, OURS);
        let buttons: Vec<&str> = found
            .iter()
            .filter(|(role, ..)| *role == Role::Button)
            .filter_map(|(_, name, ..)| name.as_deref())
            .collect();
        assert_eq!(
            buttons,
            [
                "Go back",
                "Try again",
                "Open http://nothing.example without encryption",
                "Report this site"
            ]
        );
        assert_eq!(focused(&state).1.as_deref(), Some("Go back"));
    }

    #[test]
    fn every_control_of_these_pages_has_a_name_and_a_type() {
        let error = |address: &str, reason: &str| {
            failure(crate::page::LoadFailureKind::Error, address, reason)
        };
        let cert = failure(
            crate::page::LoadFailureKind::Certificate,
            "https://expired.example/",
            "invalid peer certificate: Expired",
        );
        let mut states = vec![
            page_of_ours(&error("https://example.org/", CONNECT), false, false),
            page_of_ours(&error("https://example.org/", CONNECT), false, true),
            page_of_ours(&error("https://nothing.example/", CONNECT), true, false),
            page_of_ours(
                &error("http://127.0.0.1:25/", "Request attempted on bad port"),
                false,
                true,
            ),
            page_of_ours(
                &error("https://example.org/", "Too many redirects"),
                false,
                true,
            ),
            page_of_ours(&cert, false, false),
            page_of_ours(&cert, false, true),
        ];
        for buttons in [
            vec![line::Button::Close],
            vec![line::Button::Copy, line::Button::Close],
        ] {
            let mut with_line = state();
            with_line.line = Some(row(&buttons, true));
            states.push(with_line);
        }
        for state in states {
            let update = build(&state, &layout());
            let tree = Tree::new(update.clone(), true);
            fn check(node: NodeRef, outline: &str) {
                assert_ne!(node.role(), Role::Unknown, "{outline}");
                let named = matches!(
                    node.role(),
                    Role::Button | Role::Document | Role::Status | Role::Group
                );
                if named {
                    assert!(
                        !node.label().unwrap_or_default().is_empty(),
                        "a {:?} has no name\n{outline}",
                        node.role()
                    );
                }
                // A button that cannot be pressed (Forward, with nowhere to go) is disabled, and
                // has neither action.
                if node.role() == Role::Button && !node.is_disabled() {
                    assert!(node.data().supports_action(Action::Click), "{outline}");
                    assert!(node.data().supports_action(Action::Focus), "{outline}");
                }
                if node.role() == Role::Label {
                    assert!(
                        !node.value().unwrap_or_default().is_empty(),
                        "a text with no words\n{outline}"
                    );
                }
                for child in node.children() {
                    check(child, outline);
                }
            }
            check(tree.state().root(), &outline(&update));
            // Every button of the page can be given the keyboard from outside, and the stops
            // are exactly the buttons.
            for focus in Focus::order(&state) {
                let node = keyboard_node(&State {
                    focus,
                    ..state.clone()
                });
                assert!(
                    tree.state()
                        .node_by_tree_local_id(node, TreeId::ROOT)
                        .is_some(),
                    "{focus:?}"
                );
                if let Focus::Stop(_) | Focus::Line(_) = focus {
                    assert_eq!(focus_of(node, 1), Some(focus));
                }
            }
        }
    }

    #[test]
    fn the_engines_page_behind_a_page_of_ours_is_not_offered() {
        let state = page_of_ours(
            &failure(
                crate::page::LoadFailureKind::Certificate,
                "https://expired.example/",
                "invalid peer certificate: Expired",
            ),
            false,
            true,
        );
        // The graft holder is hidden: no tool is shown the engine's own page with its button
        // "Allow certificate temporarily".
        let tree = read(&state, &layout());
        let holder = tree
            .state()
            .node_by_tree_local_id(PAGE_HOLDER, TreeId::ROOT)
            .expect("the holder");
        assert!(holder.is_hidden());
    }

    fn report_state(page: &crate::report_page::ReportPage) -> State {
        let screen = page.screen();
        State {
            title: format!("{} - Preck", screen.heading),
            tabs: vec![screen.heading.to_owned()],
            page_stops: screen.stops.len(),
            focus: Focus::Stop(0),
            report: Some(screen),
            status: None,
            page_tree: page_tree(true, false),
            ..state()
        }
    }

    /// Rules NA1 to NA4 of the report page: a document named by its heading, with the choices as
    /// radio buttons in a group that says which is chosen, the description as a field, the ticks as
    /// check boxes in a group, the report as a field that is read and not written, and each
    /// button as a button; "Copied. Nothing was sent." is a status that appears after Copy.
    #[test]
    fn the_report_page_is_a_document_of_groups_fields_ticks_and_buttons() {
        use crate::broken::report::{Facts, Problem, Tick};
        use crate::report_page::ReportPage;

        let facts = Facts::site(
            "example.org",
            "https://example.org/a",
            "1.4.2",
            "linux-x86_64",
        );
        let mut page = ReportPage::new(facts);
        page.choose(Problem::of(crate::broken::report::Kind::Site)[1]);
        page.toggle(Tick::Page);
        page.describe("The page stays blank.");
        let state = report_state(&page);
        let tree = read(&state, &layout());
        let tree_state = tree.state();
        let document = tree_state
            .node_by_tree_local_id(REPORT, TreeId::ROOT)
            .expect("the report page");
        assert_eq!(document.role(), Role::Document);
        assert_eq!(
            document.label().as_deref(),
            Some("Report a site that does not work")
        );
        let below: Vec<(Role, Option<String>)> = document
            .children()
            .map(|child| {
                let name = if child.label_comes_from_value() {
                    child.value()
                } else {
                    child.label()
                };
                (child.role(), name)
            })
            .collect();
        let roles: Vec<Role> = below.iter().map(|(role, _)| *role).collect();
        assert!(roles.contains(&Role::RadioGroup), "{below:?}");
        assert!(roles.contains(&Role::TextInput), "{below:?}");
        assert!(roles.contains(&Role::MultilineTextInput), "{below:?}");
        assert!(roles.contains(&Role::Group), "{below:?}");
        assert!(roles.contains(&Role::Button), "{below:?}");
        // The group of choices says which is chosen, and the field holds what was written.
        let group = tree_state
            .node_by_tree_local_id(ours_button_node(0), TreeId::ROOT)
            .expect("the group");
        let toggled: Vec<bool> = group
            .children()
            .map(|radio| radio.toggled() == Some(Toggled::True))
            .collect();
        assert_eq!(
            toggled.iter().filter(|chosen| **chosen).count(),
            1,
            "{toggled:?}"
        );
        assert!(toggled[1]);
        let described = tree_state
            .node_by_tree_local_id(ours_button_node(1), TreeId::ROOT)
            .expect("the description");
        assert_eq!(described.value().as_deref(), Some("The page stays blank."));
        // The report is read and not written, and is the text of the page.
        let at = page
            .screen()
            .stops
            .iter()
            .position(|s| *s == ReportStop::Text)
            .unwrap();
        let text = tree_state
            .node_by_tree_local_id(ours_button_node(at), TreeId::ROOT)
            .expect("the report");
        assert!(text.is_read_only());
        assert_eq!(text.value(), Some(page.text()));
        // After Copy, a status says so, once.
        assert!(
            tree_state
                .node_by_tree_local_id(REPORT_COPIED, TreeId::ROOT)
                .is_none()
        );
        let copy = page
            .screen()
            .stops
            .iter()
            .position(|s| *s == ReportStop::Copy)
            .unwrap();
        page.press(copy);
        let tree = read(&report_state(&page), &layout());
        let status = tree
            .state()
            .node_by_tree_local_id(REPORT_COPIED, TreeId::ROOT)
            .expect("the status");
        assert_eq!(status.role(), Role::Status);
    }

    #[test]
    fn no_node_of_the_new_parts_collides_with_another() {
        let mut state = page_of_ours(
            &failure(
                crate::page::LoadFailureKind::Certificate,
                "https://expired.example/",
                "invalid peer certificate: Expired",
            ),
            false,
            true,
        );
        state.line = Some(row(&[line::Button::Copy, line::Button::Close], true));
        open_panel(&mut state, View::Main, 3);
        let update = build(&state, &layout());
        let mut ids: Vec<NodeId> = update.nodes.iter().map(|(id, _)| *id).collect();
        let count = ids.len();
        ids.sort_by_key(|id| id.0);
        ids.dedup();
        assert_eq!(ids.len(), count, "{}", outline(&update));
        // A node of the page's own tree is not mistaken for one of the window's controls.
        assert_eq!(line_button_of(NodeId(OURS_BUTTON)), None);
        assert_eq!(ours_button_of(NodeId(LINE_BUTTON)), None);
        assert_eq!(ours_button_of(NodeId(OURS_TEXT)), None);
    }

    #[test]
    fn the_keyboard_is_on_the_item_of_the_page_that_has_it() {
        let state = settings_state();
        let (node, label) = focused(&state);
        assert_eq!(label.as_deref(), Some("Search settings"));
        let keyboard = state
            .settings
            .as_ref()
            .and_then(|settings| settings.keyboard)
            .expect("an item has the keyboard");
        assert_eq!(node, settings_node(keyboard));
    }
}
