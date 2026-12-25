/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! Other files that the `<use>` elements of a page refer to, such as a sheet of icons.
//!
//! A file is fetched for the page like an image, under the page's Content Security Policy, and only
//! from the page's own origin or where the server allows it with CORS. It never becomes a document:
//! [`SvgFile`] keeps the SVG elements and their attributes as text, without scripts, event handlers
//! and anything that is not SVG. So nothing in it can run or load something in the name of the page.
//!
//! For a picture (see [`SVGSVGElement`]), [`SvgFile::make_nodes`] makes DOM nodes of the elements
//! that a `<use>` shows, in a document that is not shown and runs nothing, so that they get their
//! styles. Of what these refer to, such as a gradient, [`FileDefinitions`] writes a copy under a
//! name that is made up for that picture. The ids of several files therefore cannot meet, and those
//! of the page only if it has an id such as `svg-file-0` itself.
//!
//! An `<a>`, an `<image>`, an animation or a `style` with an address of another place stays in the
//! text. It loads nothing, but that is not looked after here: the text is only ever drawn as a
//! picture, and the image cache (`components/net/image_cache.rs`) gives a picture nothing from
//! outside.
//!
//! [`SVGSVGElement`]: crate::dom::svg::svgsvgelement::SVGSVGElement

use std::borrow::Cow;
use std::mem;
use std::rc::Rc;

use bytes::Bytes;
use data_url::mime::Mime;
use encoding_rs::{Encoding, UTF_8};
use html5ever::{LocalName, QualName, local_name, ns};
use js::context::JSContext;
use net_traits::request::{CorsSettings, Destination, RequestId};
use net_traits::{FetchMetadata, Metadata, NetworkError, ResourceFetchTiming};
use percent_encoding::percent_decode_str;
use pixels::{CorsStatus, svg_entities_are_within_limit};
use resvg::usvg::roxmltree;
use rustc_hash::{FxHashMap, FxHashSet};
use servo_url::ServoUrl;
use style::attr::AttrValue;
use style::properties::{PropertyDeclarationBlock, parse_style_attribute};
use style::stylesheets::{CssRuleType, UrlExtraData};

use crate::dom::bindings::codegen::Bindings::NodeBinding::NodeMethods;
use crate::dom::bindings::refcounted::Trusted;
use crate::dom::bindings::root::DomRoot;
use crate::dom::bindings::str::DOMString;
use crate::dom::csp::{GlobalCspReporting, Violation};
use crate::dom::document::Document;
use crate::dom::element::{CustomElementCreationMode, Element, ElementCreator};
use crate::dom::globalscope::GlobalScope;
use crate::dom::node::{Node, NodeTraits};
use crate::dom::performance::performanceresourcetiming::InitiatorType;
use crate::dom::svg::picture_style::set_style_attribute;
use crate::dom::text::Text;
use crate::event_loop::document_loader::LoadType;
use crate::fetch::fetch::{RequestWithGlobalScope, create_a_potential_cors_request};
use crate::fetch::network_listener::{
    self, FetchResponseListener, ResourceTimingListener, check_response_status,
};
use crate::mime::{APPLICATION, MimeExt, TEXT, XML};

const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";
const XLINK_NAMESPACE: &str = "http://www.w3.org/1999/xlink";

/// How many files can follow from one another, each used in the one before. A server can make up a
/// new one for each request, so there has to be an end.
const MAX_FILES_IN_A_ROW: usize = 8;

/// The largest number of nodes that a file can have.
const MAX_NODES_IN_FILE: u32 = 1_000_000;

/// The largest number of elements that one picture takes from other files. The elements that a file
/// refers to can lie inside of one another, and each is written on its own.
pub(crate) const MAX_ELEMENTS_IN_PICTURE: usize = 100_000;

/// The number of bytes at which one picture takes nothing more from other files. A long attribute is
/// written again for each element around it that something refers to.
pub(crate) const MAX_SOURCE_IN_PICTURE: usize = 16 * 1024 * 1024;

