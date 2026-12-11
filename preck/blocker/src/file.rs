// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The lists file, and the checks the browser makes before it uses one (BF1 to BF5, BC1 to BC8 of
//! `docs/design/blocker-lists.md`).
//!
//! **One parser.** The form of the file is read in exactly one place, [`parse_layout`]: the first
//! line, the table of contents, the notices (issue #252) and where each list begins. Everything
//! else works on what it returns. The form is `blocker-lists 1`, with the notices part as pull
//! request #256 words section 6 of the specification; if that wording changes, `parse_layout` is
//! the one function that does.
//!
//! **The file is a file.** It is read from a path by the caller. Nothing in this crate builds a
//! list into the program.

use std::fmt;
use std::io::Read;

use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::request::{Answer, Question, RequestKind};
use crate::rules::{self, Built, Rules};

/// The number of the form, the first line's last word (BF2).
pub const FORMAT: u32 = 1;
/// The first line of every lists file (BF2).
pub const FIRST_LINE: &str = "blocker-lists 1";

/// The limits of BC1, BC3 and BC5. The first two are judgements of the document.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Limits {
    /// BC1: the largest file, as it is fetched.
    pub file: u64,
    /// BC3: the largest it may be once unpacked.
    pub unpacked: u64,
    /// BC5: the most lists.
    pub lists: usize,
    /// BC5: the most examples.
    pub examples: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Limits {
            file: 16 * 1024 * 1024,
            unpacked: 64 * 1024 * 1024,
            lists: 32,
            examples: 32,
        }
    }
}

/// What the signed index says of a file: its length, its SHA-256 (lower-case hexadecimal) and its
/// date. For the file in the package, what the build wrote down.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Named {
    pub length: u64,
    pub sha256: String,
    pub date: String,
}

impl Named {
    /// What the index would say of `bytes`.
    pub fn of(bytes: &[u8], date: impl Into<String>) -> Named {
        Named {
            length: bytes.len() as u64,
            sha256: sha256_hex(bytes),
            date: date.into(),
        }
    }
}

/// The checks of section 7.1, by name.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Rule {
    /// Its length.
    Bc1,
    /// Its SHA-256.
    Bc2,
    /// It unpacks, within a limit.
    Bc3,
    /// Its first line.
    Bc4,
    /// Its table of contents.
    Bc5,
    /// Every list can be shown and is text.
    Bc6,
    /// Never backwards.
    Bc7,
    /// The blocker can be built from it, and its examples come out right.
    Bc8,
}

impl Rule {
    pub fn name(self) -> &'static str {
        match self {
            Rule::Bc1 => "BC1",
            Rule::Bc2 => "BC2",
            Rule::Bc3 => "BC3",
            Rule::Bc4 => "BC4",
            Rule::Bc5 => "BC5",
            Rule::Bc6 => "BC6",
            Rule::Bc7 => "BC7",
            Rule::Bc8 => "BC8",
        }
    }

    /// Whether a file that fails this check arrived as the index names it. A file that fails BC1
    /// or BC2 did not; one that fails a later check is the file the makers published, and
    /// fetching it again would bring the same bytes (BC10).
    pub fn arrived_as_named(self) -> bool {
        self > Rule::Bc2
    }
}

/// Why a file is not used: the check that stopped it, and the words for it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Refusal {
    pub rule: Rule,
    pub why: String,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ({})", self.why, self.rule.name())
    }
}

impl std::error::Error for Refusal {}

fn refuse(rule: Rule, why: impl Into<String>) -> Refusal {
    Refusal {
        rule,
        why: why.into(),
    }
}

/// One list's entry of the table of contents (BF4), what the page of licences and notices shows
/// (BL8).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ListEntry {
    pub id: String,
    pub name: String,
    pub publisher: String,
    /// The list's copyright line, which the page of licences shows in place of the publisher's
    /// name (BL8).
    pub copyright: String,
    pub licence: String,
    pub licence_at: String,
    /// The address of a second licence, for a list that has two (EasyList and EasyPrivacy).
    pub second_licence_at: Option<String>,
    pub source: String,
    /// The address of the files the list is built from.
    pub files_at: String,
    pub fetched: String,
    pub length: u64,
    pub sha256: String,
}

/// One of the file's own examples (BF5).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Example {
    pub question: Question,
    pub answer: Answer,
}

