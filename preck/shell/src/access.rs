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
//! What is *not* here yet, because it is another piece of work (issues of their own):
//!
//! * the caret and the selection of the address field, and typing into it from outside
//!   (piece 4): the field has its text and its value, nothing more;
//! * the page (piece 5): [`PAGE`] is the node under which Servo's tree of the page will be
//!   grafted. Until then it is a picture named "Page", which is what the window knows of it.
//!
//! Keyboard focus is piece 3 and is here: the tree says which control has the keyboard (the one of
//! [`State::focus`], found by [`node_of`]), and every control that can take it says so, by the
//! action `Focus`. `focus.rs` moves the keyboard; this file only reports it.

use std::collections::HashMap;

use accesskit::{Action, Affine, Live, Node, NodeId, Rect, Role, TreeId, TreeInfo, TreeUpdate};

use crate::commands::Command;
use crate::focus::Focus;
use crate::strings::{self, Control};

/// The window itself: the root of the tree.
pub const WINDOW: NodeId = NodeId(1);
pub const TAB_LIST: NodeId = NodeId(2);
pub const TOOLBAR: NodeId = NodeId(3);
pub const BACK: NodeId = NodeId(10);
pub const FORWARD: NodeId = NodeId(11);
pub const RELOAD: NodeId = NodeId(12);
pub const ADDRESS: NodeId = NodeId(13);
pub const NOT_SECURE: NodeId = NodeId(14);
/// The area of the window where the page is. Piece 5 grafts the page's own tree here.
pub const PAGE: NodeId = NodeId(30);
pub const STATUS: NodeId = NodeId(40);
pub const STATUS_TEXT: NodeId = NodeId(41);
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
        Focus::Address => ADDRESS,
        Focus::Page | Focus::Stop(_) => PAGE,
    }
}

