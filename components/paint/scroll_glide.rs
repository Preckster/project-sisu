// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Scrolling that goes on from picture to picture: a step of a wheel glides to its place
//! (issue #1222). It is kept and advanced here, where the page is drawn, so that it goes on
//! while the page's script is busy. Where it is at any moment follows from the clock alone,
//! never from how many pictures were drawn on the way.

use std::time::{Duration, Instant};

use servo_base::id::PipelineId;
use webrender_api::ExternalScrollId;
use webrender_api::units::LayoutVector2D;

use crate::painter::Painter;
use crate::refresh_driver::RefreshDriverObserver;

/// How long a step takes to arrive.
const DURATION: Duration = Duration::from_millis(125);

/// How much of the way's time has passed when it begins, so that the first picture, which is
/// drawn at once, has moved already.
const LEAD: Duration = Duration::from_millis(8);

/// A way shorter than this, in page pixels, is gone in one move.
const NEAR_ENOUGH: f32 = 0.5;

/// Moves of a driven node that change nothing are added up while together they are shorter
/// than this, in page pixels. Far down a very long page a slow speed moves less in one picture
/// than the offset can hold. A longer way that changes nothing is the end of the area.
const ROUNDS_AWAY: f32 = 16.0;

/// How the offset of a node changes from one picture to the next.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Move {
    /// By this much.
    By(LayoutVector2D),
    /// To this offset. A step ends so: the sum of the moves on the way is rounded, and would
    /// leave the node a hair short of its place.
    To(LayoutVector2D),
}

impl Move {
    /// The offset after this move of a node at `offset`.
    pub(crate) fn applied_to(self, offset: LayoutVector2D) -> LayoutVector2D {
        match self {
            Move::By(delta) => offset + delta,
            Move::To(destination) => destination,
        }
    }
}

/// How a node moves.
pub(crate) enum Movement {
    /// A distance, gone over [`DURATION`]: fast at the start and slower towards the end.
    Distance {
        /// The offset where the way ends.
        destination: LayoutVector2D,
        distance: LayoutVector2D,
        done: LayoutVector2D,
        start: Instant,
    },
    /// A speed, kept until the movement is taken away (issue #1227). At the end of its area
    /// the node waits there, so that the way back begins at once.
    Speed {
        per_second: LayoutVector2D,
        last: Instant,
        /// What was too little to change the offset so far. Only a driven node has any.
        owed: LayoutVector2D,
    },
}

impl Movement {
    /// The way of a node that is at `offset` to `destination`.
    fn distance(offset: LayoutVector2D, destination: LayoutVector2D, now: Instant) -> Self {
        Movement::Distance {
            destination,
            distance: destination - offset,
            done: LayoutVector2D::zero(),
            start: now.checked_sub(LEAD).unwrap_or(now),
        }
    }

    /// The way that is left to go.
    fn remaining(&self) -> LayoutVector2D {
        match *self {
            Movement::Distance { distance, done, .. } => distance - done,
            Movement::Speed { .. } => LayoutVector2D::zero(),
        }
    }

    /// How it moved since it was last asked, if it did.
    fn advance(&mut self, now: Instant) -> Option<Move> {
        match self {
            Movement::Distance {
                destination,
                distance,
                done,
                start,
            } => {
                let passed = now.saturating_duration_since(*start).as_secs_f32();
                let left = 1.0 - (passed / DURATION.as_secs_f32()).min(1.0);
                let mut position = *distance * (1.0 - left * left * left);
                if (*distance - position).length() < NEAR_ENOUGH {
                    position = *distance;
                }
                let moved = position - *done;
                *done = position;
                if moved == LayoutVector2D::zero() {
                    None
                } else if position == *distance {
                    Some(Move::To(*destination))
                } else {
                    Some(Move::By(moved))
                }
            },
            Movement::Speed {
                per_second, last, ..
            } => {
                let passed = now.saturating_duration_since(*last).as_secs_f32();
                *last = now;
                let moved = *per_second * passed;
                (moved != LayoutVector2D::zero()).then_some(Move::By(moved))
            },
        }
    }

    fn finished(&self) -> bool {
        matches!(*self, Movement::Distance { distance, done, .. } if distance == done)
    }
}

struct MovingNode {
    pipeline_id: PipelineId,
    node: ExternalScrollId,
    movement: Movement,
}

