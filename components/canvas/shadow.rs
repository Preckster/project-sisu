// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The blur of a canvas shadow.
//!
//! <https://html.spec.whatwg.org/multipage/#when-shadows-are-drawn>
//!
//! A shadow is the alpha channel of the shape, moved by the shadow offset and blurred with a
//! Gaussian whose standard deviation is half of `shadowBlur`. The blur here is done on the CPU,
//! in two passes (rows, then columns), and never holds more than the output and one line of
//! the source in memory, so the memory it needs depends on the size of the output (what is
//! visible on the canvas) and not on the size of the shape.
//!
//! A standard deviation below 2 is blurred with the Gaussian itself, a larger one with three
//! box blurs, as the Filter Effects specification allows
//! (<https://drafts.fxtf.org/filter-effects/#feGaussianBlurElement>). That is within 3 % of
//! the Gaussian, and its kernel reaches 2.8 standard deviations to each side, so it never
//! needs a source that reaches further than the three standard deviations that
//! `canvas_data::shadow_source_rect` provides.

use euclid::default::{Rect, Size2D};

/// The largest standard deviation of the blur of a shadow. Firefox caps a canvas shadow's
/// standard deviation at the same value, "to avoid overly large temp surfaces".
pub(crate) const MAX_SHADOW_BLUR_SIGMA: f64 = 100.0;

/// The standard deviation of the blur of `shadowBlur`: half of it, and at most
/// [`MAX_SHADOW_BLUR_SIGMA`]. It is zero for anything that is not a positive number.
pub(crate) fn shadow_blur_sigma(shadow_blur: f64) -> f64 {
    if shadow_blur > 0.0 {
        (shadow_blur / 2.0).min(MAX_SHADOW_BLUR_SIGMA)
    } else {
        0.0
    }
}

/// From this standard deviation on, three box blurs stand in for the Gaussian.
const MIN_SIGMA_FOR_BOX_BLUR: f64 = 2.0;

/// How a line of samples is blurred.
enum LineBlur {
    /// No blur: the line is left as it is.
    Identity,
    /// A convolution with a kernel (sampled Gaussian, normalised), `2 * reach + 1` long.
    Kernel(Vec<f32>),
    /// Three box blurs. Each is the number of samples before and after the one it is for that
    /// the box covers.
    Boxes([(usize, usize); 3]),
}

impl LineBlur {
    fn new(sigma: f64) -> Self {
        if sigma.is_nan() || sigma <= 0.0 {
            return Self::Identity;
        }
        if sigma < MIN_SIGMA_FOR_BOX_BLUR {
            let reach = (sigma * 3.0).ceil() as i32;
            let mut kernel: Vec<f32> = (-reach..=reach)
                .map(|i| (-(i as f64).powi(2) / (2.0 * sigma * sigma)).exp() as f32)
                .collect();
            let sum: f32 = kernel.iter().sum();
            kernel.iter_mut().for_each(|weight| *weight /= sum);
            return Self::Kernel(kernel);
        }
        // <https://drafts.fxtf.org/filter-effects/#feGaussianBlurElement>
        let d = (sigma * 3.0 * (2.0 * std::f64::consts::PI).sqrt() / 4.0 + 0.5).floor() as usize;
        if d % 2 == 1 {
            Self::Boxes([((d - 1) / 2, (d - 1) / 2); 3])
        } else {
            // Two boxes of an even size, one moved to each side, and one of the next, odd,
            // size in the middle.
            Self::Boxes([(d / 2, d / 2 - 1), (d / 2 - 1, d / 2), (d / 2, d / 2)])
        }
    }

    /// How many samples to each side of a sample the blur takes in.
    fn reach(&self) -> usize {
        match self {
            Self::Identity => 0,
            Self::Kernel(kernel) => kernel.len() / 2,
            Self::Boxes(boxes) => boxes
                .iter()
                .map(|(before, _)| before)
                .sum::<usize>()
                .max(boxes.iter().map(|(_, after)| after).sum::<usize>()),
        }
    }