/// How many levels of elements the copy of an element can have, and how many `<use>` elements can
/// lead to one another. The parser of the picture goes no deeper either.
pub(crate) const MAX_LEVELS_IN_COPY: usize = 500;

/// An element in another file.
#[derive(Clone, Debug, Eq, Hash, MallocSizeOf, PartialEq)]
pub(crate) struct FileReference {
    /// The address of the file, without a fragment.
    pub(crate) file: ServoUrl,
    /// The id of the element, or `None` for the first one.
    id: Option<String>,
}

impl FileReference {
    pub(crate) fn new(mut url: ServoUrl) -> Self {
        let id = url.fragment().and_then(decode_id);
        url.set_fragment(None);
        Self { file: url, id }
    }
}

/// The id that a fragment stands for, or `None` if it is empty.
pub(crate) fn decode_id(fragment: &str) -> Option<String> {
    let id = percent_decode_str(fragment).decode_utf8_lossy();
    (!id.is_empty()).then(|| id.into_owned())
}

#[derive(Debug, MallocSizeOf)]
enum FileNode {
    /// The place of a child element in [`SvgFile::elements`].
    Element(usize),
    Text(String),
}

#[derive(Debug, Default, MallocSizeOf)]
struct FileElement {
    name: String,
    /// The attributes without a namespace, and `xlink:href` as `href`.
    attributes: Vec<(String, String)>,
    children: Vec<FileNode>,
    /// The place of the element that this one is in.
    parent: Option<usize>,
}

/// The SVG elements of another file.
#[derive(Debug, MallocSizeOf)]
pub(crate) struct SvgFile {
    /// The address that the page asked for, by which the file is known.
    url: ServoUrl,
    /// The address that it came from in the end, for the addresses in it.
    base_url: ServoUrl,
    elements: Vec<FileElement>,
    ids: FxHashMap<String, usize>,
}

impl SvgFile {
    /// Read the source of a file. There is nothing to show in one that is not well-formed, or whose
    /// entities could fill the memory.
    pub(crate) fn parse(source: &str, url: ServoUrl, base_url: ServoUrl) -> Option<Self> {
        /// What became of an element of the source.
        #[derive(Clone, Copy)]
        enum Fate {
            Kept(usize),
            /// It is not SVG and not inside of an SVG element. There can be SVG in it.
            Passed,
            /// Neither it nor anything in it is kept.
            Dropped,
        }

        if !svg_entities_are_within_limit(source.as_bytes()) {
            warn!("The entities of {url} are too large");
            return None;
        }
        let options = roxmltree::ParsingOptions {
            allow_dtd: true,
            nodes_limit: MAX_NODES_IN_FILE,
            ..Default::default()
        };
        let document = roxmltree::Document::parse_with_options(source, options)
            .inspect_err(|error| warn!("Cannot read {url}: {error}"))
            .ok()?;

        let mut file = Self {
            url,
            base_url,
            elements: Vec::new(),
            ids: FxHashMap::default(),
        };
        let mut fates = FxHashMap::default();
        for node in document.root().descendants() {
            let parent = node
                .parent()
                .and_then(|parent| fates.get(&parent.id()).copied())
                .unwrap_or(Fate::Passed);
            if let Fate::Kept(parent) = parent &&
                let Some(text) = node.text().filter(|_| node.is_text())
            {
                let text = FileNode::Text(text.to_owned());
                file.elements[parent].children.push(text);
            }
            if !node.is_element() {
                continue;
            }

            let is_svg = node.tag_name().namespace() == Some(SVG_NAMESPACE);
            let name = node.tag_name().name();
            let fate = match parent {
                Fate::Dropped => Fate::Dropped,
                Fate::Passed if !is_svg => Fate::Passed,
                _ if !is_svg || matches!(name, "foreignObject" | "script" | "style") => {
                    Fate::Dropped
                },
                _ => {
                    let index = file.elements.len();
                    let parent = match parent {
                        Fate::Kept(parent) => Some(parent),
                        _ => None,
                    };
                    if let Some(parent) = parent {
                        file.elements[parent]
                            .children
                            .push(FileNode::Element(index));
                    }
                    if let Some(id) = node.attribute("id") {
                        file.ids.entry(id.to_owned()).or_insert(index);
                    }
                    file.elements.push(FileElement {
                        name: name.to_owned(),
                        attributes: Self::attributes(node),
                        children: Vec::new(),
                        parent,
                    });
                    Fate::Kept(index)
                },
            };
            fates.insert(node.id(), fate);
        }
        Some(file)
    }

