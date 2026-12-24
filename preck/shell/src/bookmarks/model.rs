// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What is kept: bookmarks and folders, in the order the person has them (rules BK2, BK5 to BK8
//! of `docs/design/ux/bookmarks.md`). Plain data: no window, no file, no clock (the time of
//! adding is given by whoever adds).

use url::Url;

/// Where an item is: the number of each step down from the top, counted from 0. The empty path
/// is the top itself.
pub type Path = Vec<usize>;

/// A kept page.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Link {
    pub title: String,
    pub url: String,
    /// When it was kept, in seconds since 1 January 1970. 0 when not known.
    pub added: u64,
}

/// A folder and what is in it.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Folder {
    pub name: String,
    /// Whether this is the folder of the part "Bookmarks bar" of the page. Only a folder at the
    /// top is, and at most one. It is made when something is first put there.
    pub bar: bool,
    pub added: u64,
    pub items: Vec<Item>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Item {
    Link(Link),
    Folder(Folder),
}

impl Item {
    pub fn name(&self) -> &str {
        match self {
            Item::Link(link) => &link.title,
            Item::Folder(folder) => &folder.name,
        }
    }

    /// How many pages are in this item (a page is one; a folder counts those inside it, at every
    /// depth).
    pub fn links(&self) -> usize {
        match self {
            Item::Link(_) => 1,
            Item::Folder(folder) => folder.items.iter().map(Item::links).sum(),
        }
    }
}

/// Everything that is kept.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Bookmarks {
    pub items: Vec<Item>,
}

/// A page that is found by searching: where it is, and the folders it is in.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Found {
    pub path: Path,
    /// The names of the folders it is in, outermost first.
    pub folders: Vec<String>,
}

/// Where a kept item stood, so that it can be put back (rule BK7).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Removed {
    pub item: Item,
    pub parent: Path,
    pub index: usize,
}

/// Whether an address is of a kind that is kept (rule BK4): a page of the web or a file.
pub fn can_keep(address: &str) -> bool {
    Url::parse(address.trim()).is_ok_and(|url| {
        matches!(url.scheme(), "http" | "https" | "file") &&
            (url.scheme() == "file" || url.host_str().is_some_and(|host| !host.is_empty()))
    })
}

/// The address with its fragment taken off: two addresses that differ only there are one page.
pub fn same_page_key(address: &str) -> String {
    match Url::parse(address.trim()) {
        Ok(mut url) => {
            url.set_fragment(None);
            url.to_string()
        },
        Err(_) => address.trim().to_owned(),
    }
}

/// The name a kept page gets: its title, or its address when it has none or only blanks.
pub fn name_for(title: Option<&str>, address: &str) -> String {
    match title.map(str::trim) {
        Some(title) if !title.is_empty() => title.to_owned(),
        _ => address.trim().to_owned(),
    }
}

impl Bookmarks {
    fn list(&self, parent: &[usize]) -> Option<&Vec<Item>> {
        let mut list = &self.items;
        for step in parent {
            match list.get(*step)? {
                Item::Folder(folder) => list = &folder.items,
                Item::Link(_) => return None,
            }
        }
        Some(list)
    }

    fn list_mut(&mut self, parent: &[usize]) -> Option<&mut Vec<Item>> {
        let mut list = &mut self.items;
        for step in parent {
            match list.get_mut(*step)? {
                Item::Folder(folder) => list = &mut folder.items,
                Item::Link(_) => return None,
            }
        }
        Some(list)
    }

    pub fn get(&self, path: &[usize]) -> Option<&Item> {
        let (last, parent) = path.split_last()?;
        self.list(parent)?.get(*last)
    }

    pub fn get_mut(&mut self, path: &[usize]) -> Option<&mut Item> {
        let (last, parent) = path.split_last()?;
        self.list_mut(parent)?.get_mut(*last)
    }

    /// Whether there is nothing kept. The folder of the bar with nothing in it is nothing.
    pub fn is_empty(&self) -> bool {
        self.items
            .iter()
            .all(|item| matches!(item, Item::Folder(folder) if folder.bar && folder.items.is_empty()))
    }

