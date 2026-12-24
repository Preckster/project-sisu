// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Which pages a content process may name by their pipeline (`docs/design/process-broker.md`,
//! check 17). The judgement is apart from the constellation so that it can be tested without one.

use rustc_hash::FxHashSet;
use servo_base::id::PipelineId;

/// Whether `asked` is one of `held`, the pages of a process, or a page above one of them.
/// `parent_of` gives the page that a page is a frame of, whether that page is shown or was left.
///
/// Each page is looked at once. A process numbers the frames that it makes, so what it says of
/// them must not be able to lead this round in a circle.
pub(crate) fn is_held_or_above(
    asked: PipelineId,
    held: impl IntoIterator<Item = PipelineId>,
    parent_of: impl Fn(PipelineId) -> Option<PipelineId>,
) -> bool {
    let mut seen = FxHashSet::default();
    for page in held {
        let mut next = Some(page);
        while let Some(page) = next {
            if page == asked {
                return true;
            }
            if !seen.insert(page) {
                break;
            }
            next = parent_of(page);
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use servo_base::id::{Index, PipelineNamespaceId};

    use super::*;

    fn page(index: u32) -> PipelineId {
        PipelineId {
            namespace_id: PipelineNamespaceId(1),
            index: Index::new(index).expect("an index"),
        }
    }

    /// Page 1 is at the top, with the frames 2 and 3. Page 4 is a frame of 2, and 5 of 4. Page 6
    /// is a window of its own, which page 1 opened.
    fn parent_of(asked: PipelineId) -> Option<PipelineId> {
        [(2, 1), (3, 1), (4, 2), (5, 4)]
            .into_iter()
            .find(|(frame, _)| page(*frame) == asked)
            .map(|(_, parent)| page(parent))
    }

    fn may_ask(held: &[u32]) -> Vec<u32> {
        (1..=6)
            .filter(|asked| {
                is_held_or_above(page(*asked), held.iter().copied().map(page), parent_of)
            })
            .collect()
    }

    #[test]
    fn check_17_a_process_asks_the_origin_of_its_pages_and_of_every_page_above_them() {
        // The deepest frame: its parent, and the pages above that one; not the frame beside them.
        assert_eq!(may_ask(&[5]), [1, 2, 4, 5]);
        // Not the frames below its page.
        assert_eq!(may_ask(&[2]), [1, 2]);
        assert_eq!(may_ask(&[3]), [1, 3]);
        // The top page: neither its frames nor the window that it opened.
        assert_eq!(may_ask(&[1]), [1]);
        assert_eq!(may_ask(&[6]), [6]);
    }

    #[test]
    fn check_17_each_page_of_the_process_counts() {
        assert_eq!(may_ask(&[6, 3, 4]), [1, 2, 3, 4, 6]);
        assert_eq!(may_ask(&[4, 6, 3]), [1, 2, 3, 4, 6]);
        assert_eq!(may_ask(&[]), [0; 0]);
    }

    #[test]
    fn check_17_pages_that_lead_round_in_a_circle_end() {
        let round = |asked: PipelineId| Some(if asked == page(1) { page(2) } else { page(1) });
        assert!(is_held_or_above(page(2), [page(1)], round));
        assert!(!is_held_or_above(page(3), [page(1)], round));
    }
}
