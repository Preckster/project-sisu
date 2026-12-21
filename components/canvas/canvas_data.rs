/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

use euclid::default::{Point2D, Rect, Size2D, Transform2D, Vector2D};
use malloc_size_of::MallocSizeOfOps;
use paint_api::CrossProcessPaintApi;
use pixels::Snapshot;
use profile_traits::mem::Report;
use servo_base::Epoch;
use servo_canvas_traits::canvas::*;
use webrender_api::ImageKey;

use crate::backend::GenericDrawTarget;
use crate::shadow::shadow_blur_sigma;

// Asserts on WR texture cache update for zero sized image with raw data.
// https://github.com/servo/webrender/blob/main/webrender/src/texture_cache.rs#L1475
const MIN_WR_IMAGE_SIZE: Size2D<u64> = Size2D::new(1, 1);

#[derive(Clone, Copy)]
pub(crate) enum Filter {
    Bilinear,
    Nearest,
}

pub(crate) struct CanvasData<DrawTarget: GenericDrawTarget> {
    draw_target: DrawTarget,
    paint_api: CrossProcessPaintApi,
    image_key: Option<ImageKey>,
}

impl<DrawTarget: GenericDrawTarget> CanvasData<DrawTarget> {
    pub(crate) fn new(
        size: Size2D<u64>,
        paint_api: CrossProcessPaintApi,
    ) -> CanvasData<DrawTarget> {
        CanvasData {
            draw_target: DrawTarget::new(size.max(MIN_WR_IMAGE_SIZE).cast()),
            paint_api,
            image_key: None,
        }
    }

    pub(crate) fn set_image_key(&mut self, image_key: ImageKey) {
        let (descriptor, data) = self.draw_target.image_descriptor_and_serializable_data();
        self.paint_api.add_image(image_key, descriptor, data, false);

        if let Some(old_image_key) = self.image_key.replace(image_key) {
            self.paint_api.delete_image(old_image_key);
        }
    }

    /// Returns memory-usage reports for a canvas.
    ///
    /// Called once for each canvas during memory reporting.
    pub(crate) fn collect_memory_report(
        &self,
        canvas_id: CanvasId,
        ops: &mut MallocSizeOfOps,
    ) -> Vec<Report> {
        let dimensions = self.draw_target.get_size();
        let canvas_info_string = format!(
            "canvas(id={}, {}x{})",
            canvas_id.0, dimensions.width, dimensions.height
        );
        self.draw_target
            .canvas_store_sizes(ops)
            .unwrap_or_default()
            .into_iter()
            .map(|canvas_store_type| Report {
                path: profile_traits::path!["canvas", canvas_info_string, canvas_store_type.name],
                kind: canvas_store_type.kind,
                size: canvas_store_type.size,
            })
            .collect()
    }

    #[expect(clippy::too_many_arguments)]
    pub(crate) fn draw_image(
        &mut self,
        snapshot: Snapshot,
        dest_rect: Rect<f64>,
        source_rect: Rect<f64>,
        smoothing_enabled: bool,
        shadow_options: ShadowOptions,
        composition_options: CompositionOptions,
        transform: Transform2D<f64>,
    ) {
        // We round up the floating pixel values to draw the pixels
        let source_rect = source_rect.ceil();
        // It discards the extra pixels (if any) that won't be painted
        let snapshot = if Rect::from_size(snapshot.size().to_f64()).contains_rect(&source_rect) {
            snapshot.get_rect(source_rect.to_u32())
        } else {
            snapshot
        };

        if shadow_options.need_to_draw_shadow() {
            let snapshot = snapshot.clone();
            self.draw_shadow(
                &dest_rect,
                None,
                &shadow_options,
                composition_options,
                transform,
                |draw_target, composition_options, transform| {
                    write_image::<DrawTarget>(
                        draw_target,
                        snapshot,
                        dest_rect,
                        smoothing_enabled,
                        composition_options,
                        transform,
                    );
                },
            );
        }
        write_image::<DrawTarget>(
            &mut self.draw_target,
            snapshot,
            dest_rect,
            smoothing_enabled,
            composition_options,
            transform,
        );
    }