/// The nodes of one `WebView` that are on their way.
#[derive(Default)]
pub(crate) struct ScrollGlides(
    Vec<MovingNode>,
    /// The node that the middle button drives at a speed (issue #1227). It is kept apart:
    /// what stops a glide (a script's scroll, a key, a finger) does not end this; the
    /// embedder does.
    Option<MovingNode>,
);

impl ScrollGlides {
    /// Whether nothing is moving.
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty() && !self.is_driving()
    }

    /// Whether a node is driven at a speed other than none. Its frames go on also while it
    /// does not move: nothing else would ask for the next one.
    pub(crate) fn is_driving(&self) -> bool {
        self.1.as_ref().is_some_and(|driven| {
            matches!(driven.movement, Movement::Speed { per_second, .. }
                if per_second != LayoutVector2D::zero())
        })
    }

    /// Choose the node that is driven. It stands still until it is given a speed.
    pub(crate) fn drive(&mut self, pipeline_id: PipelineId, node: ExternalScrollId, now: Instant) {
        self.clear();
        self.1 = Some(MovingNode {
            pipeline_id,
            node,
            movement: Movement::Speed {
                per_second: LayoutVector2D::zero(),
                last: now,
                owed: LayoutVector2D::zero(),
            },
        });
    }

    /// Give the driven node, if there is one, this speed from `now` on.
    pub(crate) fn set_speed(&mut self, speed: LayoutVector2D, now: Instant) {
        if let Some(MovingNode {
            movement:
                Movement::Speed {
                    per_second,
                    last,
                    owed,
                },
            ..
        }) = &mut self.1
        {
            // The time it stood still is no time on the way.
            if *per_second == LayoutVector2D::zero() {
                *last = now;
            }
            // What is owed one way does not hold up the way back.
            if owed.dot(speed) <= 0.0 {
                *owed = LayoutVector2D::zero();
            }
            *per_second = speed;
        }
    }

    pub(crate) fn stop_driving(&mut self) {
        self.1 = None;
    }

    /// Stop what goes against `delta`, so that turning the wheel back turns the page at once.
    pub(crate) fn turn_back(&mut self, delta: LayoutVector2D) {
        self.0
            .retain(|moving| moving.movement.remaining().dot(delta) >= 0.0);
    }

    /// The offset where the node's way ends, if it is on a way that has an end.
    pub(crate) fn destination(
        &self,
        pipeline_id: PipelineId,
        node: ExternalScrollId,
    ) -> Option<LayoutVector2D> {
        self.0
            .iter()
            .find(|moving| moving.pipeline_id == pipeline_id && moving.node == node)
            .and_then(|moving| match moving.movement {
                Movement::Distance { destination, .. } => Some(destination),
                Movement::Speed { .. } => None,
            })
    }

    /// Send the node, which is at `offset`, to `destination`.
    pub(crate) fn go_to(
        &mut self,
        pipeline_id: PipelineId,
        node: ExternalScrollId,
        offset: LayoutVector2D,
        destination: LayoutVector2D,
        now: Instant,
    ) {
        self.cancel(pipeline_id, node);
        self.0.push(MovingNode {
            pipeline_id,
            node,
            movement: Movement::distance(offset, destination, now),
        });
    }

    pub(crate) fn cancel(&mut self, pipeline_id: PipelineId, node: ExternalScrollId) {
        self.0
            .retain(|moving| moving.pipeline_id != pipeline_id || moving.node != node);
    }

    pub(crate) fn clear(&mut self) {
        self.0.clear();
    }

    /// Move every node to where it is at `now`. `scroll` answers whether the node could be
    /// moved; one that could not has reached the end of its area, or is gone.
    pub(crate) fn advance(
        &mut self,
        now: Instant,
        mut scroll: impl FnMut(PipelineId, ExternalScrollId, Move) -> bool,
    ) {
        self.0.retain_mut(|moving| {
            if let Some(change) = moving.movement.advance(now) &&
                !scroll(moving.pipeline_id, moving.node, change)
            {
                return false;
            }
            !moving.movement.finished()
        });
        if let Some(driven) = &mut self.1 &&
            let Some(Move::By(step)) = driven.movement.advance(now) &&
            let Movement::Speed { owed, .. } = &mut driven.movement
        {
            let way = *owed + step;
            let moved = scroll(driven.pipeline_id, driven.node, Move::By(way));
            *owed = if !moved && way.length() < ROUNDS_AWAY {
                way
            } else {
                LayoutVector2D::zero()
            };
        }
    }
}

