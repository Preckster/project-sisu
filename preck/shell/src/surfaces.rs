// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What hangs in the window and can come and go: the menus, the panels, the suggestions, the find
//! bar and the sidebar (`docs/design/ux/motion.md`).
//!
//! The window's state and the accessibility tree have a thing closed at once. What is kept here
//! is only its picture, for the short time that it takes to go. Plain data with no window in it,
//! so that its tests need neither Iced nor the engine.

use crate::access::State;
use crate::download_page::Screen as Downloads;
use crate::find::Facts as FindFacts;
use crate::menu::Menu;
use crate::notification::Shown as Notification;
use crate::panel::Panel;
use crate::permission::Question;
use crate::sidebar::Sidebar;
use crate::suggest::Panel as Suggestions;
use crate::tab::TabId;
use crate::tab_menu::TabMenu;

/// One thing that can come and go, as it was drawn.
#[derive(Clone, Debug, PartialEq)]
pub enum Surface {
    Menu(Menu),
    TabMenu(TabMenu),
    Panel(Panel),
    Suggestions(Suggestions),
    Question(Question),
    Downloads(Downloads),
    Find(FindFacts),
    Sidebar(Sidebar),
    Notification(Notification),
}

impl Surface {
    /// Which of them it is: a number for each kind.
    pub fn kind(&self) -> u64 {
        match self {
            Surface::Menu(_) => 1,
            Surface::TabMenu(_) => 2,
            Surface::Panel(_) => 3,
            Surface::Suggestions(_) => 4,
            Surface::Question(_) => 5,
            Surface::Downloads(_) => 6,
            Surface::Find(_) => FIND,
            Surface::Sidebar(_) => SIDEBAR,
            Surface::Notification(_) => 9,
        }
    }
}

/// The number of the find bar and that of the sidebar (see [`Surface::kind`]).
pub const FIND: u64 = 7;
pub const SIDEBAR: u64 = 8;

/// What is up in the window now, of the things that come and go.
pub fn up(state: &State, suggestions: Option<&Suggestions>) -> Vec<Surface> {
    let mut up = Vec::new();
    up.extend(state.menu.clone().map(Surface::Menu));
    up.extend(state.tab_menu.clone().map(Surface::TabMenu));
    up.extend(state.panel.clone().map(Surface::Panel));
    up.extend(suggestions.cloned().map(Surface::Suggestions));
    up.extend(state.question.clone().map(Surface::Question));
    up.extend(
        state
            .downloads
            .as_ref()
            .and_then(|bar| bar.panel.clone())
            .map(Surface::Downloads),
    );
    up.extend(state.find.clone().map(Surface::Find));
    up.extend(state.side.clone().map(Surface::Sidebar));
    up.extend(state.notification.clone().map(Surface::Notification));
    up
}

/// One that has been closed and is still to be seen going.
#[derive(Clone, Debug, PartialEq)]
pub struct Gone {
    /// A number of its own.
    pub serial: u64,
    pub surface: Surface,
}

/// What the window knows of the things that come and go.
#[derive(Debug, Default)]
pub struct Surfaces {
    up: Vec<Surface>,
    gone: Vec<Gone>,
    serial: u64,
    /// The tab that was shown.
    tab: Option<TabId>,
    /// Every tab that has been shown: one of these that is shown again is as it was left.
    seen: Vec<TabId>,
    /// The kinds that are up and slide in: the find bar and the sidebar, which also appear
    /// when a person only goes to a tab that has them, and then are just there.
    slid: Vec<u64>,
}