/// A lists file that passed every check.
#[derive(Clone, Debug)]
pub struct ListsFile {
    pub date: String,
    /// The SHA-256 of the file as it was fetched.
    pub sha256: String,
    /// The notices, text as they were in the file (BF2, section 6.3 of the specification). The
    /// browser does not read into them: it hands them to the page of licences and notices, which
    /// shows the licence text from them with no network (BL8).
    pub notices: String,
    pub lists: Vec<ListEntry>,
    /// The text of each list, exactly as it was in the file (BF3), in the order of `lists`.
    pub texts: Vec<String>,
    pub examples: Vec<Example>,
}

/// A file that passed every check, with the rules built from it.
pub struct Accepted {
    pub file: ListsFile,
    pub rules: Rules,
    pub built: Built,
}

// The table of contents as it is read. An entry that this version does not know is not looked at
// (BF1): serde ignores unknown fields. The fields that the page of licences shows are read as
// values so that a list that lacks one is refused by BC6 and not by BC5.
#[derive(Deserialize)]
struct Contents {
    format: u32,
    date: String,
    /// The length and SHA-256 of the notices (BF4). Missing in a file as it was before the notices
    /// were added, which BC5 refuses by name.
    #[serde(default)]
    notices: Option<RawNotices>,
    lists: Vec<RawList>,
    examples: Vec<RawExample>,
}

#[derive(Deserialize)]
struct RawNotices {
    length: u64,
    sha256: String,
}

#[derive(Deserialize)]
struct RawList {
    id: String,
    length: u64,
    sha256: String,
    fetched: String,
    #[serde(default)]
    name: Value,
    #[serde(default)]
    publisher: Value,
    #[serde(default)]
    licence: Value,
    #[serde(default)]
    licence_at: Value,
    #[serde(default)]
    copyright: Value,
    #[serde(default)]
    second_licence_at: Value,
    #[serde(default)]
    files_at: Value,
    #[serde(default)]
    source: Value,
}

#[derive(Deserialize)]
struct RawExample {
    address: String,
    #[serde(rename = "for")]
    kind: String,
    page: String,
    answer: String,
}

/// The file once it is unpacked: the table of contents, and the bytes of each list.
pub struct Layout<'a> {
    contents: Contents,
    /// The notices, as they are in the unpacked file.
    notices: &'a [u8],
    /// Where each list is in the unpacked file, in order.
    bodies: Vec<&'a [u8]>,
}

/// Reads the form of an unpacked file (BF2): the first line (BC4), the table of contents (BC5),
/// and cuts the notices and the lists out by the lengths the table gives. **This is the only reader of the
/// form.**
pub fn parse_layout<'a>(
    unpacked: &'a [u8],
    named: &Named,
    limits: &Limits,
) -> Result<Layout<'a>, Refusal> {
    // BC4: the first line.
    let first_end = unpacked.iter().position(|byte| *byte == b'\n');
    let first = first_end.map(|end| &unpacked[..end]).unwrap_or(&[]);
    if !is_first_line_of_a_lists_file(first) {
        return Err(refuse(Rule::Bc4, "it does not begin as a lists file does"));
    }
    if first != FIRST_LINE.as_bytes() {
        return Err(refuse(
            Rule::Bc4,
            "it is in a form that this version does not know",
        ));
    }
    let first_end = first_end.unwrap_or(0);

    // BC5: the table of contents, whole, before any list is looked at.
    let unreadable = || refuse(Rule::Bc5, "its table of contents cannot be read");
    let rest = &unpacked[first_end + 1..];
    let second_end = rest
        .iter()
        .position(|byte| *byte == b'\n')
        .ok_or_else(unreadable)?;
    let contents: Contents =
        serde_json::from_slice(&rest[..second_end]).map_err(|_| unreadable())?;
    if contents.format != FORMAT {
        return Err(unreadable());
    }
    if contents.lists.is_empty() ||
        contents.lists.len() > limits.lists ||
        contents.examples.len() > limits.examples
    {
        return Err(refuse(
            Rule::Bc5,
            "its table of contents names too few or too many things",
        ));
    }
    for example in &contents.examples {
        if !is_web_address(&example.address) ||
            !is_web_address(&example.page) ||
            Answer::from_word(&example.answer).is_none()
        {
            return Err(unreadable());
        }
    }
    if contents.date != named.date {
        return Err(refuse(Rule::Bc5, "its date is not the one the index names"));
    }

    // The notices begin straight after the table of contents, and the first list straight after
    // the last byte of the notices (BF2). This is the only place that knows it.
    let Some(notices) = &contents.notices else {
        return Err(refuse(Rule::Bc5, "its table of contents names no notices"));
    };
    let lengths = || {
        refuse(
            Rule::Bc5,
            "the lengths in its table of contents do not fit the file",
        )
    };
    let end_of = |at: usize, length: u64| {
        usize::try_from(length)
            .ok()
            .and_then(|length| at.checked_add(length))
            .filter(|end| *end <= unpacked.len())
    };
    let mut at = first_end + 1 + second_end + 1;
    let notices_end = end_of(at, notices.length).ok_or_else(lengths)?;
    let notices_body = &unpacked[at..notices_end];
    if sha256_hex(notices_body) != notices.sha256 {
        return Err(refuse(
            Rule::Bc5,
            "its notices are not those that its table of contents names",
        ));
    }
    at = notices_end;
    let mut bodies = Vec::with_capacity(contents.lists.len());
    for list in &contents.lists {
        let end = end_of(at, list.length).ok_or_else(lengths)?;
        let body = &unpacked[at..end];
        at = end;
        if sha256_hex(body) != list.sha256 {
            return Err(refuse(
                Rule::Bc5,
                format!(
                    "the list {} is not the one its table of contents names",
                    list.id
                ),
            ));
        }
        bodies.push(body);
    }
    if at != unpacked.len() {
        return Err(lengths());
    }
    Ok(Layout {
        contents,
        notices: notices_body,
        bodies,
    })
}

