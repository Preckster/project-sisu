// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The accessibility tree of the window, built from plain data.
//!
//! Nothing here knows about Iced or about Windows. The window's state goes in as a [`Model`],
//! and three AccessKit tree updates come out:
//!
//! 1. the window's own tree: a toolbar with Back, Forward, Reload and Address, a status line,
//!    and an empty node where the page goes (AccessKit calls it a graft node);
//! 2. the tree of the page's view, which Servo's `WebView` sends
//!    (`components/servo/webview.rs`, `send_accessibility_root_node`): a scroll view and one
//!    more graft node;
//! 3. the tree of the document, which Servo's layout sends
//!    (`components/layout/accessibility/`): here a stand-in with a heading and a paragraph, in
//!    the shape Servo gives them.
//!
//! The order matters. AccessKit refuses a tree whose graft node it has not been given yet.

use std::collections::HashMap;

use accesskit::{
    Action, Affine, Live, Node, NodeId, Rect, Role, TreeId, TreeInfo, TreeUpdate, Uuid,
};

/// The controls of the toolbar that the keyboard can reach.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Control {
    Back,
    Forward,
    Reload,
    Address,
}

impl Control {
    /// In the order the Tab key visits them.
    pub const ALL: [Control; 4] = [
        Control::Back,
        Control::Forward,
        Control::Reload,
        Control::Address,
    ];

    /// The name a screen reader says. It comes from here, not from what is drawn on the
    /// button, so a button that shows only an icon still has one.
    pub fn name(self) -> &'static str {
        match self {
            Control::Back => "Back",
            Control::Forward => "Forward",
            Control::Reload => "Reload",
            Control::Address => "Address",
        }
    }

    pub fn node(self) -> NodeId {
        match self {
            Control::Back => BACK,
            Control::Forward => FORWARD,
            Control::Reload => RELOAD,
            Control::Address => ADDRESS,
        }
    }

    pub fn from_node(node: NodeId) -> Option<Control> {
        Control::ALL
            .into_iter()
            .find(|control| control.node() == node)
    }
}

/// A part of the window whose place on screen the tree reports.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Part {
    Toolbar,
    Control(Control),
    Status,
    Page,
    Heading,
    Paragraph,
}

/// Where the parts are, in Iced's logical pixels from the top left of the window's content.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layout {
    /// Physical pixels to a logical one.
    pub scale: f64,
    pub parts: HashMap<Part, Rect>,
}

/// The page that is shown: what Servo would describe.
#[derive(Clone, Debug, PartialEq)]
pub struct Page {
    pub heading: String,
    pub paragraph: String,
}

/// Everything the tree is built from.
#[derive(Clone, Debug, PartialEq)]
pub struct Model {
    pub title: String,
    pub address: String,
    pub status: String,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    /// The control that has the keyboard, if one has.
    pub focus: Option<Control>,
    pub page: Page,
    pub layout: Layout,
}

pub const WINDOW: NodeId = NodeId(1);
pub const TOOLBAR: NodeId = NodeId(2);
pub const BACK: NodeId = NodeId(10);
pub const FORWARD: NodeId = NodeId(11);
pub const RELOAD: NodeId = NodeId(12);
pub const ADDRESS: NodeId = NodeId(13);
pub const STATUS: NodeId = NodeId(20);
/// The node of the window's tree under which the page's view is grafted.
pub const PAGE: NodeId = NodeId(30);

/// The tree of the page's view. Servo makes a random one for each `WebView`
/// (`WebView::set_accessibility_active`); a fixed one keeps the probe's output the same from
/// run to run.
pub const VIEW_TREE: TreeId = TreeId(Uuid::from_u128(0x5eed_0000_0000_4000_8000_0000_0000_0001));
/// The tree of the document inside the view.
pub const DOCUMENT_TREE: TreeId =
    TreeId(Uuid::from_u128(0x5eed_0000_0000_4000_8000_0000_0000_0002));

const VIEW_ROOT: NodeId = NodeId(0);
const VIEW_GRAFT: NodeId = NodeId(1);
const DOCUMENT_ROOT: NodeId = NodeId(1);
const DOCUMENT_BODY: NodeId = NodeId(2);
pub const DOCUMENT_HEADING: NodeId = NodeId(3);
const DOCUMENT_HEADING_TEXT: NodeId = NodeId(4);
const DOCUMENT_PARAGRAPH: NodeId = NodeId(5);
const DOCUMENT_PARAGRAPH_TEXT: NodeId = NodeId(6);

/// The three updates, in the order an adapter must receive them.
pub fn build(model: &Model) -> Vec<TreeUpdate> {
    vec![window_tree(model), view_tree(model), document_tree(model)]
}

