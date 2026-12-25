/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A limit on the work that an SVG picture is for its parser, `usvg`.
//!
//! `usvg` writes out everything that a picture uses more than once: the content of a `<use>` for each
//! `<use>`, a marker for each corner of a line, and a pattern, a mask or a clip path for each shape
//! that has it, unless they can share one. So a small file can need much memory and time, and
//! `usvg` has no limit for this.
//!
//! This walks through the picture in the order in which `usvg` does, without making anything, and
//! counts. It ends as soon as the count is beyond the limit, so it never takes long itself. Where it
//! cannot know what `usvg` does, it takes the larger number. The figures behind the weights are in
//! `docs/measurements/svg-image-limits.md`.

use std::borrow::Cow;
use std::cell::Cell;
use std::io::Read;
use std::rc::Rc;

use data_url::DataUrl;
use flate2::read::GzDecoder;
use pixels::{MAX_ENTITY_GROWTH, svg_entity_growth};
use resvg::usvg::roxmltree::{Attribute, Document, Node, NodeId, ParsingOptions};
use rustc_hash::{FxHashMap, FxHashSet};
use simplecss::{
    AttributeOperator, Declaration, DeclarationTokenizer, Element, PseudoClass, StyleSheet,
};
use smallvec::SmallVec;

/// The largest amount of work that one SVG picture may be, with the SVG pictures inside of it.
///
/// One unit is about one byte of path data: 20 ns and at most 8 bytes of memory in a release build.
pub(crate) const MAX_SVG_WORK: u64 = 96 * 1024 * 1024;

/// The largest number of attributes of one element, and of names for namespaces in one file.
/// `roxmltree` compares each with all the others.
const MAX_ATTRIBUTES: usize = 500;
/// The largest number of times that `roxmltree` may compare two names of namespaces or entities.
const MAX_COMPARISONS: usize = 500_000_000;

/// What an element costs beside its attributes.
const ELEMENT: u64 = 64;
/// What an attribute costs beside its value.
const ATTRIBUTE: u64 = 4;
/// What a character of a text costs: it becomes an outline.
const CHARACTER: u64 = 64;
/// What it costs to lay out a character once.
const LAYOUT: u64 = 20;
/// What a character that has a place of its own costs beside that.
const PLACED_CHARACTER: u64 = 256;
/// What a byte of a path costs beside itself if the element has a `pathLength`: `usvg` measures the
/// path to stretch its dashes, and halves a curve until the result is good.
const MEASURED_BYTE: u64 = 40;
/// Values up to this length are not counted again for each element that inherits them.
const SHORT_VALUE: usize = 64;
/// How many levels of elements a resource inside of another one counts for. `usvg` calls itself for
/// both, and needs more of the stack for a resource.
const RESOURCE_LEVELS: u32 = 10;
/// The same for an SVG picture inside of this one.
const PICTURE_LEVELS: u32 = 20;
/// What it costs to visit an element once more. At its end `usvg` goes through the whole picture
/// several times, and through a resource again for each element that has it, also if they share it.
const VISIT: u64 = 4;
/// `usvg` keeps a text three times: as it was read, laid out, and as paths. Each has its own copy of a
/// paint whose coordinates are those of the box of the text, but only the paths are visited at the end.
const TEXT_COPIES: u64 = 3;
/// The lines that `text-decoration` can draw. Each is a path of its own, with a paint.
const TEXT_LINES: [&str; 3] = ["underline", "overline", "line-through"];

/// Attributes that can be long and that no other element inherits.
const NOT_INHERITED_VALUES: [&str; 13] = [
    "class",
    "d",
    "dx",
    "dy",
    "href",
    "id",
    "points",
    "rotate",
    "style",
    "transform",
    "values",
    "x",
    "y",
];

/// How many steps of matching selectors are one unit of work. They are made twice, here and by
/// `usvg`.
const STEPS: u64 = 3;

const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";
const XLINK_NAMESPACE: &str = "http://www.w3.org/1999/xlink";
const XML_NAMESPACE: &str = "http://www.w3.org/XML/1998/namespace";

/// How a compressed SVG document begins.
pub(crate) const GZIP_MAGIC_NUMBER: &[u8] = &[0x1f, 0x8b];

/// The picture is more work than it may be.
#[derive(Debug, PartialEq)]
pub(crate) struct TooMuchWork;

type Result<T> = std::result::Result<T, TooMuchWork>;

/// Unpack an SVG document if it is compressed, and stop one byte after `limit`. If it cannot be
/// unpacked, the error is the number of bytes before the mistake.
pub(crate) fn unpack_svg(bytes: &[u8], limit: usize) -> std::result::Result<Cow<'_, [u8]>, usize> {
    if !bytes.starts_with(GZIP_MAGIC_NUMBER) {
        return Ok(Cow::Borrowed(bytes));
    }
    let mut unpacked = Vec::new();
    match GzDecoder::new(bytes)
        .take(limit as u64 + 1)
        .read_to_end(&mut unpacked)
    {
        Ok(_) => Ok(Cow::Owned(unpacked)),
        Err(_) => Err(unpacked.len()),
    }
}

/// Whether the XML parser gets through the source in a time that grows with its length only. To be
/// asked before the source is parsed at all. `growth` is what its entities may add.
pub(crate) fn is_svg_source_simple(source: &[u8], growth: usize) -> bool {
    let mut names = FxHashSet::default();
    let mut declarations = growth / 16;
    let mut entities = 0_usize;
    let mut position = 0;
    while let Some(start) = source[position..].iter().position(|byte| *byte == b'<') {
        position += start + 1;
        let tag = &source[position..];
        if tag.starts_with(b"!--") || tag.starts_with(b"![CDATA[") {
            continue;
        }
        if tag.starts_with(b"!ENTITY") {
            entities += 1;
        }
        let mut attributes = 0;
        let mut quote = None;
        let mut name_start = 0;
        for (index, byte) in tag.iter().enumerate() {
            match (quote, *byte) {
                (Some(open), byte) if byte == open => {
                    quote = None;
                    name_start = index + 1;
                },
                // There is no `<` in an attribute, but there is in an entity.
                (_, b'<') | (None, b'>') => break,
                (None, b'"' | b'\'') => {
                    quote = Some(*byte);
                    let name = tag[name_start..index].trim_ascii();
                    let Some(name) = name.strip_suffix(b"=") else {
                        continue;
                    };
                    attributes += 1;
                    if attributes > MAX_ATTRIBUTES {
                        return false;
                    }
                    // Before the first one is the name of the element.
                    let name = name
                        .trim_ascii()
                        .rsplit(u8::is_ascii_whitespace)
                        .next()
                        .unwrap_or_default();
                    if name.starts_with(b"xmlns") {
                        declarations += 1;
                        names.insert(name);
                    }
                },
                _ => {},
            }
        }
    }
    // An element with a namespace of its own gets a copy of all those around it, and an entity is
    // looked for among all.
    let copies = declarations.saturating_mul(names.len() * names.len());
    let references = source.iter().filter(|byte| **byte == b'&').count() + growth / 4;
    names.len() <= MAX_ATTRIBUTES &&
        copies.saturating_add(references.saturating_mul(entities)) <= MAX_COMPARISONS
}

/// Take the work that a picture is from `left`, or fail if it is more than that.
pub(crate) fn take_svg_work(document: &Document, max_depth: u32, left: &Cell<u64>) -> Result<()> {
    take_work_at(document, 0, max_depth, left).map(|_| ())
}

/// The same for a picture that is `depth` levels deep inside of others.
fn take_work_at(document: &Document, depth: u32, max_depth: u32, left: &Cell<u64>) -> Result<Made> {
    let texts = style_texts(document);
    let budget = Budget { left };
    budget.take(style_sheet_work(&texts))?;
    let mut style_sheet = StyleSheet::new();
    for text in &texts {
        style_sheet.parse_more(text);
    }

    let mut walk = Walk::new(document, &style_sheet, max_depth, budget);
    let start = walk.begin(depth);
    for child in document.root().children() {
        walk.element(
            child,
            &Style::default(),
            &State::default(),
            depth,
            Place::Drawn,
        )?;
    }
    walk.take_searches()?;
    Ok(walk.end(start, depth))
}

/// The content of the `<style>` elements, as `usvg` takes it.
fn style_texts(document: &Document) -> Vec<String> {
    document
        .descendants()
        .filter(|node| node.has_tag_name("style"))
        .map(|node| {
            node.children()
                .filter(|child| child.is_text())
                .filter_map(|child| child.text())
                .collect()
        })
        .collect()
}

/// What it costs to parse the style sheets. This is asked before that is done.
fn style_sheet_work(texts: &[String]) -> u64 {
    let mut work: u64 = 0;
    let mut selectors: u64 = 0;
    for text in texts {
        let length = text.len() as u64;
        let longest_line = text.lines().map(str::len).max().unwrap_or(0) as u64;
        let text = &without_data_addresses(text);
        let count = |bytes: &[u8]| -> u64 {
            text.bytes().filter(|byte| bytes.contains(byte)).count() as u64
        };
        // At the end of each value and after each number, the parser finds its place in the text: it
        // goes back to the start of the line, and counts all the lines before it.
        let places = count(b"{:#@!") + count_numbers(text);
        work = work
            .saturating_add(length)
            .saturating_add(places.saturating_mul(longest_line + length / 6) / 25);

        // Every selector of a list gets a copy of all the declarations, of 40 bytes each.
        let copies = if has_hidden_braces(text) {
            (count(b",") + 1).saturating_mul(count(b":"))
        } else {
            declaration_copies(text)
        };
        work = work.saturating_add(copies.saturating_mul(5));

        // All rules are sorted again after each `<style>`.
        selectors += count(b"{,");
        work = work.saturating_add(selectors);
    }
    work
}

/// A style sheet without the content of its `data:` addresses. Drawing programs put whole fonts into
/// them, and the parser goes over those in one step.
///
/// This cannot hide anything that the parser does look at. After a quote or a parenthesis that is
/// not the start of an address, `data:` is a mistake, and the parser goes on after the next brace.
fn without_data_addresses(text: &str) -> String {
    const DATA: &str = "data:";
    let mut result = String::new();
    let mut rest = text;
    while let Some(start) = rest.find(DATA) {
        let (before, address) = rest.split_at(start + DATA.len());
        result.push_str(before);
        rest = address;
        if before[..start].ends_with(['"', '\'', '(']) {
            let end = rest.find(['"', '\'', '(', ')', '{', '}']);
            rest = &rest[end.unwrap_or(rest.len())..];
        }
    }
    result.push_str(rest);
    result
}

/// Whether a style sheet may have a brace that neither begins nor ends a block, because it is in a
/// comment, in a string or between parentheses.
fn has_hidden_braces(text: &str) -> bool {
    let mut end = None;
    let mut previous = b' ';
    for byte in text.bytes() {
        let is_comment = previous == b'/' && byte == b'*';
        match end {
            None if is_comment => end = Some(b'/'),
            None if matches!(byte, b'"' | b'\'') => end = Some(byte),
            None if byte == b'(' => end = Some(b')'),
            None => {},
            Some(b'/') if byte == b'/' && previous == b'*' => end = None,
            Some(last) if byte == last && last != b'/' => end = None,
            Some(_) if is_comment || matches!(byte, b'{' | b'}' | b'\\') => return true,
            Some(_) => {},
        }
        previous = byte;
    }
    false
}

/// The number of declarations of each block, times the number of its selectors.
fn declaration_copies(text: &str) -> u64 {
    let mut copies: u64 = 0;
    let mut selectors: u64 = 1;
    let mut in_block = false;
    for byte in text.bytes() {
        match byte {
            b'{' => in_block = true,
            b'}' => {
                in_block = false;
                selectors = 1;
            },
            b',' if !in_block => selectors += 1,
            b':' if in_block => copies = copies.saturating_add(selectors),
            _ => {},
        }
    }
    copies
}

#[derive(Clone, Copy)]
struct Budget<'a> {
    left: &'a Cell<u64>,
}

impl Budget<'_> {
    fn take(&self, work: u64) -> Result<()> {
        let left = self.left.get().checked_sub(work).ok_or(TooMuchWork)?;
        self.left.set(left);
        Ok(())
    }
}

/// The properties that lead to other elements, or that hide one.
#[derive(Clone, Copy, PartialEq)]
enum Property {
    ClipPath,
    Mask,
    Filter,
    Display,
    Fill,
    Stroke,
    MarkerStart,
    MarkerMid,
    MarkerEnd,
    TextDecoration,
    /// `xml:space`
    Space,
}

