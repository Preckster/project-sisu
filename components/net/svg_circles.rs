/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! `<use>` elements that go round in a circle, such as those of two symbols that use each other.
//!
//! Only the `<use>` that closes a circle shows nothing: the one that refers to an element which it
//! is in itself, or which a `<use>` that led to it is in
//! (<https://svgwg.org/svg2-draft/struct.html#UseElement>). `usvg` finds only the shortest circles.
//! It goes round in the others until it is too deep, and then gives up the whole drawing.
//!
//! Which `<use>` closes a circle depends on where the drawing enters it. So [`without_circles`]
//! writes a new source, in which each `<use>` of a circle has a copy of what it refers to, made for
//! the way that led there.

use std::collections::VecDeque;

use log::warn;
use resvg::usvg::roxmltree::{Document, Node, NodeId};
use rustc_hash::{FxHashMap, FxHashSet};

const XLINK_NAMESPACE: &str = "http://www.w3.org/1999/xlink";
const XML_NAMESPACE: &str = "http://www.w3.org/XML/1998/namespace";

/// The largest number of bytes that the new source may have. Symbols that all use each other have
/// more ways through them than there is memory, and what is short in the document, such as a prefix
/// that stands for a long namespace, can be written out in many places.
const MAX_SOURCE: usize = 16 * 1024 * 1024;

/// The largest number of elements that all the ways to the copies have together. A `<use>` whose
/// copy is missing shows nothing.
const MAX_WAY_ELEMENTS: usize = 1_000_000;

/// The largest number of elements that all the [`CircleUse::inside`] have together.
const MAX_INSIDE_ELEMENTS: usize = 1_000_000;

/// The source of `document` without circles, or `None` if there is none in it, or if it would take
/// too much memory. The document is then taken as it is. If it has a long circle it is refused,
/// because the count of its work (`svg_work.rs`) goes round in the circle until it is too deep.
pub(crate) fn without_circles(document: &Document, max_depth: u32) -> Option<String> {
    const END: &str = "</svg>";
    let root = document.root_element();
    if root.tag_name().name() != "svg" {
        return None;
    }
    let mut writer = Writer {
        circles: Circles::find(document, max_depth)?,
        source: String::new(),
        names: FxHashMap::default(),
        pending: VecDeque::new(),
        way_elements: 0,
    };
    writer.write(root, None, &[])?;
    writer.source.truncate(writer.source.len() - END.len());
    writer.source.push_str("<defs>");
    while let Some(copy) = writer.pending.pop_front() {
        let name = writer.names[&copy].clone();
        let element = document.get_node(copy.element)?;
        writer.write(element, Some(&name), &copy.way)?;
    }
    writer.source.push_str("</defs>");
    writer.source.push_str(END);
    Some(writer.source)
}

/// The id that a `<use>` refers to, as `usvg` reads it.
fn used_id<'a>(node: Node<'a, '_>) -> Option<&'a str> {
    if !node.is_element() || node.tag_name().name() != "use" {
        return None;
    }
    node.attributes()
        .find(|attribute| attribute.name() == "href" && attribute.namespace().is_none())
        .or_else(|| node.attribute_node((XLINK_NAMESPACE, "href")))?
        .value()
        .trim()
        .strip_prefix('#')
}

/// A `<use>` that is part of a circle.
struct CircleUse {
    target: NodeId,
    /// The elements that this one is in and that a `<use>` of a circle refers to.
    inside: Vec<NodeId>,
}

struct Circles {
    uses: FxHashMap<NodeId, CircleUse>,
    /// What the ids of the copies begin with. No id of the document does.
    prefix: String,
}