    pub(crate) fn fill_text(
        &mut self,
        text_bounds: Rect<f64>,
        text_runs: Vec<TextRun>,
        fill_or_stroke_style: FillOrStrokeStyle,
        shadow_options: ShadowOptions,
        composition_options: CompositionOptions,
        transform: Transform2D<f64>,
    ) {
        if shadow_options.need_to_draw_shadow() {
            self.draw_shadow(
                &text_ink_bounds(&text_runs),
                Some((&fill_or_stroke_style, &text_bounds)),
                &shadow_options,
                composition_options,
                transform,
                |draw_target, composition_options, transform| {
                    draw_target.fill_text(
                        &text_runs,
                        fill_or_stroke_style.clone(),
                        composition_options,
                        transform,
                    );
                },
            );
        }
        self.maybe_bound_shape_with_pattern(
            fill_or_stroke_style,
            composition_options,
            &text_bounds,
            transform,
            |self_, style| {
                self_
                    .draw_target
                    .fill_text(&text_runs, style, composition_options, transform);
            },
        );
    }

    pub(crate) fn stroke_text(
        &mut self,
        text_bounds: Rect<f64>,
        text_runs: Vec<TextRun>,
        fill_or_stroke_style: FillOrStrokeStyle,
        line_options: LineOptions,
        shadow_options: ShadowOptions,
        composition_options: CompositionOptions,
        transform: Transform2D<f64>,
    ) {
        if shadow_options.need_to_draw_shadow() {
            self.draw_shadow(
                &stroke_bounds(&text_ink_bounds(&text_runs), &line_options),
                Some((&fill_or_stroke_style, &text_bounds)),
                &shadow_options,
                composition_options,
                transform,
                |draw_target, composition_options, transform| {
                    draw_target.stroke_text(
                        &text_runs,
                        fill_or_stroke_style.clone(),
                        line_options.clone(),
                        composition_options,
                        transform,
                    );
                },
            );
        }
        self.maybe_bound_shape_with_pattern(
            fill_or_stroke_style,
            composition_options,
            &text_bounds,
            transform,
            |self_, style| {
                self_.draw_target.stroke_text(
                    &text_runs,
                    style,
                    line_options,
                    composition_options,
                    transform,
                );
            },
        );
    }

    pub(crate) fn fill_rect(
        &mut self,
        rect: &Rect<f32>,
        style: FillOrStrokeStyle,
        shadow_options: ShadowOptions,
        composition_options: CompositionOptions,
        transform: Transform2D<f64>,
    ) {
        if style.is_zero_size_gradient() {
            return; // Paint nothing if gradient size is zero.
        }

        if shadow_options.need_to_draw_shadow() {
            self.draw_shadow(
                &rect.cast(),
                Some((&style, &rect.cast())),
                &shadow_options,
                composition_options,
                transform,
                |draw_target, composition_options, transform| {
                    draw_target.fill_rect(rect, style.clone(), composition_options, transform);
                },
            );
        }
        self.maybe_bound_shape_with_pattern(
            style,
            composition_options,
            &rect.cast(),
            transform,
            |self_, style| {
                self_
                    .draw_target
                    .fill_rect(rect, style, composition_options, transform);
            },
        );
    }

    pub(crate) fn clear_rect(&mut self, rect: &Rect<f32>, transform: Transform2D<f64>) {
        self.draw_target.clear_rect(rect, transform);
    }

    pub(crate) fn stroke_rect(
        &mut self,
        rect: &Rect<f32>,
        style: FillOrStrokeStyle,
        line_options: LineOptions,
        shadow_options: ShadowOptions,
        composition_options: CompositionOptions,
        transform: Transform2D<f64>,
    ) {
        if style.is_zero_size_gradient() {
            return; // Paint nothing if gradient size is zero.
        }

        if shadow_options.need_to_draw_shadow() {
            self.draw_shadow(
                &stroke_bounds(&rect.cast(), &line_options),
                Some((&style, &rect.cast())),
                &shadow_options,
                composition_options,
                transform,
                |draw_target, composition_options, transform| {
                    draw_target.stroke_rect(
                        rect,
                        style.clone(),
                        line_options.clone(),
                        composition_options,
                        transform,
                    );
                },
            );
        }
        self.maybe_bound_shape_with_pattern(
            style,
            composition_options,
            &rect.cast(),
            transform,
            |self_, style| {
                self_.draw_target.stroke_rect(
                    rect,
                    style,
                    line_options,
                    composition_options,
                    transform,
                );
            },
        )
    }