    /// Blurs `line` in place. The samples outside of it count as zero, so it must have
    /// [`Self::reach`] zeros at both ends if the blur is to reach into them. `scratch` is a
    /// slice of the same length.
    fn apply(&self, line: &mut [f32], scratch: &mut [f32]) {
        match self {
            Self::Identity => {},
            Self::Kernel(kernel) => {
                let reach = kernel.len() / 2;
                for (i, out) in scratch.iter_mut().enumerate() {
                    let first = i.saturating_sub(reach);
                    let last = (i + reach).min(line.len() - 1);
                    *out = line[first..=last]
                        .iter()
                        .zip(&kernel[first + reach - i..])
                        .map(|(sample, weight)| sample * weight)
                        .sum();
                }
                line.copy_from_slice(scratch);
            },
            Self::Boxes(boxes) => {
                for &(before, after) in boxes {
                    box_blur(line, scratch, before, after);
                    line.copy_from_slice(scratch);
                }
            },
        }
    }
}

/// `output[i]` is the mean of `input[i - before..=i + after]`, with zeros outside of `input`.
fn box_blur(input: &[f32], output: &mut [f32], before: usize, after: usize) {
    let len = input.len();
    let scale = 1.0 / (before + after + 1) as f64;
    // The sum is kept in an `f64`: an `f32` loses what it adds and takes off again on a long line.
    let mut sum: f64 = input[..(after + 1).min(len)]
        .iter()
        .map(|&s| s as f64)
        .sum();
    for (i, out) in output.iter_mut().enumerate() {
        *out = (sum * scale) as f32;
        if let Some(&entering) = input.get(i + after + 1) {
            sum += entering as f64;
        }
        if i >= before {
            sum -= input[i - before] as f64;
        }
    }
}

/// How many pixels the blur of a shadow with the standard deviation `sigma` reaches to each
/// side of the shape.
pub(crate) fn blur_reach(sigma: f64) -> usize {
    LineBlur::new(sigma.min(MAX_SHADOW_BLUR_SIGMA)).reach()
}

