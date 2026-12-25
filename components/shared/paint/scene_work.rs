// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How much work a display list is when WebRender builds its scene, beyond one step for each item.
//!
//! Layout and the first process's gate count with the same [`SceneWork`], before the scene is
//! built: layout leaves out what is over the bound, and the gate refuses a list that is over it all
//! the same.

/// The most work of each of the two kinds that [`SceneWork`] counts, for one display list. One is
/// about a glyph or a clip that is copied.
pub const MOST_SCENE_WORK: usize = 8_000_000;

/// The most shadows that one piece of text is drawn with.
pub const MOST_SHADOWS_TOGETHER: usize = 1024;

/// What the copy of an item counts, beside its glyphs.
const ITEM: usize = 32;

/// The clips that hold for what is drawn next.
#[derive(Clone, Copy, Debug, Default)]
struct Clips {
    /// The innermost clip chain, if there is one.
    chain: Option<usize>,
    /// How many clips there are, those of the stacking contexts outside with them.
    count: usize,
}

#[derive(Clone, Copy, Debug)]
struct Chain {
    parent: Option<usize>,
    /// How many clips it has, with those of its parents.
    clips: usize,
}

/// Counts the work of a display list, which is told to it item by item. A clip chain is named by
/// its number in the list.
#[derive(Debug, Default)]
pub struct SceneWork {
    chains: Vec<Chain>,
    clips: Clips,
    /// The clips outside each stacking context that is open.
    outside: Vec<Clips>,
    /// How many shadows are open, and the clips outside them.
    shadows: usize,
    outside_shadows: Clips,
    layer_work: usize,
    shadow_work: usize,
}

impl SceneWork {
    /// The next clip chain, with so many clips of its own.
    pub fn define_clip_chain(&mut self, parent: Option<usize>, clips: usize) {
        let outer = parent.map_or(0, |parent| self.chains[parent].clips);
        self.chains.push(Chain {
            parent,
            clips: outer.saturating_add(clips),
        });
    }

    /// The clips inside something with this chain. What it shares with the chain around it is
    /// counted once.
    fn clips_with(&self, chain: Option<usize>) -> Clips {
        let Some(chain) = chain else {
            return self.clips;
        };
        // A chain has a higher number than its parent.
        let (mut one, mut other) = (Some(chain), self.clips.chain);
        while one != other {
            if one > other {
                one = one.and_then(|chain| self.chains[chain].parent);
            } else {
                other = other.and_then(|chain| self.chains[chain].parent);
            }
        }
        if one == Some(chain) {
            return self.clips;
        }
        let shared = one.map_or(0, |chain| self.chains[chain].clips);
        let more = self.chains[chain].clips - shared;
        Clips {
            chain: Some(chain),
            count: self.clips.count.saturating_add(more),
        }
    }

    pub fn push_stacking_context(&mut self, chain: Option<usize>) {
        self.outside.push(self.clips);
        self.clips = self.clips_with(chain);
        self.layer_work = self.layer_work.saturating_add(self.clips.count);
    }

    pub fn pop_stacking_context(&mut self) {
        self.clips = self.outside.pop().unwrap_or_default();
    }

    pub fn embed_page(&mut self, chain: Option<usize>) {
        self.push_stacking_context(chain);
        self.pop_stacking_context();
    }

    pub fn push_shadow(&mut self, chain: Option<usize>) {
        if self.shadows == 0 {
            self.outside_shadows = self.clips;
        }
        self.shadows += 1;
        self.clips = self.clips_with(chain);
        self.shadow_work = self.shadow_work.saturating_add(self.clips.count);
    }

    /// An item is drawn. It costs nothing more outside a shadow, and neither do its glyphs.
    pub fn draw_item(&mut self) {
        self.draw_glyphs(ITEM);
    }

    /// The item that was just drawn has so many glyphs.
    pub fn draw_glyphs(&mut self, glyphs: usize) {
        let copies = self.shadows.saturating_mul(glyphs);
        self.shadow_work = self.shadow_work.saturating_add(copies);
    }

    pub fn pop_all_shadows(&mut self) {
        if self.shadows > 0 {
            self.shadows = 0;
            self.clips = self.outside_shadows;
        }
    }

    /// How many of the `wanted` shadows there is room for, on `items` that have `glyphs` together.
    /// They are counted here, and by nothing else.
    pub fn take_shadows(
        &mut self,
        wanted: usize,
        chain: Option<usize>,
        items: usize,
        glyphs: usize,
    ) -> usize {
        let each = self
            .clips_with(chain)
            .count
            .saturating_add(items.max(1).saturating_mul(ITEM))
            .saturating_add(glyphs);
        let room = MOST_SCENE_WORK.saturating_sub(self.shadow_work) / each;
        let taken = wanted.min(room).min(MOST_SHADOWS_TOGETHER);
        self.shadow_work += taken * each;
        taken
    }

    /// Whether layout has to stop here. It sees this only after a stacking context, so the gate
    /// gives it more room: see [`Self::is_too_much`].
    pub fn is_full(&self) -> bool {
        self.layer_work > MOST_SCENE_WORK
    }