    pub(crate) fn fill_path(
        &mut self,
        path: &Path,
        fill_rule: FillRule,
        style: FillOrStrokeStyle,
        shadow_options: ShadowOptions,
        composition_options: CompositionOptions,
        transform: Transform2D<f64>,
    ) {
        if style.is_zero_size_gradient() {
            return; // Paint nothing if gradient size is zero.
        }

        if shadow_options.need_to_draw_shadow() {
            self.draw_shadow(
                &path.bounding_box(),
                Some((&style, &path.bounding_box())),
                &shadow_options,
                composition_options,
                transform,
                |draw_target, composition_options, transform| {
                    draw_target.fill(
                        path,
                        fill_rule.clone(),
                        style.clone(),
                        composition_options,
                        transform,
                    );
                },
            );
        }
        self.maybe_bound_shape_with_pattern(
            style,
            composition_options,
            &path.bounding_box(),
            transform,
            |self_, style| {
                self_
                    .draw_target
                    .fill(path, fill_rule, style, composition_options, transform)
            },
        )
    }

    pub(crate) fn stroke_path(
        &mut self,
        path: &Path,
        style: FillOrStrokeStyle,
        line_options: LineOptions,
        shadow_options: ShadowOptions,
        composition_options: CompositionOptions,
        transform: Transform2D<f64>,
    ) {
        if style.is_zero_size_gradient() {
            return; // Paint nothing if gradient size is zero.
        }

        if shadow_options.need_to_draw_shadow() {
            self.draw_shadow(
                &stroke_bounds(&path.bounding_box(), &line_options),
                Some((&style, &path.bounding_box())),
                &shadow_options,
                composition_options,
                transform,
                |draw_target, composition_options, transform| {
                    draw_target.stroke(
                        path,
                        style.clone(),
                        line_options.clone(),
                        composition_options,
                        transform,
                    );
                },
            );
        }
        self.maybe_bound_shape_with_pattern(
            style,
            composition_options,
            &path.bounding_box(),
            transform,
            |self_, style| {
                self_
                    .draw_target
                    .stroke(path, style, line_options, composition_options, transform);
            },
        )
    }

    pub(crate) fn clip_path(
        &mut self,
        path: &Path,
        fill_rule: FillRule,
        transform: Transform2D<f64>,
    ) {
        self.draw_target.push_clip(path, fill_rule, transform);
    }

    /// <https://html.spec.whatwg.org/multipage/#reset-the-rendering-context-to-its-default-state>
    pub(crate) fn recreate(&mut self, size: Option<Size2D<u64>>) {
        let size = size
            .unwrap_or_else(|| self.draw_target.get_size().to_u64())
            .max(MIN_WR_IMAGE_SIZE);

        // Step 1. Clear canvas's bitmap to transparent black.
        self.draw_target = self
            .draw_target
            .create_similar_draw_target(&Size2D::new(size.width, size.height).cast());

        self.update_image_rendering(None);
    }

    /// Update image in WebRender
    pub(crate) fn update_image_rendering(&mut self, canvas_epoch: Option<Epoch>) {
        let Some(image_key) = self.image_key else {
            return;
        };

        let (descriptor, data) = {
            let _span =
                profile_traits::trace_span!("image_descriptor_and_serializable_data").entered();
            self.draw_target.image_descriptor_and_serializable_data()
        };

        self.paint_api
            .update_image(image_key, descriptor, data, canvas_epoch);
    }

    /// <https://html.spec.whatwg.org/multipage/#dom-context-2d-putimagedata>
    pub(crate) fn put_image_data(&mut self, snapshot: Snapshot, rect: Rect<u32>) {
        // The script keeps these equal; a process that has been taken over does not, and the
        // canvas thread, which every page shares, must not end at it (check 36, F39 (d)).
        if rect.size != snapshot.size() {
            log::warn!(
                "PutImageData: the rectangle {:?} is not the size of its image {:?}",
                rect.size,
                snapshot.size()
            );
            return;
        }
        let Some(source_surface) = self.draw_target.create_source_surface_from_data(snapshot)
        else {
            log::warn!("PutImageData: no surface can be made of the image");
            return;
        };
        self.draw_target.copy_surface(
            source_surface,
            Rect::from_size(rect.size.to_i32()),
            rect.origin.to_i32(),
        );
    }

