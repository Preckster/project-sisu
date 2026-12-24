// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Which page embeds which, in the display lists that WebRender holds for a window.
//!
//! Building a scene goes from a page's list to the lists of the pages that it embeds. It ends, and
//! builds each page at most once, if no page has two embedders and there is no circle. The first
//! process's gate lets a list embed only the frames of its page (`docs/design/process-broker.md`,
//! check 18), but it does not see which lists are still here. So this looks at those.

use rustc_hash::FxHashMap;
use webrender_api::PipelineId;

#[derive(Default)]
pub(crate) struct EmbeddedPages {
    /// For each embedded page, the page whose list embeds it. There is one, and no circle:
    /// [`Self::install`] keeps it so.
    embedder: FxHashMap<PipelineId, PipelineId>,
}

impl EmbeddedPages {
    /// A new list for `page`, in the place of its old one, embeds the pages that are the keys of
    /// `embedded`. `false`, with nothing changed, if WebRender may not have the list: the list of
    /// another page embeds one of them, or one of them is `page` or a page that `page` is
    /// embedded in.
    #[must_use]
    pub(crate) fn install<T>(
        &mut self,
        page: PipelineId,
        embedded: &FxHashMap<PipelineId, T>,
    ) -> bool {
        if embedded.keys().any(|named| {
            self.embedder
                .get(named)
                .is_some_and(|embedder| *embedder != page)
        }) {
            return false;
        }
        let mut above = Some(page);
        while let Some(current) = above {
            if embedded.contains_key(&current) {
                return false;
            }
            above = self.embedder.get(&current).copied();
        }
        self.remove(page);
        self.embedder
            .extend(embedded.keys().map(|named| (*named, page)));
        true
    }

    /// WebRender holds no list for `page` any more, or an empty one.
    pub(crate) fn remove(&mut self, page: PipelineId) {
        self.embedder.retain(|_, embedder| *embedder != page);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn page(index: u32) -> PipelineId {
        PipelineId(1, index)
    }

    fn install(pages: &mut EmbeddedPages, of: u32, embedded: &[u32]) -> bool {
        let embedded = embedded.iter().map(|index| (page(*index), ())).collect();
        pages.install(page(of), &embedded)
    }

    #[test]
    fn a_circle_of_embedded_pages_is_refused() {
        let mut pages = EmbeddedPages::default();
        assert!(!install(&mut pages, 1, &[1]));
        assert!(install(&mut pages, 1, &[2]));
        assert!(!install(&mut pages, 2, &[1]));
        assert!(install(&mut pages, 2, &[3]));
        assert!(!install(&mut pages, 3, &[4, 1]));
        // Nothing of a refused list is kept.
        assert!(install(&mut pages, 5, &[4]));
    }

    #[test]
    fn a_page_is_embedded_by_the_list_of_one_page() {
        let mut pages = EmbeddedPages::default();
        assert!(install(&mut pages, 1, &[3]));
        assert!(!install(&mut pages, 2, &[3]));
        // The next list of the same page may.
        assert!(install(&mut pages, 1, &[3, 4]));
    }

    #[test]
    fn a_list_that_is_replaced_or_removed_embeds_nothing() {
        let mut pages = EmbeddedPages::default();
        assert!(install(&mut pages, 1, &[2]));
        assert!(install(&mut pages, 1, &[]));
        assert!(install(&mut pages, 2, &[1]));
        pages.remove(page(2));
        assert!(install(&mut pages, 1, &[2]));
    }
}
