// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The bookmarks in the profile (rule BK9 of `docs/design/ux/bookmarks.md`): one readable file in
//! the folder that `--profile` names. A change is written when it is made, to a file beside it
//! that is then put in its place, so that a crash leaves the old file or the new one.
//!
//! A file that cannot be read is left exactly as it is, nothing is written to it in that run, and
//! the page says so, as the settings do (`settings/store.rs`).

use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Map, Value, json};

use super::model::{Bookmarks, Folder, Item, Link};

/// The name of the file in the profile.
pub const FILE: &str = "bookmarks.json";

/// The version of the form of the file. A file with another number is not read.
const FORM: u64 = 1;

/// A profile folder.
#[derive(Clone, Debug)]
pub struct Store {
    directory: PathBuf,
}

/// What opening the bookmarks of a profile found.
#[derive(Clone, Debug, Default)]
pub struct Opened {
    pub bookmarks: Bookmarks,
    /// The file is there and could not be read. Nothing is written to it in this run.
    pub unreadable: Option<String>,
}

impl Store {
    pub fn new(directory: impl Into<PathBuf>) -> Store {
        Store {
            directory: directory.into(),
        }
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    fn file(&self) -> PathBuf {
        self.directory.join(FILE)
    }

    /// Reads the bookmarks. No file is no bookmarks.
    pub fn open(&self) -> Opened {
        let text = match std::fs::read_to_string(self.file()) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Opened::default(),
            Err(error) => {
                return Opened {
                    bookmarks: Bookmarks::default(),
                    unreadable: Some(error.to_string()),
                };
            },
        };
        match parse(&text) {
            Ok(bookmarks) => Opened {
                bookmarks,
                unreadable: None,
            },
            Err(why) => Opened {
                bookmarks: Bookmarks::default(),
                unreadable: Some(why),
            },
        }
    }

    /// Writes the bookmarks.
    pub fn write(&self, bookmarks: &Bookmarks) -> io::Result<()> {
        std::fs::create_dir_all(&self.directory)?;
        let temporary = self.directory.join(format!("{FILE}.new"));
        std::fs::write(&temporary, text_of(bookmarks))?;
        std::fs::rename(&temporary, self.file())
    }
}

fn value_of(item: &Item) -> Value {
    match item {
        Item::Link(link) => json!({
            "type": "link",
            "title": link.title,
            "url": link.url,
            "added": link.added,
        }),
        Item::Folder(folder) => {
            let mut value = json!({
                "type": "folder",
                "name": folder.name,
                "added": folder.added,
                "items": folder.items.iter().map(value_of).collect::<Vec<_>>(),
            });
            if folder.bar {
                value["bar"] = Value::Bool(true);
            }
            value
        },
    }
}

/// The text of the file.
pub fn text_of(bookmarks: &Bookmarks) -> String {
    let value = json!({
        "form": FORM,
        "items": bookmarks.items.iter().map(value_of).collect::<Vec<_>>(),
    });
    let mut text = serde_json::to_string_pretty(&value).expect("bookmarks are plain data");
    text.push('\n');
    text
}

fn text_field<'a>(object: &'a Map<String, Value>, key: &str) -> Result<&'a str, String> {
    object
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("an item has no {key:?} that is text"))
}

fn items_of(value: Option<&Value>, depth: usize) -> Result<Vec<Item>, String> {
    if depth > 64 {
        return Err("folders are nested too deep".to_owned());
    }
    let Some(value) = value else {
        return Ok(Vec::new());
    };
    let list = value
        .as_array()
        .ok_or_else(|| "\"items\" is not a list".to_owned())?;
    list.iter()
        .map(|entry| {
            let object = entry
                .as_object()
                .ok_or_else(|| "an item is not an object".to_owned())?;
            let added = object.get("added").and_then(Value::as_u64).unwrap_or(0);
            match text_field(object, "type")? {
                "link" => Ok(Item::Link(Link {
                    title: text_field(object, "title")?.to_owned(),
                    url: text_field(object, "url")?.to_owned(),
                    added,
                })),
                "folder" => Ok(Item::Folder(Folder {
                    name: text_field(object, "name")?.to_owned(),
                    // One folder, at the top. The mark anywhere else says nothing.
                    bar: depth == 0 && object.get("bar").and_then(Value::as_bool) == Some(true),
                    added,
                    items: items_of(object.get("items"), depth + 1)?,
                })),
                other => Err(format!("an item has the type {other:?}")),
            }
        })
        .collect()
}

