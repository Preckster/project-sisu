// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the tests share: the model's three made-up lists, and a builder of lists files. The
//! builder is the test's own writer of the form of section 6 of the document; the makers' job
//! (BJ), which will build the real file, is not part of this crate.
#![allow(dead_code)]

use std::io::Write;

use flate2::Compression;
use flate2::write::GzEncoder;
use preck_blocker::file::{FIRST_LINE, sha256_hex};
use serde_json::{Value, json};

pub const DATE: &str = "2027-03-02";

pub const EASYLIST: &str = include_str!("../fixtures/model-easylist.txt");
pub const UBLOCK: &str = include_str!("../fixtures/model-ublock.txt");
pub const OWN: &str = include_str!("../fixtures/model-own.txt");

/// Made-up notices, in the place and of the kind of section 6.3 of the specification: text, for
/// each list its copyright line, its licence and where its files are. The browser does not read
/// into them (BF2), so the words are not the real ones.
pub const NOTICES: &str = "NOTICES FOR THE LISTS IN THIS FILE\n\nThis file holds filter lists that other people write.\n\nEasyList\n  Copyright (c) The EasyList authors (https://easylist.to/)\n  Licence: see the end of these notices.\n\nThe licence text of the made-up file follows.\n";

#[derive(Clone)]
pub struct ListSpec {
    pub id: &'static str,
    pub name: &'static str,
    pub publisher: &'static str,
    pub copyright: &'static str,
    pub second_licence_at: Option<&'static str>,
    pub files_at: &'static str,
    pub licence: &'static str,
    pub licence_at: &'static str,
    pub source: &'static str,
    pub fetched: &'static str,
    pub text: String,
}

#[derive(Clone)]
pub struct ExampleSpec {
    pub address: &'static str,
    pub kind: &'static str,
    pub page: Option<&'static str>,
    pub answer: &'static str,
}

pub fn lists() -> Vec<ListSpec> {
    vec![
        ListSpec {
            id: "easylist",
            name: "EasyList",
            publisher: "The EasyList authors (https://easylist.to/)",
            copyright: "Copyright (c) The EasyList authors (https://easylist.to/)",
            second_licence_at: Some("https://creativecommons.org/licenses/by-sa/3.0/"),
            files_at: "https://github.com/easylist/easylist",
            licence: "GNU General Public License version 3 or later, or Creative Commons Attribution-ShareAlike 3.0 Unported or later",
            licence_at: "https://easylist.to/pages/licence.html",
            source: "https://easylist.to/easylist/easylist.txt",
            fetched: "2027-03-02T04:00:12Z",
            text: EASYLIST.to_owned(),
        },
        ListSpec {
            id: "ublock-filters",
            name: "uBlock filters",
            publisher: "The uBlock Origin project (https://github.com/uBlockOrigin/uAssets)",
            copyright: "Copyright (c) The uBlock Origin project and the contributors to its lists (https://github.com/uBlockOrigin/uAssets)",
            second_licence_at: None,
            files_at: "https://github.com/uBlockOrigin/uAssets",
            licence: "GNU General Public License version 3",
            licence_at: "https://github.com/uBlockOrigin/uAssets/blob/master/LICENSE",
            source: "https://ublockorigin.github.io/uAssets/filters/filters.min.txt",
            fetched: "2027-02-27T04:00:15Z",
            text: UBLOCK.to_owned(),
        },
        ListSpec {
            id: "own",
            name: "The makers' own list",
            publisher: "The makers of this browser",
            copyright: "Copyright (c) PLACEHOLDER: the registered name of the makers",
            second_licence_at: None,
            files_at: "PLACEHOLDER: the address of the repository",
            licence: "Mozilla Public License 2.0",
            licence_at: "https://mozilla.org/MPL/2.0/",
            source: "the browser's repository",
            fetched: "2027-03-02T04:00:00Z",
            text: OWN.to_owned(),
        },
    ]
}

