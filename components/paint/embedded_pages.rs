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
//!
//! For the same reason this adds up how deep the pages go that are embedded in each other. The gate
//! holds one list to [`MOST_NESTED`](paint_api::display_list::MOST_NESTED), and says how deep it
//! is; here the limit is for all of them together. The clips around a page add to the work of
//! building its part of the scene, and that has a bound here too
//! ([`MOST_SCENE_WORK`](paint_api::scene_work::MOST_SCENE_WORK)).

use log::debug;
use paint_api::display_list::{DisplayListDepth, Nesting};
use rustc_hash::FxHashMap;
use webrender_api::PipelineId;

#[derive(Default)]
pub(crate) struct EmbeddedPages {
    /// For each embedded page, the page whose list embeds it. There is one, and no circle:
    /// [`Self::install`] keeps it so.
    embedder: FxHashMap<PipelineId, PipelineId>,
    /// How deep the list of each page is that WebRender holds.
    depths: FxHashMap<PipelineId, DisplayListDepth>,
}

impl EmbeddedPages {
    /// A new list for `page`, in the place of its old one, embeds the pages that are the keys of
    /// `embedded`, and is as deep as `depth` says.
    ///
    /// An error, with nothing changed, if WebRender may not have the list: the list of another
    /// page embeds one of them, or one of them is `page` or a page that `page` is embedded in, or
    /// the list is too deep or too large for its place.
    ///
    /// Otherwise the pages in it, at any depth, whose lists are that now. They are forgotten
    /// here, and WebRender may not keep their lists. So a page in a frame cannot keep the page
    /// around it from being painted.
    pub(crate) fn install<T>(
        &mut self,
        page: PipelineId,
        embedded: &FxHashMap<PipelineId, T>,
        depth: DisplayListDepth,
    ) -> Result<Vec<PipelineId>, &'static str> {
        if embedded.keys().any(|named| {
            self.embedder
                .get(named)
                .is_some_and(|embedder| *embedder != page)
        }) {
            return Err("embeds a page that another one embeds");
        }
        let mut around = Nesting::default();
        let mut above = Some(page);
        while let Some(current) = above {
            if embedded.contains_key(&current) {
                return Err("embeds a page that it is in");
            }
            above = self.embedder.get(&current).copied();
            if let Some(embedder) = above {
                around = around.with(self.around(embedder, current));
            }
        }
        if around.with(depth.deepest).is_too_deep() {
            return Err("is too deep for the place that it is embedded in");
        }
        debug!(
            "Work for the clips around {page:?}: {}",
            depth.work_in(around)
        );
        if depth.is_too_large_in(around) {
            return Err("is too large for the place that it is embedded in");
        }
        self.remove(page);
        self.embedder
            .extend(embedded.keys().map(|named| (*named, page)));
        self.depths.insert(page, depth);
        Ok(self.remove_what_has_no_place(page, around))
    }

    /// What is around the page `named` in the list of `embedder`.
    fn around(&self, embedder: PipelineId, named: PipelineId) -> Nesting {
        self.depths
            .get(&embedder)
            .and_then(|depth| depth.embedded.iter().find(|(page, _)| *page == named))
            .map(|(_, around)| *around)
            .unwrap_or_default()
    }

    /// Forget the pages in `page` that are too deep or too large, and return them. `around` is
    /// what is around `page` itself.
    fn remove_what_has_no_place(&mut self, page: PipelineId, around: Nesting) -> Vec<PipelineId> {
        let mut removed = Vec::new();
        let mut to_do = vec![(page, around)];
        while let Some((page, around)) = to_do.pop() {
            let Some(depth) = self.depths.get(&page) else {
                continue;
            };
            if around.with(depth.deepest).is_too_deep() || depth.is_too_large_in(around) {
                self.remove(page);
                removed.push(page);
                continue;
            }
            to_do.extend(
                depth
                    .embedded
                    .iter()
                    .map(|(named, within)| (*named, around.with(*within))),
            );
        }
        removed
    }

    /// WebRender holds no list for `page` any more, or an empty one.
    pub(crate) fn remove(&mut self, page: PipelineId) {
        self.embedder.retain(|_, embedder| *embedder != page);
        self.depths.remove(&page);
    }
}

#[cfg(test)]
mod tests {
    use paint_api::display_list::MOST_NESTED;
    use paint_api::scene_work::MOST_SCENE_WORK;

    use super::*;

    fn page(index: u32) -> PipelineId {
        PipelineId(1, index)
    }

    fn install(pages: &mut EmbeddedPages, of: u32, embedded: &[u32]) -> bool {
        let embedded = embedded.iter().map(|index| (page(*index), ())).collect();
        pages
            .install(page(of), &embedded, DisplayListDepth::default())
            .is_ok()
    }

