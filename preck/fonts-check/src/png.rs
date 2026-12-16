// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! A comparison of two screenshots, for the page-level check of the font swap.

use std::fmt;
use std::path::Path;

use image::RgbaImage;

/// How two screenshots of the same size differ.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Difference {
    /// Pixels where any channel differs.
    pub differing_pixels: u64,
    /// Pixels in each image.
    pub total_pixels: u64,
    /// The largest difference in any channel of any pixel, 0 to 255.
    pub max_channel_delta: u8,
    /// The sum of the differences of all channels of all pixels, which a small count of pixels
    /// that differ a lot cannot be mistaken for by a large count that differ a little.
    pub total_channel_delta: u64,
}

impl Difference {
    /// Whether the images are the same, pixel for pixel.
    pub fn is_identical(&self) -> bool {
        self.differing_pixels == 0
    }

    /// Whether the difference is within the given limits.
    pub fn is_within(&self, max_pixels: u64, max_channel_delta: u8) -> bool {
        self.differing_pixels <= max_pixels && self.max_channel_delta <= max_channel_delta
    }
}

impl fmt::Display for Difference {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} of {} pixels differ; largest difference in a channel: {}; sum of differences: {}",
            self.differing_pixels,
            self.total_pixels,
            self.max_channel_delta,
            self.total_channel_delta
        )
    }
}

/// Compares two images of the same size. `None` if the sizes differ.
pub fn compare(a: &RgbaImage, b: &RgbaImage) -> Option<Difference> {
    if a.dimensions() != b.dimensions() {
        return None;
    }
    let mut difference = Difference {
        total_pixels: u64::from(a.width()) * u64::from(a.height()),
        ..Difference::default()
    };
    for (pixel_a, pixel_b) in a.pixels().zip(b.pixels()) {
        let mut differs = false;
        for (channel_a, channel_b) in pixel_a.0.iter().zip(pixel_b.0.iter()) {
            let delta = channel_a.abs_diff(*channel_b);
            if delta != 0 {
                differs = true;
                difference.max_channel_delta = difference.max_channel_delta.max(delta);
                difference.total_channel_delta += u64::from(delta);
            }
        }
        if differs {
            difference.differing_pixels += 1;
        }
    }
    Some(difference)
}

/// Compares two image files, usually PNG screenshots.
pub fn compare_files(a: &Path, b: &Path) -> Result<Difference, String> {
    let open = |path: &Path| {
        image::open(path)
            .map(|image| image.to_rgba8())
            .map_err(|error| format!("cannot read {}: {error}", path.display()))
    };
    let (image_a, image_b) = (open(a)?, open(b)?);
    compare(&image_a, &image_b).ok_or_else(|| {
        format!(
            "the images differ in size: {}x{} and {}x{}",
            image_a.width(),
            image_a.height(),
            image_b.width(),
            image_b.height()
        )
    })
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;

    fn grey(width: u32, height: u32) -> RgbaImage {
        RgbaImage::from_pixel(width, height, Rgba([128, 128, 128, 255]))
    }

    #[test]
    fn the_same_image_is_identical() {
        let difference = compare(&grey(4, 3), &grey(4, 3)).unwrap();
        assert!(difference.is_identical());
        assert_eq!(difference.total_pixels, 12);
        assert_eq!(difference.max_channel_delta, 0);
        assert!(difference.is_within(0, 0));
    }

    #[test]
    fn one_changed_channel_is_counted_once() {
        let mut changed = grey(4, 3);
        changed.put_pixel(1, 2, Rgba([128, 120, 128, 255]));
        let difference = compare(&grey(4, 3), &changed).unwrap();
        assert_eq!(difference.differing_pixels, 1);
        assert_eq!(difference.max_channel_delta, 8);
        assert_eq!(difference.total_channel_delta, 8);
        assert!(!difference.is_identical());
        assert!(difference.is_within(1, 8));
        assert!(!difference.is_within(0, 8));
        assert!(!difference.is_within(1, 7));
    }

    #[test]
    fn images_of_different_sizes_cannot_be_compared() {
        assert_eq!(compare(&grey(4, 3), &grey(3, 4)), None);
    }
}
