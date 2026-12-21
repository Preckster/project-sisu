// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The accessibility tree of the downloads: the button, its panel and the page.

use super::*;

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
pub(super) fn downloads_nodes(state: &State, layout: &Layout, nodes: &mut Vec<(NodeId, Node)>) {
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