    /// Where the folder of the bookmarks bar is at the top, if it was made.
    pub fn bar(&self) -> Option<usize> {
        self.items
            .iter()
            .position(|item| matches!(item, Item::Folder(folder) if folder.bar))
    }

    /// The folder of the bookmarks bar, made at the end of the top if there is none, so that no
    /// other item changes its place.
    pub fn ensure_bar(&mut self, name: &str, added: u64) -> Path {
        let at = self.bar().unwrap_or_else(|| {
            self.items.push(Item::Folder(Folder {
                name: name.to_owned(),
                bar: true,
                added,
                items: Vec::new(),
            }));
            self.items.len() - 1
        });
        vec![at]
    }

    /// How many pages are kept.
    pub fn count(&self) -> usize {
        self.items.iter().map(Item::links).sum()
    }

    /// Keeps a page at the end of a folder (the top when `parent` is empty). Returns where it
    /// is, or `None` if `parent` is not a folder.
    pub fn add_link(
        &mut self,
        parent: &[usize],
        title: &str,
        url: &str,
        added: u64,
    ) -> Option<Path> {
        let list = self.list_mut(parent)?;
        list.push(Item::Link(Link {
            title: title.to_owned(),
            url: url.trim().to_owned(),
            added,
        }));
        let mut path = parent.to_vec();
        path.push(list.len() - 1);
        Some(path)
    }

    /// Makes a folder at the end of a folder.
    pub fn add_folder(&mut self, parent: &[usize], name: &str, added: u64) -> Option<Path> {
        let list = self.list_mut(parent)?;
        list.push(Item::Folder(Folder {
            name: name.to_owned(),
            bar: false,
            added,
            items: Vec::new(),
        }));
        let mut path = parent.to_vec();
        path.push(list.len() - 1);
        Some(path)
    }

    /// The first kept page that is this page (its fragment does not count).
    pub fn find_page(&self, address: &str) -> Option<Path> {
        let key = same_page_key(address);
        self.walk()
            .into_iter()
            .find(
                |(_, _, item)| matches!(item, Item::Link(link) if same_page_key(&link.url) == key),
            )
            .map(|(path, _, _)| path)
    }

    /// Takes an item away, with where it stood.
    pub fn remove(&mut self, path: &[usize]) -> Option<Removed> {
        let (last, parent) = path.split_last()?;
        let list = self.list_mut(parent)?;
        if *last >= list.len() {
            return None;
        }
        Some(Removed {
            item: list.remove(*last),
            parent: parent.to_vec(),
            index: *last,
        })
    }

    /// Puts back what `remove` took away. Returns where it is now.
    pub fn restore(&mut self, removed: Removed) -> Path {
        // The place may have gone (its folder was deleted since): then the item goes to the top.
        let (parent, wanted) = if self.list(&removed.parent).is_some() {
            (removed.parent, removed.index)
        } else {
            (Vec::new(), usize::MAX)
        };
        let list = self.list_mut(&parent).expect("a list that was just found");
        let index = wanted.min(list.len());
        list.insert(index, removed.item);
        let mut path = parent;
        path.push(index);
        path
    }

    /// Every item in the order of reading, with how deep it is (0 at the top).
    pub fn walk(&self) -> Vec<(Path, usize, &Item)> {
        fn go<'a>(items: &'a [Item], path: &mut Path, out: &mut Vec<(Path, usize, &'a Item)>) {
            for (index, item) in items.iter().enumerate() {
                path.push(index);
                out.push((path.clone(), path.len() - 1, item));
                if let Item::Folder(folder) = item {
                    go(&folder.items, path, out);
                }
                path.pop();
            }
        }
        let mut out = Vec::new();
        go(&self.items, &mut Vec::new(), &mut out);
        out
    }

    /// Every folder, with the names of the folders it is in and its own: the places a page can
    /// be put in (the top is the empty path, and is not listed).
    pub fn folders(&self) -> Vec<(Path, Vec<String>)> {
        let mut names: Vec<String> = Vec::new();
        let mut out = Vec::new();
        for (path, depth, item) in self.walk() {
            names.truncate(depth);
            if let Item::Folder(folder) = item {
                names.push(folder.name.clone());
                out.push((path, names.clone()));
            }
        }
        out
    }