    fn attributes(node: roxmltree::Node) -> Vec<(String, String)> {
        let has_href = node
            .attributes()
            .any(|attribute| attribute.namespace().is_none() && attribute.name() == "href");
        node.attributes()
            .filter(|attribute| match attribute.namespace() {
                None => {
                    attribute.name() != "id" &&
                        !attribute.name().to_ascii_lowercase().starts_with("on")
                },
                Some(XLINK_NAMESPACE) => attribute.name() == "href" && !has_href,
                Some(_) => false,
            })
            .map(|attribute| (attribute.name().to_owned(), attribute.value().to_owned()))
            .collect()
    }

    fn find(&self, id: Option<&str>) -> Option<usize> {
        match id {
            Some(id) => self.ids.get(id).copied(),
            None => (!self.elements.is_empty()).then_some(0),
        }
    }

    /// The address by which the file is known.
    pub(crate) fn url(&self) -> &ServoUrl {
        &self.url
    }

    /// The place of the element that a reference to this file is about.
    pub(crate) fn find_reference(&self, reference: &FileReference) -> Option<usize> {
        self.find(reference.id.as_deref())
    }

    /// Whether the element at `index` is the one at `ancestor` or in it.
    pub(crate) fn is_in(&self, index: usize, ancestor: usize) -> bool {
        std::iter::successors(Some(index), |index| self.elements[*index].parent)
            .any(|index| index == ancestor)
    }

    /// Make DOM nodes in `document` of an element and everything in it, so that the engine can
    /// compute their styles. They come in tree order. There is nothing if they are too many or too
    /// deep.
    ///
    /// The document has to be one that is not shown and runs nothing.
    pub(crate) fn make_nodes(
        &self,
        cx: &mut JSContext,
        document: &Document,
        index: usize,
    ) -> Option<Vec<FileCopyNode>> {
        let mut nodes: Vec<FileCopyNode> = Vec::new();
        let first = FileNode::Element(index);
        let mut pending: Vec<(&FileNode, Option<usize>, usize)> = vec![(&first, None, 0)];
        while let Some((file_node, parent, depth)) = pending.pop() {
            if nodes.len() >= MAX_ELEMENTS_IN_PICTURE || depth > MAX_LEVELS_IN_COPY {
                warn!("An inline SVG uses too much of {}", self.url);
                return None;
            }
            let copy = match file_node {
                FileNode::Text(text) => {
                    let text = Text::new(cx, DOMString::from(text.as_str()), document);
                    FileCopyNode {
                        node: DomRoot::upcast(text),
                        element: None,
                        reference: None,
                    }
                },
                FileNode::Element(index) => {
                    let element = &self.elements[*index];
                    let children = element.children.iter().rev();
                    pending.extend(children.map(|child| (child, Some(nodes.len()), depth + 1)));
                    let href = element
                        .attributes
                        .iter()
                        .find(|(name, _)| element.name == "use" && name == "href");
                    FileCopyNode {
                        node: DomRoot::upcast(self.make_element(cx, document, element)),
                        element: Some(*index),
                        reference: href
                            .and_then(|(_, href)| self.resolve_href(&element.name, href)),
                    }
                },
            };
            if let Some(parent) = parent {
                let _ = nodes[parent].node.AppendChild(cx, &copy.node);
            }
            nodes.push(copy);
        }
        Some(nodes)
    }