/// Blurs the alpha channel of `source` and returns the pixels of `output` of it, row by row.
///
/// - `source` holds `source_size` pixels of 4 bytes, the alpha channel the last of them. What is
///   outside of the source counts as transparent.
/// - `sigma` is the standard deviation of the Gaussian blur, in pixels (it is capped at
///   [`MAX_SHADOW_BLUR_SIGMA`]).
/// - `output` is in the coordinates of the source, and may reach out of it by [`blur_reach`].
///
/// The memory used is `output.width * source_size.height` bytes, and lines of the source.
pub(crate) fn blurred_alpha(
    source: &[u8],
    source_size: Size2D<usize>,
    sigma: f64,
    output: Rect<i32>,
) -> Vec<u8> {
    debug_assert_eq!(source.len(), source_size.width * source_size.height * 4);
    let blur = LineBlur::new(sigma.min(MAX_SHADOW_BLUR_SIGMA));
    let reach = blur.reach();
    let output_width = output.size.width.max(0) as usize;
    let output_height = output.size.height.max(0) as usize;
    let mut result = vec![0u8; output_width * output_height];
    if result.is_empty() || source_size.width == 0 || source_size.height == 0 {
        return result;
    }

    // Pass 1: the rows of the source, blurred and cut down to the columns of the output.
    let mut rows = vec![0u8; output_width * source_size.height];
    let mut line = vec![0.0f32; source_size.width + 2 * reach];
    let mut scratch = vec![0.0f32; line.len()];
    for (y, row) in rows.chunks_exact_mut(output_width).enumerate() {
        let source_row = &source[y * source_size.width * 4..][..source_size.width * 4];
        let (pixels, _) = source_row.as_chunks::<4>();
        if pixels.iter().all(|pixel| pixel[3] == 0) {
            continue;
        }
        line.fill(0.0);
        for (sample, pixel) in line[reach..].iter_mut().zip(pixels) {
            *sample = pixel[3] as f32;
        }
        blur.apply(&mut line, &mut scratch);
        for (x, out) in row.iter_mut().enumerate() {
            // The column `output.origin.x + x` of the source is `reach` further in the line.
            let index = output.origin.x + x as i32 + reach as i32;
            *out = line[index as usize].round().clamp(0.0, 255.0) as u8;
        }
    }

    // Pass 2: the columns of those rows, blurred and cut down to the rows of the output.
    let mut line = vec![0.0f32; source_size.height + 2 * reach];
    let mut scratch = vec![0.0f32; line.len()];
    for x in 0..output_width {
        line.fill(0.0);
        let mut any = false;
        for (sample, row) in line[reach..]
            .iter_mut()
            .zip(rows.chunks_exact(output_width))
        {
            *sample = row[x] as f32;
            any |= row[x] != 0;
        }
        if !any {
            continue;
        }
        blur.apply(&mut line, &mut scratch);
        for y in 0..output_height {
            let index = output.origin.y + y as i32 + reach as i32;
            result[y * output_width + x] = line[index as usize].round().clamp(0.0, 255.0) as u8;
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use euclid::default::{Point2D, Rect, Size2D};

    use super::*;

    /// A source of `width` × `height` pixels, with the alpha of each given by `alpha`.
    fn source(width: usize, height: usize, alpha: impl Fn(usize, usize) -> u8) -> Vec<u8> {
        let mut source = vec![0; width * height * 4];
        for y in 0..height {
            for x in 0..width {
                source[(y * width + x) * 4 + 3] = alpha(x, y);
            }
        }
        source
    }

    fn rect(x: i32, y: i32, width: i32, height: i32) -> Rect<i32> {
        Rect::new(Point2D::new(x, y), Size2D::new(width, height))
    }

    #[test]
    fn sigma_of_the_blur_is_half_of_it_and_capped() {
        assert_eq!(shadow_blur_sigma(0.0), 0.0);
        assert_eq!(shadow_blur_sigma(-5.0), 0.0);
        assert_eq!(shadow_blur_sigma(f64::NAN), 0.0);
        assert_eq!(shadow_blur_sigma(30.0), 15.0);
        assert_eq!(shadow_blur_sigma(200.0), 100.0);
        assert_eq!(shadow_blur_sigma(f64::MAX), 100.0);
    }

    #[test]
    fn the_blur_reaches_no_further_than_three_standard_deviations() {
        for tenth in 1..=1000 {
            let sigma = tenth as f64 / 10.0;
            let reach = blur_reach(sigma);
            assert!(
                reach as f64 <= (sigma * 3.0).ceil(),
                "sigma {sigma} reaches {reach}"
            );
        }
        assert_eq!(blur_reach(0.0), 0);
        assert_eq!(blur_reach(1.0e9), blur_reach(MAX_SHADOW_BLUR_SIGMA));
    }

    #[test]
    fn no_blur_copies_the_alpha_channel() {
        let source = source(4, 3, |x, y| (x * 10 + y) as u8);
        let output = blurred_alpha(&source, Size2D::new(4, 3), 0.0, rect(0, 0, 4, 3));
        let expected: Vec<u8> = (0..3)
            .flat_map(|y| (0..4).map(move |x| (x * 10 + y) as u8))
            .collect();
        assert_eq!(output, expected);
    }

    #[test]
    fn output_is_the_part_of_the_blur_that_was_asked_for() {
        let source = source(6, 6, |x, y| if (x, y) == (2, 3) { 255 } else { 0 });
        let all = blurred_alpha(&source, Size2D::new(6, 6), 1.0, rect(-3, -3, 12, 12));
        let part = blurred_alpha(&source, Size2D::new(6, 6), 1.0, rect(1, 2, 3, 2));
        for y in 0..2usize {
            for x in 0..3usize {
                assert_eq!(part[y * 3 + x], all[(y + 5) * 12 + x + 4]);
            }
        }
    }

    /// The weight of the Gaussian that lies to the left of `x`, for a standard deviation of 1
    /// (Abramowitz and Stegun 7.1.26).
    fn normal_cdf(x: f64) -> f64 {
        let t = 1.0 / (1.0 + 0.3275911 * (x.abs() / std::f64::consts::SQRT_2));
        let poly = t *
            (0.254829592 +
                t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))));
        let erf = 1.0 - poly * (-(x * x) / 2.0).exp();
        0.5 * (1.0 + erf.copysign(x))
    }

    /// The test of `shadowBlur_gaussian_tolerance.1.html` asks for a Gaussian within 5 %. Here
    /// the edge of a large square is blurred with every standard deviation that the test and
    /// the pages after it are likely to use, and the result is held to 4 % (10 of 255).
    #[test]
    fn blurred_edge_is_a_gaussian() {
        for sigma in [1.0, 1.9, 2.0, 3.0, 7.5, 15.0, 33.3, 60.0, 100.0] {
            let reach = blur_reach(sigma) as i32;
            // A square from the left and top of the source up to (edge, edge), as far from
            // the source's own edges as the blur reaches, and the output is the area around
            // the square's corner that the blur reaches.
            let edge = 2 * reach + 4;
            let size = edge as usize + 1;
            let source = source(size, size, |x, y| {
                if (x as i32) < edge && (y as i32) < edge {
                    255
                } else {
                    0
                }
            });
            let output = rect(
                edge - reach - 1,
                edge - reach - 1,
                2 * reach + 2,
                2 * reach + 2,
            );
            let alpha = blurred_alpha(&source, Size2D::new(size, size), sigma, output);
            let mut worst = 0.0f64;
            for y in 0..output.size.height {
                for x in 0..output.size.width {
                    let sx = (output.origin.x + x) as f64 + 0.5 - edge as f64;
                    let sy = (output.origin.y + y) as f64 + 0.5 - edge as f64;
                    // The pixels to the left of `edge` were set; the Gaussian's weight on them.
                    let expected = normal_cdf(-sx / sigma) * normal_cdf(-sy / sigma);
                    let actual = alpha[(y * output.size.width + x) as usize] as f64 / 255.0;
                    worst = worst.max((actual - expected).abs());
                }
            }
            assert!(
                worst < 10.0 / 255.0,
                "sigma {sigma}: the blur is {} of 255 away from the Gaussian",
                worst * 255.0
            );
        }
    }

    #[test]
    fn blur_keeps_the_total_alpha() {
        let source = source(40, 40, |x, y| {
            if (15..25).contains(&x) && (15..25).contains(&y) {
                255
            } else {
                0
            }
        });
        for sigma in [1.0, 4.0, 5.0] {
            let reach = blur_reach(sigma) as i32;
            let output = rect(-reach, -reach, 40 + 2 * reach, 40 + 2 * reach);
            let alpha = blurred_alpha(&source, Size2D::new(40, 40), sigma, output);
            let total: u64 = alpha.iter().map(|&a| a as u64).sum();
            let expected = 100 * 255;
            let error = total.abs_diff(expected) as f64 / expected as f64;
            assert!(error < 0.01, "sigma {sigma}: the total changed by {error}");
        }
    }

    #[test]
    fn empty_source_or_output_gives_nothing() {
        assert!(
            blurred_alpha(&[], Size2D::new(0, 0), 3.0, rect(0, 0, 4, 4))
                .iter()
                .all(|&a| a == 0)
        );
        assert!(blurred_alpha(&[0; 16], Size2D::new(2, 2), 3.0, rect(0, 0, 0, 4)).is_empty());
    }
}
