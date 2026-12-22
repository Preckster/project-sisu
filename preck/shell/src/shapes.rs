// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The four shapes of the site button, drawn as pictures (section 3.1 of
//! `docs/design/ux/site-button.md`, rules SB2, SB5 and SB6).
//!
//! The specification describes the shapes and says that "the look of the icons ... is set late and
//! in one place": this file is that place. Each shape is a few lines on a square of 1 by 1, and
//! [`coverage`] says, for a picture of any size, how much of each pixel they cover. The window
//! turns that into the colour of the palette; the test of rule SB6 (section 11.2, test ST2)
//! turns it into two values, drawn and not drawn, in each palette and at each scaling, and
//! compares every pair of shapes.
//!
//! No padlock and no tick (rule SB7): the shield is an outline with nothing in it.

use crate::site_button::Shape;

type Point = (f32, f32);

/// How thick the outline is, as part of the picture's side.
const STROKE: f32 = 0.10;
/// How thick the bar of the struck-through shield is. It is a little thicker than the outline,
/// so that it is seen at the smallest size.
const BAR: f32 = 0.14;
/// How wide the break in the outline is, on each side of the bar, as part of the picture's side.
const GAP: f32 = 0.07;

/// The outline of the shield: flat along the top, coming to a point at the bottom.
const SHIELD: [Point; 9] = [
    (0.16, 0.10),
    (0.84, 0.10),
    (0.84, 0.48),
    (0.78, 0.68),
    (0.64, 0.83),
    (0.50, 0.94),
    (0.36, 0.83),
    (0.22, 0.68),
    (0.16, 0.48),
];

/// The bar across the shield, from the upper left to the lower right. It reaches beyond the
/// outline at both ends.
const BAR_LINE: (Point, Point) = ((0.03, 0.04), (0.97, 0.96));

/// A triangle standing on its base.
const TRIANGLE: [Point; 3] = [(0.50, 0.08), (0.96, 0.90), (0.04, 0.90)];

/// An upright rectangle with one corner folded over.
const PAGE: [Point; 5] = [
    (0.22, 0.06),
    (0.60, 0.06),
    (0.80, 0.26),
    (0.80, 0.94),
    (0.22, 0.94),
];
const FOLD: [Point; 3] = [(0.60, 0.06), (0.60, 0.26), (0.80, 0.26)];

/// The lines of a shape, each as the points it passes through, and whether it closes on its
/// first point.
fn lines(shape: Shape) -> Vec<(Vec<Point>, bool)> {
    match shape {
        Shape::Shield | Shape::ShieldStruck => vec![(SHIELD.to_vec(), true)],
        Shape::Warning => vec![
            (TRIANGLE.to_vec(), true),
            // The exclamation mark: a stroke, and a dot under it.
            (vec![(0.50, 0.38), (0.50, 0.62)], false),
            (vec![(0.50, 0.76), (0.50, 0.77)], false),
        ],
        Shape::Page => vec![(PAGE.to_vec(), true), (FOLD.to_vec(), false)],
    }
}

/// How far a point is from a line segment.
fn distance_to_segment(point: Point, from: Point, to: Point) -> f32 {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let length = dx * dx + dy * dy;
    let along = if length == 0.0 {
        0.0
    } else {
        (((point.0 - from.0) * dx + (point.1 - from.1) * dy) / length).clamp(0.0, 1.0)
    };
    let (nearest_x, nearest_y) = (from.0 + along * dx, from.1 + along * dy);
    ((point.0 - nearest_x).powi(2) + (point.1 - nearest_y).powi(2)).sqrt()
}

/// Whether a point of the unit square is drawn.
fn drawn_at(shape: Shape, point: Point) -> bool {
    let near_a_line = lines(shape).iter().any(|(points, closed)| {
        let count = points.len();
        let segments = if *closed { count } else { count - 1 };
        (0..segments).any(|index| {
            distance_to_segment(point, points[index], points[(index + 1) % count]) <= STROKE / 2.0
        })
    });
    if shape == Shape::ShieldStruck {
        let to_bar = distance_to_segment(point, BAR_LINE.0, BAR_LINE.1);
        // The bar, and the outline broken where the bar crosses it.
        return to_bar <= BAR / 2.0 || (near_a_line && to_bar > BAR / 2.0 + GAP);
    }
    near_a_line
}

/// How much of each pixel of a picture `size` pixels on a side the shape covers, from 0 (none)
/// to 255 (all), row by row from the top. Each pixel is looked at in a grid of 4 by 4.
pub fn coverage(shape: Shape, size: u32) -> Vec<u8> {
    const GRID: u32 = 4;
    let side = size.max(1);
    let mut picture = Vec::with_capacity((side * side) as usize);
    for row in 0..side {
        for column in 0..side {
            let mut inside = 0u32;
            for sub_row in 0..GRID {
                for sub_column in 0..GRID {
                    let x = (column as f32 + (sub_column as f32 + 0.5) / GRID as f32) / side as f32;
                    let y = (row as f32 + (sub_row as f32 + 0.5) / GRID as f32) / side as f32;
                    if drawn_at(shape, (x, y)) {
                        inside += 1;
                    }
                }
            }
            picture.push((inside * 255 / (GRID * GRID)) as u8);
        }
    }
    picture
}