    /// Draws the shadow of a shape (but not the shape): the alpha channel of the shape, moved
    /// by the offset of `shadow_options` and blurred, in the colour of `shadow_options`.
    ///
    /// `bounds` are the bounds of the shape, in the coordinates that `transform` takes to the
    /// canvas's. `draw_source` draws the shape on a surface of its own, as it is asked to by
    /// the arguments it gets: with the composition options (`source-over` with the alpha) and
    /// the transform that put it where the shadow's source is wanted. `pattern_bound` is the style
    /// of the shape and the bounds of the shape that the style's non-repeating bound is taken
    /// from (see [`Self::maybe_bound_shape_with_pattern`]), when the shape is drawn with one;
    /// the source is clipped to it as the shape is. The surface only holds
    /// the part of the shape that its shadow can carry onto the canvas (see
    /// [`shadow_source_rect`]), so its size depends on the canvas and not on the shape.
    ///
    /// <https://html.spec.whatwg.org/multipage/#when-shadows-are-drawn>
    fn draw_shadow<F>(
        &mut self,
        bounds: &Rect<f64>,
        pattern_bound: Option<(&FillOrStrokeStyle, &Rect<f64>)>,
        shadow_options: &ShadowOptions,
        composition_options: CompositionOptions,
        transform: Transform2D<f64>,
        draw_source: F,
    ) where
        F: FnOnce(&mut DrawTarget, CompositionOptions, Transform2D<f64>),
    {
        let device_bounds = transform.outer_transformed_rect(bounds);
        if !(device_bounds.origin.is_finite() && device_bounds.size.to_vector().is_finite()) {
            return;
        }
        let Some(source) = shadow_source_rect(
            &device_bounds,
            self.draw_target.get_size().cast(),
            shadow_options,
        ) else {
            return;
        };
        // The source is made of whole pixels. Its shadow is `offset` away, and the fraction of
        // that is drawn with the shape, which is antialiased for it, since a surface cannot
        // be put at a fraction of a pixel. The shape then needs one pixel more on each axis.
        let source = source.round_out();
        if source.is_empty() {
            return;
        }
        let offset = Vector2D::new(shadow_options.offset_x, shadow_options.offset_y);
        let whole_offset = offset.floor();
        let fraction = offset - whole_offset;
        let size = Size2D::new(source.size.width + 1., source.size.height + 1.)
            .min(Size2D::splat(MAX_DRAW_TARGET_SIZE));
        let mut shadow_source = self.draw_target.create_similar_draw_target(&size.to_i32());
        // The shadow's source is the shape with the alpha, and not the composition operation,
        // which is that of the shadow, and the shape.
        let source_options = CompositionOptions {
            alpha: composition_options.alpha,
            composition_operation: CompositionOrBlending::Composition(CompositionStyle::SourceOver),
        };
        let transform = transform.then(&Transform2D::translation(
            fraction.x - source.origin.x,
            fraction.y - source.origin.y,
        ));
        // A pattern that does not repeat limits the shape, and so its shadow, to the pattern.
        let pattern_clip = pattern_bound.and_then(|(style, path_bound_box)| {
            Self::pattern_bound_rect(style, composition_options, path_bound_box, transform)
        });
        if let Some(rect) = &pattern_clip {
            shadow_source.push_clip_rect(&rect.cast());
        }
        draw_source(&mut shadow_source, source_options, transform);
        if pattern_clip.is_some() {
            shadow_source.pop_clip();
        }
        self.draw_target.draw_shadow_of_surface(
            shadow_source.surface(),
            (source.origin + whole_offset).to_i32(),
            shadow_options,
            composition_options,
        );
    }

