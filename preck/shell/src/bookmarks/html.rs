// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The bookmarks file that browsers trade (issue #83; section 5 of
//! `docs/design/ux/bookmarks.md`): the "Netscape bookmark file", an HTML file of nested
//! `<DL>` lists in which `<DT><H3>` is a folder's name and `<DT><A HREF>` is a page. Firefox,
//! Chrome, Brave, Edge and Safari all write and read it.
//!
//! Reading is forgiving, as the browsers' own readers are: the file is never run, drawn or
//! fetched from; it is scanned for the few tags that matter, and everything else (the icons, the
//! tags, the descriptions, the separators, the dates of change) is passed over. Writing is
//! plain: what Firefox and Chrome read back as folders and pages.

use super::model::{Bookmarks, Folder, Item, Link, can_keep};
use crate::strings::bookmarks as words;

/// How deep folders are kept. A folder inside folders deeper than this is put in the one above
/// (the file of the profile does not read deeper than 64, and nobody keeps bookmarks that way).
const MAX_DEPTH: usize = 32;

/// The longest name kept for a page or a folder, in characters.
const MAX_NAME: usize = 500;

/// What was read from a file.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Parsed {
    /// The folders and pages of the file, at the top as the file has them.
    pub items: Vec<Item>,
    /// How many pages are among them.
    pub links: usize,
    /// How many entries were left out because their address is not a page of the web or a file
    /// (a `javascript:` bookmarklet, Firefox's `place:` searches, an address that is not one).
    pub skipped: usize,
}

// ---------- writing ----------

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c => out.push(c),
        }
    }
    out
}

fn date_attribute(added: u64) -> String {
    if added == 0 {
        String::new()
    } else {
        format!(" ADD_DATE=\"{added}\"")
    }
}

fn write_items(items: &[Item], depth: usize, out: &mut String) {
    let indent = "    ".repeat(depth);
    for item in items {
        match item {
            Item::Link(link) => out.push_str(&format!(
                "{indent}<DT><A HREF=\"{}\"{}>{}</A>\n",
                escape(&link.url),
                date_attribute(link.added),
                escape(&link.title)
            )),
            // The folder of the bar with nothing in it was never made by the person.
            Item::Folder(folder) if folder.bar && folder.items.is_empty() => {},
            Item::Folder(folder) => {
                // Other browsers put this folder's pages on their own bar.
                let bar = if folder.bar {
                    " PERSONAL_TOOLBAR_FOLDER=\"true\""
                } else {
                    ""
                };
                out.push_str(&format!(
                    "{indent}<DT><H3{}{bar}>{}</H3>\n{indent}<DL><p>\n",
                    date_attribute(folder.added),
                    escape(&folder.name)
                ));
                write_items(&folder.items, depth + 1, out);
                out.push_str(&format!("{indent}</DL><p>\n"));
            },
        }
    }
}

/// The text of the file for these bookmarks.
pub fn write(bookmarks: &Bookmarks) -> String {
    let mut out = String::from(
        "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n\
         <!-- A file of bookmarks, in the form that web browsers read and write. -->\n\
         <META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n\
         <TITLE>Bookmarks</TITLE>\n\
         <H1>Bookmarks</H1>\n\
         <DL><p>\n",
    );
    write_items(&bookmarks.items, 1, &mut out);
    out.push_str("</DL><p>\n");
    out
}

// ---------- reading ----------

/// The text of a character reference or entity, if the text starts with one.
fn entity(rest: &str) -> Option<(char, usize)> {
    let end = rest.find(';').filter(|end| *end <= 10)?;
    let name = &rest[1..end];
    let c = if let Some(number) = name.strip_prefix('#') {
        let value = match number.strip_prefix(['x', 'X']) {
            Some(hex) => u32::from_str_radix(hex, 16).ok()?,
            None => number.parse().ok()?,
        };
        char::from_u32(value).filter(|c| *c != '\0')?
    } else {
        match name {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            "nbsp" => ' ',
            _ => return None,
        }
    };
    Some((c, end + 1))
}