fn window_tree(model: &Model) -> TreeUpdate {
    let layout = &model.layout;

    let mut window = Node::new(Role::Window);
    window.set_label(model.title.clone());
    // Everything below is in Iced's logical pixels; the window is in physical ones.
    if layout.scale != 1.0 {
        window.set_transform(Affine::scale(layout.scale));
    }
    window.set_children(vec![TOOLBAR, STATUS, PAGE]);

    let mut toolbar = Node::new(Role::Toolbar);
    toolbar.set_label("Navigation");
    set_bounds(&mut toolbar, layout, Part::Toolbar);
    toolbar.set_children(vec![BACK, FORWARD, RELOAD, ADDRESS]);

    let mut nodes = vec![(WINDOW, window), (TOOLBAR, toolbar)];

    for (control, enabled) in [
        (Control::Back, model.can_go_back),
        (Control::Forward, model.can_go_forward),
        (Control::Reload, true),
    ] {
        let mut button = Node::new(Role::Button);
        button.set_label(control.name());
        set_bounds(&mut button, layout, Part::Control(control));
        if enabled {
            button.add_action(Action::Click);
            button.add_action(Action::Focus);
        } else {
            button.set_disabled();
        }
        nodes.push((control.node(), button));
    }

    let mut address = Node::new(Role::TextInput);
    address.set_label(Control::Address.name());
    address.set_value(model.address.clone());
    address.set_placeholder("Type an address");
    set_bounds(&mut address, layout, Part::Control(Control::Address));
    address.add_action(Action::Focus);
    address.add_action(Action::SetValue);
    nodes.push((ADDRESS, address));

    // A screen reader says a polite live region aloud when its text changes, without the
    // person having to go and look.
    let mut status = Node::new(Role::Status);
    status.set_label(model.status.clone());
    status.set_live(Live::Polite);
    set_bounds(&mut status, layout, Part::Status);
    nodes.push((STATUS, status));

    // The page. Servo's nodes are in physical pixels from the top left of the page, so this
    // node moves them to where the page is in the window, and undoes the window's scale
    // (as `ports/servoshell/desktop/webview_widget.rs` does for its own window).
    let mut page = Node::new(Role::GenericContainer);
    page.set_tree_id(VIEW_TREE);
    let origin = layout
        .parts
        .get(&Part::Page)
        .map_or((0.0, 0.0), |rect| (rect.x0, rect.y0));
    let unscale = 1.0 / layout.scale;
    page.set_transform(Affine::new([unscale, 0.0, 0.0, unscale, origin.0, origin.1]));
    nodes.push((PAGE, page));

    TreeUpdate {
        nodes,
        tree: Some(TreeInfo {
            root: WINDOW,
            toolkit_name: Some("a11y-probe on Iced".to_owned()),
            toolkit_version: Some("0.14.0".to_owned()),
        }),
        tree_id: TreeId::ROOT,
        focus: model.focus.map_or(WINDOW, Control::node),
    }
}

/// What `WebView::send_accessibility_root_node` sends: a scroll view the size of the page's
/// view, in CSS pixels, and under it the place where the document's tree goes.
fn view_tree(model: &Model) -> TreeUpdate {
    let layout = &model.layout;
    let mut root = Node::new(Role::ScrollView);
    if let Some(page) = layout.parts.get(&Part::Page) {
        root.set_bounds(Rect {
            x0: 0.0,
            y0: 0.0,
            x1: page.x1 - page.x0,
            y1: page.y1 - page.y0,
        });
    }
    // CSS pixels to physical ones. The probe's page is not zoomed, so this is the scale of
    // the window.
    if layout.scale != 1.0 {
        root.set_transform(Affine::scale(layout.scale));
    }
    root.set_children(vec![VIEW_GRAFT]);

    let mut graft = Node::new(Role::GenericContainer);
    graft.set_tree_id(DOCUMENT_TREE);

    TreeUpdate {
        nodes: vec![(VIEW_ROOT, root), (VIEW_GRAFT, graft)],
        tree: Some(TreeInfo::new(VIEW_ROOT)),
        tree_id: VIEW_TREE,
        focus: VIEW_ROOT,
    }
}

