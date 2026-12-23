// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The sidebar that Bookmarks, History, Downloads and Settings share (issue #548): "Library"
//! over "Settings", so that each of the four pages is one press from the others. It is part of
//! the page and not a panel of the window.
//!
//! This module says what is in it; `sidebar_view.rs` draws it, and the window's tree is made
//! from the same [`Sidebar`]. On the page of settings the categories are the page's own (one
//! stop, moved in with Up and Down, rule EO3), so the sidebar there holds only the Library.

use crate::icons::Icon;
use crate::look;
use crate::settings::tree::Cat;
use crate::strings::sidebar as words;

/// Whether the window is too narrow for the sidebar to stand beside the page.
pub fn is_narrow(width: f32) -> bool {
    width < look::SIDE_NARROW_BELOW
}

/// Where something of one of the four pages stands, as far as scrolling is concerned.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Stands {
    /// In the column of the wide sidebar.
    Column,
    /// In the part of a wide page that stays where it is, over the part that scrolls.
    Above,
    /// In the part of the page that scrolls.
    Main,
}

/// A part that scrolls.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Scrolls {
    /// The column of the wide sidebar.
    Column,
    /// The page.
    Page,
}

/// What moves a thing that stands there. In a narrow window the rows of the sidebar, the top of
/// the page and the rest of it scroll as one, so that a low window is not filled by what stands
/// still.
pub fn scrolled_by(stands: Stands, narrow: bool) -> Option<Scrolls> {
    match stands {
        _ if narrow => Some(Scrolls::Page),
        Stands::Column => Some(Scrolls::Column),
        Stands::Main => Some(Scrolls::Page),
        Stands::Above => None,
    }
}

/// One entry of the sidebar.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Entry {
    Bookmarks,
    History,
    Downloads,
    /// A category of Settings.
    Category(Cat),
}

/// The three lists of the Library, in their order.
pub const LIBRARY: [Entry; 3] = [Entry::Bookmarks, Entry::History, Entry::Downloads];

impl Entry {
    pub fn name(self) -> &'static str {
        match self {
            Entry::Bookmarks => words::BOOKMARKS,
            Entry::History => words::HISTORY,
            Entry::Downloads => words::DOWNLOADS,
            Entry::Category(cat) => cat.name(),
        }
    }

    pub fn icon(self) -> Icon {
        match self {
            Entry::Bookmarks => Icon::Bookmarks,
            Entry::History => Icon::History,
            Entry::Downloads => Icon::Downloads,
            Entry::Category(cat) => match cat {
                Cat::General => Icon::General,
                Cat::Privacy => Icon::Blocking,
                Cat::Search => Icon::Search,
                Cat::Appearance => Icon::Appearance,
                Cat::Keyboard => Icon::Keyboard,
                Cat::Accessibility => Icon::Accessibility,
                Cat::About => Icon::About,
            },
        }
    }

    /// The entry's number among all of them, which its node in the window's tree is made from.
    pub fn number(self) -> usize {
        match self {
            Entry::Bookmarks => 0,
            Entry::History => 1,
            Entry::Downloads => 2,
            Entry::Category(cat) => {
                LIBRARY.len() +
                    Cat::ALL
                        .iter()
                        .position(|other| *other == cat)
                        .unwrap_or_default()
            },
        }
    }

    pub fn from_number(number: usize) -> Option<Entry> {
        LIBRARY
            .into_iter()
            .chain(Cat::ALL.into_iter().map(Entry::Category))
            .nth(number)
    }
}

/// Which of the four pages the sidebar stands on.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Current {
    Bookmarks,
    History,
    Downloads,
    Settings,
}

/// What the sidebar shows.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Sidebar {
    pub current: Current,
    /// How many bookmarks and downloads there are.
    pub bookmarks: usize,
    pub downloads: usize,
    /// The version that runs, shown beside "About".
    pub version: String,
}

impl Sidebar {
    /// The entries that the sidebar itself is made of: those that are stops of the window's
    /// keyboard, in their order.
    pub fn entries(&self) -> Vec<Entry> {
        let mut entries = LIBRARY.to_vec();
        if self.current != Current::Settings {
            entries.extend(Cat::ALL.into_iter().map(Entry::Category));
        }
        entries
    }

    /// Whether the entry is the page that is shown. A category is never marked here: on the
    /// page of settings the categories are the page's own, and on the other pages none is shown.
    pub fn is_current(&self, entry: Entry) -> bool {
        matches!(
            (self.current, entry),
            (Current::Bookmarks, Entry::Bookmarks) |
                (Current::History, Entry::History) |
                (Current::Downloads, Entry::Downloads)
        )
    }