    /// The rectangle, in the coordinates that `transform` takes to the canvas's, that the
    /// non-repeating bound (either x, y, or both) of the given pattern limits the drawing of a
    /// shape to. `None` when nothing limits it.
    fn pattern_bound_rect(
        style: &FillOrStrokeStyle,
        composition_options: CompositionOptions,
        path_bound_box: &Rect<f64>,
        transform: Transform2D<f64>,
    ) -> Option<Rect<f64>> {
        let x_bound = style.x_bound();
        let y_bound = style.y_bound();
        // Clear operations are also unbounded.
        if matches!(
            composition_options.composition_operation,
            CompositionOrBlending::Composition(CompositionStyle::Clear)
        ) || (x_bound.is_none() && y_bound.is_none())
        {
            return None;
        }
        let rect = Rect::from_size(Size2D::new(
            x_bound.unwrap_or(path_bound_box.size.width.ceil() as u32),
            y_bound.unwrap_or(path_bound_box.size.height.ceil() as u32),
        ))
        .cast();
        Some(transform.outer_transformed_rect(&rect))
    }

    /// Push a clip to the draw target to respect the non-repeating bound (either x, y, or both)
    /// of the given pattern.
    fn maybe_bound_shape_with_pattern<F>(
        &mut self,
        style: FillOrStrokeStyle,
        composition_options: CompositionOptions,
        path_bound_box: &Rect<f64>,
        transform: Transform2D<f64>,
        draw_shape: F,
    ) where
        F: FnOnce(&mut Self, FillOrStrokeStyle),
    {
        let Some(rect) =
            Self::pattern_bound_rect(&style, composition_options, path_bound_box, transform)
        else {
            draw_shape(self, style);
            return;
        };
        self.draw_target.push_clip_rect(&rect.cast());
        draw_shape(self, style);
        self.draw_target.pop_clip();
    }

    /// It reads image data from the canvas
    /// canvas_size: The size of the canvas we're reading from
    /// read_rect: The area of the canvas we want to read from
    #[servo_tracing::instrument(skip_all)]
    pub(crate) fn read_pixels(&mut self, read_rect: Option<Rect<u32>>) -> Snapshot {
        let canvas_size: Size2D<u32> = self.draw_target.get_size().cast();

        if let Some(read_rect) = read_rect {
            // Only a rectangle that lies inside the canvas is read; the script clips it before
            // it asks, and a process that has been taken over does not. A rectangle that sticks
            // out (or one whose far corner does not fit in 32 bits) was an assertion in the
            // pixels crate or an overflow in euclid, which ended the canvas thread (check 36).
            let lies_inside = |origin: u32, length: u32, canvas: u32| {
                origin
                    .checked_add(length)
                    .is_some_and(|far_edge| far_edge <= canvas)
            };
            if read_rect.is_empty() ||
                !lies_inside(read_rect.origin.x, read_rect.size.width, canvas_size.width) ||
                !lies_inside(
                    read_rect.origin.y,
                    read_rect.size.height,
                    canvas_size.height,
                )
            {
                Snapshot::empty()
            } else {
                self.draw_target.snapshot().get_rect(read_rect)
            }
        } else {
            self.draw_target.snapshot()
        }
    }

    pub(crate) fn pop_clips(&mut self, clips: usize) {
        for _ in 0..clips {
            self.draw_target.pop_clip();
        }
    }
}

impl<D: GenericDrawTarget> Drop for CanvasData<D> {
    fn drop(&mut self) {
        if let Some(image_key) = self.image_key {
            self.paint_api.delete_image(image_key);
        }
    }
}

/// How far the blur of a shadow reaches, in standard deviations of its Gaussian. Less than
/// 0.14% of the weight lies further out on each side, which is under one step of an 8-bit
/// channel. The blur of [`crate::shadow`] reaches no further.
const SHADOW_BLUR_REACH_IN_SIGMAS: f64 = 3.0;

/// The largest width and height of a draw target.
const MAX_DRAW_TARGET_SIZE: f64 = u16::MAX as f64;