/// Moves the glides of one `WebView` on at the start of each frame.
pub(crate) struct GlideRefreshDriverObserver {
    pub webview_id: servo_base::id::WebViewId,
}

impl RefreshDriverObserver for GlideRefreshDriverObserver {
    fn frame_started(&self, painter: &mut Painter) -> bool {
        painter.advance_scroll_glides(self.webview_id)
    }
}

#[cfg(test)]
mod tests {
    use webrender_api::PipelineId as WebRenderPipelineId;

    use super::*;

    fn down(y: f32) -> LayoutVector2D {
        LayoutVector2D::new(0.0, y)
    }

    fn pipeline() -> PipelineId {
        PipelineId::from(WebRenderPipelineId(1, 1))
    }

    fn node(number: u64) -> ExternalScrollId {
        ExternalScrollId(number, WebRenderPipelineId(1, 1))
    }

    /// Advance, and add what each node moved to its place in `places`.
    fn advance(glides: &mut ScrollGlides, now: Instant, places: &mut [LayoutVector2D]) {
        glides.advance(now, |_, node, change| {
            let place = &mut places[node.0 as usize];
            *place = change.applied_to(*place);
            true
        });
    }

    /// Where a step of 76 pixels is after each of `times` (in milliseconds), with a picture
    /// `rate` times a second in between.
    fn way(rate: u64, times: &[u64]) -> Vec<f32> {
        let start = Instant::now();
        let mut glides = ScrollGlides::default();
        glides.go_to(pipeline(), node(0), down(0.0), down(76.0), start);
        let mut places = [down(0.0)];
        let mut picture = 0;
        times
            .iter()
            .map(|&time| {
                let time = start + Duration::from_millis(time);
                loop {
                    let next = start + Duration::from_micros(picture * 1_000_000 / rate);
                    if next >= time {
                        break;
                    }
                    advance(&mut glides, next, &mut places);
                    picture += 1;
                }
                advance(&mut glides, time, &mut places);
                places[0].y
            })
            .collect()
    }

    #[test]
    fn the_way_follows_the_clock_and_not_the_number_of_pictures() {
        let times = [0, 20, 50, 80, 110, 125];
        let at_60 = way(60, &times);
        let at_144 = way(144, &times);
        for (slow, fast) in at_60.iter().zip(&at_144) {
            assert!((slow - fast).abs() < 0.001, "{at_60:?} {at_144:?}");
        }
    }

    #[test]
    fn a_step_starts_at_once_slows_down_and_arrives_within_its_time() {
        let way = way(144, &[0, 25, 50, 75, 100, 117]);
        assert!(way[0] > 5.0, "{way:?}");
        assert!(way.windows(2).all(|pair| pair[1] >= pair[0]), "{way:?}");
        assert!(way[1] - way[0] > way[3] - way[2], "{way:?}");
        assert!(way[2] < 70.0, "{way:?}");
        assert_eq!(way[5], 76.0);
    }

    /// The sum of the rounded moves on the way from 54 is 129.99998, which a page reads as 129.
    #[test]
    fn a_step_ends_exactly_at_its_destination() {
        let start = Instant::now();
        let mut glides = ScrollGlides::default();
        let mut places = [down(54.0)];
        glides.go_to(pipeline(), node(0), places[0], down(130.0), start);
        for picture in 0..30 {
            let now = start + Duration::from_micros(picture * 1_000_000 / 144);
            advance(&mut glides, now, &mut places);
        }
        assert_eq!(places[0], down(130.0));
        assert!(glides.is_empty());
    }

    #[test]
    fn a_further_step_extends_the_way_without_a_jump() {
        let start = Instant::now();
        let later = start + Duration::from_millis(40);
        let mut glides = ScrollGlides::default();
        let mut places = [down(0.0)];
        glides.go_to(pipeline(), node(0), places[0], down(76.0), start);
        advance(&mut glides, later, &mut places);
        let before = places[0].y;

        assert_eq!(glides.destination(pipeline(), node(0)), Some(down(76.0)));
        glides.go_to(pipeline(), node(0), places[0], down(152.0), later);
        assert_eq!(glides.destination(pipeline(), node(0)), Some(down(152.0)));
        advance(&mut glides, later, &mut places);
        assert!(places[0].y > before);
        assert!(places[0].y - before < 0.25 * (152.0 - before));

        advance(&mut glides, later + DURATION, &mut places);
        assert_eq!(places[0].y, 152.0);
        assert!(glides.is_empty());
    }