/// The text with its character references read.
fn decode(text: &str) -> String {
    let mut decoded = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        decoded.push_str(&rest[..at]);
        rest = &rest[at..];
        match entity(rest) {
            Some((c, length)) => {
                decoded.push(c);
                rest = &rest[length..];
            },
            None => {
                decoded.push('&');
                rest = &rest[1..];
            },
        }
    }
    decoded.push_str(rest);
    decoded
}

/// A name: the text with its character references read, its blanks made single, its control
/// characters dropped, and cut to a length that a list can show.
fn tidy(text: &str) -> String {
    decode(text)
        .split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(MAX_NAME)
        .collect()
}

/// One tag: its lower-case name, whether it closes, and the text between the name and the `>`.
struct Tag<'a> {
    name: String,
    closing: bool,
    attributes: &'a str,
}

/// Where the tag that starts at `start` (the `<`) ends: the position after its `>`. A quote
/// that follows `=` keeps a `>` inside it; a quote that never closes is ignored.
fn tag_end(text: &str, start: usize) -> usize {
    let bytes = text.as_bytes();
    let mut at = start + 1;
    while at < bytes.len() {
        match bytes[at] {
            b'>' => return at + 1,
            quote @ (b'"' | b'\'') if bytes[start..at].last_non_blank() == Some(b'=') => {
                match text[at + 1..].find(quote as char) {
                    Some(close) => at += close + 2,
                    None => {
                        // The quote never closes: the tag ends at the next `>`.
                        return text[start..]
                            .find('>')
                            .map_or(text.len(), |close| start + close + 1);
                    },
                }
                continue;
            },
            _ => {},
        }
        at += 1;
    }
    text.len()
}

trait LastNonBlank {
    fn last_non_blank(&self) -> Option<u8>;
}

impl LastNonBlank for [u8] {
    fn last_non_blank(&self) -> Option<u8> {
        self.iter()
            .rev()
            .copied()
            .find(|byte| !byte.is_ascii_whitespace())
    }
}

fn read_tag(inside: &str) -> Tag<'_> {
    let (closing, inside) = match inside.strip_prefix('/') {
        Some(rest) => (true, rest),
        None => (false, inside),
    };
    let name_end = inside
        .find(|c: char| !c.is_ascii_alphanumeric())
        .unwrap_or(inside.len());
    Tag {
        name: inside[..name_end].to_ascii_lowercase(),
        closing,
        attributes: &inside[name_end..],
    }
}

/// The value of an attribute, read as HTML does: quoted or not, in any case.
fn attribute(attributes: &str, wanted: &str) -> Option<String> {
    let mut rest = attributes.trim_start();
    while !rest.is_empty() {
        let key_end = rest
            .find(|c: char| c.is_whitespace() || c == '=' || c == '/')
            .unwrap_or(rest.len());
        let key = &rest[..key_end];
        rest = rest[key_end..].trim_start();
        let value = if let Some(after) = rest.strip_prefix('=') {
            let after = after.trim_start();
            match after.chars().next() {
                Some(quote @ ('"' | '\'')) => {
                    let body = &after[1..];
                    let end = body.find(quote).unwrap_or(body.len());
                    rest = body.get(end + 1..).unwrap_or("");
                    Some(&body[..end])
                },
                _ => {
                    let end = after
                        .find(|c: char| c.is_whitespace())
                        .unwrap_or(after.len());
                    rest = &after[end..];
                    Some(&after[..end])
                },
            }
        } else {
            None
        };
        if key.eq_ignore_ascii_case(wanted) {
            return Some(value.unwrap_or_default().to_owned());
        }
        rest = rest.trim_start_matches(['/', ' ', '\t', '\r', '\n']);
    }
    None
}

/// A date of a file, as seconds since 1 January 1970. Chrome and Firefox write seconds; some
/// files have milliseconds or microseconds, and those are brought back to seconds.
fn seconds(value: Option<String>) -> u64 {
    let Some(number) = value.and_then(|text| text.trim().parse::<u64>().ok()) else {
        return 0;
    };
    match number {
        0..100_000_000_000 => number,
        100_000_000_000..100_000_000_000_000 => number / 1000,
        _ => number / 1_000_000,
    }
}