/// The control that a node stands for, if the node is one that can take the keyboard. An
/// assistive tool that asks for the keyboard to be put on a node (the action `Focus`) is
/// answered with this.
pub fn focus_of(node: NodeId, tabs: usize) -> Option<Focus> {
    if node == ADDRESS {
        return Some(Focus::Address);
    }
    if node == PAGE {
        return Some(Focus::Page);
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
/// key, or the address field's) has none. The match is complete on purpose: a command that is
/// added must be given a place here, or the program does not compile.
pub fn button_node(command: Command) -> Option<NodeId> {
    match command {
        Command::Back => Some(BACK),
        Command::Forward => Some(FORWARD),
        Command::Reload => Some(RELOAD),
        Command::GoToAddress |
        Command::FocusAddress |
        Command::Cancel |
        Command::NextControl |
        Command::PreviousControl |
        Command::SwitchPane |
        Command::PressFocused => None,
    }
}

/// The command that a button's node sends, if the node is a button.
pub fn command_of(node: NodeId) -> Option<Command> {
    BUTTONS
        .into_iter()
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
    Address,
    NotSecure,
    Page,
    /// The panel over the page's corner. It is there only while it has something to say.
    Status,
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

/// What the window shows, as far as the tree is concerned.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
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
    /// Whether the address is one that is not encrypted, and the window says so.
    pub not_secure: bool,
    /// What the panel over the page says, if it is shown.
    pub status: Option<String>,
    /// How many stops the page has when it is one of the window's own pages (`start_page.rs`):
    /// the keyboard goes through them where it goes through the page. None on a page of the web.
    pub page_stops: usize,
    /// The control that has the keyboard. It is always one that the window has: see
    /// [`Focus::settled`].
    pub focus: Focus,
}

impl State {
    /// Whether the button of a command can be pressed now.
    pub fn enabled(&self, command: Command) -> bool {
        match command {
            Command::Back => self.can_go_back,
            Command::Forward => self.can_go_forward,
            Command::Reload => self.can_reload,
            Command::GoToAddress |
            Command::FocusAddress |
            Command::Cancel |
            Command::NextControl |
            Command::PreviousControl |
            Command::SwitchPane |
            Command::PressFocused => false,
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
        strings::Role::Image => Role::Image,
    }
}

/// The role that a control of the table has, looked up by its name.
fn role_named(name: &str) -> Role {
    strings::CONTROLS
        .iter()
        .find(|control: &&Control| control.name == name)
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
    window.set_children(vec![TAB_LIST, TOOLBAR, PAGE, STATUS]);
    let mut nodes = vec![(WINDOW, window)];

    // The row of tabs. The name of each tab is the words drawn on it.
    let mut tab_list = Node::new(Role::TabList);
    tab_list.set_label(strings::TABS);
    let tab_nodes: Vec<NodeId> = (0..state.tabs.len())
        .map(|index| NodeId(TAB_FIRST + index as u64))
        .collect();
    tab_list.set_children(tab_nodes.clone());
    // The row of tabs is where its tabs are, from the first one's left edge to the last one's
    // right edge; Iced's row has no place of its own to ask for.
    let tab_places: Vec<Rect> = (0..state.tabs.len())
        .filter_map(|index| layout.parts.get(&Part::Tab(index)).copied())
        .collect();
    if let Some(first) = tab_places.first() {
        tab_list.set_bounds(tab_places.iter().fold(*first, |row, tab| row.union(*tab)));
    }
    nodes.push((TAB_LIST, tab_list));
    for (index, (id, label)) in tab_nodes.into_iter().zip(&state.tabs).enumerate() {
        let mut tab = Node::new(role_named(strings::TAB));
        tab.set_label(label.clone());
        tab.set_selected(index == state.active_tab);
        set_bounds(&mut tab, layout, Part::Tab(index));
        // A tab can take the keyboard (Tab moves to it), and says so.
        tab.add_action(Action::Focus);
        nodes.push((id, tab));
    }

    // The toolbar: the buttons, the address field and, when it applies, the warning.
    let mut toolbar = Node::new(Role::Toolbar);
    toolbar.set_label(strings::NAVIGATION);
    set_bounds(&mut toolbar, layout, Part::Toolbar);
    let mut toolbar_children: Vec<NodeId> = BUTTONS
        .into_iter()
        .filter_map(button_node)
        .chain([ADDRESS])
        .collect();
    if state.not_secure {
        toolbar_children.push(NOT_SECURE);
    }
    toolbar.set_children(toolbar_children);
    nodes.push((TOOLBAR, toolbar));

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

    // The address field. It has its text and its value; where the caret is, and what can be
    // done to the text from outside, is piece 4.
    let characters: Vec<u8> = state
        .address
        .chars()
        .map(|character| character.len_utf8() as u8)
        .collect();
    let runs = text_runs(&state.address, &characters);
    let mut address = Node::new(role_named(strings::ADDRESS));
    address.set_label(strings::ADDRESS);
    address.set_value(state.address.clone());
    address.set_placeholder(strings::ADDRESS_PLACEHOLDER);
    address.add_action(Action::Focus);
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

    if state.not_secure {
        let mut warning = Node::new(Role::Label);
        warning.set_value(strings::NOT_SECURE);
        set_bounds(&mut warning, layout, Part::NotSecure);
        nodes.push((NOT_SECURE, warning));
    }

    // The page. A picture the engine made, named for what it is. Piece 5 turns this node into
    // the place where Servo's tree of the page hangs.
    let mut page = Node::new(role_named(strings::PAGE));
    page.set_label(strings::PAGE);
    set_bounds(&mut page, layout, Part::Page);
    page.add_action(Action::Focus);
    nodes.push((PAGE, page));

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
        focus: node_of(state.focus.settled(state)),
    }
}

fn set_bounds(node: &mut Node, layout: &Layout, part: Part) {
    if let Some(rect) = layout.parts.get(&part) {
        node.set_bounds(*rect);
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
            not_secure: true,
            status: Some("Loading...".to_owned()),
            page_stops: 0,
            focus: Focus::Page,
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
                (Part::Address, rect(216.0, 40.0, 780.0, 72.0)),
                (Part::NotSecure, rect(786.0, 46.0, 890.0, 66.0)),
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
        // The commands with no button are the keys and the address field's own Enter.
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
                Command::PressFocused
            ]
        );
        for command in Command::ALL {
            assert_eq!(
                button_node(command).is_some(),
                BUTTONS.contains(&command),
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
        assert_eq!(command_of(ADDRESS), None);
        assert_eq!(command_of(PAGE), None);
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

    #[test]
    fn the_warning_is_there_only_when_the_address_is_not_secure() {
        let mut state = state();
        assert!(named(&everything(&state), Role::Label, strings::NOT_SECURE));
        state.not_secure = false;
        assert!(!named(
            &everything(&state),
            Role::Label,
            strings::NOT_SECURE
        ));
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
            [Role::TabList, Role::Toolbar, Role::Image, Role::Status]
        );
        let toolbar = root.children().nth(1).expect("the toolbar");
        let toolbar_roles: Vec<Role> = toolbar.children().map(|child| child.role()).collect();
        assert_eq!(
            toolbar_roles,
            [
                Role::Button,
                Role::Button,
                Role::Button,
                Role::TextInput,
                Role::Label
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
        state.not_secure = false;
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
        assert_eq!(focus.role(), Role::Image);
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
            (Focus::Button(Command::Back), "Back"),
            (Focus::Button(Command::Forward), "Forward"),
            (Focus::Button(Command::Reload), "Reload"),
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
        for node in [WINDOW, TAB_LIST, TOOLBAR, NOT_SECURE, STATUS, STATUS_TEXT] {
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
}