impl Property {
    const COUNT: usize = 11;
    /// These can keep an element from being drawn. No other element inherits them.
    const HIDING: [Self; 4] = [Self::ClipPath, Self::Mask, Self::Filter, Self::Display];
    const MARKERS: [Self; 3] = [Self::MarkerStart, Self::MarkerMid, Self::MarkerEnd];

    fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "clip-path" => Self::ClipPath,
            "mask" => Self::Mask,
            "filter" => Self::Filter,
            "display" => Self::Display,
            "fill" => Self::Fill,
            "stroke" => Self::Stroke,
            "marker-start" => Self::MarkerStart,
            "marker-mid" => Self::MarkerMid,
            "marker-end" => Self::MarkerEnd,
            "text-decoration" => Self::TextDecoration,
            "space" => Self::Space,
            _ => return None,
        })
    }
}

/// The fill and the stroke of an element.
type Paints<'a> = [Option<&'a str>; 2];

/// What an element gets from the place where it is written.
#[derive(Clone, Default)]
struct Style<'a> {
    values: [Option<&'a str>; Property::COUNT],
    /// Whether the element itself has a transformation. If that is not valid, nothing is drawn.
    has_transform: bool,
    /// How much there is to look through to find an inherited value.
    ancestors: u64,
    /// The length of the long values that may be inherited.
    long_values: u64,
    /// The paints of the lines at a text. They are those of the element that asks for the line.
    lines: [Option<Paints<'a>>; TEXT_LINES.len()],
}

impl<'a> Style<'a> {
    fn get(&self, property: Property) -> Option<&'a str> {
        self.values[property as usize].filter(|value| *value != "none")
    }

    fn paints(&self) -> Paints<'a> {
        [Property::Fill, Property::Stroke].map(|property| self.get(property))
    }

    fn is_hidden(&self) -> bool {
        self.values[Property::Display as usize] == Some("none")
    }
}

/// What an element gets from the place where it is used.
#[derive(Clone, Default)]
struct State<'a> {
    in_clip_path: bool,
    /// What `context-fill` and `context-stroke` stand for.
    context: Paints<'a>,
    /// The `<use>` that this is the content of.
    origin: Option<NodeId>,
}

#[derive(Clone, Copy, PartialEq)]
enum Place {
    Drawn,
    /// In `<defs>` and the like. It is read, but drawn only where something refers to it.
    Hidden,
}

/// The things that `usvg` keeps in lists and looks for from the start of the list.
#[derive(Clone, Copy)]
enum Listed {
    ClipPath,
    Mask,
    Filter,
    Paint,
}

/// What `usvg` meets when it goes through the picture at its end.
#[derive(Clone, Copy, Default)]
struct Searches {
    lengths: [u64; 4],
    searches: [u64; 4],
    /// How many elements `usvg` visits when it goes through the picture and all its resources. The
    /// content of a resource is visited for each element that has it. This doubles with each level
    /// if resources use each other twice, so nothing here may overflow.
    visits: u64,
}

impl Searches {
    fn combine(&mut self, other: &Self, combine: impl Fn(u64, u64) -> u64) {
        let pairs = self.lengths.iter_mut().zip(other.lengths);
        for (value, other) in pairs.chain(self.searches.iter_mut().zip(other.searches)) {
            *value = combine(*value, other);
        }
        self.visits = combine(self.visits, other.visits);
    }

    fn add(&mut self, other: &Self) {
        self.combine(other, u64::saturating_add);
    }

    /// What has been added since `before`.
    fn since(mut self, before: &Self) -> Self {
        self.combine(before, u64::saturating_sub);
        self
    }
}

/// What a part of the picture was when it was made.
#[derive(Clone, Copy, Default)]
struct Made {
    searches: Searches,
    /// How many levels there are inside of it.
    levels: u32,
}

/// The state before a part is made.
struct Start {
    searches: Searches,
    deepest: u32,
    circles: u64,
}

type Nodes<'a, 'input> = SmallVec<[Node<'a, 'input>; 2]>;

struct Walk<'a, 'input> {
    budget: Budget<'a>,
    style_sheet: &'a StyleSheet<'a>,
    max_depth: u32,
    /// The first element with an id, for `<use>`.
    targets: FxHashMap<&'a str, Node<'a, 'input>>,
    /// All the elements with an id, for everything else.
    links: FxHashMap<&'a str, Nodes<'a, 'input>>,
    nodes: u64,
    /// The styles of the places where resources are written.
    styles: FxHashMap<NodeId, Rc<Style<'a>>>,
    /// The resources that `usvg` makes only once and has made.
    shared: FxHashMap<NodeId, Made>,
    /// The resources that are being drawn now. `usvg` leaves out circles too.
    active: Vec<NodeId>,
    /// How often something was left out because of a circle.
    circles: u64,
    /// The work that the SVG pictures inside of this one are.
    pictures: FxHashMap<NodeId, (u64, Option<Made>)>,
    searches: Searches,
    /// The deepest level since the last `begin`.
    deepest: u32,
}