/// A folder or the top, while it is being read.
struct Frame {
    /// `None` for a list that has no name: its contents belong to the one around it.
    name: Option<(String, u64)>,
    items: Vec<Item>,
}

/// What the text between two tags goes to.
enum Capture {
    Nothing,
    FolderName {
        added: u64,
        text: String,
    },
    PageName {
        address: String,
        added: u64,
        text: String,
    },
}

struct Reader {
    stack: Vec<Frame>,
    /// A folder's name that has been read and whose list has not started.
    pending: Option<(String, u64)>,
    capture: Capture,
    links: usize,
    skipped: usize,
    seen: bool,
}

impl Reader {
    fn top(&mut self) -> &mut Vec<Item> {
        &mut self
            .stack
            .last_mut()
            .expect("the top frame is always there")
            .items
    }

    fn named_depth(&self) -> usize {
        self.stack
            .iter()
            .filter(|frame| frame.name.is_some())
            .count()
    }

    /// A folder name with no list after it is an empty folder.
    fn flush_pending(&mut self) {
        if let Some((name, added)) = self.pending.take() {
            self.top().push(Item::Folder(Folder {
                name,
                bar: false,
                added,
                items: Vec::new(),
            }));
        }
    }

    fn end_capture(&mut self) {
        match std::mem::replace(&mut self.capture, Capture::Nothing) {
            Capture::Nothing => {},
            Capture::FolderName { added, text } => {
                let mut name = tidy(&text);
                if name.is_empty() {
                    name = words::UNNAMED_FOLDER.to_owned();
                }
                self.pending = Some((name, added));
            },
            Capture::PageName {
                address,
                added,
                text,
            } => {
                // A line break in an address is dropped, as browsers drop it.
                let address = decode(&address).replace(['\n', '\r', '\t'], "");
                let address = address.trim().to_owned();
                if can_keep(&address) {
                    let title = tidy(&text);
                    let title = if title.is_empty() {
                        address.clone()
                    } else {
                        title
                    };
                    self.top().push(Item::Link(Link {
                        title,
                        url: address,
                        added,
                    }));
                    self.links += 1;
                } else {
                    self.skipped += 1;
                }
            },
        }
    }

    fn end_list(&mut self) {
        self.flush_pending();
        if self.stack.len() <= 1 {
            return;
        }
        let frame = self.stack.pop().expect("a frame above the top one");
        let parent = self.top();
        match frame.name {
            Some((name, added)) => parent.push(Item::Folder(Folder {
                name,
                bar: false,
                added,
                items: frame.items,
            })),
            None => parent.extend(frame.items),
        }
    }

    fn tag(&mut self, tag: &Tag<'_>) {
        // A tag that starts something new ends the name that was being read, as a missing
        // `</A>` or `</H3>` does in the files browsers write by hand.
        if matches!(tag.name.as_str(), "a" | "h3" | "dt" | "dl" | "dd" | "hr") {
            self.end_capture();
        }
        match (tag.name.as_str(), tag.closing) {
            ("dl", false) => {
                self.seen = true;
                let name = if self.named_depth() < MAX_DEPTH {
                    self.pending.take()
                } else {
                    // Too deep: the folder's name is dropped and its pages stay in the one above.
                    self.pending = None;
                    None
                };
                self.stack.push(Frame {
                    name,
                    items: Vec::new(),
                });
            },
            ("dl", true) => self.end_list(),
            ("h3", false) => {
                self.flush_pending();
                self.capture = Capture::FolderName {
                    added: seconds(attribute(tag.attributes, "add_date")),
                    text: String::new(),
                };
            },
            ("a", false) => {
                self.flush_pending();
                // An anchor with no address is not a bookmark.
                if let Some(address) = attribute(tag.attributes, "href") {
                    self.seen = true;
                    self.capture = Capture::PageName {
                        address,
                        added: seconds(attribute(tag.attributes, "add_date")),
                        text: String::new(),
                    };
                }
            },
            _ => {},
        }
    }

    fn text(&mut self, text: &str) {
        match &mut self.capture {
            Capture::FolderName { text: into, .. } | Capture::PageName { text: into, .. } => {
                into.push_str(text);
            },
            Capture::Nothing => {},
        }
    }
}

