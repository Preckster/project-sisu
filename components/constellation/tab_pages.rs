// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Which pages belong to what a web view shows, for the first process's check of the tab that a
//! request is for (`docs/design/process-broker/717-tab-of-a-request.md`, check 42). The judgement is
//! apart from the constellation so that it can be tested without one.

use servo_base::id::PipelineId;

/// What a page is in its browsing context.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Standing {
    /// The page that the browsing context shows.
    Current,
    /// A page that is still loading, and takes the place of the current one when it is there.
    Pending,
    /// A page in the session history, or one that was closed.
    Past,
}

/// Where a page is in its web view.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Place {
    pub standing: Standing,
    /// The page that it is a frame of. `None` for a page at the top of the web view.
    pub parent: Option<PipelineId>,
}

/// Whether `page` gives its process the web view: the web view shows it, or it is on its way
/// there, at the top of the web view or as a frame of a page that is shown. A frame that is still
/// loading in a page that was left is not on its way: its process decides when a load ends, and
/// could keep the web view for good with one that never does.
pub(crate) fn belongs_to_its_tab(
    page: PipelineId,
    place_of: impl Fn(PipelineId) -> Option<Place>,
) -> bool {
    let Some(place) = place_of(page) else {
        return false;
    };
    place.standing != Standing::Past && a_page_made_in_belongs_to_its_tab(place.parent, place_of)
}

/// Whether a page that is made now gives its process the web view: one at the top does
/// (`parent` is `None`), and a frame does while the page that it is made in, `parent`, is shown,
/// and every page above that one. The first process must know it before the page's process hears
/// of the page, so it is asked before the page has a place of its own.
pub(crate) fn a_page_made_in_belongs_to_its_tab(
    parent: Option<PipelineId>,
    place_of: impl Fn(PipelineId) -> Option<Place>,
) -> bool {
    let mut above = parent;
    while let Some(parent) = above {
        match place_of(parent) {
            Some(place) if place.standing == Standing::Current => above = place.parent,
            _ => return false,
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use servo_base::id::{Index, PipelineNamespaceId};

    use super::Standing::{Current, Past, Pending};
    use super::*;

    fn page(index: u32) -> PipelineId {
        PipelineId {
            namespace_id: PipelineNamespaceId(1),
            index: Index::new(index).expect("an index"),
        }
    }

    /// Whether the last page of `line` belongs to its web view. The first is at the top, and each
    /// of the others is a frame of the one before it.
    fn last_belongs(line: &[Standing]) -> bool {
        let place_of = |asked: PipelineId| {
            let at = (0..line.len()).find(|at| page(*at as u32 + 1) == asked)?;
            Some(Place {
                standing: line[at],
                parent: (at > 0).then(|| page(at as u32)),
            })
        };
        belongs_to_its_tab(page(line.len() as u32), place_of)
    }

    #[test]
    fn check_42_a_page_at_the_top_belongs_to_its_tab_while_shown_or_loading() {
        assert!(last_belongs(&[Current]));
        assert!(last_belongs(&[Pending]));
        assert!(!last_belongs(&[Past]));
    }

    #[test]
    fn check_42_a_frame_belongs_to_its_tab_while_every_page_above_it_is_shown() {
        for frame in [Current, Pending] {
            assert!(last_belongs(&[Current, frame]), "{frame:?}");
            assert!(last_belongs(&[Current, Current, frame]), "{frame:?}");
            // The page that it is in was left, or the one above that.
            assert!(!last_belongs(&[Past, frame]), "{frame:?}");
            assert!(!last_belongs(&[Current, Past, frame]), "{frame:?}");
            assert!(!last_belongs(&[Past, Current, frame]), "{frame:?}");
            // The page that it is in is not there yet. It may never be.
            assert!(!last_belongs(&[Pending, frame]), "{frame:?}");
            assert!(!last_belongs(&[Past, Pending, frame]), "{frame:?}");
        }
        assert!(!last_belongs(&[Current, Past]));
    }

    /// It is asked before the constellation knows the page, so the page has no place yet.
    #[test]
    fn check_42_a_page_that_is_made_belongs_to_its_tab_while_the_page_it_is_in_is_shown() {
        assert!(a_page_made_in_belongs_to_its_tab(None, |_| None));
        for (standing, is_shown) in [(Current, true), (Pending, false), (Past, false)] {
            let place_of = |asked: PipelineId| {
                (asked == page(1)).then_some(Place {
                    standing,
                    parent: None,
                })
            };
            assert_eq!(
                a_page_made_in_belongs_to_its_tab(Some(page(1)), place_of),
                is_shown,
                "{standing:?}"
            );
        }
        // The page that it is made in is gone.
        assert!(!a_page_made_in_belongs_to_its_tab(Some(page(1)), |_| None));
    }

    #[test]
    fn check_42_a_page_that_is_not_known_belongs_to_no_tab() {
        assert!(!belongs_to_its_tab(page(1), |_| None));
        // A frame whose parent is gone.
        let orphan = |asked: PipelineId| {
            (asked == page(2)).then_some(Place {
                standing: Current,
                parent: Some(page(1)),
            })
        };
        assert!(!belongs_to_its_tab(page(2), orphan));
    }
}