    fn make_element(
        &self,
        cx: &mut JSContext,
        document: &Document,
        file_element: &FileElement,
    ) -> DomRoot<Element> {
        let name = QualName::new(None, ns!(svg), LocalName::from(file_element.name.as_str()));
        let element = Element::create(
            cx,
            name,
            None,
            document,
            ElementCreator::ScriptCreated,
            CustomElementCreationMode::Asynchronous,
            None,
        );
        for (name, value) in &file_element.attributes {
            if name == "style" {
                let block = parse_style_attribute(
                    value,
                    &UrlExtraData(self.base_url.get_arc()),
                    None,
                    document.quirks_mode(),
                    CssRuleType::Style,
                );
                set_style_attribute(cx, &element, value.clone(), block);
                continue;
            }
            element.set_attribute_from_parser(
                cx,
                QualName::new(None, ns!(), LocalName::from(name.as_str())),
                DOMString::from(value.as_str()),
            );
        }
        element
    }

    /// What the `href` of an element of this file refers to. Only a `<use>` can take something from
    /// another file.
    fn resolve_href(&self, element_name: &str, href: &str) -> Option<FileReference> {
        let href = href.trim();
        if !href.starts_with('#') && element_name != "use" {
            return None;
        }
        let url = self.base_url.join(href).ok()?;
        let is_in_this_file = url.is_equal_excluding_fragments(&self.base_url);
        let mut reference = FileReference::new(url);
        if is_in_this_file {
            reference.file = self.url.clone();
        }
        Some(reference)
    }

    /// The other files that this one uses.
    fn used_files(&self) -> Vec<ServoUrl> {
        let mut files = Vec::new();
        for element in self.elements.iter().filter(|element| element.name == "use") {
            for (_, href) in element.attributes.iter().filter(|(name, _)| name == "href") {
                if let Some(reference) = self.resolve_href(&element.name, href) &&
                    reference.file != self.url &&
                    !files.contains(&reference.file)
                {
                    files.push(reference.file);
                }
            }
        }
        files
    }
}

/// A node that [`SvgFile::make_nodes`] made.
pub(crate) struct FileCopyNode {
    pub(crate) node: DomRoot<Node>,
    /// The place of the element in the file, unless this is a text.
    pub(crate) element: Option<usize>,
    /// What the element refers to, if it is a `<use>`.
    pub(crate) reference: Option<FileReference>,
}

/// Replace each `url(#id)` in the value of an attribute, where `name` gives the new id.
fn replace_url_references(value: &str, mut name: impl FnMut(&str) -> String) -> Cow<'_, str> {
    const START: &str = "url(";
    if !value.contains(START) {
        return Cow::Borrowed(value);
    }
    let mut result = String::with_capacity(value.len());
    let mut rest = value;
    while let Some(start) = rest.find(START) {
        let (before, after) = rest.split_at(start + START.len());
        result.push_str(before);
        let Some(end) = after.find(')') else {
            rest = after;
            break;
        };
        let (url, after) = after.split_at(end);
        match url
            .trim()
            .trim_matches(['"', '\''])
            .trim()
            .strip_prefix('#')
            .and_then(decode_id)
        {
            Some(id) => {
                result.push('#');
                result.push_str(&name(&id));
            },
            None => result.push_str(url),
        }
        rest = after;
    }
    result.push_str(rest);
    Cow::Owned(result)
}

fn push_escaped(source: &mut String, text: &str) {
    for character in text.chars() {
        match character {
            '&' => source.push_str("&amp;"),
            '<' => source.push_str("&lt;"),
            '>' => source.push_str("&gt;"),
            '"' => source.push_str("&quot;"),
            // Otherwise the parser takes these for spaces.
            '\t' => source.push_str("&#9;"),
            '\n' => source.push_str("&#10;"),
            '\r' => source.push_str("&#13;"),
            _ => source.push(character),
        }
    }
}