fn is_first_line_of_a_lists_file(line: &[u8]) -> bool {
    let Some(number) = line.strip_prefix(b"blocker-lists ") else {
        return false;
    };
    !number.is_empty() && number.iter().all(u8::is_ascii_digit)
}

/// Whether `text` is an address of the web: `http` or `https`, with a host.
fn is_web_address(text: &str) -> bool {
    let rest = text
        .strip_prefix("https://")
        .or_else(|| text.strip_prefix("http://"));
    match rest {
        Some(rest) => {
            let host = rest.split(['/', '?', '#']).next().unwrap_or("");
            !host.is_empty() && !host.starts_with('@')
        },
        None => false,
    }
}

/// The checks of section 7.1, in order, each on the whole file before the next; the first that
/// fails ends them (BC1 to BC8). `in_use` is the date of the lists the blocker has now, if any
/// (BC7). On success the rules are built, beside whatever is answering (BC11).
pub fn read(
    bytes: &[u8],
    named: &Named,
    in_use: Option<&str>,
    limits: &Limits,
) -> Result<Accepted, Refusal> {
    // BC1: its length.
    if bytes.len() as u64 > limits.file {
        return Err(refuse(Rule::Bc1, "it is larger than a lists file may be"));
    }
    if bytes.len() as u64 != named.length {
        return Err(refuse(
            Rule::Bc1,
            "its length is not the one the index names (UV5)",
        ));
    }
    // BC2: its SHA-256.
    let sha256 = sha256_hex(bytes);
    if sha256 != named.sha256 {
        return Err(refuse(
            Rule::Bc2,
            "its SHA-256 is not the one the index names (UV5)",
        ));
    }
    // BC3: it unpacks, within a limit, which is kept while unpacking and not afterwards.
    let mut unpacked = Vec::new();
    let unpacking = flate2::read::GzDecoder::new(bytes)
        .take(limits.unpacked + 1)
        .read_to_end(&mut unpacked);
    if unpacking.is_err() {
        return Err(refuse(Rule::Bc3, "it cannot be unpacked"));
    }
    if unpacked.len() as u64 > limits.unpacked {
        return Err(refuse(
            Rule::Bc3,
            "unpacked, it is larger than lists may be",
        ));
    }
    // BC4 and BC5.
    let layout = parse_layout(&unpacked, named, limits)?;

    // BC6: the notices and every list can be shown, and are text. The table of contents has been
    // checked whole (BC5) before any of this.
    let notices = std::str::from_utf8(layout.notices)
        .map_err(|_| refuse(Rule::Bc6, "its notices are not text"))?
        .to_owned();
    let mut lists = Vec::with_capacity(layout.bodies.len());
    let mut texts = Vec::with_capacity(layout.bodies.len());
    for (raw, body) in layout.contents.lists.iter().zip(&layout.bodies) {
        let lacks = || {
            refuse(
                Rule::Bc6,
                format!(
                    "the list {} lacks something that has to be shown: its name, its publisher, its copyright line, its licence, where that licence is stated, where the list came from or where its files are",
                    raw.id
                ),
            )
        };
        let shown = |value: &Value| {
            value
                .as_str()
                .filter(|text| !text.is_empty())
                .map(str::to_owned)
        };
        let second_licence_at = match &raw.second_licence_at {
            Value::Null => None,
            value => Some(
                shown(value)
                    .filter(|text| is_web_address(text))
                    .ok_or_else(|| {
                        refuse(
                            Rule::Bc6,
                            format!(
                                "the list {} has a second licence address that is not an address",
                                raw.id
                            ),
                        )
                    })?,
            ),
        };
        let entry = ListEntry {
            id: raw.id.clone(),
            name: shown(&raw.name).ok_or_else(lacks)?,
            publisher: shown(&raw.publisher).ok_or_else(lacks)?,
            copyright: shown(&raw.copyright).ok_or_else(lacks)?,
            licence: shown(&raw.licence).ok_or_else(lacks)?,
            licence_at: shown(&raw.licence_at).ok_or_else(lacks)?,
            second_licence_at,
            source: shown(&raw.source).ok_or_else(lacks)?,
            files_at: shown(&raw.files_at).ok_or_else(lacks)?,
            fetched: raw.fetched.clone(),
            length: raw.length,
            sha256: raw.sha256.clone(),
        };
        let text = std::str::from_utf8(body)
            .map_err(|_| refuse(Rule::Bc6, format!("the list {} is not text", raw.id)))?;
        lists.push(entry);
        texts.push(text.to_owned());
    }

    // BC7: never backwards.
    if let Some(in_use) = in_use &&
        layout.contents.date.as_str() < in_use
    {
        return Err(refuse(Rule::Bc7, "it is older than the lists in use (UV3)"));
    }

    // BC8: the blocker can be built from it, and its examples come out right.
    if !rules::any_rule_can_be_read(&texts) {
        return Err(refuse(Rule::Bc8, "no rule in it could be read"));
    }
    let (rules, built) = Rules::build(&texts);
    let mut answers = (false, false);
    let mut examples = Vec::with_capacity(layout.contents.examples.len());
    for raw in &layout.contents.examples {
        let wanted = Answer::from_word(&raw.answer).expect("checked by BC5");
        let question = Question::new(&raw.address, RequestKind::from_word(&raw.kind), &raw.page);
        let got = rules.ask(&question);
        if got != wanted {
            return Err(refuse(
                Rule::Bc8,
                format!(
                    "one of its own examples comes out wrong: {} should be \"{}\" and is \"{}\"",
                    raw.address,
                    wanted.word(),
                    got.word()
                ),
            ));
        }
        match wanted {
            Answer::Stop => answers.0 = true,
            Answer::LetGo => answers.1 = true,
        }
        examples.push(Example {
            question,
            answer: wanted,
        });
    }
    if !(answers.0 && answers.1) {
        return Err(refuse(Rule::Bc8, "it has no example of each answer"));
    }

    Ok(Accepted {
        file: ListsFile {
            date: layout.contents.date.clone(),
            sha256,
            notices,
            lists,
            texts,
            examples,
        },
        rules,
        built,
    })
}