    /// A list with `deepest` in each other, which embeds the page `named` with `around` around it.
    fn install_deep(
        pages: &mut EmbeddedPages,
        of: u32,
        deepest: Nesting,
        named: u32,
        around: Nesting,
    ) -> Result<Vec<PipelineId>, &'static str> {
        let embedded = [(page(named), ())].into_iter().collect();
        let depth = DisplayListDepth {
            deepest,
            embedded: vec![(page(named), around)],
            walks: 0,
        };
        pages.install(page(of), &embedded, depth)
    }

    /// A list with so many `walks`, which embeds the page `named` in so many `clips`.
    fn install_large(
        pages: &mut EmbeddedPages,
        of: u32,
        walks: usize,
        named: u32,
        clips: usize,
    ) -> Result<Vec<PipelineId>, &'static str> {
        let embedded = [(page(named), ())].into_iter().collect();
        let around = Nesting {
            clips,
            ..Default::default()
        };
        let depth = DisplayListDepth {
            embedded: vec![(page(named), around)],
            walks,
            ..Default::default()
        };
        pages.install(page(of), &embedded, depth)
    }

    /// The two kinds of nesting: so many of the one and none of the other.
    fn kinds() -> [fn(usize) -> Nesting; 2] {
        [
            |count| Nesting {
                stacking_contexts: count,
                ..Default::default()
            },
            |count| Nesting {
                spatial_nodes: count,
                ..Default::default()
            },
        ]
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

    /// Three pages in each other. The lists of the outer ones are there first.
    #[test]
    fn a_list_that_is_too_deep_for_its_place_is_refused() {
        for kind in kinds() {
            let mut pages = EmbeddedPages::default();
            // The lists go deeper than the place of the page in them. Only the place counts for it.
            let (quarter, half) = (kind(MOST_NESTED / 4), kind(MOST_NESTED / 2));
            assert_eq!(install_deep(&mut pages, 1, half, 2, quarter), Ok(vec![]));
            assert_eq!(install_deep(&mut pages, 2, half, 3, quarter), Ok(vec![]));
            let more = kind(MOST_NESTED / 2 + 1);
            assert!(install_deep(&mut pages, 3, more, 4, kind(0)).is_err());
            assert_eq!(install_deep(&mut pages, 3, half, 4, kind(0)), Ok(vec![]));
            // A page that is gone is around nothing.
            pages.remove(page(1));
            assert_eq!(install_deep(&mut pages, 3, more, 4, kind(0)), Ok(vec![]));
        }
    }

    /// The list of the innermost page is there first. The pages around it are painted without it.
    #[test]
    fn a_page_that_is_too_deep_does_not_keep_the_pages_around_it_from_being_painted() {
        for kind in kinds() {
            let mut pages = EmbeddedPages::default();
            let (none, one) = (kind(0), kind(1));
            let most = kind(MOST_NESTED);
            assert_eq!(install_deep(&mut pages, 3, most, 4, none), Ok(vec![]));
            assert_eq!(install_deep(&mut pages, 2, one, 3, none), Ok(vec![]));
            assert_eq!(install_deep(&mut pages, 1, one, 2, one), Ok(vec![page(3)]));
            // It is forgotten, with what it embeds.
            assert_eq!(install_deep(&mut pages, 1, one, 2, one), Ok(vec![]));
            assert!(install(&mut pages, 5, &[4]));
            // It is painted again once its list is less deep.
            let less = kind(MOST_NESTED - 1);
            assert_eq!(install_deep(&mut pages, 3, less, 6, none), Ok(vec![]));
        }
    }

    /// How often a list may go through 1000 clips.
    const MOST_WALKS: usize = MOST_SCENE_WORK / 1000;

    /// Three pages in each other, with 400 and 600 clips around the inner two. The outer ones are
    /// there first.
    #[test]
    fn a_list_that_is_too_large_for_its_place_is_refused() {
        let mut pages = EmbeddedPages::default();
        // Nothing is around the outermost page, so it may be as large as it likes.
        assert_eq!(install_large(&mut pages, 1, usize::MAX, 2, 400), Ok(vec![]));
        assert_eq!(install_large(&mut pages, 2, 1, 3, 600), Ok(vec![]));
        assert!(install_large(&mut pages, 3, MOST_WALKS + 1, 4, 0).is_err());
        assert_eq!(install_large(&mut pages, 3, MOST_WALKS, 4, 0), Ok(vec![]));
        // The clips of a page that is gone are around nothing.
        pages.remove(page(1));
        let more = MOST_SCENE_WORK / 600;
        assert_eq!(install_large(&mut pages, 3, more, 4, 0), Ok(vec![]));
        assert!(install_large(&mut pages, 3, more + 1, 4, 0).is_err());
    }

    /// The same with the innermost page there first. The pages around it are painted without it.
    #[test]
    fn a_page_that_is_too_large_does_not_keep_the_pages_around_it_from_being_painted() {
        for (walks, left_out) in [(MOST_WALKS, vec![]), (MOST_WALKS + 1, vec![page(3)])] {
            let mut pages = EmbeddedPages::default();
            assert_eq!(install_large(&mut pages, 3, walks, 4, 0), Ok(vec![]));
            assert_eq!(install_large(&mut pages, 2, 1, 3, 600), Ok(vec![]));
            assert_eq!(install_large(&mut pages, 1, 1, 2, 400), Ok(left_out));
        }
    }
}