/// The elements that one picture needs from other files.
#[derive(Default)]
pub(crate) struct FileDefinitions {
    names: FxHashMap<FileReference, String>,
    /// The references whose element is not written yet.
    pending: Vec<FileReference>,
}

impl FileDefinitions {
    /// The id under which the element is in the picture. Each element is written once, so elements
    /// that use each other come to an end.
    pub(crate) fn name(&mut self, reference: FileReference) -> String {
        if let Some(name) = self.names.get(&reference) {
            return name.clone();
        }
        let name = format!("svg-file-{}", self.names.len());
        self.names.insert(reference.clone(), name.clone());
        self.pending.push(reference);
        name
    }

    /// Have an element of the picture, which was made of one of `file`, refer to what it needs of
    /// that file under the names of this picture. The `href` of a `<use>` is left as it is, because
    /// what that shows is a copy of its own.
    pub(crate) fn rename_references(
        &mut self,
        cx: &mut JSContext,
        file: &SvgFile,
        element: &Element,
    ) {
        let attributes: Vec<(LocalName, String)> = element
            .attrs()
            .borrow()
            .iter()
            .map(|attribute| {
                let value = String::from(&**attribute.value());
                (attribute.local_name().clone(), value)
            })
            .collect();
        for (name, value) in attributes {
            if name == local_name!("href") {
                let element_name = &**element.local_name();
                if element_name != "use" &&
                    let Some(reference) = file.resolve_href(element_name, &value)
                {
                    let value = format!("#{}", self.name(reference));
                    element.set_attribute(cx, &name, AttrValue::String(value));
                }
                continue;
            }
            let Cow::Owned(value) = replace_url_references(&value, |id| {
                self.name(FileReference {
                    file: file.url.clone(),
                    id: Some(id.to_owned()),
                })
            }) else {
                continue;
            };
            if name == local_name!("style") {
                set_style_attribute(cx, element, value, PropertyDeclarationBlock::new());
            } else if name == name.to_ascii_lowercase() {
                element.set_attribute(cx, &name, AttrValue::String(value));
            }
        }
    }

    /// The source of the elements, with everything that they refer to. An element of a file that
    /// `get_file` does not have is left out.
    pub(crate) fn into_source(
        mut self,
        get_file: impl Fn(&ServoUrl) -> Option<Rc<SvgFile>>,
    ) -> String {
        let mut source = String::new();
        let mut elements_left = MAX_ELEMENTS_IN_PICTURE;
        while let Some(reference) = self.pending.pop() {
            let Some(file) = get_file(&reference.file) else {
                continue;
            };
            let Some(index) = file.find(reference.id.as_deref()) else {
                continue;
            };
            let id = self.name(reference);
            if !self.write(&file, index, &id, &mut source, &mut elements_left) {
                warn!("An inline SVG uses too much of {}", file.url);
                return String::new();
            }
        }
        source
    }