/// The SHA-256 of `bytes` as lower-case hexadecimal.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut text = String::with_capacity(64);
    for byte in digest.iter() {
        text.push(char::from_digit(u32::from(byte >> 4), 16).expect("a nibble"));
        text.push(char::from_digit(u32::from(byte & 15), 16).expect("a nibble"));
    }
    text
}

/// The date a lists file's own table of contents gives, without any check. For a file that
/// nobody has named (a file given to the program by hand): the checks that tie the file to the
/// index (BC1, BC2) say nothing about such a file, and every other check is still made.
pub fn own_date(bytes: &[u8], limits: &Limits) -> Option<String> {
    #[derive(Deserialize)]
    struct DateOnly {
        date: String,
    }
    let mut unpacked = Vec::new();
    flate2::read::GzDecoder::new(bytes)
        .take(limits.unpacked + 1)
        .read_to_end(&mut unpacked)
        .ok()?;
    let mut lines = unpacked.split(|byte| *byte == b'\n');
    lines.next()?;
    serde_json::from_slice::<DateOnly>(lines.next()?)
        .ok()
        .map(|toc| toc.date)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_of_nothing() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn web_addresses() {
        assert!(is_web_address("https://example.org/"));
        assert!(is_web_address("http://example.org"));
        assert!(!is_web_address("stun:stun.example:3478"));
        assert!(!is_web_address("https://"));
        assert!(!is_web_address("example.org"));
    }

    #[test]
    fn only_a_check_after_the_second_means_the_file_arrived_as_named() {
        assert!(!Rule::Bc1.arrived_as_named());
        assert!(!Rule::Bc2.arrived_as_named());
        assert!(Rule::Bc3.arrived_as_named());
        assert!(Rule::Bc8.arrived_as_named());
    }
}