/// Reads the text of a bookmarks file. Fails, in words, only when the text has no list and no
/// page with an address, which is no bookmarks file at all.
pub fn parse(text: &str) -> Result<Parsed, String> {
    let mut reader = Reader {
        stack: vec![Frame {
            name: None,
            items: Vec::new(),
        }],
        pending: None,
        capture: Capture::Nothing,
        links: 0,
        skipped: 0,
        seen: false,
    };
    let mut at = 0;
    // Lower case, made once and only if a script or style turns up (the same length, so the
    // same places); lowering the rest of the text at each script would be quadratic.
    let mut lower: Option<String> = None;
    while let Some(found) = text[at..].find('<') {
        let start = at + found;
        reader.text(&text[at..start]);
        if text[start..].starts_with("<!--") {
            at = text[start + 4..]
                .find("-->")
                .map_or(text.len(), |close| start + 4 + close + 3);
            continue;
        }
        let end = tag_end(text, start);
        let inside = text[start + 1..end]
            .strip_suffix('>')
            .unwrap_or(&text[start + 1..end]);
        // `<!DOCTYPE ...>` and the like have no name that is read.
        let tag = read_tag(inside);
        reader.tag(&tag);
        at = end;
        // What is inside a script or a style is not read at all.
        if !tag.closing && matches!(tag.name.as_str(), "script" | "style") {
            let closing = format!("</{}", tag.name);
            let lower = lower.get_or_insert_with(|| text.to_ascii_lowercase());
            at = lower[end..]
                .find(&closing)
                .map_or(text.len(), |close| end + close);
        }
    }
    reader.text(&text[at..]);
    reader.end_capture();
    reader.flush_pending();
    while reader.stack.len() > 1 {
        reader.end_list();
    }
    if !reader.seen {
        return Err(words::NOT_A_BOOKMARKS_FILE.to_owned());
    }
    let items = reader.stack.pop().expect("the top frame").items;
    Ok(Parsed {
        items,
        links: reader.links,
        skipped: reader.skipped,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_is_written_as_the_toolbar_and_an_empty_one_not_at_all() {
        let mut bookmarks = Bookmarks::default();
        let bar = bookmarks.ensure_bar("Bookmarks bar", 1);
        assert!(!write(&bookmarks).contains("Bookmarks bar"));
        bookmarks.add_link(&bar, "A", "https://a.test/", 3);
        bookmarks.add_folder(&[], "Plain", 4);
        let text = write(&bookmarks);
        assert!(
            text.contains("PERSONAL_TOOLBAR_FOLDER=\"true\">Bookmarks bar</H3>"),
            "{text}"
        );
        assert_eq!(text.matches("PERSONAL_TOOLBAR_FOLDER").count(), 1);
    }

    fn names(items: &[Item]) -> Vec<String> {
        items.iter().map(|item| item.name().to_owned()).collect()
    }

    fn sample() -> Bookmarks {
        let mut bookmarks = Bookmarks::default();
        bookmarks.add_link(
            &[],
            "Tom & Jerry <\"quoted\"> it's \u{e9}\u{4e2d}",
            "https://example.org/?a=1&b=2&c=\"x\"",
            1_700_000_000,
        );
        let folder = bookmarks
            .add_folder(&[], "Reading & <more>", 1_700_000_001)
            .unwrap();
        bookmarks.add_link(&folder, "Inside", "http://127.0.0.1:8000/", 0);
        let inner = bookmarks.add_folder(&folder, "Later", 0).unwrap();
        bookmarks.add_link(&inner, "Deep", "file:///tmp/a.html", 5);
        bookmarks.add_folder(&[], "Empty", 0);
        bookmarks
    }

    #[test]
    fn what_is_written_is_read_back_with_its_folders_names_and_dates() {
        let parsed = parse(&write(&sample())).unwrap();
        assert_eq!(parsed.items, sample().items);
        assert_eq!(parsed.links, 3);
        assert_eq!(parsed.skipped, 0);
    }

    #[test]
    fn the_file_has_the_header_and_the_lists_that_browsers_read() {
        let text = write(&sample());
        assert!(text.starts_with("<!DOCTYPE NETSCAPE-Bookmark-file-1>\n"));
        assert!(
            text.contains(
                "<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">"
            )
        );
        assert!(text.contains(
            "<DT><H3 ADD_DATE=\"1700000001\">Reading &amp; &lt;more&gt;</H3>\n    <DL><p>\n"
        ));
        assert!(text.contains(
            "<DT><A HREF=\"https://example.org/?a=1&amp;b=2&amp;c=&quot;x&quot;\" ADD_DATE=\"1700000000\">Tom &amp; Jerry"
        ));
        assert!(text.ends_with("</DL><p>\n"));
        // Nothing is left unescaped inside a name.
        assert!(!text.contains("<more>"));
    }

    #[test]
    fn a_file_in_the_form_firefox_writes_is_read_with_its_folders() {
        let text = "<!DOCTYPE NETSCAPE-Bookmark-file-1>\n\
            <!-- This is an automatically generated file.\n     It will be read and overwritten.\n     DO NOT EDIT! -->\n\
            <META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">\n\
            <meta http-equiv=\"Content-Security-Policy\"\n      content=\"default-src 'self'; script-src 'none'; img-src data: *; object-src 'none'\"></meta>\n\
            <TITLE>Bookmarks</TITLE>\n<H1>Bookmarks Menu</H1>\n\n<DL><p>\n\
            \x20   <DT><H3 ADD_DATE=\"1700000000\" LAST_MODIFIED=\"1700000100\">Mozilla Firefox</H3>\n\
            \x20   <DL><p>\n\
            \x20       <DT><A HREF=\"https://support.mozilla.org/products/firefox\" ADD_DATE=\"1700000000\" LAST_MODIFIED=\"1700000000\" ICON_URI=\"fake-favicon-uri:https://support.mozilla.org/\" ICON=\"data:image/png;base64,iVBORw0KGgo=\">Help and Tutorials</A>\n\
            \x20   </DL><p>\n\
            \x20   <DT><H3 ADD_DATE=\"1700000000\" LAST_MODIFIED=\"1700000100\" PERSONAL_TOOLBAR_FOLDER=\"true\">Bookmarks Toolbar</H3>\n\
            \x20   <DL><p>\n\
            \x20       <DT><A HREF=\"https://example.org/a?x=1&amp;y=2\" ADD_DATE=\"1700000200\" TAGS=\"one,two\">The &quot;A&quot; page</A>\n\
            \x20       <DD>A description that is not a bookmark\n\
            \x20       <HR>\n\
            \x20       <DT><A HREF=\"place:type=6&amp;sort=14&amp;maxResults=10\">Recent Tags</A>\n\
            \x20       <DT><A HREF=\"javascript:alert(1)\">A bookmarklet</A>\n\
            \x20   </DL><p>\n\
            \x20   <DT><H3 ADD_DATE=\"1700000000\" LAST_MODIFIED=\"1700000100\" UNFILED_BOOKMARKS_FOLDER=\"true\">Other Bookmarks</H3>\n\
            \x20   <DL><p>\n\
            \x20       <DT><H3>Nested</H3>\n\
            \x20       <DL><p>\n\
            \x20           <DT><A HREF=\"https://example.net/\">Deep one</A>\n\
            \x20       </DL><p>\n\
            \x20   </DL><p>\n\
            </DL>\n";
        let parsed = parse(text).unwrap();
        assert_eq!(parsed.links, 3);
        assert_eq!(parsed.skipped, 2);
        assert_eq!(
            names(&parsed.items),
            ["Mozilla Firefox", "Bookmarks Toolbar", "Other Bookmarks"]
        );
        let Item::Folder(toolbar) = &parsed.items[1] else {
            panic!("a folder");
        };
        assert_eq!(names(&toolbar.items), ["The \"A\" page"]);
        let Item::Link(page) = &toolbar.items[0] else {
            panic!("a page");
        };
        assert_eq!(page.url, "https://example.org/a?x=1&y=2");
        assert_eq!(page.added, 1_700_000_200);
        let Item::Folder(other) = &parsed.items[2] else {
            panic!("a folder");
        };
        let Item::Folder(nested) = &other.items[0] else {
            panic!("a nested folder");
        };
        assert_eq!(nested.name, "Nested");
        assert_eq!(names(&nested.items), ["Deep one"]);
    }

    #[test]
    fn a_file_in_the_form_chrome_writes_is_read_with_its_folders() {
        // As Chrome 156 writes it: CR LF line ends, the bookmarks bar as a folder, the items of
        // "Other bookmarks" loose after it with no heading, an empty folder, and a raw & in an
        // address.
        let lines = [
            "<!DOCTYPE NETSCAPE-Bookmark-file-1>",
            "<!-- This is an automatically generated file.",
            "     It will be read and overwritten.",
            "     DO NOT EDIT! -->",
            "<META HTTP-EQUIV=\"Content-Type\" CONTENT=\"text/html; charset=UTF-8\">",
            "<TITLE>Bookmarks</TITLE>",
            "<H1>Bookmarks</H1>",
            "<DL><p>",
            "    <DT><H3 ADD_DATE=\"1700000000\" LAST_MODIFIED=\"1700000100\" PERSONAL_TOOLBAR_FOLDER=\"true\">Bookmarks bar</H3>",
            "    <DL><p>",
            "        <DT><A HREF=\"https://www.example.com/\" ADD_DATE=\"1700000000\" ICON=\"data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAABAAAAAQ\">Example</A>",
            "        <DT><H3 ADD_DATE=\"1700000001\" LAST_MODIFIED=\"1700000002\">News</H3>",
            "        <DL><p>",
            "            <DT><A HREF=\"https://news.example.org/?a=1&b=2\" ADD_DATE=\"1700000003\">News &amp; weather</A>",
            "        </DL><p>",
            "    </DL><p>",
            "    <DT><A HREF=\"https://other.example.net/\" ADD_DATE=\"1700000004\">Loose</A>",
            "    <DT><H3 ADD_DATE=\"1700000005\" LAST_MODIFIED=\"1700000006\">Empty folder</H3>",
            "    <DL><p>",
            "    </DL><p>",
            "</DL><p>",
        ];
        let text = lines.join("\r\n") + "\r\n";
        let parsed = parse(&text).unwrap();
        assert_eq!(parsed.links, 3);
        assert_eq!(parsed.skipped, 0);
        assert_eq!(
            names(&parsed.items),
            ["Bookmarks bar", "Loose", "Empty folder"]
        );
        let Item::Folder(bar) = &parsed.items[0] else {
            panic!("a folder");
        };
        assert_eq!(names(&bar.items), ["Example", "News"]);
        assert_eq!(parsed.items[2].links(), 0);
        let Item::Folder(news) = &bar.items[1] else {
            panic!("a folder");
        };
        assert_eq!(news.added, 1_700_000_001);
        assert_eq!(names(&news.items), ["News & weather"]);
        let Item::Link(link) = &news.items[0] else {
            panic!("a page");
        };
        assert_eq!(link.url, "https://news.example.org/?a=1&b=2");
        let Item::Link(loose) = &parsed.items[1] else {
            panic!("a page");
        };
        assert_eq!(loose.url, "https://other.example.net/");
    }

    #[test]
    fn a_file_with_no_closing_tags_and_odd_case_and_quotes_is_read() {
        let text = "<dl><dt><h3>Mixed</h3><dl>\n\
            <dt><a href='https://a.test/' add_date=5>One\n   two\n<dt><A HREF=https://b.test/ >Three</a>\n\
            <dt><a name=\"x\">no address</a><dt><a href=\"\">empty</a>";
        let parsed = parse(text).unwrap();
        assert_eq!(names(&parsed.items), ["Mixed"]);
        let Item::Folder(folder) = &parsed.items[0] else {
            panic!("a folder");
        };
        assert_eq!(names(&folder.items), ["One two", "Three"]);
        let Item::Link(one) = &folder.items[0] else {
            panic!("a page");
        };
        assert_eq!((one.url.as_str(), one.added), ("https://a.test/", 5));
        assert_eq!(parsed.skipped, 1);
    }

    #[test]
    fn a_page_with_no_name_is_named_by_its_address_and_a_folder_with_none_says_so() {
        let parsed =
            parse("<DL><DT><H3></H3><DL><DT><A HREF=\"https://a.test/x\"></A></DL></DL>").unwrap();
        let Item::Folder(folder) = &parsed.items[0] else {
            panic!("a folder");
        };
        assert_eq!(folder.name, words::UNNAMED_FOLDER);
        assert_eq!(names(&folder.items), ["https://a.test/x"]);
    }

    #[test]
    fn dates_in_milliseconds_and_microseconds_are_brought_to_seconds() {
        assert_eq!(seconds(Some("1700000000".to_owned())), 1_700_000_000);
        assert_eq!(seconds(Some("1700000000123".to_owned())), 1_700_000_000);
        assert_eq!(seconds(Some("1700000000123456".to_owned())), 1_700_000_000);
        assert_eq!(seconds(Some("soon".to_owned())), 0);
        assert_eq!(seconds(None), 0);
    }

    #[test]
    fn folders_nested_beyond_the_limit_are_flattened_so_the_file_of_the_profile_can_read_them() {
        let mut text = String::new();
        for _ in 0..(MAX_DEPTH + 20) {
            text.push_str("<DT><H3>f</H3><DL>");
        }
        text.push_str("<DT><A HREF=\"https://a.test/\">deep</A>");
        for _ in 0..(MAX_DEPTH + 20) {
            text.push_str("</DL>");
        }
        let parsed = parse(&text).unwrap();
        assert_eq!(parsed.links, 1);
        fn depth(items: &[Item]) -> usize {
            items
                .iter()
                .map(|item| match item {
                    Item::Folder(folder) => 1 + depth(&folder.items),
                    Item::Link(_) => 0,
                })
                .max()
                .unwrap_or(0)
        }
        assert_eq!(depth(&parsed.items), MAX_DEPTH);
        // And what was read is read back by the profile's own file.
        let kept = super::super::store::text_of(&Bookmarks {
            items: parsed.items,
        });
        assert!(super::super::store::parse(&kept).is_ok());
    }

    #[test]
    fn text_that_is_no_bookmarks_file_is_refused_and_a_quote_that_never_closes_does_not_swallow_the_rest()
     {
        assert_eq!(
            parse("<html><body><p>Hello</p></body></html>").unwrap_err(),
            words::NOT_A_BOOKMARKS_FILE
        );
        assert!(parse("").is_err());
        assert!(parse("{\"form\": 1}").is_err());
        let parsed =
            parse("<DL><DT><A HREF='https://a.test/' TITLE=\"never closed>One</A></DL>").unwrap();
        assert_eq!(names(&parsed.items), ["One"]);
    }

    #[test]
    fn a_line_break_in_an_address_is_dropped_and_a_file_of_no_pages_reads_as_empty() {
        let parsed = parse("<DL><DT><A HREF=\"https://a.test/x\ny\">T</A></DL>").unwrap();
        let Item::Link(link) = &parsed.items[0] else {
            panic!("a page");
        };
        assert_eq!(link.url, "https://a.test/xy");
        let empty = parse("<DL><p></DL>").unwrap();
        assert_eq!((empty.links, empty.skipped, empty.items.len()), (0, 0, 0));
    }

    #[test]
    fn a_script_or_a_style_is_not_read() {
        let parsed = parse(
            "<DL><script>var s = '<a href=\"https://bad.test/\">x</a>';</script>\
             <DT><A HREF=\"https://a.test/\">A</A><STYLE>a { }</STYLE></DL>",
        )
        .unwrap();
        assert_eq!(names(&parsed.items), ["A"]);
    }

    #[test]
    fn names_are_cut_and_control_characters_dropped() {
        let long = "x".repeat(MAX_NAME + 50);
        assert_eq!(tidy(&long).chars().count(), MAX_NAME);
        assert_eq!(tidy("a\u{7}b\n\n c"), "a b c");
        assert_eq!(tidy("&#65;&#x42;&bogus;&amp"), "AB&bogus;&amp");
    }
}