/// Returns the part of `shape_bounds` (the bounds of a shape, in canvas pixels) that the
/// shadow of the shape needs as its source, or `None` if no part of the shadow can reach the
/// canvas. The shadow of a pixel lands `shadow_options.offset_x` and `offset_y` away from it
/// and the blur spreads it by [`SHADOW_BLUR_REACH_IN_SIGMAS`] standard deviations, so the
/// source is needed only that far around the canvas.
///
/// <https://html.spec.whatwg.org/multipage/#when-shadows-are-drawn>
fn shadow_source_rect(
    shape_bounds: &Rect<f64>,
    canvas_size: Size2D<f64>,
    shadow_options: &ShadowOptions,
) -> Option<Rect<f64>> {
    // The standard deviation of the blur is half of `shadowBlur`, and at most 100.
    let sigma = shadow_blur_sigma(shadow_options.blur);
    let reach = (sigma * SHADOW_BLUR_REACH_IN_SIGMAS).ceil();
    let offset = Vector2D::new(shadow_options.offset_x, shadow_options.offset_y);
    let reachable = Rect::from_size(canvas_size)
        .translate(-offset)
        .inflate(reach, reach)
        .round_out();
    let source = shape_bounds.intersection(&reachable)?;
    Some(Rect::new(
        source.origin,
        source.size.min(Size2D::splat(MAX_DRAW_TARGET_SIZE)),
    ))
}

/// The bounds of the stroke of a shape that is within `bounds`. A stroke reaches half of the
/// line's width from the shape; a square cap reaches √2 times that, and a miter join as many
/// times as the miter limit says.
fn stroke_bounds(bounds: &Rect<f64>, line_options: &LineOptions) -> Rect<f64> {
    let join_factor = match line_options.join_style {
        LineJoinStyle::Miter => line_options.miter_limit.max(1.0),
        LineJoinStyle::Round | LineJoinStyle::Bevel => 1.0,
    };
    // `min` also takes care of a width that is not a number.
    let reach = (line_options.width / 2.0 * join_factor.max(std::f64::consts::SQRT_2)).min(1.0e9);
    bounds.inflate(reach, reach)
}

/// Bounds for the glyphs of `text_runs`, which hold their ink: the glyphs' origins, and two
/// ems around each of them. (The bounds that come with the text are those of the typographic
/// metrics of its first run, and not of the ink.)
fn text_ink_bounds(text_runs: &[TextRun]) -> Rect<f64> {
    let mut bounds: Option<Rect<f64>> = None;
    for text_run in text_runs {
        let em = text_run.pt_size as f64;
        for glyph in &text_run.glyphs_and_positions {
            let glyph_bounds =
                Rect::new(glyph.point.cast(), Size2D::zero()).inflate(2.0 * em, 2.0 * em);
            bounds = Some(bounds.map_or(glyph_bounds, |bounds| bounds.union(&glyph_bounds)));
        }
    }
    bounds.unwrap_or_default()
}

/// It writes an image to the destination target
/// draw_target: the destination target where the image_data will be copied
/// image_data: Pixel information of the image to be written. It takes RGBA8
/// image_size: The size of the image to be written
/// dest_rect: Area of the destination target where the pixels will be copied
/// smoothing_enabled: It determines if smoothing is applied to the image result
/// premultiply: Determines whenever the image data should be premultiplied or not
fn write_image<DrawTarget: GenericDrawTarget>(
    draw_target: &mut DrawTarget,
    snapshot: Snapshot,
    dest_rect: Rect<f64>,
    smoothing_enabled: bool,
    composition_options: CompositionOptions,
    transform: Transform2D<f64>,
) {
    if snapshot.size().is_empty() {
        return;
    }

    let image_rect = Rect::new(Point2D::zero(), snapshot.size().cast());

    // From spec https://html.spec.whatwg.org/multipage/#dom-context-2d-drawimage
    // When scaling up, if the imageSmoothingEnabled attribute is set to true, the user agent should attempt
    // to apply a smoothing algorithm to the image data when it is scaled.
    // Otherwise, the image must be rendered using nearest-neighbor interpolation.
    let filter = if smoothing_enabled {
        Filter::Bilinear
    } else {
        Filter::Nearest
    };

    let source_surface = draw_target
        .create_source_surface_from_data(snapshot)
        .unwrap();

    draw_target.draw_surface(
        source_surface,
        dest_rect,
        image_rect,
        filter,
        composition_options,
        transform,
    );
}