/// The shape as RGBA pixels, in one colour whose opacity is the coverage, for the window to draw.
pub fn rgba(shape: Shape, size: u32, colour: [u8; 3]) -> Vec<u8> {
    coverage(shape, size)
        .into_iter()
        .flat_map(|alpha| [colour[0], colour[1], colour[2], alpha])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::look::{Colours, Role, Scheme, System, Variant};

    /// The side of the button's picture in logical pixels, and the scalings that section 11.2
    /// asks for.
    const SIDE: f32 = 20.0;
    const SCALES: [f32; 3] = [1.0, 1.5, 2.0];

    fn luminance(colour: [u8; 4]) -> f32 {
        let channel = |value: u8| {
            let value = f32::from(value) / 255.0;
            if value <= 0.03928 {
                value / 12.92
            } else {
                ((value + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(colour[0]) + 0.7152 * channel(colour[1]) + 0.0722 * channel(colour[2])
    }

    /// The test of section 11.2: draw the shape in the palette's colour on the palette's field,
    /// and reduce the picture to two values, drawn or not drawn.
    fn two_values(shape: Shape, size: u32, variant: Variant) -> Vec<bool> {
        let colours = Colours::new(Scheme::Fjord, variant, &System::default());
        let (shape_colour, field) = (colours.get(Role::Shape), colours.get(Role::Field));
        let (light, dark) = (luminance(shape_colour), luminance(field));
        coverage(shape, size)
            .into_iter()
            .map(|alpha| {
                // The pixel as it is on screen: the shape's colour over the field.
                let share = f32::from(alpha) / 255.0;
                let shown = light * share + dark * (1.0 - share);
                (shown - dark).abs() * 2.0 >= (light - dark).abs()
            })
            .collect()
    }

    #[test]
    fn the_four_shapes_differ_without_colour() {
        for variant in Variant::ALL {
            for scale in SCALES {
                let size = (SIDE * scale).round() as u32;
                let pictures: Vec<(Shape, Vec<bool>)> = Shape::ALL
                    .iter()
                    .map(|shape| (*shape, two_values(*shape, size, variant)))
                    .collect();
                for (shape, picture) in &pictures {
                    assert!(
                        picture.iter().any(|drawn| *drawn),
                        "{shape:?} draws nothing in {variant:?} at {scale}"
                    );
                }
                for (index, (one, first)) in pictures.iter().enumerate() {
                    for (other, second) in &pictures[index + 1..] {
                        let differ = first.iter().zip(second).filter(|(a, b)| a != b).count();
                        let smaller = first
                            .iter()
                            .filter(|drawn| **drawn)
                            .count()
                            .min(second.iter().filter(|drawn| **drawn).count());
                        // A fifth of the pixels drawn in the smaller of the two.
                        assert!(
                            differ * 5 >= smaller,
                            "{one:?} and {other:?} differ in {differ} pixels, and the smaller draws \
                             {smaller}, in {variant:?} at {scale}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn the_bar_counts_as_a_difference_at_the_smallest_size() {
        // The shield and the struck-through shield are the two that are most alike.
        let size = 16;
        let shield = two_values(Shape::Shield, size, Variant::Light);
        let struck = two_values(Shape::ShieldStruck, size, Variant::Light);
        let differ = shield.iter().zip(&struck).filter(|(a, b)| a != b).count();
        let smaller = shield
            .iter()
            .filter(|drawn| **drawn)
            .count()
            .min(struck.iter().filter(|drawn| **drawn).count());
        assert!(differ * 5 >= smaller, "{differ} against {smaller}");
    }

    #[test]
    fn the_shield_has_nothing_inside_it() {
        // No padlock and no tick (rule SB7): the middle of the shield is not drawn.
        let size = 40;
        let picture = coverage(Shape::Shield, size);
        let middle = (size * 4 / 10..size * 6 / 10)
            .flat_map(|row| (size * 4 / 10..size * 6 / 10).map(move |column| (row, column)));
        for (row, column) in middle {
            assert_eq!(picture[(row * size + column) as usize], 0);
        }
    }

    #[test]
    fn the_outline_is_broken_where_the_bar_crosses_it() {
        // At the middle of the shield's top edge the outline is drawn; where the bar crosses the
        // top edge, on its upper left, it is not, apart from the bar itself.
        let size = 100;
        let at = |x: f32, y: f32| {
            coverage(Shape::ShieldStruck, size)
                [((y * size as f32) as u32 * size + (x * size as f32) as u32) as usize]
        };
        // The top edge, away from the bar.
        assert!(at(0.80, 0.10) > 200);
        // Beside the bar, on the outline's line: the break.
        assert_eq!(at(0.24, 0.10), 0);
        // The bar itself reaches beyond the outline at its ends.
        assert!(at(0.06, 0.07) > 200);
    }

    #[test]
    fn the_pictures_are_the_size_asked_for_and_in_one_colour() {
        for shape in Shape::ALL {
            let pixels = rgba(shape, 24, [10, 20, 30]);
            assert_eq!(pixels.len(), 24 * 24 * 4);
            assert!(pixels.chunks(4).all(|pixel| pixel[..3] == [10, 20, 30]));
        }
    }
}