    #[test]
    fn turning_back_drops_what_is_left_of_the_way() {
        let start = Instant::now();
        let later = start + Duration::from_millis(30);
        let mut glides = ScrollGlides::default();
        let mut places = [down(0.0)];
        glides.go_to(pipeline(), node(0), places[0], down(76.0), start);
        advance(&mut glides, later, &mut places);
        let turned_at = places[0].y;

        glides.turn_back(down(76.0));
        assert!(!glides.is_empty());
        glides.turn_back(down(-76.0));
        assert!(glides.is_empty());
        let back = down(turned_at - 76.0);
        glides.go_to(pipeline(), node(0), places[0], back, later);
        advance(&mut glides, later, &mut places);
        assert!(places[0].y < turned_at);
        advance(&mut glides, later + DURATION, &mut places);
        assert_eq!(places[0], back);
    }

    #[test]
    fn each_node_goes_its_own_way_and_is_dropped_when_it_cannot_move() {
        let start = Instant::now();
        let mut glides = ScrollGlides::default();
        let mut places = [down(0.0), down(0.0)];
        glides.go_to(pipeline(), node(0), down(0.0), down(10.0), start);
        glides.go_to(pipeline(), node(1), down(0.0), down(20.0), start);
        advance(&mut glides, start, &mut places);
        assert!(places[0].y > 0.0 && places[1].y > places[0].y);

        glides.cancel(pipeline(), node(0));
        assert_eq!(glides.destination(pipeline(), node(0)), None);
        glides.advance(start + Duration::from_millis(10), |_, _, _| false);
        assert!(glides.is_empty());
    }

    /// A million pixels down, the offset goes in steps of a sixteenth of a pixel, and one
    /// picture of a slow speed is less than half of that.
    #[test]
    fn a_slow_speed_far_down_a_long_page_still_moves() {
        let start = Instant::now();
        let far = 1_000_000.0;
        let mut glides = ScrollGlides::default();
        glides.drive(pipeline(), node(0), start);
        glides.set_speed(down(2.0), start);
        let mut place = down(far);
        for picture in 1..=144 {
            let now = start + Duration::from_micros(picture * 1_000_000 / 144);
            glides.advance(now, |_, _, change| {
                let before = place;
                place = change.applied_to(place);
                place != before
            });
        }
        // Each move that counts is rounded up to a whole step, so it may go a little fast.
        assert!(place.y - far >= 1.0 && place.y - far <= 4.0, "{place:?}");
    }

    /// Pushing against the end of an area owes it nothing when the speed turns round.
    #[test]
    fn what_is_owed_one_way_does_not_hold_up_the_way_back() {
        let start = Instant::now();
        let at = |milliseconds| start + Duration::from_millis(milliseconds);
        let mut glides = ScrollGlides::default();
        glides.drive(pipeline(), node(0), start);
        glides.set_speed(down(100.0), start);
        glides.advance(at(100), |_, _, _| false);
        glides.set_speed(down(-100.0), at(100));
        let mut places = [down(50.0)];
        advance(&mut glides, at(200), &mut places);
        assert!((places[0].y - 40.0).abs() < 0.001, "{places:?}");
    }

    #[test]
    fn a_speed_goes_by_the_clock_until_it_is_taken_away() {
        let start = Instant::now();
        let at = |milliseconds| start + Duration::from_millis(milliseconds);
        let mut glides = ScrollGlides::default();
        glides.drive(pipeline(), node(0), start);
        let mut places = [down(0.0)];
        // Without a speed nothing is on its way, however long it has stood.
        assert!(glides.is_empty());
        advance(&mut glides, at(900), &mut places);
        glides.set_speed(down(100.0), at(1000));
        assert!(!glides.is_empty());
        for milliseconds in [1007, 1500, 3000] {
            advance(&mut glides, at(milliseconds), &mut places);
        }
        assert!((places[0].y - 200.0).abs() < 0.001, "{places:?}");

        // A node that cannot move, at the end of its area, stays driven; so does one when
        // what stops a glide happens.
        glides.advance(at(3100), |_, _, _| false);
        glides.cancel(pipeline(), node(0));
        glides.clear();
        glides.set_speed(down(-100.0), at(3100));
        advance(&mut glides, at(3600), &mut places);
        assert!((places[0].y - 150.0).abs() < 0.001, "{places:?}");

        glides.stop_driving();
        assert!(glides.is_empty());
        advance(&mut glides, at(5000), &mut places);
        assert!((places[0].y - 150.0).abs() < 0.001, "{places:?}");
    }
}