    /// Returns `false` if there are too many elements, or if they are too long.
    fn write(
        &mut self,
        file: &SvgFile,
        index: usize,
        id: &str,
        source: &mut String,
        elements_left: &mut usize,
    ) -> bool {
        enum Step<'a> {
            Node(&'a FileNode),
            End(&'a str),
        }

        // This is not recursive, because a file can be nested deeper than the stack is.
        let first = FileNode::Element(index);
        let mut steps = vec![Step::Node(&first)];
        let mut id = Some(id);
        while let Some(step) = steps.pop() {
            if source.len() > MAX_SOURCE_IN_PICTURE {
                return false;
            }
            let element = match step {
                Step::Node(FileNode::Element(index)) => &file.elements[*index],
                Step::Node(FileNode::Text(text)) => {
                    push_escaped(source, text);
                    continue;
                },
                Step::End(name) => {
                    source.push_str("</");
                    source.push_str(name);
                    source.push('>');
                    continue;
                },
            };
            if *elements_left == 0 {
                return false;
            }
            *elements_left -= 1;

            source.push('<');
            source.push_str(&element.name);
            if let Some(id) = id.take() {
                source.push_str(&format!(" id=\"{id}\""));
            }
            for (name, value) in &element.attributes {
                let reference = (name == "href")
                    .then(|| file.resolve_href(&element.name, value))
                    .flatten();
                let value = match reference {
                    Some(reference) => Cow::Owned(format!("#{}", self.name(reference))),
                    None => replace_url_references(value, |id| {
                        self.name(FileReference {
                            file: file.url.clone(),
                            id: Some(id.to_owned()),
                        })
                    }),
                };
                source.push(' ');
                source.push_str(name);
                source.push_str("=\"");
                push_escaped(source, &value);
                source.push('"');
            }
            source.push('>');
            steps.push(Step::End(&element.name));
            steps.extend(element.children.iter().rev().map(Step::Node));
        }
        true
    }
}

#[derive(MallocSizeOf)]
enum SvgFileState {
    Loading,
    Loaded(#[conditional_malloc_size_of] Rc<SvgFile>),
    Failed,
}

/// A file that a document uses.
#[derive(MallocSizeOf)]
pub(crate) struct SvgFileEntry {
    state: SvgFileState,
    /// How many files lead to this one from the page, at least.
    level: usize,
}

impl Document {
    /// Fetch a file that a `<use>` in this document refers to, unless that was done before.
    pub(crate) fn load_svg_file(&self, url: ServoUrl) {
        self.load_svg_file_at_level(url, 1);
    }

    fn load_svg_file_at_level(&self, url: ServoUrl, level: usize) {
        // Only a page loads something, and not a document that a script has parsed.
        // <https://svgwg.org/svg2-draft/struct.html#UseElementHrefAttribute>: no `data:` URLs.
        if !self.has_browsing_context() || level > MAX_FILES_IN_A_ROW || url.scheme() == "data" {
            return;
        }
        let mut next_files = None;
        let is_new = {
            let mut files = self.svg_files().borrow_mut();
            match files.get_mut(&url) {
                Some(entry) if entry.level <= level => return,
                Some(entry) => {
                    entry.level = level;
                    if let SvgFileState::Loaded(file) = &entry.state {
                        next_files = Some(file.used_files());
                    }
                    false
                },
                None => {
                    let state = SvgFileState::Loading;
                    files.insert(url.clone(), SvgFileEntry { state, level });
                    true
                },
            }
        };
        for next_url in next_files.into_iter().flatten() {
            self.load_svg_file_at_level(next_url, level + 1);
        }
        if !is_new {
            return;
        }

        let global = self.owner_global();
        let request = create_a_potential_cors_request(
            Some(self.webview_id()),
            url.clone(),
            Destination::Image,
            Some(CorsSettings::Anonymous),
            None,
            global.get_referrer(),
        )
        .with_global_scope(&global);
        let context = SvgFileContext {
            document: Trusted::new(self),
            url: url.clone(),
            metadata: None,
            data: Vec::new(),
        };
        self.fetch_blocking(LoadType::Image(url), request, context);
    }

    pub(crate) fn loaded_svg_file(&self, url: &ServoUrl) -> Option<Rc<SvgFile>> {
        match &self.svg_files().borrow().get(url)?.state {
            SvgFileState::Loaded(file) => Some(file.clone()),
            _ => None,
        }
    }

