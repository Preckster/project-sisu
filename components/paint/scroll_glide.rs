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

/// How a node moves.
pub(crate) enum Movement {
    /// A distance, gone over [`DURATION`]: fast at the start and slower towards the end.
    Distance {
        distance: LayoutVector2D,
        done: LayoutVector2D,
        start: Instant,
    },
    /// A speed, kept until the movement is taken away or the area ends (issue #1227).
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "scrolling with the middle button, issue #1227")
    )]
    Speed {
        per_second: LayoutVector2D,
        last: Instant,
    },
}

impl Movement {
    fn distance(distance: LayoutVector2D, now: Instant) -> Self {
        Movement::Distance {
            distance,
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

    /// How far it moved since it was last asked.
    fn advance(&mut self, now: Instant) -> LayoutVector2D {
        match self {
            Movement::Distance {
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
                moved
            },
            Movement::Speed { per_second, last } => {
                let passed = now.saturating_duration_since(*last).as_secs_f32();
                *last = now;
                *per_second * passed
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
pub(crate) struct ScrollGlides(Vec<MovingNode>);

impl ScrollGlides {
    pub(crate) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Stop what goes against `delta`, so that turning the wheel back turns the page at once.
    pub(crate) fn turn_back(&mut self, delta: LayoutVector2D) {
        self.0
            .retain(|moving| moving.movement.remaining().dot(delta) >= 0.0);
    }

    /// The way that the node still has to go.
    pub(crate) fn remaining(
        &self,
        pipeline_id: PipelineId,
        node: ExternalScrollId,
    ) -> LayoutVector2D {
        self.0
            .iter()
            .find(|moving| moving.pipeline_id == pipeline_id && moving.node == node)
            .map_or_else(LayoutVector2D::zero, |moving| moving.movement.remaining())
    }

    /// Send the node `distance` further than where it is going already.
    pub(crate) fn add(
        &mut self,
        pipeline_id: PipelineId,
        node: ExternalScrollId,
        distance: LayoutVector2D,
        now: Instant,
    ) {
        let distance = self.remaining(pipeline_id, node) + distance;
        self.cancel(pipeline_id, node);
        self.0.push(MovingNode {
            pipeline_id,
            node,
            movement: Movement::distance(distance, now),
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
        mut scroll: impl FnMut(PipelineId, ExternalScrollId, LayoutVector2D) -> bool,
    ) {
        self.0.retain_mut(|moving| {
            let moved = moving.movement.advance(now);
            if moved != LayoutVector2D::zero() && !scroll(moving.pipeline_id, moving.node, moved) {
                return false;
            }
            !moving.movement.finished()
        });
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
        glides.advance(now, |_, node, moved| {
            places[node.0 as usize] += moved;
            true
        });
    }

    /// Where a step of 76 pixels is after each of `times` (in milliseconds), with a picture
    /// `rate` times a second in between.
    fn way(rate: u64, times: &[u64]) -> Vec<f32> {
        let start = Instant::now();
        let mut glides = ScrollGlides::default();
        glides.add(pipeline(), node(0), down(76.0), start);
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

    #[test]
    fn a_further_step_extends_the_way_without_a_jump() {
        let start = Instant::now();
        let later = start + Duration::from_millis(40);
        let mut glides = ScrollGlides::default();
        let mut places = [down(0.0)];
        glides.add(pipeline(), node(0), down(76.0), start);
        advance(&mut glides, later, &mut places);
        let before = places[0].y;

        glides.add(pipeline(), node(0), down(76.0), later);
        assert!((glides.remaining(pipeline(), node(0)).y - (152.0 - before)).abs() < 0.001);
        advance(&mut glides, later, &mut places);
        assert!(places[0].y > before);
        assert!(places[0].y - before < 0.25 * (152.0 - before));

        advance(&mut glides, later + DURATION, &mut places);
        assert!((places[0].y - 152.0).abs() < 0.001, "{places:?}");
        assert!(glides.is_empty());
    }

    #[test]
    fn turning_back_drops_what_is_left_of_the_way() {
        let start = Instant::now();
        let later = start + Duration::from_millis(30);
        let mut glides = ScrollGlides::default();
        let mut places = [down(0.0)];
        glides.add(pipeline(), node(0), down(76.0), start);
        advance(&mut glides, later, &mut places);
        let turned_at = places[0].y;

        glides.turn_back(down(76.0));
        assert!(!glides.is_empty());
        glides.turn_back(down(-76.0));
        assert!(glides.is_empty());
        glides.add(pipeline(), node(0), down(-76.0), later);
        advance(&mut glides, later, &mut places);
        assert!(places[0].y < turned_at);
        advance(&mut glides, later + DURATION, &mut places);
        assert!(
            (places[0].y - (turned_at - 76.0)).abs() < 0.001,
            "{places:?}"
        );
    }

    #[test]
    fn each_node_goes_its_own_way_and_is_dropped_when_it_cannot_move() {
        let start = Instant::now();
        let mut glides = ScrollGlides::default();
        let mut places = [down(0.0), down(0.0)];
        glides.add(pipeline(), node(0), down(10.0), start);
        glides.add(pipeline(), node(1), down(20.0), start);
        advance(&mut glides, start, &mut places);
        assert!(places[0].y > 0.0 && places[1].y > places[0].y);

        glides.cancel(pipeline(), node(0));
        assert_eq!(glides.remaining(pipeline(), node(0)), down(0.0));
        glides.advance(start + Duration::from_millis(10), |_, _, _| false);
        assert!(glides.is_empty());
    }

    #[test]
    fn a_speed_goes_by_the_clock_until_it_is_taken_away() {
        let start = Instant::now();
        let mut glides = ScrollGlides(vec![MovingNode {
            pipeline_id: pipeline(),
            node: node(0),
            movement: Movement::Speed {
                per_second: down(100.0),
                last: start,
            },
        }]);
        let mut places = [down(0.0)];
        for milliseconds in [7, 500, 2000] {
            advance(
                &mut glides,
                start + Duration::from_millis(milliseconds),
                &mut places,
            );
        }
        assert!((places[0].y - 200.0).abs() < 0.001, "{places:?}");
        assert!(!glides.is_empty());
        glides.clear();
        assert!(glides.is_empty());
    }
}