impl<'a, 'input: 'a> Walk<'a, 'input> {
    fn new(
        document: &'a Document<'input>,
        style_sheet: &'a StyleSheet<'a>,
        max_depth: u32,
        budget: Budget<'a>,
    ) -> Self {
        let mut targets = FxHashMap::default();
        let mut links: FxHashMap<&str, Nodes> = FxHashMap::default();
        let mut nodes = 0;
        for node in document.descendants() {
            nodes += 1;
            if let Some(id) = node.attribute("id") {
                targets.entry(id).or_insert(node);
            }
            for attribute in node.attributes().filter(|name| name.name() == "id") {
                links.entry(attribute.value()).or_default().push(node);
            }
        }
        Self {
            budget,
            style_sheet,
            max_depth,
            targets,
            links,
            nodes,
            styles: FxHashMap::default(),
            shared: FxHashMap::default(),
            active: Vec::new(),
            circles: 0,
            pictures: FxHashMap::default(),
            searches: Searches::default(),
            deepest: 0,
        }
    }

    fn take(&self, work: u64) -> Result<()> {
        self.budget.take(work)
    }

    /// Go to a level, or fail if it is too deep.
    fn reach(&mut self, depth: u32) -> Result<()> {
        self.deepest = self.deepest.max(depth);
        if depth > self.max_depth {
            return Err(TooMuchWork);
        }
        Ok(())
    }

    /// To be called before a part is made whose size is needed later.
    fn begin(&mut self, depth: u32) -> Start {
        Start {
            searches: self.searches,
            deepest: std::mem::replace(&mut self.deepest, depth),
            circles: self.circles,
        }
    }

    /// Returns what has been made since `start`, which was at the same depth.
    fn end(&mut self, start: Start, depth: u32) -> Made {
        let levels = self.deepest - depth;
        self.deepest = self.deepest.max(start.deepest);
        Made {
            searches: self.searches.since(&start.searches),
            levels,
        }
    }

    /// End a resource, and keep it if `usvg` makes it only once.
    fn share(&mut self, node: Node<'a, 'input>, start: Start, depth: u32, can_share: bool) {
        // What is left out of a circle depends on where the circle was entered. The next element may
        // get more, so it has to be counted again.
        let is_whole = self.circles == start.circles;
        let mut made = self.end(start, depth);
        if can_share && is_whole {
            // Nothing new comes into the lists when it is used again.
            made.searches.lengths = Default::default();
            self.shared.insert(node.id(), made);
        }
    }

    /// Count a part that has been made before: `usvg` goes through all of it again. That can be
    /// deeper than where it was made.
    fn visit_again(&mut self, made: &Made, depth: u32) -> Result<()> {
        self.reach(depth + made.levels)?;
        self.searches.add(&made.searches);
        Ok(())
    }

    /// Whether a resource is being drawn now, so that it is not drawn inside of itself.
    fn is_active(&mut self, node: Node<'a, 'input>) -> bool {
        let is_active = self.active.contains(&node.id());
        self.circles += u64::from(is_active);
        is_active
    }

    fn visit(&mut self, elements: u64) {
        self.searches.visits = self.searches.visits.saturating_add(elements);
    }

    /// Count an element as `usvg` reads it and, if it is drawn, as `usvg` converts it. Returns whether
    /// it surely becomes a part of the picture.
    fn element(
        &mut self,
        node: Node<'a, 'input>,
        parent: &Style<'a>,
        state: &State<'a>,
        depth: u32,
        place: Place,
    ) -> Result<bool> {
        self.take(1)?;
        let name = node.tag_name().name();
        if !is_svg_element(node) || name == "style" {
            return Ok(false);
        }
        self.reach(depth)?;
        let style = self.style(node, parent)?;
        let place = if style.is_hidden() {
            Place::Hidden
        } else {
            place
        };

        let is_group = matches!(name, "g" | "a" | "svg" | "switch");
        let mut is_sure = false;
        match name {
            "use" => is_sure = self.use_element(node, &style, state, depth, place)?,
            "text" => self.text(node, &style, state, depth, place)?,
            _ => {
                // A clip path takes no groups.
                let place = if is_group && !state.in_clip_path {
                    place
                } else {
                    Place::Hidden
                };
                for child in node.children() {
                    self.element(child, &style, state, depth + 1, place)?;
                }
            },
        }
        if name == "feImage" {
            // `usvg` looks for circles in the element that this shows.
            for target in self.linked(href(node).and_then(iri), &[]) {
                for _ in target.descendants() {
                    self.take(ELEMENT)?;
                }
            }
        }
        if place == Place::Hidden {
            return Ok(false);
        }

        self.visit(1);
        if is_shape(name) {
            self.shape(node, &style, state, depth)?;
            is_sure = is_shape_sure(node);
        } else if matches!(name, "g" | "a") {
            is_sure = !state.in_clip_path;
        } else if name == "image" {
            self.picture(node, depth)?;
        }
        if matches!(name, "image" | "svg") {
            // `usvg` may add a clip path of its own.
            self.search(Listed::ClipPath, 1);
        }
        if is_shape(name) || is_group || matches!(name, "use" | "text" | "image") {
            self.references(&style, state, depth)?;
        }
        Ok(is_sure && is_plain(node, &style))
    }

    /// Count the attributes and the matching rules of an element, and find what it gets from them.
    fn style(&self, node: Node<'a, 'input>, parent: &Style<'a>) -> Result<Style<'a>> {
        self.take(ELEMENT + parent.ancestors / 8)?;
        let mut style = Style {
            values: parent.values,
            has_transform: false,
            ancestors: parent.ancestors + 2,
            long_values: parent.long_values,
            lines: parent.lines,
        };
        for property in Property::HIDING {
            style.values[property as usize] = None;
        }
        style.values[Property::TextDecoration as usize] = None;
        let mut declared = [None; Property::COUNT];

        for attribute in node.attributes() {
            let (name, value) = (attribute.name(), attribute.value());
            if !matches!(
                attribute.namespace(),
                None | Some(SVG_NAMESPACE | XLINK_NAMESPACE | XML_NAMESPACE)
            ) {
                self.take(1)?;
                continue;
            }
            // A picture in an address is only copied, which is faster than anything else.
            let length = value.len() as u64;
            self.take(ATTRIBUTE + if name == "href" { length / 2 } else { length })?;
            style.ancestors += 1;
            style.has_transform |= name.starts_with("transform");
            if value == "inherit" {
                self.take(parent.ancestors / 8)?;
            }
            if value.len() > SHORT_VALUE && !NOT_INHERITED_VALUES.contains(&name) {
                style.long_values += length;
            }
            // The first one counts, if there are several with different namespaces.
            if let Some(property) = Property::from_name(name) &&
                declared[property as usize].is_none()
            {
                declared[property as usize] = Some((value, false));
            }
        }

        let available = self.budget.left.get().saturating_mul(STEPS);
        let steps = Cell::new(available);
        let element = Matched {
            node,
            steps: &steps,
        };
        for rule in &self.style_sheet.rules {
            if !element.step(1) {
                return Err(TooMuchWork);
            }
            if rule.selector.matches(&element) {
                for declaration in &rule.declarations {
                    self.declaration(declaration, &mut style, &mut declared)?;
                }
            }
        }
        self.take((available - steps.get()) / STEPS)?;

        if let Some(value) = node.attribute("style") {
            for declaration in DeclarationTokenizer::from(value) {
                self.declaration(&declaration, &mut style, &mut declared)?;
            }
        }

        for (index, declared) in declared.into_iter().enumerate() {
            match declared {
                Some(("inherit", _)) => style.values[index] = parent.values[index],
                Some((value, _)) => style.values[index] = Some(value),
                None => {},
            }
        }
        if let Some(value) = style.get(Property::TextDecoration) {
            let paints = style.paints();
            for (name, line) in TEXT_LINES.iter().zip(&mut style.lines) {
                if value.split(' ').any(|word| word == *name) {
                    *line = Some(paints);
                }
            }
        }
        Ok(style)
    }

    fn declaration(
        &self,
        declaration: &Declaration<'a>,
        style: &mut Style<'a>,
        declared: &mut [Option<(&'a str, bool)>; Property::COUNT],
    ) -> Result<()> {
        let Declaration {
            name,
            value,
            important,
        } = *declaration;
        self.take(ATTRIBUTE + value.len() as u64)?;
        style.ancestors += 1;
        style.has_transform |= name.starts_with("transform");
        if value.len() > SHORT_VALUE {
            style.long_values += value.len() as u64;
        }
        if name == "font" {
            // This is short for 18 others.
            style.ancestors += 18;
            self.take(18 * ATTRIBUTE)?;
        }
        let mut declare = |property: Property| {
            let slot = &mut declared[property as usize];
            if !slot.is_some_and(|(_, is_important)| is_important) {
                *slot = Some((value, important));
            }
        };
        if name == "marker" {
            Property::MARKERS.into_iter().for_each(declare);
        } else if let Some(property) = Property::from_name(name) &&
            property != Property::Space
        {
            // `usvg` reads `xml:space` only as an attribute.
            declare(property);
        }
        Ok(())
    }

    /// The style of the place where an element is written, with its own.
    fn style_of(&mut self, node: Node<'a, 'input>) -> Result<Rc<Style<'a>>> {
        let mut missing = Vec::new();
        let mut style = Rc::new(Style::default());
        for ancestor in node.ancestors().filter(|ancestor| ancestor.is_element()) {
            if let Some(known) = self.styles.get(&ancestor.id()) {
                style = known.clone();
                break;
            }
            missing.push(ancestor);
        }
        for ancestor in missing.into_iter().rev() {
            style = Rc::new(self.style(ancestor, &style)?);
            self.styles.insert(ancestor.id(), style.clone());
        }
        Ok(style)
    }

    fn use_element(
        &mut self,
        node: Node<'a, 'input>,
        style: &Style<'a>,
        state: &State<'a>,
        depth: u32,
        place: Place,
    ) -> Result<bool> {
        let Some(link) = self.use_target(node) else {
            return Ok(false);
        };
        if link == node ||
            Some(link.id()) == state.origin ||
            !is_svg_element(link) ||
            self.is_circle(node, link)?
        {
            return Ok(false);
        }

        let mut state = state.clone();
        state.origin = Some(node.id());
        if place == Place::Drawn && !state.in_clip_path {
            self.take(style.ancestors + style.long_values)?;
            self.paint(style.paints(), 1, 1, &state, depth)?;
            state.context = Self::context(style, &state);
        }
        let name = link.tag_name().name();
        if name != "symbol" {
            self.element(link, style, &state, depth + 2, place)?;
            return Ok(is_shape(name) || name == "g");
        }

        self.reach(depth + 2)?;
        self.search(Listed::ClipPath, 1);
        let symbol = self.style(link, style)?;
        // A clip path takes no symbols.
        let place = if state.in_clip_path {
            Place::Hidden
        } else {
            place
        };
        for child in link.children() {
            self.element(child, &symbol, &state, depth + 3, place)?;
        }
        if place == Place::Drawn {
            self.references(&symbol, &state, depth)?;
        }
        Ok(false)
    }

    /// Whether the content of a `<use>` leads back to it. `usvg` looks through the whole content
    /// for this.
    fn is_circle(&self, node: Node<'a, 'input>, link: Node<'a, 'input>) -> Result<bool> {
        for (index, child) in link.descendants().enumerate().skip(1) {
            if index % 4 == 0 {
                self.take(1)?;
            }
            if child.has_tag_name((SVG_NAMESPACE, "use")) {
                self.take(4)?;
                if let Some(target) = self.use_target(child) &&
                    (target == node || target == link)
                {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    fn use_target(&self, node: Node<'a, 'input>) -> Option<Node<'a, 'input>> {
        self.targets.get(iri(href(node)?)?).copied()
    }

    /// Count an SVG picture in a `data:` address. `usvg` reads it again for each use.
    fn picture(&mut self, node: Node<'a, 'input>, depth: u32) -> Result<()> {
        let depth = depth + PICTURE_LEVELS;
        if let Some((work, made)) = self.pictures.get(&node.id()).copied() {
            self.take(work)?;
            return made.map_or(Ok(()), |made| self.visit_again(&made, depth));
        }
        let before = self.budget.left.get();
        // Another picture than an SVG has nothing inside.
        let mut made = None;
        if let Some(address) = href(node) &&
            let Ok(address) = DataUrl::process(address) &&
            is_svg_type(&address.mime_type().type_, &address.mime_type().subtype) &&
            let Ok((data, _)) = address.decode_to_vec()
        {
            made = Some(self.picture_source(&data, depth)?);
        }
        let work = before - self.budget.left.get();
        self.pictures.insert(node.id(), (work, made));
        made.map_or(Ok(()), |made| self.visit_again(&made, depth))
    }

    fn picture_source(&self, data: &[u8], depth: u32) -> Result<Made> {
        let source = match unpack_svg(data, self.budget.left.get() as usize) {
            Ok(source) => source,
            Err(length) => {
                self.take(length as u64)?;
                return Ok(Made::default());
            },
        };
        self.take(source.len() as u64)?;
        let growth = svg_entity_growth(&source);
        if growth > MAX_ENTITY_GROWTH || !is_svg_source_simple(&source, growth) {
            return Err(TooMuchWork);
        }
        let options = ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        };
        if let Ok(text) = std::str::from_utf8(&source) &&
            let Ok(document) = Document::parse_with_options(text, options)
        {
            return take_work_at(&document, depth, self.max_depth, self.budget.left);
        }
        Ok(Made::default())
    }

    /// The paints that `context-fill` and `context-stroke` stand for inside of this element.
    fn context(style: &Style<'a>, state: &State<'a>) -> Paints<'a> {
        style.paints().map(|value| match value?.trim() {
            "context-fill" => state.context[0],
            "context-stroke" => state.context[1],
            _ => value,
        })
    }

    /// Count what a shape inherits, what it is painted with and its markers. The data of its path is
    /// counted with the attributes.
    fn shape(
        &mut self,
        node: Node<'a, 'input>,
        style: &Style<'a>,
        state: &State<'a>,
        depth: u32,
    ) -> Result<()> {
        self.take(style.ancestors + style.long_values)?;
        if state.in_clip_path {
            return Ok(());
        }
        if attribute(node, "pathLength").is_some() {
            let length: usize = ["d", "points"]
                .into_iter()
                .filter_map(|name| attribute(node, name))
                .map(str::len)
                .sum();
            self.take(length as u64 * MEASURED_BYTE)?;
        }
        self.paint(style.paints(), 1, 1, state, depth)?;

        for property in Property::MARKERS {
            let Some(value) = style.get(property) else {
                continue;
            };
            let count = if property == Property::MarkerMid {
                corners(node)
            } else {
                1
            };
            let mut state = state.clone();
            state.context = Self::context(style, &state);
            for id in references(value) {
                for marker in self.linked(Some(id), &["marker"]) {
                    self.search(Listed::ClipPath, 1);
                    self.marker(marker, count, &state, depth)?;
                }
            }
        }
        Ok(())
    }

    /// Count a marker as often as it is drawn. `count` is at least one.
    fn marker(
        &mut self,
        marker: Node<'a, 'input>,
        count: u64,
        state: &State<'a>,
        depth: u32,
    ) -> Result<()> {
        let before = self.taken();
        self.take(ELEMENT)?;
        self.resource(marker, marker, state, depth)?;
        // It has been counted once. Counting it twice would double it with each marker in a marker.
        self.repeat(before, count, count)
    }

    /// To be called before a part that is to be repeated.
    fn taken(&self) -> (u64, Searches) {
        (self.budget.left.get(), self.searches)
    }

    /// Make everything since `before` as much as `times` such parts, which is at least one. Only
    /// `visited` of them are in the picture when `usvg` goes through it at its end.
    fn repeat(&mut self, before: (u64, Searches), times: u64, visited: u64) -> Result<()> {
        let (left, searches) = before;
        let work = left - self.budget.left.get();
        self.take(work.saturating_mul(times - 1))?;
        self.searches.combine(&searches, |now, before| {
            before.saturating_add((now - before).saturating_mul(visited))
        });
        Ok(())
    }

    /// Count what a resource costs where it is used. Its content is that of `with_content`, which is
    /// another one if the resource takes it from there. Returns whether something is surely drawn.
    fn resource(
        &mut self,
        node: Node<'a, 'input>,
        with_content: Node<'a, 'input>,
        state: &State<'a>,
        depth: u32,
    ) -> Result<bool> {
        if self.is_active(with_content) || self.is_active(node) {
            return Ok(false);
        }
        // `usvg` has no limit for resources that use each other.
        let depth = depth + RESOURCE_LEVELS;
        self.reach(depth)?;
        self.take(ELEMENT)?;
        let style = self.style_of(with_content)?;
        let state = State {
            origin: None,
            ..state.clone()
        };
        self.active.push(node.id());
        self.active.push(with_content.id());
        let mut is_sure = false;
        for child in with_content.children() {
            is_sure |= self.element(child, &style, &state, depth + 1, Place::Drawn)?;
        }
        self.active.truncate(self.active.len() - 2);
        Ok(is_sure)
    }

    /// The elements with an id that have one of the names. There is more than one only if the
    /// picture has the same id twice.
    fn linked(&self, id: Option<&str>, names: &[&str]) -> Nodes<'a, 'input> {
        id.and_then(|id| self.links.get(id))
            .into_iter()
            .flatten()
            .filter(|node| names.is_empty() || names.contains(&node.tag_name().name()))
            .copied()
            .collect()
    }

    /// Count the clip path, the mask and the filters of an element.
    fn references(&mut self, style: &Style<'a>, state: &State<'a>, depth: u32) -> Result<()> {
        if let Some(value) = style.get(Property::ClipPath) {
            self.clip_path_or_mask(value, Property::ClipPath, state, depth)?;
        }
        if state.in_clip_path {
            return Ok(());
        }
        if let Some(value) = style.get(Property::Mask) {
            self.clip_path_or_mask(value, Property::Mask, state, depth)?;
        }
        if let Some(value) = style.get(Property::Filter) {
            let functions = value.bytes().filter(|byte| *byte == b'(').count() as u64;
            self.take(functions * ELEMENT)?;
            self.search(Listed::Filter, functions);
            for id in references(value) {
                for filter in self.linked(Some(id), &["filter"]) {
                    self.filter(filter, state, depth)?;
                }
            }
        }
        Ok(())
    }

    /// Returns whether all of them are sure to be made.
    fn clip_path_or_mask(
        &mut self,
        value: &'a str,
        property: Property,
        state: &State<'a>,
        depth: u32,
    ) -> Result<bool> {
        let is_clip_path = property == Property::ClipPath;
        let (name, listed) = if is_clip_path {
            ("clipPath", Listed::ClipPath)
        } else {
            ("mask", Listed::Mask)
        };
        let mut are_all_sure = true;
        let mut count = 0;
        for id in references(value) {
            for node in self.linked(Some(id), &[name]) {
                count += 1;
                self.take(ELEMENT)?;
                if let Some(made) = self.shared.get(&node.id()).copied() {
                    self.visit_again(&made, depth)?;
                    continue;
                }
                let start = self.begin(depth);
                self.search(listed, 1);
                let state = State {
                    in_clip_path: is_clip_path,
                    ..state.clone()
                };
                let mut is_sure = self.resource(node, node, &state, depth)?;
                // It can have one itself.
                let own = self.style_of(node)?.get(property);
                if let Some(own) = own &&
                    !self.is_active(node)
                {
                    self.active.push(node.id());
                    let depth = depth + RESOURCE_LEVELS;
                    is_sure &= self.clip_path_or_mask(own, property, &state, depth)?;
                    self.active.pop();
                }
                let is_shared = if is_clip_path {
                    has_user_space(&[node], "clipPathUnits", true)
                } else {
                    has_user_space(&[node], "maskUnits", false) &&
                        has_user_space(&[node], "maskContentUnits", true)
                };
                self.share(node, start, depth, is_sure && is_shared);
                are_all_sure &= is_sure;
            }
        }
        Ok(are_all_sure && count > 0)
    }

    fn filter(&mut self, node: Node<'a, 'input>, state: &State<'a>, depth: u32) -> Result<()> {
        self.take(ELEMENT)?;
        if let Some(made) = self.shared.get(&node.id()).copied() {
            return self.visit_again(&made, depth);
        }
        let start = self.begin(depth);
        self.search(Listed::Filter, 1);
        let chain = self.chain(node)?;
        self.chain_content(&chain, state, depth)?;

        let mut is_sure = true;
        for link in &chain {
            // Each part looks for its input among those before it.
            let (mut parts, mut inputs) = (0_u64, 0_u64);
            for child in link.children().filter(|child| is_svg_element(*child)) {
                if parts == 0 {
                    is_sure &= is_filter_part_sure(child);
                }
                parts += 1;
                inputs += 1 + child.children().count() as u64;
                if child.tag_name().name() == "feImage" {
                    self.picture(child, depth)?;
                    for target in self.linked(href(child).and_then(iri), &[]) {
                        self.fe_image(target, state, depth)?;
                    }
                }
            }
            self.take(parts.saturating_mul(inputs) / 20)?;
        }
        let has_content = chain.iter().any(|link| link.children().any(is_svg_element));
        let can_share = is_sure &&
            has_content &&
            has_user_space(&chain, "filterUnits", false) &&
            has_user_space(&chain, "primitiveUnits", true);
        self.share(node, start, depth, can_share);
        Ok(())
    }

    fn fe_image(&mut self, target: Node<'a, 'input>, state: &State<'a>, depth: u32) -> Result<()> {
        if self.is_active(target) {
            return Ok(());
        }
        let style = match target.parent_element() {
            Some(parent) => self.style_of(parent)?,
            None => Rc::default(),
        };
        let state = State {
            origin: None,
            ..state.clone()
        };
        self.active.push(target.id());
        let depth = depth + RESOURCE_LEVELS;
        self.element(target, &style, &state, depth, Place::Drawn)?;
        self.active.pop();
        Ok(())
    }

    /// Count the fill and the stroke of an element that becomes `paths` paths. If `usvg` cannot share
    /// a paint, it makes `copies` of it for each.
    fn paint(
        &mut self,
        paints: Paints<'a>,
        paths: u64,
        copies: u64,
        state: &State<'a>,
        depth: u32,
    ) -> Result<()> {
        let times = paths.saturating_mul(copies);
        for value in paints.into_iter().flatten() {
            // `usvg` makes a new copy for each shape that takes the paint of its context.
            let (value, is_context) = match value.trim() {
                "context-fill" => (state.context[0], true),
                "context-stroke" => (state.context[1], true),
                _ => (Some(value), false),
            };
            for id in references(value.unwrap_or_default()) {
                for pattern in self.linked(Some(id), &["pattern"]) {
                    let before = self.taken();
                    self.pattern(pattern, is_context, state, depth)?;
                    if is_context || !self.shared.contains_key(&pattern.id()) {
                        self.repeat(before, times, paths)?;
                    } else if paths > 1 {
                        // It is made only once. The other paths only visit it.
                        let before = self.taken();
                        self.pattern(pattern, is_context, state, depth)?;
                        self.repeat(before, paths - 1, paths - 1)?;
                    }
                }
                for gradient in self.linked(Some(id), &["linearGradient", "radialGradient"]) {
                    self.gradient(gradient, is_context)?;
                    if times > 1 {
                        // The first time is more work than the others.
                        let before = self.taken();
                        self.gradient(gradient, is_context)?;
                        self.repeat(before, times - 1, paths - 1)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn pattern(
        &mut self,
        node: Node<'a, 'input>,
        is_context: bool,
        state: &State<'a>,
        depth: u32,
    ) -> Result<()> {
        self.take(ELEMENT)?;
        if let Some(made) = self.shared.get(&node.id()).copied() &&
            !is_context
        {
            return self.visit_again(&made, depth);
        }
        let start = self.begin(depth);
        self.search(Listed::Paint, 1);
        let chain = self.chain(node)?;
        let is_sure = self.chain_content(&chain, state, depth)?;
        let can_share = is_sure &&
            has_user_space(&chain, "patternUnits", false) &&
            has_user_space(&chain, "patternContentUnits", true);
        self.share(node, start, depth, can_share);
        Ok(())
    }

    fn gradient(&mut self, node: Node<'a, 'input>, is_context: bool) -> Result<()> {
        let chain = self.chain(node)?;
        let mut stops: u64 = 0;
        // `usvg` takes the first that has a stop.
        let mut used_stops = 0;
        for link in &chain {
            let mut own_stops = 0;
            for child in link.children() {
                // Each shape gets a copy, unless the gradient has the coordinates of the picture.
                self.take(2)?;
                stops += 1;
                if is_svg_element(child) && child.tag_name().name() == "stop" {
                    own_stops += 1;
                }
            }
            if used_stops == 0 {
                used_stops = own_stops;
            }
        }
        let is_made = self.shared.contains_key(&node.id());
        if is_made && !is_context && has_user_space(&chain, "gradientUnits", false) {
            let searches = &mut self.searches.searches[Listed::Paint as usize];
            *searches = searches.saturating_add(1);
        } else {
            self.search(Listed::Paint, 1);
        }
        if !is_made {
            // Stops at the same place are taken out one by one.
            self.take(16 * stops + stops * stops / 32)?;
            let has_radius = chain.iter().all(|link| {
                attribute(*link, "r").is_none_or(|radius| is_simple_number(radius, true))
            });
            if used_stops >= 2 && has_radius {
                self.shared.insert(node.id(), Made::default());
            }
        }
        Ok(())
    }

    /// The element and all those that it can take its content and its attributes from.
    fn chain(&self, node: Node<'a, 'input>) -> Result<Nodes<'a, 'input>> {
        let mut chain = Nodes::new();
        let mut visited = FxHashSet::default();
        chain.push(node);
        visited.insert(node.id());
        let mut position = 0;
        while let Some(current) = chain.get(position).copied() {
            self.take(ELEMENT)?;
            position += 1;
            for link in self.linked(href(current).and_then(iri), &[]) {
                if visited.insert(link.id()) {
                    chain.push(link);
                }
            }
        }
        Ok(chain)
    }

    /// Count the content of a resource that can take it from others. `usvg` takes the first that
    /// there is. Returns whether something is surely drawn.
    fn chain_content(
        &mut self,
        chain: &[Node<'a, 'input>],
        state: &State<'a>,
        depth: u32,
    ) -> Result<bool> {
        let mut are_all_sure = true;
        let mut count = 0;
        for link in chain {
            if link.children().any(is_svg_element) {
                count += 1;
                are_all_sure &= self.resource(chain[0], *link, state, depth)?;
            }
        }
        Ok(are_all_sure && count > 0)
    }

    fn text(
        &mut self,
        node: Node<'a, 'input>,
        style: &Style<'a>,
        state: &State<'a>,
        depth: u32,
        place: Place,
    ) -> Result<()> {
        let mut text = Text {
            state,
            place,
            characters: 0,
            spans: 0,
            path: 0,
            position: 0,
            placed_end: 0,
        };
        // `usvg` looks for the paint of a line no further out than here.
        let mut style = style.clone();
        let paints = style.paints();
        for line in style.lines.iter_mut().flatten() {
            *line = paints;
        }
        self.text_content(node, &style, depth, &mut text)?;
        self.end_chunk(&mut text)
    }

    /// Begin an element of a text. The numbers in its `x` and `y` are the places of its first
    /// characters, also of those in the elements inside of it. Returns what to set `placed_end` to
    /// when the element ends.
    fn begin_places(&self, node: Node<'a, 'input>, text: &mut Text) -> Result<u64> {
        let places = accepted_attributes(node)
            .filter(|attribute| matches!(attribute.name(), "x" | "y"))
            .map(|attribute| count_numbers(attribute.value()))
            .max()
            .unwrap_or(0);
        if places > 0 {
            self.end_chunk(text)?;
        }
        let outer = text.placed_end;
        text.placed_end = outer.max(text.position + places);
        Ok(outer)
    }

    fn text_content(
        &mut self,
        node: Node<'a, 'input>,
        style: &Style<'a>,
        depth: u32,
        text: &mut Text<'_, 'a>,
    ) -> Result<()> {
        self.reach(depth)?;
        let outer = self.begin_places(node, text)?;
        for child in node.children() {
            self.take(1)?;
            if child.is_text() {
                self.span(child.text().unwrap_or_default(), style, depth, text)?;
                continue;
            }
            let name = child.tag_name().name();
            if !is_svg_element(child) || !matches!(name, "tspan" | "tref" | "textPath" | "a") {
                continue;
            }
            let child_style = self.style(child, style)?;
            match name {
                "tref" => {
                    // `usvg` goes through the whole file to find the element.
                    self.take(self.nodes / 4)?;
                    let outer = self.begin_places(child, text)?;
                    let position = text.position;
                    // Here `xlink:href` goes before `href`.
                    let link = child
                        .attribute((XLINK_NAMESPACE, "href"))
                        .or_else(|| child.attribute("href"));
                    let target = link.and_then(iri).and_then(|id| self.targets.get(id));
                    if let Some(target) = target.copied() {
                        for content in target.descendants().filter(|content| content.is_text()) {
                            self.take(1)?;
                            let content = content.text().unwrap_or_default();
                            self.span(content, &child_style, depth, text)?;
                        }
                    }
                    // `usvg` may not take the text. Then what follows has the places.
                    text.position = position;
                    text.placed_end = outer;
                },
                // `usvg` leaves out one that is deeper inside.
                "textPath" if node.tag_name().name() != "text" => {},
                "textPath" => {
                    self.end_chunk(text)?;
                    text.path = self.text_path_length(child);
                    self.take(text.path.saturating_mul(4))?;
                    self.text_content(child, &child_style, depth + 1, text)?;
                    self.end_chunk(text)?;
                    text.path = 0;
                },
                _ => self.text_content(child, &child_style, depth + 1, text)?,
            }
        }
        text.placed_end = outer;
        Ok(())
    }

    /// Count a piece of text with one style.
    fn span(
        &mut self,
        content: &str,
        style: &Style<'a>,
        depth: u32,
        text: &mut Text<'_, 'a>,
    ) -> Result<()> {
        // Each level of the text counts its characters.
        self.take(content.len() as u64 * (1 + u64::from(depth) / 8))?;
        let keeps_spaces = style.get(Property::Space) == Some("preserve");
        let mut characters = 0;
        let mut spaces = 0;
        let mut pictures = 0;
        let mut was_space = false;
        for character in content.chars() {
            let is_space = character.is_ascii_whitespace();
            if !is_space || !was_space || keeps_spaces {
                characters += 1;
                spaces += u64::from(is_space);
                pictures += u64::from(can_be_picture(character));
            }
            was_space = is_space;
        }
        let placed = characters.min(text.placed_end.saturating_sub(text.position));
        // `usvg` may leave out a space, and then the next character has its place.
        text.position += characters - spaces;
        if text.place != Place::Drawn || characters == 0 {
            return Ok(());
        }

        self.take(ELEMENT + 2 * style.ancestors + style.long_values)?;
        let lines = style.lines.iter().flatten().count() as u64;
        // Each character that has a place of its own is laid out by itself, with a copy of the style.
        let work = PLACED_CHARACTER + style.long_values + 4 * text.path + lines * ELEMENT;
        self.take(placed.saturating_mul(work))?;
        // It is a path of its own too, and so is what stands between two pictures.
        let paths = placed.max(1) + pictures;
        if !text.state.in_clip_path {
            for paints in [style.paints()]
                .into_iter()
                .chain(style.lines.into_iter().flatten())
            {
                self.paint(paints, paths, TEXT_COPIES, text.state, depth)?;
            }
        }
        // A character can be a picture of its own. Otherwise a span is a path or a few.
        self.visit(characters + 2 + lines * paths);
        text.characters += characters;
        text.spans += 1;
        Ok(())
    }

    /// `usvg` lays out the whole of a chunk again for each style in it, and goes through all its
    /// characters for each of them.
    fn end_chunk(&self, text: &mut Text) -> Result<()> {
        let characters = std::mem::take(&mut text.characters);
        let spans = std::mem::take(&mut text.spans);
        self.take(characters * CHARACTER)?;
        self.take((characters * LAYOUT).saturating_mul(spans))?;
        self.take(characters.saturating_mul(characters) / 20)
    }

    /// The length of the data of the paths that a text is put on.
    fn text_path_length(&self, node: Node<'a, 'input>) -> u64 {
        let linked = self.linked(href(node).and_then(iri), &[]);
        linked
            .into_iter()
            .chain([node])
            .flat_map(|node| ["d", "points", "path"].map(|name| attribute(node, name)))
            .map(|data| data.map_or(0, str::len) as u64)
            .sum()
    }

    fn search(&mut self, listed: Listed, new: u64) {
        let length = &mut self.searches.lengths[listed as usize];
        *length = length.saturating_add(new);
        let searches = &mut self.searches.searches[listed as usize];
        *searches = searches.saturating_add(new);
    }

    /// `usvg` puts all the clip paths, masks, filters and paints into lists, and looks through the
    /// whole list for each that it meets on its way through the picture.
    fn take_searches(&self) -> Result<()> {
        self.take(self.searches.visits.saturating_mul(VISIT))?;
        for (length, searches) in self.searches.lengths.iter().zip(self.searches.searches) {
            self.take(length.saturating_mul(searches) / 40)?;
        }
        Ok(())
    }
}

/// What has been read of a `<text>` since the last character with a place of its own.
struct Text<'s, 'a> {
    state: &'s State<'a>,
    place: Place,
    characters: u64,
    spans: u64,
    /// The length of the data of the path that the text is put on.
    path: u64,
    /// How many characters there were, without the spaces.
    position: u64,
    /// The characters before this one have places of their own.
    placed_end: u64,
}

/// An element whose selectors are matched. A selector can go through the ancestors again and again,
/// so the steps are counted, and nothing matches once there are none left.
struct Matched<'a, 'input, 'steps> {
    node: Node<'a, 'input>,
    steps: &'steps Cell<u64>,
}

impl<'a, 'input> Matched<'a, 'input, '_> {
    /// Returns `false` if there are no steps left.
    fn step(&self, steps: u64) -> bool {
        self.steps.set(self.steps.get().saturating_sub(steps));
        self.steps.get() > 0
    }

    fn go_to(&self, node: Option<Node<'a, 'input>>) -> Option<Self> {
        let steps = self.steps;
        node.filter(|_| self.step(1))
            .map(|node| Self { node, steps })
    }
}

impl Element for Matched<'_, '_, '_> {
    fn parent_element(&self) -> Option<Self> {
        self.go_to(self.node.parent_element())
    }

    fn prev_sibling_element(&self) -> Option<Self> {
        self.go_to(self.node.prev_sibling_element())
    }

    fn has_local_name(&self, name: &str) -> bool {
        self.step(1) && self.node.tag_name().name() == name
    }

    fn attribute_matches(&self, name: &str, operator: AttributeOperator<'_>) -> bool {
        let value = self.node.attribute(name);
        let length = value.map_or(0, str::len) + self.node.attributes().len();
        self.step(1 + length as u64 / 16) && value.is_some_and(|value| operator.matches(value))
    }

    fn pseudo_class_matches(&self, class: PseudoClass<'_>) -> bool {
        class == PseudoClass::FirstChild && self.prev_sibling_element().is_none()
    }
}

/// Whether `usvg` reads a picture of this type as SVG. It takes `text/plain` too, if it is no other
/// picture.
pub(crate) fn is_svg_type(main: &str, sub: &str) -> bool {
    matches!((main, sub), ("image", "svg+xml") | ("text", "plain"))
}

fn is_svg_element(node: Node) -> bool {
    node.is_element() && matches!(node.tag_name().namespace(), None | Some(SVG_NAMESPACE))
}

fn is_shape(name: &str) -> bool {
    matches!(
        name,
        "path" | "rect" | "circle" | "ellipse" | "line" | "polyline" | "polygon"
    )
}

/// The attributes that `usvg` reads. It leaves out those with a namespace that it does not know.
fn accepted_attributes<'a, 'input: 'a>(
    node: Node<'a, 'input>,
) -> impl Iterator<Item = Attribute<'a, 'input>> {
    node.attributes().filter(|attribute| {
        matches!(
            attribute.namespace(),
            None | Some(SVG_NAMESPACE | XLINK_NAMESPACE | XML_NAMESPACE)
        )
    })
}

/// The value of an attribute as `usvg` finds it. `Node::attribute` takes the first with the name, also
/// if its namespace is another one.
fn attribute<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    accepted_attributes(node)
        .find(|attribute| attribute.name() == name)
        .map(|attribute| attribute.value())
}

/// Whether a font may have a picture for a character, and not an outline. These are the emoji, and
/// the characters that emoji are put together from.
fn can_be_picture(character: char) -> bool {
    matches!(character,
        '#' | '*' | '0'..='9' | '\u{a9}' | '\u{ae}' | '\u{200d}'..='\u{2bff}' |
        '\u{3030}' | '\u{303d}' | '\u{3297}' | '\u{3299}' | '\u{1f000}'..)
}

/// `href`, or `xlink:href` if there is none.
fn href<'a>(node: Node<'a, '_>) -> Option<&'a str> {
    let with_namespace = |namespace: Option<&str>| {
        node.attributes()
            .find(|attribute| attribute.name() == "href" && attribute.namespace() == namespace)
            .map(|attribute| attribute.value())
    };
    with_namespace(None).or_else(|| with_namespace(Some(XLINK_NAMESPACE)))
}

/// The id in `#id`.
fn iri(value: &str) -> Option<&str> {
    let id = value.trim_ascii_start().strip_prefix('#')?;
    Some(id.split(' ').next().unwrap_or(id))
}

/// The ids in all the `url(#id)` of a value.
fn references(value: &str) -> impl Iterator<Item = &str> {
    value.split("url(").skip(1).filter_map(|rest| {
        let rest = rest.trim_ascii_start();
        match rest.chars().next()? {
            quote @ ('"' | '\'') => {
                let rest = rest[1..].trim_ascii_start().strip_prefix('#')?;
                Some(rest.split(quote).next()?.trim_end())
            },
            _ => rest.strip_prefix('#')?.split([' ', ')']).next(),
        }
    })
}

/// Whether the coordinates in a resource are surely those of the picture, so that `usvg` can share
/// it. The attribute can come from any element of the chain. `default` is what holds without it.
fn has_user_space(chain: &[Node], name: &str, default: bool) -> bool {
    let mut values = chain
        .iter()
        .filter_map(|node| attribute(*node, name))
        .peekable();
    if values.peek().is_none() {
        return default;
    }
    values.all(|value| value == "userSpaceOnUse")
}

fn is_filter_part_sure(part: Node) -> bool {
    matches!(
        part.tag_name().name(),
        "feGaussianBlur" | "feOffset" | "feColorMatrix" | "feFlood" | "feBlend"
    ) && ["x", "y", "width", "height"]
        .iter()
        .all(|name| attribute(part, name).is_none())
}

/// Whether nothing can keep `usvg` from drawing an element whose own content is good.
fn is_plain(node: Node, style: &Style) -> bool {
    Property::HIDING
        .into_iter()
        .all(|property| style.values[property as usize].is_none()) &&
        !style.has_transform &&
        !node.attributes().any(|attribute| {
            matches!(
                attribute.name(),
                "requiredExtensions" | "requiredFeatures" | "systemLanguage"
            )
        })
}

/// Whether a shape surely has a path. If one in a resource has, `usvg` keeps the resource. If not,
/// it makes the resource again for the next shape that refers to it.
fn is_shape_sure(node: Node) -> bool {
    let is_number = |name: &str, is_needed: bool| match attribute(node, name) {
        Some(value) => is_simple_number(value, is_needed),
        None => !is_needed,
    };
    match node.tag_name().name() {
        "rect" => {
            is_number("width", true) &&
                is_number("height", true) &&
                ["x", "y", "rx", "ry"]
                    .iter()
                    .all(|name| is_number(name, false))
        },
        "circle" => is_number("r", true) && is_number("cx", false) && is_number("cy", false),
        "path" => attribute(node, "d").is_some_and(is_path_sure),
        "polygon" | "polyline" => attribute(node, "points")
            .is_some_and(|points| take_numbers(points, 4).is_some() && has_small_numbers(points)),
        _ => false,
    }
}

/// A short number without an exponent or a unit.
fn is_simple_number(value: &str, is_positive: bool) -> bool {
    value.len() <= 12 &&
        value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || matches!(byte, b'-' | b'.')) &&
        value
            .parse::<f32>()
            .is_ok_and(|number| !is_positive || number > 0.0001)
}

/// Whether no number in a list can be too large.
fn has_small_numbers(value: &str) -> bool {
    let mut digits = 0;
    value.bytes().all(|byte| {
        digits = if byte.is_ascii_digit() { digits + 1 } else { 0 };
        digits < 20 && !matches!(byte, b'e' | b'E')
    })
}

/// Whether the data of a path surely has a start and one line.
fn is_path_sure(data: &str) -> bool {
    let Some(rest) = data
        .trim_ascii_start()
        .strip_prefix(['M', 'm'])
        .and_then(|rest| take_numbers(rest, 2))
    else {
        return false;
    };
    let rest = rest.trim_ascii_start();
    let count = match rest.bytes().next() {
        Some(b'H' | b'h' | b'V' | b'v') => 1,
        Some(b'L' | b'l' | b'T' | b't') => 2,
        Some(b'S' | b's' | b'Q' | b'q') => 4,
        Some(b'C' | b'c') => 6,
        _ => return false,
    };
    take_numbers(&rest[1..], count).is_some() && has_small_numbers(data)
}

/// What follows after `count` numbers.
fn take_numbers(value: &str, count: usize) -> Option<&str> {
    let mut rest = value;
    for index in 0..count {
        rest = rest.trim_ascii_start();
        if index > 0 {
            rest = rest.strip_prefix(',').unwrap_or(rest).trim_ascii_start();
        }
        rest = rest.strip_prefix('-').unwrap_or(rest);
        let digits = |text: &str| text.bytes().take_while(u8::is_ascii_digit).count();
        let whole = digits(rest);
        rest = &rest[whole..];
        let mut fraction = 0;
        if let Some(after) = rest.strip_prefix('.') {
            fraction = digits(after);
            rest = &after[fraction..];
        }
        if whole + fraction == 0 {
            return None;
        }
    }
    Some(rest)
}

/// How many numbers there are in a list, at most.
fn count_numbers(value: &str) -> u64 {
    let mut numbers = 0;
    let mut in_number = false;
    let mut has_point = false;
    let mut previous = b' ';
    for byte in value.bytes() {
        let starts = match byte {
            b'0'..=b'9' => !in_number,
            b'.' => !in_number || has_point,
            b'+' | b'-' => !matches!(previous, b'e' | b'E'),
            b'e' | b'E' => false,
            _ => {
                in_number = false;
                false
            },
        };
        if starts {
            numbers += 1;
            in_number = true;
            has_point = false;
        }
        has_point |= byte == b'.';
        previous = byte;
    }
    numbers
}

/// How many corners the path of a shape has, at most.
fn corners(node: Node) -> u64 {
    if node.tag_name().name() != "path" {
        return attribute(node, "points").map_or(16, |points| 1 + count_numbers(points) / 2);
    }
    let data = attribute(node, "d").unwrap_or_default();
    let is_command = |byte: &u8| byte.is_ascii_alphabetic() && !matches!(byte, b'e' | b'E');
    let mut corners = 1;
    let mut rest = data;
    while let Some(start) = rest.bytes().position(|byte| is_command(&byte)) {
        let command = rest.as_bytes()[start].to_ascii_uppercase();
        rest = &rest[start + 1..];
        let end = rest.bytes().position(|byte| is_command(&byte));
        let numbers = count_numbers(&rest[..end.unwrap_or(rest.len())]);
        corners += match command {
            b'M' | b'L' | b'T' => numbers.div_ceil(2),
            b'S' | b'Q' => numbers.div_ceil(4),
            b'C' => numbers.div_ceil(6),
            // The next line begins with a new start.
            b'Z' => 1 + numbers,
            // An arc of seven numbers becomes up to five curves.
            _ => numbers,
        };
    }
    corners
}

#[cfg(test)]
mod test {
    use super::*;

    const DEPTH: u32 = 500;
    const PLENTY: u64 = 1 << 40;

    fn svg(defs: &str, content: &str) -> String {
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink"
            width="9" height="9"><defs>{defs}</defs>{content}</svg>"#
        )
    }

    fn work_with(source: &str, limit: u64) -> Result<u64> {
        let options = ParsingOptions {
            allow_dtd: true,
            ..Default::default()
        };
        let document = Document::parse_with_options(source, options).unwrap();
        let left = Cell::new(limit);
        take_svg_work(&document, DEPTH, &left)?;
        Ok(limit - left.get())
    }

    fn work(defs: &str, content: &str) -> u64 {
        work_with(&svg(defs, content), PLENTY).unwrap()
    }

    fn is_refused(defs: &str, content: &str) -> bool {
        work_with(&svg(defs, content), MAX_SVG_WORK).is_err()
    }

    /// The data of a path with this many lines.
    fn long_path(lines: usize) -> String {
        format!("M0 0h1v1{}", "h1".repeat(lines))
    }

    /// Whether the work of `defs` is taken again for each of the elements.
    fn is_repeated(defs: &str, element: &str) -> bool {
        let one = work(defs, element);
        let ten = work(defs, &element.repeat(10));
        // The long path of the tests has 20,000 bytes.
        let added = (ten - one) / 9;
        assert!(!(2_000..20_000).contains(&added), "{added}");
        added >= 20_000
    }

    #[test]
    fn a_use_takes_the_work_of_what_it_shows() {
        let path = format!(r#"<path id="a" d="{}"/>"#, long_path(10_000));
        assert!(is_repeated(&path, r##"<use href="#a"/>"##));
        assert!(is_repeated(&path, r##"<use xlink:href="#a"/>"##));
        assert!(is_repeated(&path, r##"<use href="#a" xlink:href="#b"/>"##));
        assert!(!is_repeated(&path, r##"<use href="#b" xlink:href="#a"/>"##));
        assert!(!is_repeated(&path, r##"<use href="#b"/>"##));
        let symbol = format!(
            r#"<symbol id="a"><path d="{}"/></symbol>"#,
            long_path(10_000)
        );
        assert!(is_repeated(&symbol, r##"<use href="#a"/>"##));
        assert!(is_refused(&path, &r##"<use href="#a"/>"##.repeat(5_000)));
    }

    #[test]
    fn uses_inside_of_uses_multiply() {
        let doubled = |levels: usize| {
            let groups: String = (1..=levels)
                .map(|level| {
                    let below = format!(r##"<use href="#l{}"/>"##, level - 1).repeat(2);
                    format!(r#"<g id="l{level}">{below}</g>"#)
                })
                .collect();
            let defs = format!(r#"<path id="l0" d="M0 0h1v1z"/>{groups}"#);
            (defs, format!(r##"<use href="#l{levels}"/>"##))
        };
        let (defs, content) = doubled(5);
        assert!(!is_refused(&defs, &content));
        let (defs, content) = doubled(100);
        assert!(is_refused(&defs, &content));
    }

    #[test]
    fn a_use_that_leads_back_to_itself_is_left_out() {
        let content = r##"<g id="a"><use href="#a"/><rect width="1" height="1"/></g>"##;
        assert!(!is_refused("", content));
        assert!(!is_refused("", r##"<use id="a" href="#a"/>"##));
    }

    #[test]
    fn a_resource_that_cannot_be_shared_is_taken_for_each_shape() {
        let path = format!(r#"<path d="{}"/>"#, long_path(10_000));
        let user_space = |name: &str| format!(r#"{name}="userSpaceOnUse""#);
        let bounding_box = |name: &str| format!(r#"{name}="objectBoundingBox""#);
        for (tag, property, units, content_units, default_is_shared) in [
            ("clipPath", "clip-path", "clipPathUnits", None, true),
            ("mask", "mask", "maskUnits", Some("maskContentUnits"), false),
            (
                "pattern",
                "fill",
                "patternUnits",
                Some("patternContentUnits"),
                false,
            ),
        ] {
            let shape = format!(r#"<rect width="9" height="9" {property}="url(#a)"/>"#);
            let resource = |attributes: &str, content: &str| {
                format!(r#"<{tag} id="a" width="9" height="9" {attributes}>{content}</{tag}>"#)
            };
            assert_eq!(
                is_repeated(&resource("", &path), &shape),
                !default_is_shared
            );
            assert!(!is_repeated(&resource(&user_space(units), &path), &shape));
            assert!(is_repeated(&resource(&bounding_box(units), &path), &shape));
            if let Some(content_units) = content_units {
                let attributes = format!("{} {}", user_space(units), bounding_box(content_units));
                assert!(is_repeated(&resource(&attributes, &path), &shape));
            }
            // `usvg` keeps nothing if nothing is drawn, and tries it again for the next shape.
            for content in [
                path.replace("M0 0h1", "M0 0L1e99 1h1"),
                path.replace("<path", r#"<path transform="scale(0)""#),
                path.replace("<path", r#"<path style="transform:scale(0)""#),
                path.replace("<path", r##"<path clip-path="url(#none)""##),
                path.replace("<path", r#"<path systemLanguage="xx""#),
            ] {
                assert!(
                    is_repeated(&resource(&user_space(units), &content), &shape),
                    "{tag}: {}",
                    &content[..60]
                );
            }
        }
    }

    const USER_SPACE: &str = r#"clipPathUnits="userSpaceOnUse" maskUnits="userSpaceOnUse"
        patternUnits="userSpaceOnUse" filterUnits="userSpaceOnUse""#;

    /// Resources that can be shared. Each has a shape, and `uses` more that have the one before.
    fn shared_resources(tag: &str, property: &str, levels: usize, uses: usize) -> String {
        let shape = r#"<rect width="9" height="9"/>"#;
        (0..=levels)
            .map(|level| {
                let below = match level {
                    0 => String::new(),
                    _ => format!(
                        r#"<rect width="9" height="9" {property}="url(#l{})"/>"#,
                        level - 1
                    ),
                };
                let content = below.repeat(uses);
                format!(r#"<{tag} id="l{level}" {USER_SPACE}>{shape}{content}</{tag}>"#)
            })
            .collect()
    }

    #[test]
    fn a_shared_resource_is_visited_for_each_element() {
        for (tag, property) in [
            ("clipPath", "clip-path"),
            ("mask", "mask"),
            ("pattern", "fill"),
        ] {
            let is_doubled_refused = |levels: usize| {
                is_refused(
                    &shared_resources(tag, property, levels, 2),
                    &format!(r#"<rect width="9" height="9" {property}="url(#l{levels})"/>"#),
                )
            };
            assert!(!is_doubled_refused(10), "{tag}");
            assert!(is_doubled_refused(30), "{tag}");
        }
        let shapes = r#"<rect width="9" height="9"/>"#.repeat(2_000);
        let clip_path = format!(r#"<clipPath id="a">{shapes}</clipPath>"#);
        let image = format!(
            r##"<g id="b">{shapes}</g>
            <filter id="a" {USER_SPACE}><feOffset/><feImage href="#b"/></filter>"##
        );
        let parts = format!(
            r#"<filter id="a" {USER_SPACE}>{}</filter>"#,
            "<feOffset/>".repeat(2_000)
        );
        let text = format!(
            r#"<mask id="a" {USER_SPACE}><rect width="9" height="9"/><text>{}</text></mask>"#,
            "a".repeat(2_000)
        );
        for (defs, property) in [
            (clip_path, "clip-path"),
            (image, "filter"),
            (parts, "filter"),
            (text, "mask"),
        ] {
            let element = format!(r#"<g {property}="url(#a)"/>"#);
            assert!(!is_refused(&defs, &element.repeat(1_000)));
            assert!(is_refused(&defs, &element.repeat(20_000)));
        }
    }

    #[test]
    fn a_shared_resource_is_as_deep_as_where_it_is_used() {
        // The first shape has the first clip path, and so on. So each is made at the top, but
        // `usvg` goes through all those below it.
        let chain = |levels: usize| {
            let shapes: String = (0..=levels)
                .map(|level| format!(r#"<rect width="9" height="9" clip-path="url(#l{level})"/>"#))
                .collect();
            is_refused(
                &shared_resources("clipPath", "clip-path", levels, 1),
                &shapes,
            )
        };
        assert!(!chain(20));
        assert!(chain(100));
    }

    #[test]
    fn a_resource_in_a_circle_is_not_shared() {
        // The first shape has `a`, and gets `b` without `a` in it. `usvg` leaves out the other link,
        // because `b` is the first of the two, so each `b` has the long path.
        let defs = format!(
            r#"<mask id="b" {USER_SPACE}><rect width="9" height="9"/>
                <rect width="9" height="9" mask="url(#a)"/></mask>
            <mask id="a" {USER_SPACE}><rect width="9" height="9" mask="url(#b)"/>
                <path d="{}"/></mask>"#,
            long_path(10_000)
        );
        let first = r#"<rect width="9" height="9" mask="url(#a)"/>"#;
        let with = |count: usize| {
            let others = r#"<rect width="9" height="9" mask="url(#b)"/>"#.repeat(count);
            work(&defs, &format!("{first}{others}"))
        };
        assert!(with(10) > with(0) + 10 * 20_000);
    }

    #[test]
    fn pictures_inside_have_one_limit_of_the_depth_together() {
        let groups = |levels: usize, content: &str| {
            format!("{}{content}{}", "<g>".repeat(levels), "</g>".repeat(levels))
        };
        let image = |source: &str| {
            let source: String = source.bytes().map(|byte| format!("%{byte:02x}")).collect();
            format!(r#"<image id="a" href="data:image/svg+xml,{source}"/>"#)
        };
        let inner = image(&svg("", &groups(300, "")));
        assert!(!is_refused("", &groups(100, &inner)));
        assert!(is_refused("", &groups(300, &inner)));
        // Three of them, and each alone is far from the limit.
        let middle = image(&svg("", &groups(100, &inner)));
        assert!(is_refused("", &groups(100, &middle)));
        // The same picture first at the top and then deep inside.
        let again = groups(300, r##"<use href="#a"/>"##);
        assert!(!is_refused("", &format!("{inner}{inner}")));
        assert!(is_refused("", &format!("{inner}{again}")));
        // Another picture has no levels.
        let png = r#"<image href="data:image/png,a"/>"#;
        assert!(!is_refused("", &groups(490, &png.repeat(2))));
    }

    #[test]
    fn a_picture_inside_is_visited_with_the_one_around_it() {
        // The lists of a picture go into those of the picture around it.
        let clip_paths: String = (0..20)
            .map(|index| {
                format!(
                    r#"<clipPath id="c{index}"><rect width="9" height="9"/></clipPath>
                    <rect width="9" height="9" clip-path="url(#c{index})"/>"#
                )
            })
            .collect();
        let source: String = svg("", &clip_paths)
            .bytes()
            .map(|byte| format!("%{byte:02x}"))
            .collect();
        let image = format!(r#"<image id="b" href="data:image/svg+xml,{source}"/>"#);
        let uses = |count: usize| work(&image, &r##"<use href="#b"/>"##.repeat(count));
        // The rest of the work only doubles.
        assert!(2 * uses(8_000) > 5 * uses(4_000));
    }

    #[test]
    fn a_resource_is_found_through_the_style() {
        let defs = format!(
            r#"<mask id="a"><path d="{}"/></mask><style>.b{{mask:url(#a)}}</style>"#,
            long_path(10_000)
        );
        for (element, expected) in [
            (r#"<rect mask="url(#a)"/>"#, true),
            (r#"<rect mask="url( '#a' )"/>"#, true),
            (r#"<rect style="mask:url(#a)"/>"#, true),
            (r#"<rect class="b"/>"#, true),
            (r#"<g mask="url(#a)"><g mask="inherit"/></g>"#, true),
            (r#"<rect class="b" style="mask:none"/>"#, false),
            (r#"<rect class="b" display="none"/>"#, false),
            (r#"<rect mask="none"/>"#, false),
            (r##"<rect mask="#a"/>"##, false),
        ] {
            assert_eq!(is_repeated(&defs, element), expected, "{element}");
        }
    }

    #[test]
    fn a_paint_is_inherited() {
        let defs = format!(
            r#"<pattern id="a"><path d="{}"/></pattern>"#,
            long_path(10_000)
        );
        let shape = r#"<rect width="9" height="9"/>"#;
        assert!(is_repeated(
            &defs,
            &format!(r#"<g fill="url(#a)">{shape}</g>"#)
        ));
        assert!(is_repeated(
            &defs,
            &format!(r#"<g stroke="url(#a)">{shape}</g>"#)
        ));
        assert!(!is_repeated(
            &defs,
            &format!(r#"<g fill="url(#a)">{}</g>"#, "<g/>")
        ));
    }

    #[test]
    fn the_paint_of_the_context_is_never_shared() {
        let defs = format!(
            r#"<pattern id="a" patternUnits="userSpaceOnUse"><path d="{}"/></pattern>
            <g id="b"><rect width="9" height="9" fill="context-fill"/></g>"#,
            long_path(10_000)
        );
        assert!(is_repeated(&defs, r##"<use href="#b" fill="url(#a)"/>"##));
        assert!(!is_repeated(
            &defs,
            r##"<use href="#b" stroke="url(#a)"/>"##
        ));
    }

    #[test]
    fn a_marker_is_taken_for_each_corner() {
        let defs = r#"<marker id="a"><path d="M0 0h1v1z"/></marker>"#;
        let line = |corners: usize, property: &str| {
            work(
                defs,
                &format!(r#"<path {property}="url(#a)" d="{}"/>"#, long_path(corners)),
            )
        };
        assert!(line(10_000, "marker-mid") > 10_000 * ELEMENT);
        assert!(line(10_000, "marker-start") < 5_000 * ELEMENT);
        assert!(line(10_000, "marker-end") < 5_000 * ELEMENT);
        let style = format!(
            r#"<path style="marker:url(#a)" d="{}"/>"#,
            long_path(10_000)
        );
        assert!(work(defs, &style) > 10_000 * ELEMENT);
    }

    #[test]
    fn corners_are_counted_for_each_command() {
        let count = |data: &str| {
            let source = format!(r#"<path d="{data}"/>"#);
            corners(Document::parse(&source).unwrap().root_element())
        };
        assert_eq!(count(""), 1);
        assert_eq!(count("M0 0 1 1 2 2"), 4);
        assert_eq!(count("M0,0h1-1.5.5"), 5);
        assert_eq!(count("M0 0c1 1 2 2 3 3 1e-5 1 2 2 3 3"), 4);
        assert_eq!(count("M0 0a1 1 0 0 1 2 2"), 9);
        assert_eq!(count("M0 0zzz"), 5);
    }

    #[test]
    fn resources_inside_of_resources_come_to_an_end() {
        let nested = |levels: usize, own: bool| {
            let masks: String = (1..=levels)
                .map(|level| {
                    let below = format!(r#"mask="url(#m{})""#, level - 1);
                    let (outer, inner) = if own { (&*below, "") } else { ("", &*below) };
                    format!(
                        r#"<mask id="m{level}" {outer}><rect width="1" height="1" {inner}/></mask>"#
                    )
                })
                .collect();
            let first = r#"<mask id="m0"><rect width="1" height="1"/></mask>"#;
            is_refused(
                &format!("{first}{masks}"),
                &format!(r#"<rect width="9" height="9" mask="url(#m{levels})"/>"#),
            )
        };
        for own in [false, true] {
            assert!(!nested(20, own));
            assert!(nested(100_000, own));
        }
        // These use each other. `usvg` leaves one of them out.
        let circle = r#"<mask id="a"><rect width="1" height="1" mask="url(#b)"/></mask>
            <mask id="b" mask="url(#a)"><rect width="1" height="1" mask="url(#a)"/></mask>"#;
        assert!(!is_refused(circle, r#"<rect mask="url(#a)"/>"#));
    }

    #[test]
    fn a_long_value_counts_for_each_shape_that_inherits_it() {
        let shapes = r#"<rect width="9" height="9"/>"#.repeat(1000);
        let group = |dashes: usize| {
            let dashes = "1 ".repeat(dashes);
            work(
                "",
                &format!(r#"<g stroke-dasharray="{dashes}">{shapes}</g>"#),
            )
        };
        assert!(group(10_000) > 1000 * 20_000);
        assert!(group(10) < 1000 * 500);
    }

    #[test]
    fn a_path_that_is_measured_counts_more() {
        let path = |attributes: &str| {
            let data = long_path(10_000);
            work("", &format!(r#"<path d="{data}" {attributes}/>"#))
        };
        assert!(path(r#"pathLength="1""#) >= path("") + 20_000 * MEASURED_BYTE);

        // The slowest curves that were found: these two together took 1,683 units.
        let curves = "c9e37 9e37 0 9e37 9e37 0c-9e37 9e37 0 9e37-9e37 0".repeat(1_000);
        let path =
            |attributes: &str| work("", &format!(r#"<path d="M0 0{curves}" {attributes}/>"#));
        assert!(path(r#"pathLength="1""#) >= path("") + 1_000 * 1_683);
    }

    #[test]
    fn deep_nesting_counts_for_each_shape() {
        let shapes = r#"<rect width="9" height="9"/>"#.repeat(1000);
        let nested = |levels: usize| {
            let (start, end) = ("<g>".repeat(levels), "</g>".repeat(levels));
            work("", &format!("{start}{shapes}{end}"))
        };
        assert!(nested(400) > nested(1) + 1000 * 800);
        let too_deep = format!("{}{}", "<g>".repeat(501), "</g>".repeat(501));
        assert!(is_refused("", &too_deep));
    }

    #[test]
    fn a_selector_cannot_go_through_the_ancestors_for_ever() {
        let content = format!(
            r#"{}<rect width="9" height="9"/>{}"#,
            "<g>".repeat(100),
            "</g>".repeat(100)
        );
        let is_refused = |depth: usize| {
            let style = format!("<style>zz {}rect{{x:y}}</style>", "g ".repeat(depth));
            work_with(&svg(&style, &content), 1_000_000).is_err()
        };
        assert!(!is_refused(1));
        assert!(is_refused(20));
    }

    #[test]
    fn style_sheets_that_grow_are_refused() {
        // Each selector gets all the declarations.
        let lists = format!("{}a{{{}}}", "a,".repeat(50_000), "b:c;".repeat(50_000));
        assert!(is_refused(&format!("<style>{lists}</style>"), ""));
        // The parser looks for the line of each mistake.
        let mistakes = "a{b:}".repeat(200_000);
        assert!(is_refused(&format!("<style>{mistakes}</style>"), ""));
        let sheets = "<style>a{b:c}</style>".repeat(50_000);
        assert!(is_refused(&sheets, ""));
        // A brace in a comment, a string or parentheses does not end the list of selectors.
        for hidden in ["/*}*/", "[b='}']", ":not(})"] {
            let lists = format!("{}{hidden}{{{}}}", "a,".repeat(6_000), "b:c;".repeat(6_000));
            assert!(
                is_refused(&format!("<style>{lists}</style>"), ""),
                "{hidden}"
            );
        }
        // Commas in values make no copies.
        let colours: String = (0..3_000)
            .map(|index| format!(".st{index}{{fill:rgb(1,2,3);font-family:'A','B'}}\n"))
            .collect();
        assert!(!is_refused(&format!("<style>{colours}</style>"), ""));
        // A font in the style sheet, as Illustrator writes it, is no work.
        let font = "T1RUTwACACAA1AQA+8AQ0\\\n".repeat(20_000);
        let rules = ".a,.b{fill:red}\n".repeat(200);
        for (start, end) in [("\"", "\""), ("'", "'"), ("", "")] {
            let address = format!("url({start}data:;base64,{font}{end})");
            let sheet = format!("<style>@font-face{{src:{address}}}{rules}</style>");
            assert!(work(&sheet, "") < 10_000_000);
        }
        // But nothing else can be hidden like this.
        let numbers = "1 ".repeat(100_000);
        assert!(is_refused(
            &format!("<style>a{{data:{numbers}}}</style>"),
            ""
        ));
        let rules = "a{b:}".repeat(200_000);
        assert!(is_refused(
            &format!("<style>a{{'data:}}{rules}</style>"),
            ""
        ));
        let classes: String = (0..500)
            .map(|index| format!(".st{index}{{fill:url(#a{index});stroke:#123456}}"))
            .collect();
        assert!(!is_refused(&format!("<style>{classes}</style>"), ""));
    }

    #[test]
    fn text_is_laid_out_again_for_each_style_in_it() {
        let spans = |place: &str, count: usize| {
            let span = format!("<tspan{place}>Hello</tspan>");
            work("", &format!("<text>{}</text>", span.repeat(count)))
        };
        assert!(spans("", 200) > 3 * spans("", 100));
        // These are laid out one by one.
        assert!(spans(r#" x="1""#, 200) < 3 * spans(r#" x="1""#, 100));
        // The space between is one character.
        let spaces = work("", &format!("<text>a{}a</text>", " ".repeat(1000)));
        assert!(spaces < 1000 * CHARACTER);
        // One long text without any other style in it.
        let long = |length: usize| is_refused("", &format!("<text>{}</text>", "a".repeat(length)));
        assert!(!long(20_000));
        assert!(long(120_000));
    }

    /// A pattern with a long path. It can be shared if it has the coordinates of the picture.
    fn long_pattern(is_shared: bool) -> String {
        let units = if is_shared { USER_SPACE } else { "" };
        format!(
            r#"<pattern id="a" {units}><path d="{}"/></pattern>"#,
            long_path(10_000)
        )
    }

    /// How often the long path of a pattern is taken for this content.
    fn times_painted(content: &str) -> u64 {
        let pattern = |content: &str| work(&long_pattern(false), content) - work("", content);
        (pattern(content) - pattern("")) / 20_000
    }

    #[test]
    fn a_paint_is_copied_for_each_character_with_a_place() {
        let text = |attributes: &str, content: &str| {
            times_painted(&format!(
                r#"<text fill="url(#a)" {attributes}>{content}</text>"#
            ))
        };
        // Three copies for each path.
        assert_eq!(text("", "abcdef"), 3);
        assert_eq!(text(r#"x="1""#, "abcdef"), 3);
        assert_eq!(text(r#"x="1 2 3 4""#, "abcdef"), 12);
        assert_eq!(text(r#"y="1 2 3 4" x="1""#, "abcdef"), 12);
        assert_eq!(text(r#"x="1 2 3 4""#, "ab"), 6);
        // The places are also for the characters in the elements inside, but only so many.
        let spans = "<tspan>abc</tspan>".repeat(3);
        assert_eq!(text(r#"x="1 2 3 4""#, &spans), 3 * (3 + 1 + 1));
        // They end with their element.
        let first = r#"<tspan x="1 2 3 4 5 6">ab</tspan><tspan>abcd</tspan>"#;
        assert_eq!(text("", first), 3 * (2 + 1));
        // What `usvg` may leave out takes no place away from what follows.
        for left_out in [
            "<tspan> </tspan>",
            r##"<tref href="#none"/><tref href="#b"/>"##,
            r#"<tspan><textPath path="M0 0h1">a</textPath></tspan>"#,
        ] {
            let content = format!(r#"{left_out}<tspan fill="url(#a)">bcde</tspan>"#);
            let content = format!(r#"<foo id="b">a</foo><text x="1 2 3 4">{content}</text>"#);
            assert_eq!(times_painted(&content), 12, "{left_out}");
        }
        assert_eq!(
            times_painted(r#"<text stroke="url(#a)" x="1 2">ab</text>"#),
            6
        );
    }

    #[test]
    fn a_shared_paint_is_made_once_for_a_text() {
        let text = |places: usize| {
            format!(
                r#"<text fill="url(#a)" x="{}">{}</text>"#,
                "1 ".repeat(places),
                "a".repeat(places)
            )
        };
        let painted = |places| work(&long_pattern(true), &text(places)) - work("", &text(places));
        // It is read once and made once.
        assert!(painted(100) < 3 * 20_000);
        assert!(painted(100) > painted(1));
        // But a shape that takes it from its context gets a copy.
        let defs = format!(
            r#"{}<text id="b" fill="context-fill">a</text>"#,
            long_pattern(true)
        );
        let used = |paint: &str| work(&defs, &format!(r##"<use href="#b" {paint}/>"##));
        assert!(used(r#"fill="url(#a)""#) > used("") + 3 * 20_000);
    }

    #[test]
    fn shared_patterns_in_texts_multiply() {
        let nested = |levels: usize, attributes: &str| {
            let shape = r#"<rect width="9" height="9"/>"#;
            let patterns: String = (1..=levels)
                .map(|level| {
                    let below = level - 1;
                    format!(
                        r#"<pattern id="l{level}" {USER_SPACE}>{shape}
                        <text {attributes} fill="url(#l{below})">ab</text></pattern>"#
                    )
                })
                .collect();
            is_refused(
                &format!(r#"<pattern id="l0" {USER_SPACE}>{shape}</pattern>{patterns}"#),
                &format!(r#"<rect width="9" height="9" fill="url(#l{levels})"/>"#),
            )
        };
        assert!(!nested(30, r#"x="1""#));
        for attributes in [r#"x="1 9""#, r#"y="1 9""#, r#"text-decoration="underline""#] {
            assert!(!nested(8, attributes), "{attributes}");
            assert!(nested(30, attributes), "{attributes}");
        }
    }

    #[test]
    fn a_line_at_a_text_has_the_paint_of_the_element_that_asks_for_it() {
        let paint = r#"fill="url(#a)""#;
        for (content, expected) in [
            (format!(r#"<text {paint}>a</text>"#), 1),
            (
                format!(r#"<text {paint} text-decoration="none">a</text>"#),
                1,
            ),
            (
                format!(r#"<text {paint} text-decoration="underline">a</text>"#),
                2,
            ),
            (
                format!(
                    r#"<text {paint} text-decoration="underline overline line-through">a</text>"#
                ),
                4,
            ),
            (
                format!(r#"<text {paint} style="text-decoration:overline">a</text>"#),
                2,
            ),
            // Only the line has the pattern.
            (
                format!(
                    r#"<text {paint} text-decoration="underline"><tspan fill="red">a</tspan></text>"#
                ),
                1,
            ),
            (
                format!(
                    r#"<text><tspan {paint} text-decoration="line-through"><tspan fill="red"
                    text-decoration="none">a</tspan></tspan></text>"#
                ),
                1,
            ),
            // Another line further inside does not change the paint of the first.
            (
                format!(
                    r#"<text {paint} text-decoration="underline"><tspan fill="red"
                    text-decoration="overline">a</tspan></text>"#
                ),
                1,
            ),
            // From outside of the text, it has the paint of the text.
            (
                format!(r#"<g text-decoration="underline"><text {paint}>a</text></g>"#),
                2,
            ),
            (
                format!(
                    r#"<g text-decoration="underline"><text {paint}><tspan fill="red">a</tspan></text></g>"#
                ),
                1,
            ),
            (
                format!(r#"<g {paint} text-decoration="underline"><text fill="red">a</text></g>"#),
                0,
            ),
        ] {
            assert_eq!(times_painted(&content), 3 * expected, "{content}");
        }
        // Drawing programs write this at shapes too. They can still be shared.
        let defs = format!(
            r#"<clipPath id="a"><path style="text-decoration:none" d="{}"/></clipPath>"#,
            long_path(10_000)
        );
        assert!(!is_repeated(&defs, r#"<g clip-path="url(#a)"/>"#));
    }

    #[test]
    fn a_picture_in_a_text_divides_it() {
        let text =
            |content: &str| times_painted(&format!(r#"<text fill="url(#a)">{content}</text>"#));
        assert_eq!(text("a\u{1f600}b\u{1f600}c"), 3 * 3);
        assert_eq!(text("a\u{4e00}b\u{4e00}c"), 3);
    }

    #[test]
    fn a_long_gradient_is_copied_for_each_character_with_a_place() {
        let defs = format!(
            r#"<linearGradient id="a">{}</linearGradient>"#,
            r#"<stop offset="0"/>"#.repeat(1_000)
        );
        let text = |places: usize| {
            format!(
                r#"<text fill="url(#a)" x="{}">{}</text>"#,
                "1 ".repeat(places),
                "a".repeat(100)
            )
        };
        let painted = |places| work(&defs, &text(places)) - work("", &text(places));
        assert!(painted(100) > painted(1) + 99 * 3 * 2_000);
        assert!(painted(100) < painted(1) + 100 * 3 * 2_500);
        // The labels of a map. `usvg` makes three copies of the gradient for each letter, but looks
        // for only one of them in its lists.
        let gradient = r#"<linearGradient id="a"><stop/><stop offset="1"/></linearGradient>"#;
        let label = r#"<text fill="url(#a)" x="1 2 3 4 5 6 7 8 9 10">Copenhagen</text>"#;
        assert!(!is_refused(gradient, &label.repeat(3_000)));
        assert!(is_refused(gradient, &label.repeat(20_000)));
    }

    #[test]
    fn a_long_value_is_copied_for_each_character_with_a_place() {
        // The places are on the text, and the value is on the element inside.
        let text = |places: usize| {
            work(
                "",
                &format!(
                    r#"<text x="{}"><tspan font-family="{}">{}</tspan></text>"#,
                    "1 ".repeat(places),
                    "a".repeat(10_000),
                    "a".repeat(100)
                ),
            )
        };
        assert!(text(100) > text(1) + 99 * 10_000);
    }

    #[test]
    fn spaces_count_if_they_are_kept() {
        let text = |space: &str| {
            let spaces = " ".repeat(120_000);
            is_refused("", &format!(r#"<g {space}><text>a{spaces}a</text></g>"#))
        };
        assert!(!text(""));
        assert!(!text(r#"xml:space="default""#));
        assert!(text(r#"xml:space="preserve""#));
        // `usvg` reads it only as an attribute.
        assert!(text(r#"xml:space="preserve" style="space:default""#));
    }

    #[test]
    fn a_tref_takes_the_xlink_address_first() {
        let defs = format!(
            r#"<text id="a">{}</text><text id="b">b</text>"#,
            "a".repeat(10_000)
        );
        let text = |attributes: &str| work(&defs, &format!("<text><tref {attributes}/></text>"));
        assert!(text(r##"href="#b" xlink:href="#a""##) > 10_000 * CHARACTER);
        assert!(text(r##"href="#a""##) > 10_000 * CHARACTER);
        assert!(text(r##"href="#a" xlink:href="#b""##) < 10_000 * CHARACTER);
    }

    #[test]
    fn an_attribute_with_another_namespace_is_not_read() {
        let clip_path = |attributes: &str| {
            let defs = format!(
                r#"<clipPath id="a" xmlns:z="z" xmlns:s="{SVG_NAMESPACE}" {attributes}>
                    <path d="{}"/></clipPath>"#,
                long_path(10_000)
            );
            is_repeated(&defs, r#"<g clip-path="url(#a)"/>"#)
        };
        let shared = r#"clipPathUnits="userSpaceOnUse""#;
        let not_shared = r#"clipPathUnits="objectBoundingBox""#;
        assert!(!clip_path(shared));
        assert!(clip_path(&format!("z:{shared} {not_shared}")));
        assert!(!clip_path(&format!("z:{not_shared} {shared}")));
        // That of SVG is as good as none.
        assert!(clip_path(&format!("s:{not_shared}")));
        // The places of a text.
        let text = r#"<text fill="url(#a)" xmlns:z="z" z:x="1" x="1 2 3">abc</text>"#;
        assert_eq!(times_painted(text), 9);
    }

    #[test]
    fn markers_in_markers_are_counted_once() {
        let markers: String = (1..=20)
            .map(|level| {
                format!(
                    r#"<marker id="m{level}"><path d="M0 0h1" marker-end="url(#m{})"/></marker>"#,
                    level - 1
                )
            })
            .collect();
        let defs = format!(r#"<marker id="m0"><path d="M0 0h1"/></marker>{markers}"#);
        assert!(work(&defs, r#"<path d="M0 0h1" marker-end="url(#m20)"/>"#) < 100_000);
    }

    #[test]
    fn a_text_on_a_path_takes_the_work_of_the_path() {
        let defs = format!(r#"<path id="a" d="{}"/>"#, long_path(10_000));
        let text = r##"<text><textPath xlink:href="#a">a</textPath></text>"##;
        assert!(is_repeated(&defs, text));
    }

    #[test]
    fn a_long_gradient_is_copied_for_each_shape() {
        let gradient = |units: &str| {
            format!(
                r#"<linearGradient id="a"{units}>{}</linearGradient>"#,
                r#"<stop offset="0"/>"#.repeat(20_000)
            )
        };
        let shape = r#"<rect width="9" height="9" fill="url(#a)"/>"#;
        assert!(is_repeated(&gradient(""), shape));
        // It can take the stops from another one.
        let defs = format!(r##"{}<linearGradient id="b" href="#a"/>"##, gradient(""));
        assert!(is_repeated(
            &defs,
            r#"<rect width="9" height="9" fill="url(#b)"/>"#
        ));
        let defs = format!(
            r#"<linearGradient id="a">{}</linearGradient>"#,
            "<stop/>".repeat(200_000)
        );
        assert!(is_refused(&defs, shape));
    }

    #[test]
    fn many_resources_are_refused() {
        let shapes = |count: usize| {
            (0..count)
                .map(|index| {
                    format!(
                        r#"<clipPath id="c{index}"><rect width="9" height="9"/></clipPath>
                        <rect width="9" height="9" clip-path="url(#c{index})"/>"#
                    )
                })
                .collect::<String>()
        };
        assert!(!is_refused("", &shapes(5_000)));
        assert!(is_refused("", &shapes(70_000)));
    }

    #[test]
    fn a_filter_is_taken_for_each_element() {
        let filter = |units: &str, first: &str| {
            format!(
                r#"<filter id="a"{units}>{first}<feComponentTransfer><feFuncR tableValues="{}"/>
                </feComponentTransfer></filter>"#,
                "1 ".repeat(10_000)
            )
        };
        let element = r#"<g filter="url(#a)"/>"#;
        let units = r#" filterUnits="userSpaceOnUse""#;
        assert!(is_repeated(&filter("", "<feOffset/>"), element));
        assert!(!is_repeated(&filter(units, "<feOffset/>"), element));
        assert!(is_repeated(
            &filter(units, r#"<feOffset width="0"/>"#),
            element
        ));
        let path = format!(r#"<path id="b" d="{}"/>"#, long_path(10_000));
        let image = format!(r##"{path}<filter id="a"><feImage href="#b"/></filter>"##);
        assert!(is_repeated(&image, element));
        let functions = format!(r#"<g filter="{}"/>"#, "blur(1)".repeat(100_000));
        assert!(is_refused("", &functions));
        let parts = r#"<feOffset in="x"/>"#.repeat(60_000);
        assert!(is_refused(
            &format!(r#"<filter id="a">{parts}</filter>"#),
            element
        ));
    }

    #[test]
    fn a_picture_inside_takes_its_work_for_each_use() {
        let picture: String = svg("", &r#"<rect width="1" height="1"/>"#.repeat(300))
            .bytes()
            .map(|byte| format!("%{byte:02x}"))
            .collect();
        let image = |address: &str| format!(r#"<image id="a" href="data:{address}"/>"#);
        let element = r##"<use href="#a"/>"##;
        assert!(is_repeated(
            &image(&format!("image/svg+xml,{picture}")),
            element
        ));
        assert!(is_repeated(
            &image(&format!("text/plain,{picture}")),
            element
        ));
        let feimage = image(&format!("image/svg+xml,{picture}")).replace("image id", "feImage id");
        let filter = format!(r#"<filter id="b">{feimage}</filter>"#);
        assert!(is_repeated(&filter, r#"<g filter="url(#b)"/>"#));
        // Another picture is only copied.
        let png = image(&format!("image/png,{}", "a".repeat(50_000)));
        assert!(is_repeated(&png, element));
        assert!(work(&png, element) < 100_000);
    }

    #[test]
    fn an_id_that_is_there_twice_leads_to_both() {
        let long = format!(r#"<mask id="a"><path d="{}"/></mask>"#, long_path(10_000));
        let empty = r#"<foo><mask id="a"/></foo>"#;
        let element = r#"<rect mask="url(#a)"/>"#;
        assert!(is_repeated(&format!("{long}{empty}"), element));
        assert!(is_repeated(&format!("{empty}{long}"), element));
    }

    #[test]
    fn a_source_that_is_slow_to_read_is_refused() {
        let is_simple = |source: &str| is_svg_source_simple(source.as_bytes(), 0);
        let attributes =
            |count: usize| -> String { (0..count).map(|index| format!(" a{index}=''")).collect() };
        assert!(is_simple(&format!("<g{}/>", attributes(500))));
        assert!(!is_simple(&format!("<g{}/>", attributes(501))));
        assert!(!is_simple(&format!("<g b='>'{}/>", attributes(500))));
        assert!(is_simple(&format!("<!-- {} -->", attributes(501))));
        assert!(is_simple(&format!("<g>{}</g>", attributes(501))));

        let namespaces: String = (0..400)
            .map(|index| format!(" xmlns:a{index}='b'"))
            .collect();
        let children = "<g xmlns:b='c'/>".repeat(10_000);
        assert!(is_simple(&format!("<g{namespaces}/>")));
        assert!(!is_simple(&format!("<g{namespaces}>{children}</g>")));
        assert!(is_simple(&format!("<g>{children}</g>")));

        let entities = "<!ENTITY a 'b'>".repeat(10_000);
        assert!(is_simple(&format!(
            "<!DOCTYPE svg [{entities}]><svg>&a;</svg>"
        )));
        let references = "&a;".repeat(100_000);
        assert!(!is_simple(&format!(
            "<!DOCTYPE svg [{entities}]><svg>{references}</svg>"
        )));
    }
}