    /// Whether WebRender may not have the list. Nothing that layout made is too much: it counts its
    /// shadows before it draws them, and stops soon after [`Self::is_full`].
    pub fn is_too_much(&self) -> bool {
        self.shadow_work > MOST_SCENE_WORK ||
            self.shadows > MOST_SHADOWS_TOGETHER ||
            self.layer_work > 2 * MOST_SCENE_WORK
    }

    /// The work of the stacking contexts, and that of the shadows.
    pub fn figures(&self) -> (usize, usize) {
        (self.layer_work, self.shadow_work)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chains 0 to 4: three in each other, one beside the innermost, and one of their own.
    fn with_chains() -> SceneWork {
        let mut work = SceneWork::default();
        work.define_clip_chain(None, 1);
        work.define_clip_chain(Some(0), 1);
        work.define_clip_chain(Some(1), 3);
        work.define_clip_chain(Some(1), 1);
        work.define_clip_chain(None, 2);
        work
    }

    fn draw(work: &mut SceneWork, glyphs: usize) {
        work.draw_item();
        work.draw_glyphs(glyphs);
    }

    #[test]
    fn a_clip_is_counted_once_for_each_stacking_context_in_it() {
        let mut work = with_chains();
        let mut counted = 0;
        // The chain, and how many clips there are in it then.
        for (chain, clips) in [
            (None, 0),
            (Some(1), 2),
            (Some(1), 2),
            (Some(0), 2),
            (None, 2),
            (Some(2), 5),
            (Some(3), 6),
            (Some(4), 8),
        ] {
            work.push_stacking_context(chain);
            counted += clips;
            assert_eq!(work.figures(), (counted, 0), "{chain:?}");
        }
        for _ in 0..8 {
            work.pop_stacking_context();
        }
        work.embed_page(Some(2));
        assert_eq!(work.figures(), (counted + 5, 0));
        work.push_stacking_context(None);
        assert_eq!(work.figures(), (counted + 5, 0));
    }

    #[test]
    fn what_is_drawn_counts_for_each_shadow_that_is_open() {
        let mut work = with_chains();
        draw(&mut work, 100);
        assert_eq!(work.figures(), (0, 0));
        work.push_shadow(Some(1));
        work.push_shadow(Some(1));
        draw(&mut work, 100);
        work.push_shadow(None);
        draw(&mut work, 0);
        let counted = 3 * 2 + 2 * (ITEM + 100) + 3 * ITEM;
        assert_eq!(work.figures(), (0, counted));
        work.pop_all_shadows();
        draw(&mut work, 100);
        work.push_stacking_context(None);
        assert_eq!(work.figures(), (0, counted));
    }

    /// Layout counts shadows before it draws them, and the gate as it reads them.
    #[test]
    fn both_ways_to_count_shadows_agree() {
        let mut layout = with_chains();
        layout.push_stacking_context(Some(4));
        assert_eq!(layout.take_shadows(3, Some(2), 2, 70), 3);

        let mut gate = with_chains();
        gate.push_stacking_context(Some(4));
        for _ in 0..3 {
            gate.push_shadow(Some(2));
        }
        draw(&mut gate, 0);
        draw(&mut gate, 70);
        assert_eq!(layout.figures(), gate.figures());
    }

    #[test]
    fn shadows_are_left_out_when_there_is_no_room() {
        let mut work = SceneWork::default();
        let each = MOST_SCENE_WORK / 4;
        assert_eq!(work.take_shadows(3, None, 1, each - ITEM), 3);
        // Just enough for one more.
        assert_eq!(work.take_shadows(5, None, 1, each - ITEM), 1);
        assert_eq!(work.take_shadows(1, None, 1, 0), 0);
        assert_eq!(work.figures(), (0, MOST_SCENE_WORK));
        assert!(!work.is_too_much());
        // The page is drawn on without them.
        assert!(!work.is_full());

        let mut work = SceneWork::default();
        let most = MOST_SHADOWS_TOGETHER;
        assert_eq!(work.take_shadows(most, None, 1, 1), most);
        assert_eq!(work.take_shadows(most + 1, None, 1, 1), most);
    }

    #[test]
    fn a_list_just_over_the_bound_is_too_much() {
        let mut work = SceneWork::default();
        work.push_shadow(None);
        draw(&mut work, MOST_SCENE_WORK - ITEM);
        assert!(!work.is_too_much());
        work.pop_all_shadows();
        work.push_shadow(None);
        draw(&mut work, 0);
        assert!(work.is_too_much());

        let mut work = SceneWork::default();
        for _ in 0..MOST_SHADOWS_TOGETHER {
            work.push_shadow(None);
        }
        assert!(!work.is_too_much());
        work.push_shadow(None);
        assert!(work.is_too_much());

        let mut work = SceneWork::default();
        work.define_clip_chain(None, MOST_SCENE_WORK);
        work.push_stacking_context(Some(0));
        assert!(!work.is_full());
        work.push_stacking_context(None);
        assert!(work.is_full() && !work.is_too_much());
        work.push_stacking_context(None);
        assert!(work.is_too_much());
    }
}