    /// The names of the folders a path is in, outermost first.
    pub fn folder_names(&self, path: &[usize]) -> Vec<String> {
        self.names_to(path, 1..path.len())
    }

    /// The names of the folders on the way to a folder, and its own.
    pub fn folder_path_names(&self, folder: &[usize]) -> Vec<String> {
        self.names_to(folder, 1..=folder.len())
    }

    fn names_to(&self, path: &[usize], ends: impl Iterator<Item = usize>) -> Vec<String> {
        let mut names = Vec::new();
        for end in ends {
            if let Some(Item::Folder(folder)) = self.get(&path[..end]) {
                names.push(folder.name.clone());
            }
        }
        names
    }

    /// Moves an item into a folder (the top for the empty path), to its end. A folder cannot go
    /// into itself or into a folder inside it. Returns where it is now.
    pub fn move_to(&mut self, path: &[usize], parent: &[usize]) -> Option<Path> {
        if parent.starts_with(path) && !path.is_empty() {
            return None;
        }
        // Where the folder will stand once the item has gone from before it.
        let mut parent = parent.to_vec();
        let (last, from) = path.split_last()?;
        if parent.len() > from.len() && parent.starts_with(from) && parent[from.len()] > *last {
            parent[from.len()] -= 1;
        }
        let removed = self.remove(path)?;
        let list = self.list_mut(&parent)?;
        list.push(removed.item);
        parent.push(list.len() - 1);
        Some(parent)
    }

    /// The pages whose name or address has every one of the words, in any case (rule BK8), in
    /// the order of reading.
    pub fn search(&self, text: &str) -> Vec<Found> {
        let words = words_of(text);
        if words.is_empty() {
            return Vec::new();
        }
        self.walk()
            .into_iter()
            .filter_map(|(path, _, item)| match item {
                Item::Link(link) if matches_all(&words, &link.title, &link.url) => Some(Found {
                    folders: self.folder_names(&path),
                    path,
                }),
                _ => None,
            })
            .collect()
    }
}

/// The words of what was typed: split at blanks, in lower case.
pub fn words_of(text: &str) -> Vec<String> {
    text.split_whitespace().map(str::to_lowercase).collect()
}