impl Circles {
    fn find(document: &Document, max_depth: u32) -> Option<Self> {
        let mut ids = FxHashMap::default();
        for node in document.descendants() {
            if let Some(id) = node.attribute("id") {
                ids.entry(id).or_insert(node.id());
            }
        }
        let mut targets: FxHashMap<NodeId, NodeId> = document
            .descendants()
            .filter_map(|node| Some((node.id(), *ids.get(used_id(node)?)?)))
            .collect();
        if targets.is_empty() {
            return None;
        }

        // A `<use>` is in a circle if what it refers to leads back to it.
        let groups = groups(document, &targets);
        let group = |id: NodeId| groups[id.get_usize()];
        targets.retain(|element, target| group(*element) == group(*target));
        if targets.is_empty() {
            return None;
        }

        let used: FxHashSet<NodeId> = targets.values().copied().collect();
        let mut uses = FxHashMap::default();
        let mut inside_elements = 0;
        for (element, target) in targets {
            let mut inside = Vec::new();
            for (depth, ancestor) in document.get_node(element)?.ancestors().enumerate() {
                // What lies between two elements of a group is in the group too.
                if group(ancestor.id()) != group(element) {
                    break;
                }
                // `usvg` refuses such a document anyway.
                if depth > max_depth as usize {
                    return None;
                }
                if used.contains(&ancestor.id()) {
                    inside_elements += 1;
                    if inside_elements > MAX_INSIDE_ELEMENTS {
                        warn!("Too many <use> elements of an SVG are deep inside of its circles");
                        return None;
                    }
                    inside.push(ancestor.id());
                }
            }
            uses.insert(element, CircleUse { target, inside });
        }

        let mut prefix = "circle-".to_owned();
        while ids.keys().any(|id| id.starts_with(&prefix)) {
            prefix.push('-');
        }
        Some(Self { uses, prefix })
    }
}

/// Put the nodes of a document into groups: two are in the same one if each leads to the other,
/// where a node leads to its children and a `<use>` to what it refers to. The result has the group
/// of each node, by its number in the document.
///
/// This is Tarjan's algorithm for strongly connected components. It is not recursive, because a
/// document can be nested deeper than the stack is.
fn groups(document: &Document, targets: &FxHashMap<NodeId, NodeId>) -> Vec<usize> {
    struct Step<'a, 'input> {
        index: usize,
        next_child: Option<Node<'a, 'input>>,
        target: Option<NodeId>,
    }

    let number_of_nodes = document.descendants().count();
    // 0 stands for "none yet" in each of these.
    let mut orders = vec![0; number_of_nodes];
    let mut lowest = vec![0; number_of_nodes];
    let mut groups = vec![0; number_of_nodes];
    let (mut last_order, mut last_group) = (0, 0);
    let mut open = Vec::new();
    let mut steps: Vec<Step> = Vec::new();

    let mut next = Some(document.root());
    loop {
        if let Some(node) = next.take() {
            let index = node.id().get_usize();
            last_order += 1;
            orders[index] = last_order;
            lowest[index] = last_order;
            open.push(index);
            steps.push(Step {
                index,
                next_child: node.first_child(),
                target: targets.get(&node.id()).copied(),
            });
        }
        let Some(step) = steps.last_mut() else {
            return groups;
        };
        let index = step.index;
        let successor = match step.next_child {
            Some(child) => {
                step.next_child = child.next_sibling();
                Some(child)
            },
            None => step.target.take().and_then(|id| document.get_node(id)),
        };
        if let Some(successor) = successor {
            let successor_index = successor.id().get_usize();
            if orders[successor_index] == 0 {
                next = Some(successor);
            } else if groups[successor_index] == 0 {
                lowest[index] = lowest[index].min(orders[successor_index]);
            }
            continue;
        }

        steps.pop();
        if let Some(parent) = steps.last() {
            lowest[parent.index] = lowest[parent.index].min(lowest[index]);
        }
        if lowest[index] == orders[index] {
            last_group += 1;
            while let Some(member) = open.pop() {
                groups[member] = last_group;
                if member == index {
                    break;
                }
            }
        }
    }
}

/// A copy of an element, for one way that leads to it.
#[derive(Clone, Eq, Hash, PartialEq)]
struct ElementCopy {
    element: NodeId,
    /// The elements of the circle that each `<use>` on the way is in, sorted. Nothing in the copy
    /// can use one of them again.
    way: Vec<NodeId>,
}

struct Writer {
    circles: Circles,
    source: String,
    /// The ids of the copies.
    names: FxHashMap<ElementCopy, String>,
    /// The copies that are not written yet.
    pending: VecDeque<ElementCopy>,
    way_elements: usize,
}