/// Reads the text of the file.
pub fn parse(text: &str) -> Result<Bookmarks, String> {
    let value: Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
    let form = value.get("form").and_then(Value::as_u64);
    if form != Some(FORM) {
        return Err(format!(
            "the file has form {}, not {FORM}",
            form.map_or("none".to_owned(), |form| form.to_string())
        ));
    }
    let mut items = items_of(value.get("items"), 0)?;
    let mut bars = 0;
    for item in &mut items {
        if let Item::Folder(folder) = item &&
            folder.bar
        {
            bars += 1;
            folder.bar = bars == 1;
        }
    }
    Ok(Bookmarks { items })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Bookmarks {
        let mut bookmarks = Bookmarks::default();
        bookmarks.add_link(
            &[],
            "A \"quoted\" name \u{e9}",
            "https://example.org/?a=1&b=2",
            5,
        );
        let folder = bookmarks.add_folder(&[], "Folder", 6).unwrap();
        bookmarks.add_link(&folder, "Inside", "http://127.0.0.1:8000/", 7);
        bookmarks
    }

    #[test]
    fn what_is_written_is_read_back() {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::new(folder.path());
        assert!(store.open().bookmarks.is_empty());
        store.write(&sample()).unwrap();
        let opened = store.open();
        assert_eq!(opened.unreadable, None);
        assert_eq!(opened.bookmarks, sample());
        // No half-written file is left beside it.
        assert!(!folder.path().join("bookmarks.json.new").exists());
    }

    #[test]
    fn a_file_that_cannot_be_read_is_reported_and_left_alone() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join(FILE), "{ not json").unwrap();
        let opened = Store::new(folder.path()).open();
        assert!(opened.bookmarks.is_empty());
        assert!(opened.unreadable.is_some());
        assert_eq!(
            std::fs::read_to_string(folder.path().join(FILE)).unwrap(),
            "{ not json"
        );
    }

    #[test]
    fn a_file_of_another_form_or_with_a_bad_item_is_not_read() {
        let why = parse("{\"form\": 2, \"items\": []}").unwrap_err();
        assert!(why.contains("form 2"), "{why}");
        assert!(parse("{\"items\": []}").unwrap_err().contains("form none"));
        let why = parse("{\"form\": 1, \"items\": [{\"type\": \"star\"}]}").unwrap_err();
        assert!(why.contains("star"), "{why}");
        let why =
            parse("{\"form\": 1, \"items\": [{\"type\": \"link\", \"title\": 3}]}").unwrap_err();
        assert!(why.contains("title"), "{why}");
    }

    #[test]
    fn the_folder_of_the_bar_is_read_back_and_only_one_at_the_top_is_it() {
        let mut bookmarks = sample();
        let bar = bookmarks.ensure_bar("Bookmarks bar", 8);
        bookmarks.add_link(&bar, "On the bar", "https://example.com/", 9);
        assert_eq!(parse(&text_of(&bookmarks)), Ok(bookmarks));
        let folder = |inner: &str| {
            format!(
                "{{\"type\": \"folder\", \"name\": \"a\", \"bar\": true, \"items\": [{inner}]}}"
            )
        };
        let text = format!(
            "{{\"form\": 1, \"items\": [{}, {}]}}",
            folder(&folder("")),
            folder("")
        );
        let read = parse(&text).unwrap();
        assert_eq!(read.bar(), Some(0));
        let marks: Vec<bool> = read
            .walk()
            .into_iter()
            .filter_map(|(_, _, item)| match item {
                Item::Folder(folder) => Some(folder.bar),
                Item::Link(_) => None,
            })
            .collect();
        assert_eq!(marks, [true, false, false]);
    }

    #[test]
    fn the_file_is_readable_by_a_person() {
        let text = text_of(&sample());
        assert!(text.contains("\"type\": \"link\""), "{text}");
        assert!(text.contains("\"type\": \"folder\""), "{text}");
        assert!(text.ends_with("}\n"));
    }
}