impl Surfaces {
    /// Takes note of what is up after a message, on the tab `tab`. With no `motion` nothing is
    /// kept to be seen going.
    pub fn note(&mut self, now: Vec<Surface>, tab: TabId, motion: bool) {
        // Another tab than before, that the person has been on: its things are just there, and
        // those of the tab that was left are just gone.
        let back = self.tab != Some(tab) && self.seen.contains(&tab);
        let first = self.tab.is_none();
        let same = self.tab == Some(tab);
        for kind in [FIND, SIDEBAR] {
            let was = self.up.iter().find(|surface| surface.kind() == kind);
            let is = now.iter().find(|surface| surface.kind() == kind);
            match (was, is) {
                (None, Some(_)) if !back && !first => self.slid.push(kind),
                // The same bar on the same tab, also with other words on it, goes on sliding.
                (Some(_), Some(_)) if same => {},
                _ => self.slid.retain(|slid| *slid != kind),
            }
        }
        if same && motion {
            for surface in &self.up {
                if now.iter().all(|other| other.kind() != surface.kind()) {
                    self.serial += 1;
                    self.gone.push(Gone {
                        serial: self.serial,
                        surface: surface.clone(),
                    });
                }
            }
        } else {
            self.gone.clear();
        }
        // What is up again does not also go.
        self.gone
            .retain(|gone| now.iter().all(|other| other.kind() != gone.surface.kind()));
        if !self.seen.contains(&tab) {
            self.seen.push(tab);
        }
        self.tab = Some(tab);
        self.up = now;
    }

    /// What is still to be seen going, the oldest first.
    pub fn gone(&self) -> &[Gone] {
        &self.gone
    }

    /// The one with this number has gone.
    pub fn done(&mut self, serial: u64) {
        self.gone.retain(|gone| gone.serial != serial);
    }

    /// Whether the thing of this kind slides in ([`FIND`], [`SIDEBAR`]).
    pub fn slides(&self, kind: u64) -> bool {
        self.slid.contains(&kind)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(words: &str) -> Surface {
        Surface::Find(FindFacts {
            query: words.to_owned(),
            ..FindFacts::default()
        })
    }

    fn kinds(surfaces: &Surfaces) -> Vec<u64> {
        surfaces
            .gone()
            .iter()
            .map(|gone| gone.surface.kind())
            .collect()
    }

    #[test]
    fn what_is_closed_is_kept_until_it_has_gone() {
        let mut surfaces = Surfaces::default();
        surfaces.note(Vec::new(), 1, true);
        surfaces.note(vec![find("a")], 1, true);
        assert!(surfaces.slides(FIND));
        assert!(surfaces.gone().is_empty());
        // More words on it: it goes on sliding, and nothing goes.
        surfaces.note(vec![find("ab")], 1, true);
        assert!(surfaces.slides(FIND));
        assert!(surfaces.gone().is_empty());
        surfaces.note(Vec::new(), 1, true);
        assert_eq!(
            surfaces.gone(),
            [Gone {
                serial: 1,
                surface: find("ab")
            }]
        );
        assert!(!surfaces.slides(FIND));
        surfaces.done(1);
        assert!(surfaces.gone().is_empty());
    }

    #[test]
    fn what_is_opened_again_does_not_also_go() {
        let mut surfaces = Surfaces::default();
        surfaces.note(vec![find("a")], 1, true);
        surfaces.note(Vec::new(), 1, true);
        surfaces.note(vec![find("a")], 1, true);
        assert!(surfaces.gone().is_empty());
        assert!(surfaces.slides(FIND));
    }

    #[test]
    fn going_to_another_tab_moves_nothing() {
        let mut surfaces = Surfaces::default();
        // What is there at the start is just there.
        surfaces.note(vec![find("a")], 1, true);
        assert!(!surfaces.slides(FIND));
        // A new tab: nothing of the old one is seen going.
        surfaces.note(Vec::new(), 2, true);
        assert!(surfaces.gone().is_empty());
        // Back: the bar of that tab is just there.
        surfaces.note(vec![find("a")], 1, true);
        assert!(!surfaces.slides(FIND));
        assert!(surfaces.gone().is_empty());
    }

    #[test]
    fn a_new_tab_with_a_sidebar_has_it_slide_in() {
        let side = || {
            Surface::Sidebar(Sidebar {
                current: crate::sidebar::Current::History,
                bookmarks: 0,
                downloads: 0,
                version: String::new(),
            })
        };
        let mut surfaces = Surfaces::default();
        surfaces.note(Vec::new(), 1, true);
        surfaces.note(vec![side()], 2, true);
        assert!(surfaces.slides(SIDEBAR));
    }

    #[test]
    fn with_less_motion_nothing_is_kept_to_go() {
        let mut surfaces = Surfaces::default();
        surfaces.note(vec![find("a")], 1, false);
        surfaces.note(Vec::new(), 1, false);
        assert_eq!(kinds(&surfaces), Vec::<u64>::new());
    }
}