impl Writer {
    /// The id of the copy that a `<use>` of a circle shows, or `None` if it closes the circle.
    fn name_of_copy(&mut self, element: NodeId, way: &[NodeId]) -> Option<String> {
        let CircleUse { target, inside } = &self.circles.uses[&element];
        if way.contains(target) || inside.contains(target) {
            return None;
        }
        let mut way = [way, inside].concat();
        way.sort_unstable_by_key(|id| id.get());
        way.dedup();
        let copy = ElementCopy {
            element: *target,
            way,
        };
        if let Some(name) = self.names.get(&copy) {
            return Some(name.clone());
        }
        self.way_elements += copy.way.len();
        if self.way_elements > MAX_WAY_ELEMENTS {
            return None;
        }
        let name = format!("{}{}", self.circles.prefix, self.names.len());
        self.names.insert(copy.clone(), name.clone());
        self.pending.push_back(copy);
        Some(name)
    }

    /// Write an element with everything in it. A copy gets an id of its own, and the elements in it
    /// have none: what refers to them means the originals. Returns `None` if the source gets too
    /// large.
    fn write(&mut self, element: Node, copy_id: Option<&str>, way: &[NodeId]) -> Option<()> {
        enum Step<'a, 'input> {
            /// A node, and the namespace of its parent if that is written.
            Node(Node<'a, 'input>, Option<&'a str>),
            End(&'input str),
        }

        // This is not recursive, because a document can be nested deeper than the stack is.
        let mut steps = vec![Step::Node(element, None)];
        while let Some(step) = steps.pop() {
            let (node, parent_namespace) = match step {
                Step::Node(node, parent_namespace) => (node, parent_namespace),
                Step::End(name) => {
                    self.push("</")?;
                    self.push(name)?;
                    self.push(">")?;
                    continue;
                },
            };
            if node.is_text() {
                self.push_escaped(node.text().unwrap_or_default())?;
                continue;
            }
            if !node.is_element() {
                continue;
            }

            let element_name = node.tag_name().name();
            let namespace = node.tag_name().namespace().unwrap_or_default();
            self.push("<")?;
            self.push(element_name)?;
            if parent_namespace != Some(namespace) {
                self.push_attribute("xmlns", namespace)?;
            }
            if node == element {
                self.push_attribute("xmlns:xlink", XLINK_NAMESPACE)?;
                if let Some(id) = copy_id {
                    self.push_attribute("id", id)?;
                }
            }
            let is_in_circle = self.circles.uses.contains_key(&node.id());
            for attribute in node.attributes() {
                let name = attribute.name();
                let prefix = match attribute.namespace() {
                    None if name == "id" && copy_id.is_some() => continue,
                    None => "",
                    Some(XLINK_NAMESPACE) => "xlink:",
                    Some(XML_NAMESPACE) => "xml:",
                    // `usvg` has no use for the others.
                    Some(_) => continue,
                };
                if name == "href" && is_in_circle {
                    continue;
                }
                self.push_attribute(&format!("{prefix}{name}"), attribute.value())?;
            }
            if is_in_circle && let Some(name) = self.name_of_copy(node.id(), way) {
                self.push_attribute("href", &format!("#{name}"))?;
            }
            self.push(">")?;
            steps.push(Step::End(element_name));
            steps.extend(
                node.children()
                    .rev()
                    .map(|child| Step::Node(child, Some(namespace))),
            );
        }
        Some(())
    }

    fn push_attribute(&mut self, name: &str, value: &str) -> Option<()> {
        self.push(" ")?;
        self.push(name)?;
        self.push("=\"")?;
        self.push_escaped(value)?;
        self.push("\"")
    }

    fn push_escaped(&mut self, text: &str) -> Option<()> {
        let mut rest = text;
        while let Some(index) = rest.find(['&', '<', '>', '"']) {
            self.push(&rest[..index])?;
            self.push(match rest.as_bytes()[index] {
                b'&' => "&amp;",
                b'<' => "&lt;",
                b'>' => "&gt;",
                _ => "&quot;",
            })?;
            rest = &rest[index + 1..];
        }
        self.push(rest)
    }

    /// Everything that is written from the document goes through here, so that nothing gets past
    /// the limit.
    fn push(&mut self, text: &str) -> Option<()> {
        if self.source.len() + text.len() > MAX_SOURCE {
            warn!("An SVG gets too large without the circles of its <use> elements");
            return None;
        }
        self.source.push_str(text);
        Some(())
    }
}