/// Whether every word is found in the name or in the address (rules BK8 and G4).
pub fn matches_all(words: &[String], title: &str, address: &str) -> bool {
    let title = title.to_lowercase();
    let address = address.to_lowercase();
    words
        .iter()
        .all(|word| title.contains(word.as_str()) || address.contains(word.as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_with_nothing_in_it_is_nothing_kept() {
        let mut bookmarks = Bookmarks::default();
        let bar = bookmarks.ensure_bar("Bookmarks bar", 1);
        assert!(bookmarks.is_empty());
        assert_eq!(bookmarks.ensure_bar("Bookmarks bar", 2), bar);
        assert_eq!(bookmarks.items.len(), 1);
        bookmarks.add_link(&bar, "A", "https://a.test/", 3);
        assert!(!bookmarks.is_empty());
    }

    fn sample() -> Bookmarks {
        let mut bookmarks = Bookmarks::default();
        bookmarks.add_link(&[], "The Rust Book", "https://doc.rust-lang.org/book/", 10);
        let folder = bookmarks.add_folder(&[], "Reading", 11).unwrap();
        bookmarks.add_link(
            &folder,
            "Rust by Example",
            "https://doc.rust-lang.org/rust-by-example/",
            12,
        );
        let inner = bookmarks.add_folder(&folder, "Later", 13).unwrap();
        bookmarks.add_link(&inner, "Example Domain", "https://example.org/", 14);
        bookmarks
    }

    #[test]
    fn items_are_found_by_their_place_and_counted() {
        let bookmarks = sample();
        assert_eq!(bookmarks.count(), 3);
        assert_eq!(
            bookmarks.get(&[1, 1, 0]).map(Item::name),
            Some("Example Domain")
        );
        assert_eq!(bookmarks.get(&[0, 0]), None);
        assert_eq!(bookmarks.get(&[]), None);
        assert_eq!(bookmarks.items[1].links(), 2);
    }

    #[test]
    fn a_page_is_found_by_its_address_without_the_fragment() {
        let bookmarks = sample();
        assert_eq!(
            bookmarks.find_page("https://doc.rust-lang.org/book/#intro"),
            Some(vec![0])
        );
        assert_eq!(bookmarks.find_page("https://example.net/"), None);
    }

    #[test]
    fn only_pages_of_the_web_and_files_are_kept() {
        assert!(can_keep("https://example.org/"));
        assert!(can_keep("http://127.0.0.1:8000/a"));
        assert!(can_keep("file:///tmp/a.html"));
        for no in [
            "about:blank",
            "about:settings",
            "javascript:alert(1)",
            "data:text/html,hi",
            "mailto:a@example.org",
            "example.org",
            "",
        ] {
            assert!(!can_keep(no), "{no:?}");
        }
    }

    #[test]
    fn the_name_is_the_title_or_else_the_address() {
        assert_eq!(name_for(Some(" A title "), "https://a.test/"), "A title");
        assert_eq!(name_for(Some("   "), "https://a.test/"), "https://a.test/");
        assert_eq!(name_for(None, "https://a.test/"), "https://a.test/");
    }

    #[test]
    fn a_removed_item_goes_back_where_it_stood() {
        let mut bookmarks = sample();
        let removed = bookmarks.remove(&[1, 0]).unwrap();
        assert_eq!(bookmarks.count(), 2);
        let path = bookmarks.restore(removed);
        assert_eq!(path, vec![1, 0]);
        assert_eq!(bookmarks, sample());
    }

    #[test]
    fn an_item_whose_folder_has_gone_goes_back_to_the_top() {
        let mut bookmarks = sample();
        let removed = bookmarks.remove(&[1, 1, 0]).unwrap();
        bookmarks.remove(&[1, 1]);
        let path = bookmarks.restore(removed);
        assert_eq!(path, vec![bookmarks.items.len() - 1]);
        assert_eq!(bookmarks.get(&path).map(Item::name), Some("Example Domain"));
    }

    #[test]
    fn an_item_moves_to_the_end_of_another_folder_and_a_folder_not_into_itself() {
        let mut bookmarks = sample();
        // The first page goes into "Later", which is at [1, 1] and does not move because of it.
        let now = bookmarks.move_to(&[0], &[1, 1]).unwrap();
        assert_eq!(bookmarks.get(&now).map(Item::name), Some("The Rust Book"));
        assert_eq!(bookmarks.items.len(), 1);
        assert_eq!(now, vec![0, 1, 1]);
        // A folder into itself, and into one inside it, is refused.
        assert_eq!(bookmarks.move_to(&[0], &[0]), None);
        assert_eq!(bookmarks.move_to(&[0], &[0, 1]), None);
        // Out to the top.
        let out = bookmarks.move_to(&[0, 1, 1], &[]).unwrap();
        assert_eq!(out, vec![1]);
    }

    #[test]
    fn search_needs_every_word_in_the_name_or_the_address_in_any_case() {
        let bookmarks = sample();
        let names = |text: &str| -> Vec<String> {
            bookmarks
                .search(text)
                .iter()
                .map(|found| bookmarks.get(&found.path).unwrap().name().to_owned())
                .collect()
        };
        assert_eq!(names("RUST"), ["The Rust Book", "Rust by Example"]);
        assert_eq!(names("rust example"), ["Rust by Example"]);
        // One word in the name and one in the address.
        assert_eq!(names("domain example.org"), ["Example Domain"]);
        assert!(names("nothing like it").is_empty());
        assert!(names("   ").is_empty());
        let found = bookmarks.search("domain");
        assert_eq!(found[0].folders, ["Reading", "Later"]);
    }

    #[test]
    fn the_folders_are_listed_with_the_names_they_are_in() {
        let folders = sample().folders();
        assert_eq!(
            folders,
            [
                (vec![1], vec!["Reading".to_owned()]),
                (vec![1, 1], vec!["Reading".to_owned(), "Later".to_owned()]),
            ]
        );
    }
}