    /// The words at the end of the row: how many there are, or the version. Nothing where
    /// there is nothing to count.
    pub fn trailing(&self, entry: Entry) -> Option<String> {
        let count = |count: usize| (count > 0).then(|| count.to_string());
        match entry {
            Entry::Bookmarks => count(self.bookmarks),
            Entry::Downloads => count(self.downloads),
            Entry::Category(Cat::About) if !self.version.is_empty() => Some(self.version.clone()),
            Entry::History | Entry::Category(_) => None,
        }
    }
}

/// The entry that Tab goes to from a page that has stops of its own: the first, when the stop
/// with the keyboard is the page's last, or (`backwards`, Shift+Tab) the last entry, when it is
/// the page's first. `None` from every other stop, where the page's own round goes on.
pub fn entry_from_page<S: PartialEq>(
    sidebar: &Sidebar,
    stops: &[S],
    focus: &S,
    backwards: bool,
) -> Option<Entry> {
    let end = if backwards {
        stops.first()
    } else {
        stops.last()
    };
    if end != Some(focus) {
        return None;
    }
    let entries = sidebar.entries();
    if backwards {
        entries.last().copied()
    } else {
        entries.first().copied()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sidebar(current: Current) -> Sidebar {
        Sidebar {
            current,
            bookmarks: 24,
            downloads: 0,
            version: "1.4.3".to_owned(),
        }
    }

    #[test]
    fn the_library_comes_first_and_every_category_follows_but_on_settings() {
        let all = sidebar(Current::History).entries();
        assert_eq!(all[..3], LIBRARY);
        assert_eq!(all.len(), 10);
        assert_eq!(all[3], Entry::Category(Cat::General));
        assert_eq!(sidebar(Current::Settings).entries(), LIBRARY.to_vec());
    }

    #[test]
    fn the_shown_page_is_marked() {
        let history = sidebar(Current::History);
        assert!(history.is_current(Entry::History));
        assert!(!history.is_current(Entry::Bookmarks));
        assert!(!sidebar(Current::Settings).is_current(Entry::Category(Cat::General)));
    }

    #[test]
    fn counts_and_the_version_stand_at_the_end_of_their_rows() {
        let shown = sidebar(Current::Bookmarks);
        assert_eq!(shown.trailing(Entry::Bookmarks).as_deref(), Some("24"));
        // Nothing to count is nothing shown.
        assert_eq!(shown.trailing(Entry::Downloads), None);
        assert_eq!(shown.trailing(Entry::History), None);
        assert_eq!(
            shown.trailing(Entry::Category(Cat::About)).as_deref(),
            Some("1.4.3")
        );
    }

    #[test]
    fn tab_leaves_a_page_for_the_sidebar_only_at_the_ends_of_its_round() {
        let shown = sidebar(Current::History);
        let stops = [1, 2, 3];
        assert_eq!(
            entry_from_page(&shown, &stops, &3, false),
            Some(Entry::Bookmarks)
        );
        assert_eq!(
            entry_from_page(&shown, &stops, &1, true),
            Some(Entry::Category(Cat::About))
        );
        assert_eq!(entry_from_page(&shown, &stops, &2, false), None);
        assert_eq!(entry_from_page(&shown, &stops, &1, false), None);
        assert_eq!(entry_from_page(&shown, &stops, &3, true), None);
    }

    #[test]
    fn a_narrow_page_scrolls_as_one_and_a_wide_one_in_its_parts() {
        for stands in [Stands::Column, Stands::Above, Stands::Main] {
            assert_eq!(scrolled_by(stands, true), Some(Scrolls::Page));
        }
        assert_eq!(scrolled_by(Stands::Column, false), Some(Scrolls::Column));
        assert_eq!(scrolled_by(Stands::Main, false), Some(Scrolls::Page));
        assert_eq!(scrolled_by(Stands::Above, false), None);
    }

    #[test]
    fn a_number_stands_for_one_entry_and_back() {
        for entry in sidebar(Current::History).entries() {
            assert_eq!(Entry::from_number(entry.number()), Some(entry));
        }
        assert_eq!(Entry::from_number(10), None);
    }

    #[test]
    fn no_two_entries_have_the_same_icon() {
        let entries = sidebar(Current::History).entries();
        for (at, entry) in entries.iter().enumerate() {
            assert!(
                entries[at + 1..]
                    .iter()
                    .all(|other| other.icon() != entry.icon()),
                "{entry:?}"
            );
        }
    }

    #[test]
    fn the_sidebar_stands_above_the_page_only_in_a_narrow_window() {
        assert!(is_narrow(600.0));
        assert!(!is_narrow(1000.0));
    }
}
