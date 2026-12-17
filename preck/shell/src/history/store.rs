// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The history in the profile (rule HI2 of `docs/design/ux/history.md`): one readable file in
//! the folder that `--profile` names, written to a file beside it that is then put in its place,
//! so that a crash leaves the old file or the new one. A file that cannot be read is left exactly
//! as it is, and nothing is written to it in that run (as `bookmarks/store.rs` does).

use std::io;
use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::model::{Entry, History};

/// The name of the file in the profile.
pub const FILE: &str = "history.json";

/// The version of the form of the file. A file with another number is not read.
const FORM: u64 = 1;

/// A profile folder.
#[derive(Clone, Debug)]
pub struct Store {
    directory: PathBuf,
}

/// What opening the history of a profile found.
#[derive(Clone, Debug, Default)]
pub struct Opened {
    pub history: History,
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

    /// Reads the history. No file is no history.
    pub fn open(&self) -> Opened {
        let text = match std::fs::read_to_string(self.file()) {
            Ok(text) => text,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Opened::default(),
            Err(error) => {
                return Opened {
                    history: History::default(),
                    unreadable: Some(error.to_string()),
                };
            },
        };
        match parse(&text) {
            Ok(history) => Opened {
                history,
                unreadable: None,
            },
            Err(why) => Opened {
                history: History::default(),
                unreadable: Some(why),
            },
        }
    }

    /// Writes the history.
    pub fn write(&self, history: &History) -> io::Result<()> {
        std::fs::create_dir_all(&self.directory)?;
        let temporary = self.directory.join(format!("{FILE}.new"));
        std::fs::write(&temporary, text_of(history))?;
        std::fs::rename(&temporary, self.file())
    }
}

/// The text of the file.
pub fn text_of(history: &History) -> String {
    let pages: Vec<Value> = history
        .entries
        .iter()
        .map(|entry| {
            json!({
                "url": entry.url,
                "title": entry.title,
                "visits": entry.visits,
            })
        })
        .collect();
    let value = json!({ "form": FORM, "pages": pages });
    let mut text = serde_json::to_string_pretty(&value).expect("history is plain data");
    text.push('\n');
    text
}

/// Reads the text of the file.
pub fn parse(text: &str) -> Result<History, String> {
    let value: Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
    let form = value.get("form").and_then(Value::as_u64);
    if form != Some(FORM) {
        return Err(format!(
            "the file has form {}, not {FORM}",
            form.map_or("none".to_owned(), |form| form.to_string())
        ));
    }
    let Some(pages) = value.get("pages") else {
        return Ok(History::default());
    };
    let pages = pages
        .as_array()
        .ok_or_else(|| "\"pages\" is not a list".to_owned())?;
    let mut history = History::default();
    for page in pages {
        let object = page
            .as_object()
            .ok_or_else(|| "a page is not an object".to_owned())?;
        let url = object
            .get("url")
            .and_then(Value::as_str)
            .ok_or_else(|| "a page has no \"url\" that is text".to_owned())?;
        let title = object
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let mut visits: Vec<u64> = object
            .get("visits")
            .and_then(Value::as_array)
            .ok_or_else(|| format!("{url:?} has no \"visits\" that is a list"))?
            .iter()
            .map(|visit| {
                visit
                    .as_u64()
                    .ok_or_else(|| format!("{url:?} has a visit that is not a time"))
            })
            .collect::<Result<_, _>>()?;
        visits.sort_unstable();
        // A page with no visit is not one (rule HI2); a repeat of an address is one page.
        if visits.is_empty() {
            continue;
        }
        let entry = Entry {
            url: url.to_owned(),
            title: title.to_owned(),
            visits,
        };
        history.restore(vec![entry]);
    }
    Ok(history)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> History {
        let mut history = History::default();
        history.visit(
            "https://example.org/?a=1&b=2",
            Some("A \"quoted\" title \u{e9}"),
            1_800_000_000,
        );
        history.visit("https://example.org/?a=1&b=2", None, 1_800_000_050);
        history.visit("http://127.0.0.1:8000/x", None, 1_800_000_060);
        history
    }

    #[test]
    fn what_is_written_is_read_back() {
        let folder = tempfile::tempdir().unwrap();
        let store = Store::new(folder.path());
        assert!(store.open().history.is_empty());
        store.write(&sample()).unwrap();
        let opened = store.open();
        assert_eq!(opened.unreadable, None);
        assert_eq!(opened.history, sample());
        // No half-written file is left beside it.
        assert!(!folder.path().join("history.json.new").exists());
    }

    #[test]
    fn a_file_that_cannot_be_read_is_reported_and_left_alone() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join(FILE), "{ not json").unwrap();
        let opened = Store::new(folder.path()).open();
        assert!(opened.history.is_empty());
        assert!(opened.unreadable.is_some());
        assert_eq!(
            std::fs::read_to_string(folder.path().join(FILE)).unwrap(),
            "{ not json"
        );
    }

    #[test]
    fn a_file_of_another_form_or_with_a_bad_page_is_not_read() {
        let why = parse("{\"form\": 2, \"pages\": []}").unwrap_err();
        assert!(why.contains("form 2"), "{why}");
        assert!(parse("{\"pages\": []}").unwrap_err().contains("form none"));
        let why = parse("{\"form\": 1, \"pages\": [{\"title\": \"x\"}]}").unwrap_err();
        assert!(why.contains("url"), "{why}");
        let why = parse(
            "{\"form\": 1, \"pages\": [{\"url\": \"https://a.test/\", \"visits\": [\"x\"]}]}",
        )
        .unwrap_err();
        assert!(why.contains("not a time"), "{why}");
        assert!(parse("{\"form\": 1, \"pages\": 3}").is_err());
    }

    #[test]
    fn a_page_with_no_visit_is_left_out_and_a_page_listed_twice_is_one() {
        let history = parse(
            "{\"form\": 1, \"pages\": [\
             {\"url\": \"https://a.test/\", \"title\": \"A\", \"visits\": []},\
             {\"url\": \"https://b.test/\", \"title\": \"B\", \"visits\": [9, 3]},\
             {\"url\": \"https://b.test/\", \"title\": \"B\", \"visits\": [5]}]}",
        )
        .unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history.entries[0].visits, [3, 5, 9]);
    }

    #[test]
    fn the_file_is_readable_by_a_person() {
        let text = text_of(&sample());
        assert!(
            text.contains("\"url\": \"https://example.org/?a=1&b=2\""),
            "{text}"
        );
        assert!(text.ends_with("}\n"));
    }
}
