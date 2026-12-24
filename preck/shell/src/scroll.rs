// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How far a part that scrolls has to be scrolled to show a stretch of what is in it (issue
//! #472, W6: the row for the place in Settings, with its form and the list of towns).
//!
//! Iced can scroll a part to a proportion of its length, which is only near where a row stands
//! when the rows are not of one height. The window measures where the stretch is and where the
//! part is, and this module says where to scroll to. It knows nothing of Iced: the numbers are
//! logical pixels, and the window's own code (`app/reveal.rs`) reads them from the widgets.

/// The room kept above and below the stretch, in logical pixels, so that the ring round a
/// control in it is not cut by the edge of the part.
pub const ROOM: f32 = 20.0;

/// A part that scrolls, as Iced reports it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    /// Where the content of the part begins. Iced gives the places of what is in the part as if
    /// it had not scrolled, so a place less this is the place in the content.
    pub origin: f32,
    /// How tall the part is: how much of the content it shows.
    pub height: f32,
    /// How far the content has scrolled.
    pub shown: f32,
}

/// How far the part has to be scrolled, from the beginning of its content, so that the stretch
/// from `top` to `bottom` (places as Iced reports them) is in view with [`ROOM`] round it. `None`
/// if it is in view already, and the part is not scrolled for it. In a part that holds the
/// stretch but not all of the room, the room is what is left, half above and half below. A stretch
/// taller than the part begins at the top of the part.
pub fn offset_to_show(part: Part, top: f32, bottom: f32) -> Option<f32> {
    let spare = part.height - (bottom - top);
    let room = if spare >= 0.0 {
        ROOM.min(spare / 2.0)
    } else {
        ROOM
    };
    let top = top - part.origin - room;
    let bottom = bottom - part.origin + room;
    if bottom - top > part.height + 0.5 {
        return ((top - part.shown).abs() > 0.5).then_some(top.max(0.0));
    }
    if bottom > part.shown + part.height {
        Some(bottom - part.height)
    } else if top < part.shown {
        Some(top.max(0.0))
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PART: Part = Part {
        origin: 300.0,
        height: 400.0,
        shown: 0.0,
    };

    #[test]
    fn nothing_is_scrolled_where_the_stretch_is_in_view() {
        // 350 to 500 on the screen is 50 to 200 in the content, with room 30 to 220.
        assert_eq!(offset_to_show(PART, 350.0, 500.0), None);
    }

    #[test]
    fn a_stretch_below_the_part_is_brought_to_its_lower_edge_with_room() {
        // 900 to 1000 is 600 to 700 in the content: the part shows 0 to 400.
        let at = offset_to_show(PART, 900.0, 1000.0).expect("a scroll");
        assert_eq!(at, 700.0 + ROOM - 400.0);
        assert_eq!(at + PART.height, 700.0 + ROOM);
    }

    #[test]
    fn a_stretch_above_what_is_shown_is_brought_to_its_upper_edge_with_room() {
        let part = Part {
            shown: 500.0,
            ..PART
        };
        // 400 to 500 is 100 to 200 in the content, and the part shows 500 to 900.
        let at = offset_to_show(part, 400.0, 500.0).expect("a scroll");
        assert_eq!(at, 100.0 - ROOM);
    }

    #[test]
    fn a_stretch_taller_than_the_part_begins_at_the_top_of_the_part() {
        let at = offset_to_show(PART, 700.0, 1300.0).expect("a scroll");
        assert_eq!(at, 400.0 - ROOM);
        // And when it already does, nothing is scrolled.
        let part = Part { shown: at, ..PART };
        assert_eq!(offset_to_show(part, 700.0, 1300.0), None);
    }

    #[test]
    fn a_stretch_that_only_just_fits_is_brought_whole_into_view() {
        // 420 high in the content from 600, in a part of 440: 10 of room on each side.
        let at = offset_to_show(
            Part {
                height: 440.0,
                ..PART
            },
            900.0,
            1320.0,
        )
        .expect("a scroll");
        assert_eq!(at, 590.0);
        // As high as the part: from its top to its bottom.
        assert_eq!(offset_to_show(PART, 900.0, 1300.0), Some(600.0));
    }

    #[test]
    fn the_beginning_of_the_content_is_never_scrolled_past() {
        let part = Part {
            shown: 50.0,
            ..PART
        };
        // 310 to 330 is 10 to 30 in the content: with room it begins above the content.
        assert_eq!(offset_to_show(part, 310.0, 330.0), Some(0.0));
    }
}