    /// These files and those that they use, each with whether it is there.
    pub(crate) fn svg_files_behind(&self, urls: Vec<ServoUrl>) -> Vec<(ServoUrl, bool)> {
        let mut seen: FxHashSet<_> = urls.iter().cloned().collect();
        let mut pending = urls;
        let mut files = Vec::new();
        while let Some(url) = pending.pop() {
            let file = self.loaded_svg_file(&url);
            files.push((url, file.is_some()));
            for next_url in file.iter().flat_map(|file| file.used_files()) {
                if seen.insert(next_url.clone()) {
                    pending.push(next_url);
                }
            }
        }
        files
    }

    fn finish_svg_file(&self, cx: &mut JSContext, url: ServoUrl, file: Option<SvgFile>) {
        let next_files = file.as_ref().map(SvgFile::used_files).unwrap_or_default();
        let level = {
            let mut files = self.svg_files().borrow_mut();
            let entry = files.get_mut(&url).expect("This file was asked for");
            entry.state = match file {
                Some(file) => SvgFileState::Loaded(Rc::new(file)),
                None => SvgFileState::Failed,
            };
            entry.level
        };
        for next_url in next_files {
            self.load_svg_file_at_level(next_url, level + 1);
        }
        self.inline_svg_pictures()
            .dirty_those_with_file(cx.no_gc(), &url);
        self.finish_load(LoadType::Image(url), cx);
    }
}

struct SvgFileContext {
    document: Trusted<Document>,
    url: ServoUrl,
    metadata: Option<Metadata>,
    data: Vec<u8>,
}

impl SvgFileContext {
    fn read(&mut self) -> Option<SvgFile> {
        let metadata = self.metadata.take()?;
        let mime = Mime::from_ct(metadata.content_type?.into_inner());
        let is_xml =
            mime.has_suffix(XML) || mime.matches(TEXT, XML) || mime.matches(APPLICATION, XML);
        if !is_xml {
            warn!("{} is not an SVG file, but {mime}", self.url);
            return None;
        }
        let encoding = metadata
            .charset
            .and_then(|charset| Encoding::for_label(charset.as_bytes()))
            .unwrap_or(UTF_8);
        let data = mem::take(&mut self.data);
        let (source, _, _) = encoding.decode(&data);
        SvgFile::parse(&source, self.url.clone(), metadata.final_url)
    }
}

impl FetchResponseListener for SvgFileContext {
    fn process_request_body(&mut self, _: &GlobalScope, _: RequestId) {}

    fn process_response(
        &mut self,
        _: &mut JSContext,
        _: &GlobalScope,
        _: RequestId,
        metadata: Result<FetchMetadata, NetworkError>,
    ) {
        self.metadata = metadata
            .ok()
            .filter(|metadata| metadata.cors_status() == CorsStatus::Safe)
            .map(Metadata::from)
            .filter(|metadata| check_response_status(Some(metadata)).is_ok());
    }

    fn process_response_chunk(
        &mut self,
        _: &mut JSContext,
        _: &GlobalScope,
        _: RequestId,
        chunk: Bytes,
    ) {
        if self.metadata.is_some() {
            self.data.extend_from_slice(&chunk);
        }
    }

    fn process_response_eof(
        mut self,
        cx: &mut JSContext,
        global: &GlobalScope,
        _: RequestId,
        response: Result<(), NetworkError>,
        timing: ResourceFetchTiming,
    ) {
        network_listener::submit_timing(cx, global, &self, &response, &timing);
        let file = response.ok().and_then(|_| self.read());
        self.document.root().finish_svg_file(cx, self.url, file);
    }

    fn process_csp_violations(
        &mut self,
        cx: &mut JSContext,
        global: &GlobalScope,
        _: RequestId,
        violations: Vec<Violation>,
    ) {
        global.report_csp_violations(cx, violations, None, None);
    }
}

impl ResourceTimingListener for SvgFileContext {
    fn resource_timing_information(&self) -> (InitiatorType, ServoUrl) {
        // The page sees "other" here. `InitiatorType::Other` is for what it must not see at all.
        (
            InitiatorType::LocalName(LocalName::from("other")),
            self.url.clone(),
        )
    }
}