/// A stand-in for what Servo's layout sends for
/// `<body><h1>…</h1><p>…</p></body>`: the document, the body as the root web area, a heading
/// with its level and its name taken from its text, and the text itself as text runs.
fn document_tree(model: &Model) -> TreeUpdate {
    let layout = &model.layout;

    let mut document = Node::new(Role::GenericContainer);
    document.set_children(vec![DOCUMENT_BODY]);

    let mut body = Node::new(Role::RootWebArea);
    body.set_children(vec![DOCUMENT_HEADING, DOCUMENT_PARAGRAPH]);

    let mut heading = Node::new(Role::Heading);
    heading.set_level(1);
    heading.set_label(model.page.heading.clone());
    set_page_bounds(&mut heading, layout, Part::Heading);
    heading.set_children(vec![DOCUMENT_HEADING_TEXT]);

    let mut heading_text = Node::new(Role::TextRun);
    heading_text.set_value(model.page.heading.clone());
    set_page_bounds(&mut heading_text, layout, Part::Heading);

    let mut paragraph = Node::new(Role::Paragraph);
    set_page_bounds(&mut paragraph, layout, Part::Paragraph);
    paragraph.set_children(vec![DOCUMENT_PARAGRAPH_TEXT]);

    let mut paragraph_text = Node::new(Role::TextRun);
    paragraph_text.set_value(model.page.paragraph.clone());
    set_page_bounds(&mut paragraph_text, layout, Part::Paragraph);

    TreeUpdate {
        nodes: vec![
            (DOCUMENT_ROOT, document),
            (DOCUMENT_BODY, body),
            (DOCUMENT_HEADING, heading),
            (DOCUMENT_HEADING_TEXT, heading_text),
            (DOCUMENT_PARAGRAPH, paragraph),
            (DOCUMENT_PARAGRAPH_TEXT, paragraph_text),
        ],
        tree: Some(TreeInfo::new(DOCUMENT_ROOT)),
        tree_id: DOCUMENT_TREE,
        focus: DOCUMENT_ROOT,
    }
}

fn set_bounds(node: &mut Node, layout: &Layout, part: Part) {
    if let Some(rect) = layout.parts.get(&part) {
        node.set_bounds(*rect);
    }
}

/// The updates as indented text, one node to a line, for `--dump-tree`.
pub fn outline(updates: &[TreeUpdate]) -> String {
    let mut out = String::new();
    for update in updates {
        let name = if update.tree_id == TreeId::ROOT {
            "the window"
        } else if update.tree_id == VIEW_TREE {
            "the page's view"
        } else {
            "the document"
        };
        out.push_str(&format!(
            "tree of {name}; focus on node {}\n",
            update.focus.0
        ));
        let nodes: HashMap<NodeId, &Node> =
            update.nodes.iter().map(|(id, node)| (*id, node)).collect();
        if let Some(info) = &update.tree {
            outline_node(&nodes, info.root, 1, &mut out);
        }
    }
    out
}

fn outline_node(nodes: &HashMap<NodeId, &Node>, id: NodeId, depth: usize, out: &mut String) {
    let Some(node) = nodes.get(&id) else {
        return;
    };
    let mut line = format!("{}{} {:?}", "  ".repeat(depth), id.0, node.role());
    if let Some(label) = node.label() {
        line.push_str(&format!(" name={label:?}"));
    }
    if let Some(value) = node.value() {
        line.push_str(&format!(" value={value:?}"));
    }
    if let Some(level) = node.level() {
        line.push_str(&format!(" level={level}"));
    }
    if node.is_disabled() {
        line.push_str(" disabled");
    }
    let actions: Vec<&str> = [
        (Action::Click, "click"),
        (Action::Focus, "focus"),
        (Action::SetValue, "set-value"),
    ]
    .into_iter()
    .filter(|(action, _)| node.supports_action(*action))
    .map(|(_, name)| name)
    .collect();
    if !actions.is_empty() {
        line.push_str(&format!(" actions={}", actions.join(",")));
    }
    if let Some(rect) = node.bounds() {
        line.push_str(&format!(
            " at=({:.0},{:.0})-({:.0},{:.0})",
            rect.x0, rect.y0, rect.x1, rect.y1
        ));
    }
    if node.tree_id().is_some() {
        line.push_str(" <another tree is grafted here>");
    }
    out.push_str(&line);
    out.push('\n');
    for child in node.children() {
        outline_node(nodes, *child, depth + 1, out);
    }
}