pub(crate) trait RectToi32 {
    fn ceil(&self) -> Rect<f64>;
}

impl RectToi32 for Rect<f64> {
    fn ceil(&self) -> Rect<f64> {
        Rect::new(
            Point2D::new(self.origin.x.ceil(), self.origin.y.ceil()),
            Size2D::new(self.size.width.ceil(), self.size.height.ceil()),
        )
    }
}

#[cfg(test)]
mod tests {
    use style::color::AbsoluteColor;

    use super::*;
    use crate::shadow::MAX_SHADOW_BLUR_SIGMA;

    fn shadow(offset_x: f64, offset_y: f64, blur: f64) -> ShadowOptions {
        ShadowOptions {
            offset_x,
            offset_y,
            blur,
            color: AbsoluteColor::BLACK,
        }
    }

    fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect<f64> {
        Rect::new(Point2D::new(x, y), Size2D::new(width, height))
    }

    /// The last case of `shadowBlur_gaussian_tolerance.1.html` fills a square with sides of
    /// 60,000 pixels that ends at the corner of a canvas of 400 pixels. A source surface for
    /// the whole square has 3,600,000,000 pixels.
    #[test]
    fn shadow_source_is_no_larger_than_the_shadow_can_reach() {
        let source = shadow_source_rect(
            &rect(-60000., -60000., 60000., 60000.),
            Size2D::new(400., 400.),
            &shadow(200., 200., 120.),
        );
        // The canvas moved back by the offset is (-200, -200) to (200, 200); a blur with a
        // standard deviation of 60 reaches 180 pixels further.
        assert_eq!(source, Some(rect(-380., -380., 380., 380.)));
    }

    #[test]
    fn shadow_source_of_a_shape_within_reach_is_the_whole_shape() {
        let shape = rect(10.5, 20.25, 30., 40.);
        let source = shadow_source_rect(&shape, Size2D::new(400., 400.), &shadow(5., -5., 0.));
        assert_eq!(source, Some(shape));
    }

    #[test]
    fn shadow_source_without_blur_is_the_canvas_moved_back_by_the_offset() {
        let source = shadow_source_rect(
            &rect(-1000., -1000., 2000., 2000.),
            Size2D::new(100., 50.),
            &shadow(30., -20., 0.),
        );
        assert_eq!(source, Some(rect(-30., 20., 100., 50.)));
    }

    #[test]
    fn no_shadow_source_when_the_shadow_cannot_reach_the_canvas() {
        // The shadow lands at (-900, -900) to (-800, -800), and the blur reaches 30 pixels.
        let source = shadow_source_rect(
            &rect(-1000., -1000., 100., 100.),
            Size2D::new(400., 400.),
            &shadow(100., 100., 20.),
        );
        assert_eq!(source, None);
        // The same shape with an offset that brings its shadow onto the canvas.
        let source = shadow_source_rect(
            &rect(-1000., -1000., 100., 100.),
            Size2D::new(400., 400.),
            &shadow(1000., 1000., 20.),
        );
        assert_eq!(source, Some(rect(-1000., -1000., 100., 100.)));
    }

    #[test]
    fn shadow_source_is_bounded_for_any_blur() {
        let reach = MAX_SHADOW_BLUR_SIGMA * SHADOW_BLUR_REACH_IN_SIGMAS;
        for blur in [200., 1.0e6, f64::MAX] {
            let source = shadow_source_rect(
                &rect(-1.0e9, -1.0e9, 2.0e9, 2.0e9),
                Size2D::new(400., 300.),
                &shadow(0., 0., blur),
            );
            assert_eq!(
                source,
                Some(rect(-reach, -reach, 400. + 2. * reach, 300. + 2. * reach))
            );
        }
    }

    /// A draw target larger than `u16::MAX` cannot be made.
    #[test]
    fn shadow_source_fits_in_a_draw_target() {
        let source = shadow_source_rect(
            &rect(-1.0e9, -1.0e9, 2.0e9, 2.0e9),
            Size2D::new(65535., 4000.),
            &shadow(0., 0., 200.),
        )
        .unwrap();
        assert_eq!(source.size, Size2D::new(65535., 4600.));
    }
}