pub fn examples() -> Vec<ExampleSpec> {
    vec![
        ExampleSpec {
            address: "https://stopped.lists-check.invalid/a.js",
            kind: "script",
            page: Some("https://example.org/"),
            answer: "stop",
        },
        ExampleSpec {
            address: "https://let-go.lists-check.invalid/a.js",
            kind: "script",
            page: Some("https://example.org/"),
            answer: "let go",
        },
        ExampleSpec {
            address: "https://example.org/style.css",
            kind: "stylesheet",
            page: Some("https://example.org/"),
            answer: "let go",
        },
    ]
}

/// A change to the file after its table of contents was made, as the model's `tamper`.
pub type Tamper<'a> = &'a dyn Fn(&mut Value, &mut Vec<Vec<u8>>);

pub struct Build<'a> {
    pub date: &'a str,
    pub lists: Vec<ListSpec>,
    pub examples: Vec<ExampleSpec>,
    pub notices: String,
    pub pack: bool,
    pub first_line: &'a str,
    /// Changes the table of contents and the parts after it. In the parts, index 0 is the
    /// notices and index `1 + i` is list `i`.
    pub tamper: Option<Tamper<'a>>,
}

impl Default for Build<'_> {
    fn default() -> Self {
        Build {
            date: DATE,
            lists: lists(),
            examples: examples(),
            notices: NOTICES.to_owned(),
            pack: true,
            first_line: FIRST_LINE,
            tamper: None,
        }
    }
}

pub fn gzip(bytes: &[u8]) -> Vec<u8> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(bytes).unwrap();
    encoder.finish().unwrap()
}

/// BF2 to BF5: one line that names the form, one line that is the table of contents, the notices,
/// then every list as it was, one after another, and the whole packed with gzip.
pub fn build(build: Build<'_>) -> Vec<u8> {
    let mut parts: Vec<Vec<u8>> = std::iter::once(build.notices.clone().into_bytes())
        .chain(
            build
                .lists
                .iter()
                .map(|list| list.text.clone().into_bytes()),
        )
        .collect();
    let list_entries: Vec<Value> = build
        .lists
        .iter()
        .zip(&parts[1..])
        .map(|(list, body)| {
            let mut entry = json!({
                "id": list.id,
                "name": list.name,
                "publisher": list.publisher,
                "copyright": list.copyright,
                "licence": list.licence,
                "licence_at": list.licence_at,
                "source": list.source,
                "files_at": list.files_at,
                "fetched": list.fetched,
                "length": body.len(),
                "sha256": sha256_hex(body),
            });
            if let Some(second) = list.second_licence_at {
                entry["second_licence_at"] = json!(second);
            }
            entry
        })
        .collect();
    let example_entries: Vec<Value> = build
        .examples
        .iter()
        .map(|example| {
            let mut entry = json!({
                "address": example.address,
                "for": example.kind,
                "answer": example.answer,
            });
            if let Some(page) = example.page {
                entry["page"] = json!(page);
            }
            entry
        })
        .collect();
    let mut contents = json!({
        "format": 1,
        "date": build.date,
        "notices": { "length": parts[0].len(), "sha256": sha256_hex(&parts[0]) },
        "lists": list_entries,
        "examples": example_entries,
    });
    if let Some(tamper) = build.tamper {
        tamper(&mut contents, &mut parts);
    }
    let mut unpacked = format!("{}\n{}\n", build.first_line, contents).into_bytes();
    for part in &parts {
        unpacked.extend_from_slice(part);
    }
    if build.pack {
        gzip(&unpacked)
    } else {
        unpacked
    }
}

/// The good file of the example.
pub fn good() -> Vec<u8> {
    build(Build::default())
}

/// A copy of the lists in which the first one has more text.
pub fn lists_with_easylist(text: String) -> Vec<ListSpec> {
    let mut lists = lists();
    lists[0].text = text;
    lists
}