/// Bounds of a part of the page, from the top left of the page, as Servo reports them.
fn set_page_bounds(node: &mut Node, layout: &Layout, part: Part) {
    if let (Some(rect), Some(page)) = (layout.parts.get(&part), layout.parts.get(&Part::Page)) {
        node.set_bounds(Rect {
            x0: rect.x0 - page.x0,
            y0: rect.y0 - page.y0,
            x1: rect.x1 - page.x0,
            y1: rect.y1 - page.y0,
        });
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

    fn model() -> Model {
        let rect = |x0: f64, y0: f64, x1: f64, y1: f64| Rect { x0, y0, x1, y1 };
        let parts = HashMap::from([
            (Part::Toolbar, rect(0.0, 0.0, 900.0, 40.0)),
            (Part::Control(Control::Back), rect(8.0, 6.0, 40.0, 34.0)),
            (Part::Control(Control::Forward), rect(48.0, 6.0, 80.0, 34.0)),
            (Part::Control(Control::Reload), rect(88.0, 6.0, 150.0, 34.0)),
            (Part::Control(Control::Address), rect(158.0, 6.0, 892.0, 34.0)),
            (Part::Status, rect(0.0, 40.0, 900.0, 60.0)),
            (Part::Page, rect(0.0, 60.0, 900.0, 600.0)),
            (Part::Heading, rect(16.0, 76.0, 400.0, 110.0)),
            (Part::Paragraph, rect(16.0, 118.0, 400.0, 138.0)),
        ]);
        Model {
            title: "Accessibility probe".to_owned(),
            address: "https://example.org/".to_owned(),
            status: "Ready".to_owned(),
            can_go_back: true,
            can_go_forward: false,
            focus: None,
            page: Page {
                heading: "Example Domain".to_owned(),
                paragraph: "A paragraph.".to_owned(),
            },
            layout: Layout { scale: 1.5, parts },
        }
    }

    /// Feeds the three updates to AccessKit's own reader, as an adapter would. It panics on
    /// a tree it cannot accept.
    fn read(model: &Model) -> Tree {
        let mut updates = build(model).into_iter();
        let mut tree = Tree::new(updates.next().expect("the window's tree"), true);
        for update in updates {
            tree.update_and_process_changes(update, &mut NoChanges);
        }
        tree
    }

    /// Every node under `node`, grafted trees included, as (role, name, value).
    fn walk(node: NodeRef, found: &mut Vec<(Role, Option<String>, Option<String>)>) {
        found.push((node.role(), node.label(), node.value()));
        for child in node.children() {
            walk(child, found);
        }
    }

    fn find_heading<'a>(node: NodeRef<'a>) -> Option<NodeRef<'a>> {
        if node.role() == Role::Heading {
            return Some(node);
        }
        node.children().find_map(find_heading)
    }

    #[test]
    fn toolbar_controls_have_a_name_and_a_role() {
        let tree = read(&model());
        let mut found = Vec::new();
        walk(tree.state().root(), &mut found);

        assert!(found.contains(&(Role::Button, Some("Back".to_owned()), None)));
        assert!(found.contains(&(Role::Button, Some("Forward".to_owned()), None)));
        assert!(found.contains(&(Role::Button, Some("Reload".to_owned()), None)));
        assert!(found.contains(&(
            Role::TextInput,
            Some("Address".to_owned()),
            Some("https://example.org/".to_owned())
        )));
    }

    #[test]
    fn the_heading_of_the_page_is_reached_through_two_grafts() {
        let tree = read(&model());
        let heading = find_heading(tree.state().root()).expect("a heading");
        assert_eq!(heading.label().as_deref(), Some("Example Domain"));
        assert_eq!(heading.level(), Some(1));
        assert_eq!(heading.locate(), (DOCUMENT_HEADING, DOCUMENT_TREE));
    }

    #[test]
    fn a_button_that_cannot_be_used_is_disabled() {
        let tree = read(&model());
        let state = tree.state();
        let forward = state
            .node_by_tree_local_id(FORWARD, TreeId::ROOT)
            .expect("the Forward button");
        assert!(forward.is_disabled());
        let back = state
            .node_by_tree_local_id(BACK, TreeId::ROOT)
            .expect("the Back button");
        assert!(!back.is_disabled());
    }

    #[test]
    fn focus_follows_the_model() {
        let mut model = model();
        let tree = read(&model);
        assert_eq!(
            tree.state().focus().map(|node| node.role()),
            Some(Role::Window)
        );

        model.focus = Some(Control::Address);
        let tree = read(&model);
        let focus = tree.state().focus().expect("a focused node");
        assert_eq!(focus.role(), Role::TextInput);
        assert_eq!(focus.label().as_deref(), Some("Address"));
    }

    #[test]
    fn the_heading_is_where_the_window_draws_it() {
        let tree = read(&model());
        let heading = find_heading(tree.state().root()).expect("a heading");
        let bounds = heading.bounding_box().expect("bounds of the heading");
        // Logical (16, 76) to (400, 110), at one and a half physical pixels to a logical one.
        assert_eq!(
            bounds,
            Rect {
                x0: 24.0,
                y0: 114.0,
                x1: 600.0,
                y1: 165.0
            }
        );
    }

    #[test]
    fn a_second_set_of_updates_is_accepted() {
        let mut model = model();
        let mut tree = read(&model);
        model.address = "https://example.com/two".to_owned();
        model.page.heading = "Two".to_owned();
        model.can_go_forward = true;
        for update in build(&model) {
            tree.update_and_process_changes(update, &mut NoChanges);
        }
        let heading = find_heading(tree.state().root()).expect("a heading");
        assert_eq!(heading.label().as_deref(), Some("Two"));
    }
}
