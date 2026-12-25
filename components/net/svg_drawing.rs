/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! A limit on the work that it is to draw an SVG picture at one size.
//!
//! `resvg` draws each group with an opacity, a filter, a mask or a clip path on a layer of its own,
//! and a pattern, a mask or a clip path again for each shape that has it. So a small file can need
//! minutes, and `resvg` has neither a limit nor a way to stop it.
//!
//! This walks through the picture in the order in which `resvg` does, without drawing anything, and
//! counts pixels, layers, filters and lines. It ends as soon as the count is beyond the limit. Where
//! it cannot know what `resvg` does, it takes the larger number. The figures behind the weights are
//! in `docs/measurements/svg-image-limits.md`.

use resvg::tiny_skia::{IntRect, Path, PathSegment, PathStroker, Point, Transform};
use resvg::usvg::filter::Filter;
use resvg::usvg::filtra_types::{Primitive, TransferFunction};
use resvg::usvg::{
    BaseGradient, BlendMode, ClipPath, ColorInterpolation, Group, Image, ImageKind, Mask, Node,
    Paint, Pattern, Stop, Stroke, Tree,
};

/// The largest amount of work that it may be to draw one SVG picture at one size.
///
/// One unit is about a tenth of a nanosecond in a release build.
pub(crate) const MAX_SVG_DRAWING: u64 = 40_000_000_000;

/// What an element costs beside everything else.
const NODE: u64 = 500;
/// What a layer costs beside its pixels.
const LAYER: u64 = 20_000;
/// A pixel of a layer: it is cleared, and drawn on the layer below.
const LAYER_PIXEL: u64 = 120;
/// The same if the layer is turned, or blended in a way that needs the exact pipeline.
const SLOW_LAYER_PIXEL: u64 = 190;
/// A pixel of a clip path: a layer, and a mask that is made of it and applied.
const CLIP_PIXEL: u64 = 60;
/// The same for a mask, which takes longer to make from the colours of its layer.
const MASK_PIXEL: u64 = 200;
/// What a pixel of a mask costs beside that if its colours are converted to linear ones.
const LINEAR_MASK_PIXEL: u64 = 150;
/// More for a clip path that has a clip path itself. Its layer is kept until the other one is
/// drawn, so without this a long chain of them could take gigabytes.
const HELD_PIXEL: u64 = 60;
/// A pixel of the tile of a pattern. Its shapes count for themselves, but a tile can be very large.
/// It takes half as long: this is for the memory.
const PATTERN_PIXEL: u64 = 120;
/// A pixel of the picture itself.
const CANVAS_PIXEL: u64 = 15;

/// What a shape costs beside its lines and pixels.
const SHAPE: u64 = 10_000;
/// A line or a curve of a shape.
const SEGMENT: u64 = 600;
/// A line or a curve that gets an outline, before the outline is known.
const STROKED_SEGMENT: u64 = 2_000;
/// A line or a curve of such an outline, beside what it costs as a part of a shape.
const OUTLINE_SEGMENT: u64 = 600;
/// A dash.
const DASH: u64 = 1_500;
/// The same limit as in `tiny_skia`, which draws nothing beyond it.
const MAX_DASHES: f64 = 1_000_000.0;
/// A number in the list of dashes, which is copied and added up for each shape.
const DASH_NUMBER: u64 = 50;
/// A piece of a curve with dashes. `tiny_skia` halves the curve until each piece is nearly
/// straight, and keeps all the pieces.
const CURVE_PIECE: u64 = 250;
/// It halves a curve at most 21 times.
const MAX_CURVE_PIECES: f64 = 2_097_152.0;
/// A row of pixels of a shape.
const ROW: u64 = 200;
/// A column of pixels of a shape. The count itself goes through all of them.
const COLUMN: u64 = 12;
/// The most rows or columns that a shape may have. The count keeps some numbers for each of them,
/// so without this a tile that is one pixel wide could take gigabytes.
const MAX_SIDE: u64 = 1_000_000;
/// A line that crosses one of the four rows that `tiny_skia` makes of each row of pixels.
const CROSSED_ROW: u64 = 250;
/// Two lines that may cross each other: `tiny_skia` keeps them in order, step by step.
const PAIR: u64 = 60;
/// A line of a shape that is put into its rows and columns.
const LINE: u64 = 100;
/// How many rows `tiny_skia` makes of each row of pixels.
const SUBROWS: usize = 4;
/// `tiny_skia` draws a layer that is larger than this in tiles, and each shape again for each tile.
const TILE: u32 = 8191;
/// A pixel along a line that is one pixel wide or less. It is drawn in two runs.
const HAIRLINE_PIXEL: u64 = 300;
/// One of the lines that a curve of that width is made of.
const HAIRLINE: u64 = 1_500;

/// A pixel, and a run of pixels at the edge of a shape, in one opaque colour.
const OPAQUE: Shader = Shader { pixel: 4, run: 200 };
/// The same for a colour that is not opaque, and for everything in a clip path.
const TRANSLUCENT: Shader = Shader {
    pixel: 40,
    run: 250,
};
/// The same for a pattern.
const PATTERN: Shader = Shader {
    pixel: 850,
    run: 3_000,
};
/// The same for a gradient, beside its stops.
const GRADIENT: Shader = Shader {
    pixel: 120,
    run: 800,
};
/// `tiny_skia` goes through all the stops for each run, and for each eight pixels.
const STOP: u64 = 50;
/// What a stop costs once for each shape.
const STOP_SETUP: u64 = 600;
/// A stop that `resvg` works out for a gradient between linear colours, here and when it draws.
const LINEAR_STOP: u64 = 3_000;
/// `resvg` halves the space between two stops at most this many times.
const MAX_LINEAR_DEPTH: u32 = 8;

/// A pixel of a filter: it is copied, and drawn on its layer at the end.
const FILTER_PIXEL: u64 = 60;
/// What each part of a filter costs beside its pixels.
const PRIMITIVE: u64 = 20_000;
/// A pixel of each part of a filter. Most parts take less time than this and `INPUT_PIXEL`. Those
/// two are for the memory: `filtra` keeps the result of a part for as long as another one needs it.
const PRIMITIVE_PIXEL: u64 = 60;
/// A pixel of each input of a part. Its colours are converted, and `filtra` keeps that result too.
const INPUT_PIXEL: u64 = 80;
/// `filtra` works on this many pixels of a row at a time, also if the row is shorter.
const FILTER_STEP: u64 = 8;
/// An earlier part. Its buffer is looked at to find a free one for a new part.
const EARLIER_PART: u64 = 30;
/// An input, beside its pixels.
const INPUT: u64 = 100;
/// A number in the table of a function of `feComponentTransfer`, which is made each time, or in the
/// matrix of `feConvolveMatrix`, which is copied.
const TABLE_VALUE: u64 = 6;
/// The 255 pieces that a function of the type `gamma` is made of.
const GAMMA: u64 = 65_000;
/// A blur beside its pixels: `filtra` works out the steps and the weights for its size.
const BLUR: u64 = 80_000;
const BLUR_PIXEL: u64 = 60;
/// A row and a column of a blur, which reads beyond the edges of its region.
const BLUR_ROW: u64 = 4_000;
const BLUR_COLUMN: u64 = 500;
/// More for the colour, the offset and the merge of `feDropShadow`.
const DROP_SHADOW_PIXEL: u64 = 60;
const BLEND_PIXEL: u64 = 60;
const TRANSFER_PIXEL: u64 = 100;
const COLOR_MATRIX_PIXEL: u64 = 30;
const DISPLACEMENT_PIXEL: u64 = 120;
const LIGHTING_PIXEL: u64 = 120;
const TILE_PIXEL: u64 = 20;
const OFFSET_PIXEL: u64 = 10;
/// For each input of `feMerge`.
const MERGE_PIXEL: u64 = 10;
const FLOOD_PIXEL: u64 = 20;
const MORPHOLOGY_PIXEL: u64 = 60;
/// A number of the matrix of `feConvolveMatrix`, for each pixel.
const MATRIX_STEP: u64 = 4;
/// A row of that matrix, for each pixel.
const MATRIX_ROW: u64 = 12;
/// `filtra` makes each row of pixels longer by the width of the matrix. This is one such pixel.
const MATRIX_BORDER: u64 = 60;
/// A pixel, 16 bytes, of the rows that `filtra` keeps: as many as the matrix has, each as long as a
/// row of the region and one of the matrix together. This is for the memory. Without it, a matrix
/// with very many rows could take gigabytes on a region of a single row.
const MATRIX_CELL: u64 = 600;
/// One octave of `feTurbulence` for each pixel, and its tables.
const OCTAVE: u64 = 140;
/// The octaves beyond these are left out.
const MAX_OCTAVES: u32 = 24;
const TURBULENCE: u64 = 160_000;

/// A pixel that such a picture is drawn on: a PNG, JPEG, GIF or WebP.
const IMAGE_PIXEL: u64 = 500;
/// A pixel of the picture itself. It is decoded again each time it is drawn.
const DECODED_PIXEL: u64 = 120;
/// The same for a WebP. One without loss takes the longest.
const DECODED_WEBP_PIXEL: u64 = 200;
/// A byte of such a picture.
const DECODED_BYTE: u64 = 100;
/// The pixels that the first frame of a GIF may have. Its size is not the size of the picture, and
/// the decoder stops at 50 MB.
const GIF_PIXELS: u64 = 50_000_000 / 4;

/// To draw the picture is more work than it may be.
#[derive(Debug, PartialEq)]
pub(crate) struct TooMuchWork;

type Result<T> = std::result::Result<T, TooMuchWork>;

/// Count the work that it is to draw `tree` with `transform` on `width` x `height` pixels. Returns
/// it, unless it is more than `limit`.
pub(crate) fn svg_drawing_work(
    tree: &Tree,
    transform: Transform,
    width: u32,
    height: u32,
    limit: u64,
) -> Result<u64> {
    let mut work = Work {
        left: limit,
        lines: Vec::new(),
        rows: Steps::default(),
        moving_rows: Steps::default(),
        moving_columns: Steps::default(),
    };
    let canvas = Canvas { width, height };
    work.take(canvas.pixels(), CANVAS_PIXEL)?;
    work.tree(tree, transform, canvas)?;
    Ok(limit - work.left)
}

/// The size of the picture or the layer that something is drawn on.
#[derive(Clone, Copy)]
struct Canvas {
    width: u32,
    height: u32,
}

impl Canvas {
    fn pixels(self) -> u64 {
        u64::from(self.width) * u64::from(self.height)
    }

    fn rect(self) -> Option<IntRect> {
        IntRect::from_xywh(0, 0, self.width, self.height)
    }

    fn tiles(self) -> u64 {
        u64::from(self.width.div_ceil(TILE)) * u64::from(self.height.div_ceil(TILE))
    }

    /// The largest region that `resvg` makes a layer for, as in its `max_filter_bbox`.
    fn largest_layer(self) -> Option<IntRect> {
        IntRect::from_xywh(
            i32::try_from(self.width).ok()?.checked_mul(-2)?,
            i32::try_from(self.height).ok()?.checked_mul(-2)?,
            self.width.checked_mul(5)?,
            self.height.checked_mul(5)?,
        )
    }
}

/// Where a layer may be, seen from the layer or the picture that it is drawn on.
#[derive(Clone, Copy)]
struct Bounds {
    /// For a layer with filters.
    largest: IntRect,
    /// For any other. What is outside is not seen.
    needed: IntRect,
}

impl Bounds {
    fn transform(self, transform: Transform) -> Option<Self> {
        let map = |rect: IntRect| rect.to_rect().transform(transform)?.round_out();
        Some(Bounds {
            largest: map(self.largest)?,
            needed: map(self.needed)?,
        })
    }
}

/// What it costs to fill a shape with something.
#[derive(Clone, Copy)]
struct Shader {
    pixel: u64,
    run: u64,
}

impl Shader {
    fn with_stops(self, stops: usize) -> Self {
        let stops = (stops as u64).saturating_mul(STOP);
        Shader {
            pixel: self.pixel + stops / 8,
            run: self.run + stops,
        }
    }
}

/// How large a part of a shape is, in pixels.
#[derive(Clone, Copy)]
struct Extent {
    left: f32,
    top: f32,
    right: f32,
    bottom: f32,
}

impl Extent {
    const EMPTY: Self = Extent {
        left: f32::INFINITY,
        top: f32::INFINITY,
        right: f32::NEG_INFINITY,
        bottom: f32::NEG_INFINITY,
    };

    fn of(points: &[Point]) -> Self {
        let mut extent = Self::EMPTY;
        for point in points {
            extent.add(*point);
        }
        extent
    }

    fn add(&mut self, point: Point) {
        self.left = self.left.min(point.x);
        self.top = self.top.min(point.y);
        self.right = self.right.max(point.x);
        self.bottom = self.bottom.max(point.y);
    }

    /// The part on the canvas, or `None` if nothing is there.
    fn clip(self, canvas: Canvas) -> Option<Self> {
        let clipped = Extent {
            left: self.left.floor().max(0.0),
            top: self.top.floor().max(0.0),
            right: self.right.ceil().min(canvas.width as f32),
            bottom: self.bottom.ceil().min(canvas.height as f32),
        };
        (clipped.left < clipped.right && clipped.top < clipped.bottom).then_some(clipped)
    }

    fn area(self) -> f64 {
        f64::from(self.right - self.left) * f64::from(self.bottom - self.top)
    }
}

/// The rows and columns of a shape that a line crosses, or a curve.
#[derive(Clone, Copy)]
struct Line {
    top: usize,
    /// The first row below it.
    bottom: usize,
    left: usize,
    /// The first column to the right of it.
    right: usize,
}

/// How many lines begin before each row or column, and how many end before it or in it.
#[derive(Default)]
struct Steps {
    begun: Vec<u32>,
    ended: Vec<u32>,
}

impl Steps {
    fn fill(&mut self, length: usize, lines: impl Iterator<Item = (usize, usize)>) {
        for counts in [&mut self.begun, &mut self.ended] {
            counts.clear();
            counts.resize(length + 1, 0);
        }
        for (start, end) in lines {
            self.begun[start + 1] += 1;
            self.ended[end] += 1;
        }
        for counts in [&mut self.begun, &mut self.ended] {
            let mut sum = 0;
            for count in counts {
                sum += *count;
                *count = sum;
            }
        }
    }

    /// How many lines are somewhere between `start` and `end`.
    fn between(&self, start: usize, end: usize) -> u64 {
        u64::from(self.begun[end] - self.ended[start])
    }
}

struct Work {
    left: u64,
    /// The lines of one shape. These are kept only to be used again for the next shape.
    lines: Vec<Line>,
    rows: Steps,
    /// The same for the lines that are in more than one row.
    moving_rows: Steps,
    moving_columns: Steps,
}

impl Work {
    fn take(&mut self, count: u64, weight: u64) -> Result<()> {
        self.left = self
            .left
            .checked_sub(count.saturating_mul(weight))
            .ok_or(TooMuchWork)?;
        Ok(())
    }

    fn tree(&mut self, tree: &Tree, transform: Transform, canvas: Canvas) -> Result<()> {
        // `resvg` takes a very large region if this one overflows. Such a picture does not exist.
        let bounds = Bounds {
            largest: canvas.largest_layer().ok_or(TooMuchWork)?,
            needed: canvas.rect().ok_or(TooMuchWork)?,
        };
        self.nodes(tree.root(), bounds, transform, canvas)
    }

    fn nodes(
        &mut self,
        parent: &Group,
        bounds: Bounds,
        transform: Transform,
        canvas: Canvas,
    ) -> Result<()> {
        for node in parent.children() {
            self.take(1, NODE)?;
            match node {
                Node::Group(group) => self.group(group, bounds, transform, canvas)?,
                Node::Text(text) => self.group(text.flattened(), bounds, transform, canvas)?,
                Node::Path(path) if path.is_visible() => {
                    if let Some(fill) = path.fill() {
                        let opaque = fill.opacity().get() == 1.0;
                        let shader = self.shader(fill.paint(), opaque, bounds, transform)?;
                        self.fill(path.data(), shader, None, transform, canvas)?;
                    }
                    if let Some(stroke) = path.stroke() {
                        let opaque = stroke.opacity().get() == 1.0;
                        let shader = self.shader(stroke.paint(), opaque, bounds, transform)?;
                        let smooth = path.rendering_mode().use_shape_antialiasing();
                        self.stroke(path.data(), stroke, smooth, shader, transform, canvas)?;
                    }
                },
                Node::Image(image) if image.is_visible() => self.image(image, transform, canvas)?,
                Node::Path(_) | Node::Image(_) => {},
            }
        }
        Ok(())
    }

    /// As `render_group` and `render_layer` in `resvg`. Whatever has no size is not drawn.
    fn group(
        &mut self,
        group: &Group,
        bounds: Bounds,
        transform: Transform,
        canvas: Canvas,
    ) -> Result<()> {
        let transform = transform.pre_concat(group.transform());
        if !group.should_isolate() {
            return self.nodes(group, bounds, transform, canvas);
        }
        self.take(1, LAYER)?;

        let has_filters = !group.filters().is_empty();
        // A layer with filters is not turned. Only the finished layer is.
        let turn = if has_filters {
            let x = transform.sx.hypot(transform.ky);
            let y = transform.kx.hypot(transform.sy);
            Transform::from_row(
                transform.sx / x,
                transform.ky / x,
                transform.kx / y,
                transform.sy / y,
                0.0,
                0.0,
            )
        } else {
            Transform::identity()
        };
        let Some((bounds, transform, layer)) = turn.invert().and_then(|back| {
            let bounds = bounds.transform(back)?;
            let transform = back.pre_concat(transform);
            let region = group.layer_bounding_box()?.transform(transform)?;
            let (x, y) = (region.x().floor() as i32, region.y().floor() as i32);
            let (width, height) = (region.width().ceil(), region.height().ceil());
            let region = if has_filters {
                let region =
                    IntRect::from_xywh(x, y, width.max(1.0) as u32, height.max(1.0) as u32)?;
                intersect(region, bounds.largest)?
            } else {
                let region = IntRect::from_xywh(
                    x.checked_sub(2)?,
                    y.checked_sub(2)?,
                    (width as u32).checked_add(4)?,
                    (height as u32).checked_add(4)?,
                )?;
                intersect(region, bounds.needed)?
            };
            let layer = Canvas {
                width: region.width(),
                height: region.height(),
            };
            // What is inside is seen from this layer.
            let bounds = Bounds {
                largest: bounds.largest.translate(-region.x(), -region.y())?,
                needed: layer.rect()?,
            };
            let transform = Transform::from_translate(-region.x() as f32, -region.y() as f32)
                .pre_concat(transform);
            Some((bounds, transform, layer))
        }) else {
            return Ok(());
        };

        let is_fast = turn.is_identity() && is_fast_blend_mode(group.blend_mode());
        self.take(
            layer.pixels(),
            if is_fast {
                LAYER_PIXEL
            } else {
                SLOW_LAYER_PIXEL
            },
        )?;
        self.nodes(group, bounds, transform, layer)?;
        for filter in group.filters() {
            self.filter(filter, transform, layer)?;
        }
        if let Some(clip_path) = group.clip_path() {
            self.clip_path(clip_path, transform, layer)?;
        }
        if let Some(mask) = group.mask() {
            self.mask(mask, bounds, transform, layer)?;
        }
        Ok(())
    }

    /// A clip path is drawn again for each group that has it, on a layer as large as the group's.
    fn clip_path(&mut self, clip: &ClipPath, transform: Transform, canvas: Canvas) -> Result<()> {
        self.take(1, LAYER)?;
        self.take(canvas.pixels(), CLIP_PIXEL)?;
        self.clip_path_nodes(clip.root(), transform.pre_concat(clip.transform()), canvas)?;
        match clip.clip_path() {
            Some(clip) => {
                self.take(canvas.pixels(), HELD_PIXEL)?;
                self.clip_path(clip, transform, canvas)
            },
            None => Ok(()),
        }
    }

    fn clip_path_nodes(
        &mut self,
        parent: &Group,
        transform: Transform,
        canvas: Canvas,
    ) -> Result<()> {
        for node in parent.children() {
            self.take(1, NODE)?;
            match node {
                Node::Path(path) if path.is_visible() && path.fill().is_some() => {
                    self.fill(path.data(), TRANSLUCENT, None, transform, canvas)?;
                },
                Node::Text(text) => self.clip_path_nodes(text.flattened(), transform, canvas)?,
                Node::Group(group) => {
                    let transform = transform.pre_concat(group.transform());
                    if let Some(clip) = group.clip_path() {
                        self.take(1, LAYER)?;
                        self.take(canvas.pixels(), LAYER_PIXEL)?;
                        self.clip_path_nodes(group, transform, canvas)?;
                        self.clip_path(clip, transform, canvas)?;
                    } else {
                        self.clip_path_nodes(group, transform, canvas)?;
                    }
                },
                Node::Path(_) | Node::Image(_) => {},
            }
        }
        Ok(())
    }

    fn mask(
        &mut self,
        mask: &Mask,
        bounds: Bounds,
        transform: Transform,
        canvas: Canvas,
    ) -> Result<()> {
        self.take(1, LAYER)?;
        self.take(canvas.pixels(), MASK_PIXEL)?;
        if mask.color_interpolation() == ColorInterpolation::LinearRGB {
            self.take(canvas.pixels(), LINEAR_MASK_PIXEL)?;
        }
        self.nodes(mask.root(), bounds, transform, canvas)?;
        match mask.mask() {
            Some(mask) => self.mask(mask, bounds, transform, canvas),
            None => Ok(()),
        }
    }

    fn image(&mut self, image: &Image, transform: Transform, canvas: Canvas) -> Result<()> {
        let size = image.size();
        let pixels = (f64::from(size.width()) * f64::from(size.height())) as u64;
        let mut weight = DECODED_PIXEL;
        let (data, pixels) = match image.kind() {
            ImageKind::SVG(tree) => {
                self.take(1, LAYER)?;
                self.take(canvas.pixels(), LAYER_PIXEL)?;
                return self.tree(tree, transform, canvas);
            },
            // Each scan of a progressive JPEG can go through all the pixels.
            ImageKind::JPEG(data) => {
                let scans = data.windows(2).filter(|bytes| *bytes == [0xff, 0xda]);
                (data, pixels.saturating_mul(scans.count().max(1) as u64))
            },
            ImageKind::GIF(data) => (data, pixels.max(GIF_PIXELS)),
            ImageKind::PNG(data) => (data, pixels),
            ImageKind::WEBP(data) => {
                weight = DECODED_WEBP_PIXEL;
                (data, pixels)
            },
        };
        self.take(1, SHAPE)?;
        self.take(data.len() as u64, DECODED_BYTE)?;
        self.take(pixels, weight)?;
        let mut corners = [
            Point::from_xy(0.0, 0.0),
            Point::from_xy(size.width(), 0.0),
            Point::from_xy(0.0, size.height()),
            Point::from_xy(size.width(), size.height()),
        ];
        transform.map_points(&mut corners);
        match Extent::of(&corners).clip(canvas) {
            Some(extent) => self.take(extent.area() as u64, IMAGE_PIXEL),
            None => Ok(()),
        }
    }

    /// What it costs to fill something with `paint`. A pattern is drawn here, as `resvg` does it
    /// again for each shape.
    fn shader(
        &mut self,
        paint: &Paint,
        is_opaque: bool,
        bounds: Bounds,
        transform: Transform,
    ) -> Result<Shader> {
        let gradient: &BaseGradient = match paint {
            Paint::Color(_) if is_opaque => return Ok(OPAQUE),
            Paint::Color(_) => return Ok(TRANSLUCENT),
            Paint::Pattern(pattern) => {
                self.pattern(pattern, bounds, transform)?;
                return Ok(PATTERN);
            },
            Paint::LinearGradient(gradient) => gradient,
            Paint::RadialGradient(gradient) => gradient,
        };
        let mut stops = gradient.stops().len();
        self.take(stops as u64, STOP_SETUP)?;
        if gradient.color_interpolation() == ColorInterpolation::LinearRGB {
            // `resvg` puts more stops between them, until the colours are right.
            for pair in gradient.stops().windows(2) {
                self.take(1, LINEAR_STOP)?;
                let added = stops_between(&pair[0], &pair[1]);
                self.take(added as u64, LINEAR_STOP)?;
                stops += added;
            }
        }
        Ok(GRADIENT.with_stops(stops))
    }

    fn pattern(&mut self, pattern: &Pattern, bounds: Bounds, transform: Transform) -> Result<()> {
        self.take(1, LAYER)?;
        let rect = pattern.rect();
        let (x, y) = transform.pre_concat(pattern.transform()).get_scale();
        let tile = Canvas {
            width: (rect.width() * x).round() as u32,
            height: (rect.height() * y).round() as u32,
        };
        let Some(needed) = tile.rect() else {
            return Ok(());
        };
        self.take(tile.pixels(), PATTERN_PIXEL)?;
        let transform = Transform::from_scale(
            tile.width as f32 / rect.width(),
            tile.height as f32 / rect.height(),
        );
        let bounds = Bounds { needed, ..bounds };
        self.nodes(pattern.root(), bounds, transform, tile)
    }

    /// Fill a shape. If it is the outline of a line, `line_width` is the width of the line.
    fn fill(
        &mut self,
        path: &Path,
        shader: Shader,
        line_width: Option<f32>,
        transform: Transform,
        canvas: Canvas,
    ) -> Result<()> {
        let tiles = canvas.tiles();
        self.take(tiles, SHAPE)?;
        self.take((path.len() as u64).saturating_mul(tiles), SEGMENT)?;

        let bounds = path.bounds();
        let mut corners = [
            Point::from_xy(bounds.left(), bounds.top()),
            Point::from_xy(bounds.right(), bounds.top()),
            Point::from_xy(bounds.left(), bounds.bottom()),
            Point::from_xy(bounds.right(), bounds.bottom()),
        ];
        transform.map_points(&mut corners);
        let Some(extent) = Extent::of(&corners).clip(canvas) else {
            return Ok(());
        };
        let width = (extent.right - extent.left) as u64;
        let height = (extent.bottom - extent.top) as usize;
        if u64::max(width, height as u64) > MAX_SIDE {
            return Err(TooMuchWork);
        }
        self.take(height as u64, ROW)?;
        self.take(width, COLUMN)?;

        self.lines.clear();
        let mut area = 0.0;
        let mut length = 0.0;
        let mut contour = Extent::EMPTY;
        let mut first = Point::zero();
        let mut last = Point::zero();
        let contour_area = |contour: Extent| contour.clip(canvas).map_or(0.0, Extent::area);
        let map = |mut point: Point| {
            transform.map_point(&mut point);
            point
        };
        for segment in path.segments() {
            let (points, count) = match segment {
                PathSegment::MoveTo(point) => {
                    // A contour that is not closed is filled as if it were.
                    self.line(extent, last, &[first]);
                    area += contour_area(contour);
                    contour = Extent::EMPTY;
                    first = map(point);
                    last = first;
                    contour.add(first);
                    continue;
                },
                PathSegment::Close => ([first; 3], 1),
                PathSegment::LineTo(point) => ([map(point); 3], 1),
                PathSegment::QuadTo(control, point) => {
                    let point = map(point);
                    ([map(control), point, point], 2)
                },
                PathSegment::CubicTo(control, second, point) => {
                    ([map(control), map(second), map(point)], 3)
                },
            };
            let points = &points[..count];
            let mut before = last;
            for point in points {
                length += f64::from((point.x - before.x).hypot(point.y - before.y));
                contour.add(*point);
                before = *point;
            }
            self.line(extent, last, points);
            last = before;
        }
        self.line(extent, last, &[first]);
        area += contour_area(contour);

        // Neither the contours nor a line can cover more than this.
        if let Some(line_width) = line_width {
            area = f64::min(area, length * f64::from(line_width));
        }
        let count = self.lines.len() as u64;
        self.take(count, LINE)?;
        let rows = height * SUBROWS;
        let lines = self.lines.iter();
        self.rows
            .fill(rows, lines.map(|line| (line.top, line.bottom)));
        let mut crossed = 0;
        let mut runs = 0;
        let mut drawn_rows = 0;
        for row in 0..height {
            let crossed_here: u64 = (row * SUBROWS..(row + 1) * SUBROWS)
                .map(|row| self.rows.between(row, row + 1))
                .sum();
            crossed += crossed_here;
            runs += u64::min(crossed_here, width);
            drawn_rows += u64::from(crossed_here != 0);
        }

        // Two lines can cross only if they have a row and a column in common. Lines are put in order
        // again after each row, so one that ends in its first row never moves.
        self.lines.retain(|line| line.bottom - line.top > 1);
        let lines = self.lines.iter();
        self.moving_rows
            .fill(rows, lines.clone().map(|line| (line.top, line.bottom)));
        self.moving_columns
            .fill(width as usize, lines.map(|line| (line.left, line.right)));
        let pairs = self.lines.iter().fold(0_u64, |pairs, line| {
            let in_rows = self.moving_rows.between(line.top, line.bottom);
            let in_columns = self.moving_columns.between(line.left, line.right);
            // Without the line itself.
            pairs.saturating_add(u64::min(in_rows, in_columns) - 1)
        }) / 2;

        // In each tile the lines beside it count as well.
        let columns = u64::from(canvas.width.div_ceil(TILE));
        self.take(crossed * columns, CROSSED_ROW)?;
        self.take(pairs, PAIR)?;
        self.take(runs, shader.run)?;
        self.take(u64::min(area as u64, drawn_rows * width), shader.pixel)
    }

    /// Put a line or a curve into the rows that it crosses. This rounds as `tiny_skia` does.
    fn line(&mut self, extent: Extent, from: Point, points: &[Point]) {
        let mut whole = Extent::of(points);
        whole.add(from);
        let last_row = (extent.bottom - extent.top) as i64 * SUBROWS as i64;
        let row = |y: f32| {
            let position = (y * (SUBROWS as f32) * 64.0) as i64;
            let row = (position.saturating_add(32) >> 6) - extent.top as i64 * SUBROWS as i64;
            row.clamp(0, last_row) as usize
        };
        let (top, bottom) = (row(whole.top), row(whole.bottom));
        if top == bottom {
            return;
        }
        let last_column = (extent.right - extent.left) as usize - 1;
        let column = |x: f32| ((x - extent.left) as usize).min(last_column);
        let line = Line {
            top,
            bottom,
            left: column(whole.left),
            right: column(whole.right) + 1,
        };
        // A curve is made of lines, but only one of them is in a row, unless it turns back.
        let mut heights = [from.y; 4];
        for (height, point) in heights[1..].iter_mut().zip(points) {
            *height = point.y;
        }
        let heights = &heights[..=points.len()];
        let is_steady = heights.is_sorted() || heights.is_sorted_by(|a, b| a >= b);
        let count = if is_steady { 1 } else { points.len() };
        self.lines.extend(std::iter::repeat_n(line, count));
    }

    fn stroke(
        &mut self,
        path: &Path,
        stroke: &Stroke,
        is_smooth: bool,
        shader: Shader,
        transform: Transform,
        canvas: Canvas,
    ) -> Result<()> {
        self.take(1, SHAPE)?;
        let scale = PathStroker::compute_resolution_scale(&transform);
        let numbers = stroke.dasharray().map_or(0, <[f32]>::len) as u64;
        self.take(numbers, DASH_NUMBER)?;
        let style = stroke.to_tiny_skia();

        let dashed;
        let mut path = path;
        if let (Some(dash), Some(lengths)) = (&style.dash, stroke.dasharray()) {
            self.take(path.len() as u64, STROKED_SEGMENT)?;
            self.take(curve_pieces(path, scale), CURVE_PIECE)?;
            let dashes =
                length(path) / f64::from(lengths.iter().sum::<f32>()) * (lengths.len() / 2) as f64;
            self.take(dashes.min(MAX_DASHES) as u64, DASH)?;
            // Each contour begins the list again, and may end anywhere in it. The dashes at the
            // start can be far shorter than the others.
            let contours = path
                .segments()
                .filter(|segment| matches!(segment, PathSegment::MoveTo(_)));
            self.take(contours.count() as u64 * (numbers / 2), DASH)?;
            let Some(path_with_dashes) = path.dash(dash, scale) else {
                return Ok(());
            };
            dashed = path_with_dashes;
            path = &dashed;
        }

        if is_hairline(style.width, is_smooth, transform) {
            return self.hairline(path, shader, transform, canvas);
        }
        // The outline is really made here. It cannot be told from the line how many parts it has.
        self.take(path.len() as u64, STROKED_SEGMENT)?;
        let Some(outline) = path.stroke(&style, scale) else {
            return Ok(());
        };
        self.take(outline.len() as u64, OUTLINE_SEGMENT)?;
        self.fill(
            &outline,
            shader,
            Some(style.width * scale),
            transform,
            canvas,
        )
    }

    /// A line of one pixel or less is drawn along its length.
    fn hairline(
        &mut self,
        path: &Path,
        shader: Shader,
        transform: Transform,
        canvas: Canvas,
    ) -> Result<()> {
        let tiles = canvas.tiles();
        self.take(tiles, SHAPE)?;
        self.take((path.len() as u64).saturating_mul(tiles), SEGMENT)?;
        let (width, height) = (canvas.width as f32, canvas.height as f32);
        let map = |mut point: Point| {
            transform.map_point(&mut point);
            point
        };
        let mut pixels = 0_u64;
        let mut lines = 0_u64;
        let mut first = Point::zero();
        let mut last = Point::zero();
        for segment in path.segments() {
            let (points, count) = match segment {
                PathSegment::MoveTo(point) => {
                    first = map(point);
                    last = first;
                    continue;
                },
                PathSegment::Close => ([last, first, first, first], 2),
                PathSegment::LineTo(point) => ([last, map(point), last, last], 2),
                PathSegment::QuadTo(control, point) => ([last, map(control), map(point), last], 3),
                PathSegment::CubicTo(control, second, point) => {
                    ([last, map(control), map(second), map(point)], 4)
                },
            };
            let points = &points[..count];
            last = points[count - 1];
            // A flat line has no height, but it is drawn.
            let mut extent = Extent::of(points);
            extent.right += 1.0;
            extent.bottom += 1.0;
            if extent.clip(canvas).is_none() {
                continue;
            }
            let mut whole = 0.0;
            for pair in points.windows(2) {
                let x = (pair[1].x - pair[0].x).abs();
                let y = (pair[1].y - pair[0].y).abs();
                whole += x + y;
                pixels += (x.min(width) + y.min(height)) as u64 + 1;
            }
            lines += if count == 2 {
                1
            } else {
                // `tiny_skia` makes at most 512 lines of a curve.
                (4.0 * whole.sqrt() + 2.0).min(512.0) as u64
            };
        }
        self.take(lines, HAIRLINE)?;
        self.take(pixels, HAIRLINE_PIXEL + 2 * shader.run + shader.pixel)
    }

    /// As `plan` and `execute` in `filtra`, which draws the filters for `resvg`. No part works on more
    /// than the whole region. Those that nothing uses are left out there, but not here.
    fn filter(&mut self, filter: &Filter, transform: Transform, canvas: Canvas) -> Result<()> {
        // `filtra` goes through all the parts also if nothing of the region can be seen.
        let (x, y, region) = filter_region(filter, transform, canvas).unwrap_or((
            0,
            0,
            Canvas {
                width: 0,
                height: 0,
            },
        ));
        let transform = transform.post_translate(-(x as f32), -(y as f32));
        let pixels = region.pixels();
        self.take(canvas.pixels(), FLOOD_PIXEL)?;
        self.take(pixels, FILTER_PIXEL)?;
        let (width, height) = (u64::from(region.width), u64::from(region.height));
        let pixels = width.next_multiple_of(FILTER_STEP) * height;
        let (scale_x, scale_y) = transform.get_scale();

        let places = filter.subregions();
        for (index, (part, place)) in filter.nodes().iter().zip(places).enumerate() {
            self.take(1, PRIMITIVE)?;
            self.take(index as u64, EARLIER_PART)?;
            self.take(pixels, PRIMITIVE_PIXEL)?;
            let inputs = part.inputs.len() as u64;
            self.take(inputs, INPUT)?;
            self.take(inputs.saturating_mul(pixels), INPUT_PIXEL)?;
            let weight = match &part.primitive {
                Primitive::Blend(_) | Primitive::Composite(_) => BLEND_PIXEL,
                Primitive::DisplacementMap(_) => DISPLACEMENT_PIXEL,
                Primitive::ColorMatrix(_) => COLOR_MATRIX_PIXEL,
                Primitive::ComponentTransfer(transfer) => {
                    for function in [
                        &transfer.red,
                        &transfer.green,
                        &transfer.blue,
                        &transfer.alpha,
                    ] {
                        match function {
                            TransferFunction::Table(values) |
                            TransferFunction::Discrete(values) => {
                                self.take(values.len() as u64, TABLE_VALUE)?
                            },
                            TransferFunction::Gamma { .. } => self.take(1, GAMMA)?,
                            TransferFunction::Identity | TransferFunction::Linear { .. } => {},
                        }
                    }
                    TRANSFER_PIXEL
                },
                Primitive::ConvolveMatrix(convolve) => {
                    // The matrix is copied, also if there is nothing to draw.
                    let numbers = convolve.kernel.len() as u64;
                    self.take(numbers, TABLE_VALUE)?;
                    let (columns, rows) = match (convolve.order_x, convolve.order_y) {
                        (0, _) | (_, 0) => (3, 3),
                        (columns, rows) => (u64::from(columns), u64::from(rows)),
                    };
                    if columns.checked_mul(rows) != Some(numbers) {
                        // The matrix is not valid, so the input is only copied.
                        OFFSET_PIXEL
                    } else {
                        if pixels != 0 {
                            let cells = rows.saturating_mul(width + columns + FILTER_STEP);
                            self.take(cells, MATRIX_CELL)?;
                            self.take(height.saturating_mul(columns), MATRIX_BORDER)?;
                        }
                        numbers
                            .saturating_mul(MATRIX_STEP)
                            .saturating_add(rows.saturating_mul(MATRIX_ROW))
                    }
                },
                Primitive::DiffuseLighting(_) | Primitive::SpecularLighting(_) => LIGHTING_PIXEL,
                // How far it goes does not matter for the work.
                Primitive::DropShadow(_) | Primitive::GaussianBlur(_) => {
                    self.take(1, BLUR)?;
                    self.take(height, BLUR_ROW)?;
                    self.take(width, BLUR_COLUMN)?;
                    if matches!(part.primitive, Primitive::DropShadow(_)) {
                        BLUR_PIXEL + DROP_SHADOW_PIXEL
                    } else {
                        BLUR_PIXEL
                    }
                },
                // The radius does not matter for the work.
                Primitive::Morphology(_) => MORPHOLOGY_PIXEL,
                Primitive::Offset(_) => OFFSET_PIXEL,
                Primitive::Tile(_) => TILE_PIXEL,
                Primitive::Merge(_) => inputs.saturating_mul(MERGE_PIXEL),
                Primitive::Turbulence(turbulence) => {
                    self.take(1, TURBULENCE)?;
                    let octaves = u32::try_from(turbulence.num_octaves).unwrap_or(1);
                    u64::from(octaves.min(MAX_OCTAVES)) * OCTAVE
                },
                Primitive::Image(root) => {
                    // It is drawn on a layer as large as its place. The whole region is not smaller.
                    if let Some(rect) = region.rect() {
                        let bounds = Bounds {
                            largest: rect,
                            needed: rect,
                        };
                        let transform = Transform::from_row(
                            scale_x,
                            0.0,
                            0.0,
                            scale_y,
                            place.x * scale_x + transform.tx,
                            place.y * scale_y + transform.ty,
                        );
                        self.nodes(root, bounds, transform, region)?;
                    }
                    0
                },
                Primitive::Flood(_) => FLOOD_PIXEL,
            };
            self.take(pixels, weight)?;
        }
        Ok(())
    }
}

/// The place and the size of the part of a filter's region that is on the canvas, as
/// `covered_pixels` in `filtra` finds it.
fn filter_region(
    filter: &Filter,
    transform: Transform,
    canvas: Canvas,
) -> Option<(u32, u32, Canvas)> {
    let (scale_x, scale_y) = transform.get_scale();
    let side = |start: f32, length: f32, scale: f32, shift: f32, limit: u32| {
        let (start, end) = (start * scale + shift, (start + length) * scale + shift);
        // A number that is too large becomes the largest one.
        let (start, end) = (start.floor() as u32, (end.ceil() as u32).min(limit));
        (start < end).then(|| (start, end - start))
    };
    let region = filter.region;
    let (x, width) = side(region.x, region.width, scale_x, transform.tx, canvas.width)?;
    let (y, height) = side(
        region.y,
        region.height,
        scale_y,
        transform.ty,
        canvas.height,
    )?;
    Some((x, y, Canvas { width, height }))
}

/// How many stops `linear_rgb_stops` in `resvg` puts between two stops of a gradient. This has to do
/// the same sums as that one.
fn stops_between(first: &Stop, second: &Stop) -> usize {
    if first.offset().get() >= second.offset().get() {
        return 0;
    }
    let channels = |stop: &Stop| {
        let color = stop.color();
        [color.red, color.green, color.blue].map(|channel| f32::from(channel) / 255.0)
    };
    let linear = |color: [f32; 3]| {
        color.map(|channel| {
            if channel <= 0.04045 {
                channel / 12.92
            } else {
                ((channel + 0.055) / 1.055).powf(2.4)
            }
        })
    };
    let (first, second) = (channels(first), channels(second));
    let ends = [linear(first), linear(second)];
    halve(&ends, (0.0, first), (1.0, second), 0)
}

/// As `split` in that function.
fn halve(ends: &[[f32; 3]; 2], start: (f32, [f32; 3]), end: (f32, [f32; 3]), depth: u32) -> usize {
    if depth == MAX_LINEAR_DEPTH {
        return 0;
    }
    let position = (start.0 + end.0) / 2.0;
    let exact = std::array::from_fn(|index| {
        let linear = ends[0][index] + (ends[1][index] - ends[0][index]) * position;
        if linear <= 0.0031308 {
            linear * 12.92
        } else {
            1.055 * linear.powf(1.0 / 2.4) - 0.055
        }
    });
    let is_close = (0..3).all(|index| {
        let between = start.1[index] + (end.1[index] - start.1[index]) * 0.5;
        (exact[index] - between).abs() <= 0.5 / 255.0
    });
    if is_close {
        return 0;
    }
    let middle = (position, exact);
    1 + halve(ends, start, middle, depth + 1) + halve(ends, middle, end, depth + 1)
}

/// As `fit_to_rect` in `resvg`.
fn intersect(rect: IntRect, bounds: IntRect) -> Option<IntRect> {
    IntRect::from_ltrb(
        rect.left().max(bounds.left()),
        rect.top().max(bounds.top()),
        rect.right().min(bounds.right()),
        rect.bottom().min(bounds.bottom()),
    )
}

/// Whether `tiny_skia` has a fast way to blend like this.
fn is_fast_blend_mode(mode: BlendMode) -> bool {
    !matches!(
        mode,
        BlendMode::ColorDodge |
            BlendMode::ColorBurn |
            BlendMode::SoftLight |
            BlendMode::Hue |
            BlendMode::Saturation |
            BlendMode::Color |
            BlendMode::Luminosity
    )
}

/// As `treat_as_hairline` in `tiny_skia`.
fn is_hairline(width: f32, is_smooth: bool, transform: Transform) -> bool {
    if width == 0.0 {
        return true;
    }
    let length = |x: f32, y: f32| {
        let (x, y) = ((x * width).abs(), (y * width).abs());
        x.max(y) + x.min(y) / 2.0
    };
    is_smooth &&
        length(transform.sx, transform.ky) <= 1.0 &&
        length(transform.kx, transform.sy) <= 1.0
}

/// How long the lines of a path are together. A curve is not longer than the lines between its
/// control points.
fn length(path: &Path) -> f64 {
    let mut length = 0.0;
    let mut first = Point::zero();
    let mut last = Point::zero();
    let mut add = |last: &mut Point, point: Point| {
        length += f64::from((point.x - last.x).hypot(point.y - last.y));
        *last = point;
    };
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(point) => {
                first = point;
                last = point;
            },
            PathSegment::Close => add(&mut last, first),
            PathSegment::LineTo(point) => add(&mut last, point),
            PathSegment::QuadTo(control, point) => {
                add(&mut last, control);
                add(&mut last, point);
            },
            PathSegment::CubicTo(control, second, point) => {
                add(&mut last, control);
                add(&mut last, second);
                add(&mut last, point);
            },
        }
    }
    length
}

/// At most how many pieces `tiny_skia` makes of the curves of a path before it puts dashes on them.
fn curve_pieces(path: &Path, scale: f32) -> u64 {
    // As in `ContourMeasureIter`.
    let tolerance = 0.5 / f64::from(scale);
    let mut pieces = 0;
    let mut last = Point::zero();
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(point) | PathSegment::LineTo(point) => last = point,
            PathSegment::QuadTo(control, point) => {
                pieces += pieces_of_curve(&[last, control, point], tolerance);
                last = point;
            },
            PathSegment::CubicTo(control, second, point) => {
                pieces += pieces_of_curve(&[last, control, second, point], tolerance);
                last = point;
            },
            PathSegment::Close => {},
        }
    }
    pieces
}

/// How far a curve is from a straight line is a quarter for each half of it. Far from the origin the
/// coordinates are so coarse that the halves never become straight.
fn pieces_of_curve(points: &[Point], tolerance: f64) -> u64 {
    const ROUNDING: f64 = 16.0 * f32::EPSILON as f64;
    let mut farthest = 0.0_f64;
    let mut bend = 0.0_f64;
    for axis in [|point: &Point| point.x, |point: &Point| point.y] {
        for point in points {
            farthest = farthest.max(f64::from(axis(point)).abs());
        }
        for part in points.windows(3) {
            let [a, b, c] = [&part[0], &part[1], &part[2]].map(|point| f64::from(axis(point)));
            bend = bend.max((a - 2.0 * b + c).abs());
        }
    }
    // One half of the tolerance is for the bend, the other for the rounding.
    let tolerance = tolerance / 2.0;
    if farthest * ROUNDING > tolerance {
        return MAX_CURVE_PIECES as u64;
    }
    (2.0 * (bend / tolerance).sqrt()).clamp(1.0, MAX_CURVE_PIECES) as u64
}

#[cfg(test)]
mod tests {
    use resvg::tiny_skia::PathBuilder;
    use resvg::usvg::fontdb::Database;
    use resvg::usvg::{FontdbResolver, Options, Resolvers, Tree};

    use super::*;

    /// The pixels of the pictures of these tests, which are 100 x 100 large.
    const PIXELS: u64 = 100 * 100;
    /// What a part of a filter on such a picture counts: its rows are filled up to 104.
    const FILTERED: u64 = 104 * 100;
    const SHAPE_100: &str = r#"<rect width="100" height="100"/>"#;

    fn tree(defs: &str, content: &str) -> Tree {
        let source = format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink"
            width="100" height="100"><defs>{defs}</defs>{content}</svg>"#
        );
        let fonts = FontdbResolver::new(|| {
            let mut fonts = Database::new();
            fonts.load_font_data(include_bytes!("../../tests/wpt/tests/fonts/Ahem.ttf").to_vec());
            fonts
        });
        let resolvers = Resolvers {
            font: &fonts,
            ..Resolvers::default()
        };
        Tree::from_str(&source, &Options::default(), &resolvers).unwrap()
    }

    fn count(tree: &Tree, side: u32, limit: u64) -> Result<u64> {
        let scale = side as f32 / 100.0;
        svg_drawing_work(tree, Transform::from_scale(scale, scale), side, side, limit)
    }

    fn work(defs: &str, content: &str) -> u64 {
        count(&tree(defs, content), 100, u64::MAX).unwrap()
    }

    /// What one more `element` adds to the work.
    fn each(defs: &str, element: &str) -> u64 {
        work(defs, &element.repeat(3)) - work(defs, &element.repeat(2))
    }

    fn shape(attributes: &str) -> String {
        format!(r#"<rect width="100" height="100" {attributes}/>"#)
    }

    /// Whether `work` is at least `least`, and not very much more.
    #[track_caller]
    fn assert_about(work: u64, least: u64) {
        assert!(work >= least, "{work} is less than {least}");
        assert!(work <= least + least / 2, "{work} is far more than {least}");
    }

    #[test]
    fn test_count_ends_at_the_limit() {
        let tree = tree("", &shape(r#"opacity="0.5""#).repeat(10));
        let work = count(&tree, 100, u64::MAX).unwrap();
        assert_eq!(count(&tree, 100, work), Ok(work));
        assert_eq!(count(&tree, 100, work - 1), Err(TooMuchWork));
    }

    #[test]
    fn test_picture_itself_is_counted() {
        assert_eq!(work("", ""), PIXELS * CANVAS_PIXEL);
    }

    #[test]
    fn test_work_grows_with_the_size() {
        let tree = tree("", &shape(r#"opacity="0.5""#).repeat(10));
        let small = count(&tree, 100, u64::MAX).unwrap();
        let large = count(&tree, 1000, u64::MAX).unwrap();
        assert!(large > 50 * small, "{small} {large}");
    }

    #[test]
    fn test_layers() {
        let plain = each("", &shape(""));
        let layer = r#"<g opacity="0.5"><rect width="100" height="100"/><path d="M0 0h1v1z"/></g>"#;
        assert!(each("", layer) >= plain + LAYER + PIXELS * LAYER_PIXEL);
        // The same without a layer.
        assert!(each("", &layer.replace("opacity", "id")) < plain + PIXELS * LAYER_PIXEL);
        // Layers inside of each other are all made.
        let nested = format!(r#"<g opacity="0.5"><path d="M0 0h1v1z"/>{layer}</g>"#);
        assert!(each("", &nested) >= plain + 2 * PIXELS * LAYER_PIXEL);
        // A slow way to blend.
        let hue = shape(r#"style="mix-blend-mode:hue""#);
        assert!(each("", &hue) >= plain + PIXELS * SLOW_LAYER_PIXEL);
    }

    #[test]
    fn test_layer_is_not_larger_than_the_picture() {
        let layer = r#"<g opacity="0.5"><rect x="-9000" y="-9000" width="19000" height="19000"/>
            <path d="M0 0h1v1z"/></g>"#;
        let work = each("", layer);
        assert!(work >= PIXELS * LAYER_PIXEL);
        assert!(work < 2 * PIXELS * LAYER_PIXEL);
    }

    #[test]
    fn test_layer_of_a_filter_is_not_larger_than_five_pictures_each_way() {
        let filter = r#"<filter id="f" x="0" y="0" width="1" height="1"><feFlood/></filter>"#;
        let far = r#"x="-9000" y="-9000" width="19000" height="19000""#;
        let layer = |attributes: &str| format!(r#"<rect {far} {attributes}/>"#);
        let work = each(filter, &layer(r#"filter="url(#f)""#));
        assert!(work >= 25 * PIXELS * (LAYER_PIXEL + FILTER_PIXEL));
        assert!(work < 50 * PIXELS * (LAYER_PIXEL + FILTER_PIXEL + PRIMITIVE_PIXEL + FLOOD_PIXEL));

        // The five pictures are the same ones for a layer inside of another one, which begins at the
        // right edge here. So only the 200 columns to the right of that are left.
        let nested = format!(
            r#"<g filter="url(#f)"><rect x="100" width="9" height="9"/>
            <rect x="100" y="-9000" width="19000" height="19000" filter="url(#f)"/></g>"#
        );
        let work = each(filter, &nested);
        assert!(work >= 2 * 10 * PIXELS * (LAYER_PIXEL + FILTER_PIXEL));
        assert!(work < 2 * 15 * PIXELS * (LAYER_PIXEL + 2 * FILTER_PIXEL + PRIMITIVE_PIXEL));
    }

    #[test]
    fn test_text_is_counted() {
        let text = |letters: &str| {
            format!(r#"<text y="50" font-family="Ahem" font-size="20">{letters}</text>"#)
        };
        assert!(each("", &text("XX")) > each("", &text("X")) + 4 * SEGMENT);
    }

    #[test]
    fn test_clip_paths() {
        let plain = each("", &shape("")) + PIXELS * LAYER_PIXEL;
        let clip = |content: &str, attributes: &str| {
            let defs = format!(
                r#"<clipPath id="a"><rect width="90" height="100"/></clipPath>
                <clipPath id="c" {attributes}>{content}</clipPath>"#
            );
            each(&defs, &shape(r#"clip-path="url(#c)""#))
        };
        let one = clip(SHAPE_100, "");
        assert!(one >= plain + PIXELS * CLIP_PIXEL, "{one}");
        // Its layer is as large if hardly anything is in it but two corners.
        let tiny = clip(r#"<path d="M0 0h1v1zM99 99h1v1z"/>"#, "");
        assert!(tiny >= plain + PIXELS * CLIP_PIXEL, "{tiny}");
        // Its shapes are drawn again for each user.
        let content = PIXELS * TRANSLUCENT.pixel + SHAPE;
        assert!(clip(&SHAPE_100.repeat(5), "") >= one + 4 * content);
        assert!(
            clip(
                &format!("<text y='50' font-family='Ahem'>X</text>{SHAPE_100}"),
                ""
            ) > one + SHAPE
        );
        // A clip path on it, and one on a shape inside, which needs one more layer.
        let nested = clip(SHAPE_100, r#"clip-path="url(#a)""#);
        let content = 90 * 100 * TRANSLUCENT.pixel + 800 * (CROSSED_ROW + TRANSLUCENT.run);
        assert!(nested >= one + PIXELS * (CLIP_PIXEL + HELD_PIXEL) + content);
        let inside = clip(&shape(r#"clip-path="url(#a)""#), "");
        assert!(inside >= nested + PIXELS * (LAYER_PIXEL - HELD_PIXEL));
    }

    #[test]
    fn test_masks() {
        let plain = each("", &shape("")) + PIXELS * LAYER_PIXEL;
        let mask = |content: &str, attributes: &str| {
            let defs = format!(
                r#"<mask id="a">{SHAPE_100}</mask><mask id="c" {attributes}>{content}</mask>"#
            );
            each(&defs, &shape(r#"mask="url(#c)""#))
        };
        let one = mask(SHAPE_100, "");
        assert!(one >= plain + PIXELS * MASK_PIXEL);
        assert!(mask(&SHAPE_100.repeat(5), "") >= one + 4 * SHAPE);
        assert!(mask(SHAPE_100, r#"mask="url(#a)""#) >= one + PIXELS * MASK_PIXEL);
        let linear = mask(SHAPE_100, r#"color-interpolation="linearRGB""#);
        assert_eq!(linear - one, PIXELS * LINEAR_MASK_PIXEL);
    }

    #[test]
    fn test_patterns_are_drawn_for_each_shape() {
        let pattern = |side: u32, shapes: usize| {
            let content = r#"<rect width="9" height="9"/>"#.repeat(shapes);
            format!(
                r#"<pattern id="c" width="{side}" height="{side}"
                patternUnits="userSpaceOnUse">{content}</pattern>"#
            )
        };
        let filled = shape(r#"fill="url(#c)""#);
        let one = each(&pattern(10, 1), &filled);
        assert!(one >= PIXELS * PATTERN.pixel);
        assert!(each(&pattern(10, 5), &filled) >= one + 4 * SHAPE);
        assert!(each(&pattern(200, 1), &filled) >= one + (200 * 200 - 10 * 10) * PATTERN_PIXEL);
        let stroked = shape(r#"fill="none" stroke-width="9" stroke="url(#c)""#);
        assert!(each(&pattern(10, 5), &stroked) >= each(&pattern(10, 1), &stroked) + 4 * SHAPE);
    }

    #[test]
    fn test_stops_of_gradients() {
        let gradient = |tag: &str, stops: u64| {
            let stops: String = (0..stops)
                .map(|stop| format!(r#"<stop offset="{}"/>"#, stop as f32 / 100.0))
                .collect();
            format!(r#"<{tag} id="c">{stops}</{tag}>"#)
        };
        for tag in ["linearGradient", "radialGradient"] {
            let few = each(&gradient(tag, 2), &shape(r#"fill="url(#c)""#));
            assert!(few >= PIXELS * GRADIENT.pixel);
            let many = each(&gradient(tag, 82), &shape(r#"fill="url(#c)""#));
            assert!(many >= few + PIXELS * 80 * STOP / 8 + 80 * STOP_SETUP);
            // At the edges it is done for each run: two lines cross each of the 400 rows.
            let thin = r#"<path fill="url(#c)" d="M0 0L9 100L10 0"/>"#;
            let runs = each(&gradient(tag, 82), thin) - each(&gradient(tag, 2), thin);
            assert!(runs >= 800 * 80 * STOP, "{runs}");
            // The stops are set up for a shape outside of the picture too.
            let outside = shape(r#"x="200" fill="url(#c)""#);
            assert_eq!(
                each(&gradient(tag, 82), &outside) - each(&gradient(tag, 2), &outside),
                80 * STOP_SETUP
            );
        }
    }

    #[test]
    fn test_stops_between_linear_colours() {
        let gradient = |colours: [&str; 2], space: &str| {
            let defs = format!(
                r#"<linearGradient id="c" color-interpolation="{space}">
                <stop offset="0" stop-color="{}"/><stop offset="1" stop-color="{}"/>
                </linearGradient>"#,
                colours[0], colours[1]
            );
            each(&defs, &shape(r#"fill="url(#c)""#))
        };
        let plain = gradient(["black", "white"], "sRGB");
        assert_eq!(gradient(["black", "black"], "sRGB"), plain);
        // Between equal colours there is nothing to add.
        assert_eq!(
            gradient(["black", "black"], "linearRGB"),
            plain + LINEAR_STOP
        );
        // `resvg` 0.51 adds more than ten stops here, and never more than 255.
        let many = gradient(["black", "white"], "linearRGB") - plain;
        assert!(many >= 10 * LINEAR_STOP + PIXELS * 10 * STOP / 8, "{many}");
        assert!(many <= 256 * LINEAR_STOP + (PIXELS + 100 * 8) * 256 * STOP);
    }

    #[test]
    fn test_pixels_of_shapes() {
        let opaque = each("", &shape(""));
        // Both sides cross each of the four rows that a row of pixels is made of.
        assert_about(
            opaque,
            PIXELS * OPAQUE.pixel + 100 * 8 * (CROSSED_ROW + OPAQUE.run),
        );
        let translucent = each("", &shape(r#"fill-opacity="0.5""#));
        assert_eq!(
            translucent - opaque,
            PIXELS * (TRANSLUCENT.pixel - OPAQUE.pixel) + 800 * (TRANSLUCENT.run - OPAQUE.run)
        );
        // Only what lies on the picture is drawn.
        assert!(each("", &shape(r#"x="200" fill-opacity="0.5""#)) < SHAPE + 10 * SEGMENT);
        let outside = r#"<rect x="-900" y="-900" width="1900" height="1900"/>"#;
        assert!(each("", outside) <= opaque);
        assert_eq!(each("", &shape(r#"visibility="hidden""#)), NODE);
        // Where two contours lie on each other, the pixels are drawn once.
        let contours = |count: usize| {
            let contours = "M0 0h100v100h-100z".repeat(count);
            each("", &format!(r#"<path fill-opacity="0.5" d="{contours}"/>"#))
        };
        let second = contours(2) - contours(1);
        let lines = 800 * (CROSSED_ROW + TRANSLUCENT.run);
        assert!(second >= lines, "{second}");
        assert!(second < lines + PIXELS * TRANSLUCENT.pixel / 2, "{second}");
    }

    #[test]
    fn test_space_between_the_parts_of_a_shape_is_free() {
        let path = |second: &str| {
            format!(r#"<path fill-opacity="0.5" d="M0 0h10v100h-10z{second}h10v100h-10z"/>"#)
        };
        let apart = each("", &path("M90 0"));
        let near = each("", &path("M20 0"));
        // Only the columns between them count.
        assert_eq!(apart, near + 70 * COLUMN);
        // The same for rows.
        let below = |y: u32| {
            let path = format!(r#"<path d="M0 0h100v10h-100zM0 {y}h100v10h-100z"/>"#);
            each("", &path)
        };
        assert_eq!(below(90), below(20) + 70 * ROW);
        // A contour that is not closed counts as well.
        let open = path("M20 0").replace('z', "");
        assert!(each("", &open) >= near - 10 * SEGMENT);
    }

    #[test]
    fn test_lines_that_cross_rows_and_each_other() {
        let zigzag = |lines: usize, height: f32| {
            let lines = format!("L100 {height}L0 0").repeat(lines / 2);
            each("", &format!(r#"<path d="M0 0{lines}"/>"#))
        };
        // All of them are in the same rows and columns, so each pair of them can cross. A row has
        // no more runs than pixels.
        let pairs = (200 * 199 - 100 * 99) / 2;
        assert_eq!(
            zigzag(200, 100.0) - zigzag(100, 100.0),
            100 * (400 * CROSSED_ROW + SEGMENT + LINE) + pairs * PAIR
        );
        // Lines that end in the first of the four rows of a pixel are never put in order.
        assert_eq!(
            zigzag(200, 0.25) - zigzag(100, 0.25),
            100 * (CROSSED_ROW + SEGMENT + LINE)
        );
        // A row of its own for each.
        let stairs = |lines: usize| {
            let lines = "h1v1".repeat(lines);
            each("", &format!(r#"<path d="M0 0{lines}"/>"#))
        };
        let crossed = 800 * (CROSSED_ROW + OPAQUE.run);
        assert!(stairs(100) < 200 * SEGMENT + crossed + PIXELS * OPAQUE.pixel + 80_000);
        // Lines that have only their rows or only their columns in common do not cross: twice as
        // many are not more than twice the work.
        let side_by_side = |x: usize| format!("M{} 0h1v100h-1z", 2 * x);
        let below_each_other = |y: usize| format!("M0 {}h100v1h-100z", 2 * y);
        let parts = |part: &dyn Fn(usize) -> String, count: usize| {
            let parts: String = (0..count).map(part).collect();
            each("", &format!(r#"<path d="{parts}"/>"#))
        };
        // A row has no more runs than pixels, and 99 pixels are one more than twice 49.
        let one_run_more = 100 * OPAQUE.run;
        assert!(parts(&side_by_side, 50) <= 2 * parts(&side_by_side, 25) + one_run_more);
        assert!(parts(&below_each_other, 50) <= 2 * parts(&below_each_other, 25));
        // Curves that turn back cross their rows more than once.
        let straight = each("", r#"<path d="M0 0C50 20 50 80 50 100"/>"#);
        let turning = each("", r#"<path d="M0 0C50 100 50 0 50 100"/>"#);
        assert!(turning >= straight + 2 * 400 * CROSSED_ROW);
        let quadratic = each("", r#"<path d="M0 0Q50 100 50 0"/>"#);
        assert!(quadratic >= 2 * 400 * CROSSED_ROW);
    }

    #[test]
    fn test_large_layers_are_drawn_in_tiles() {
        let layer = |attribute: &str, path: &str, shapes: usize| {
            format!(
                r#"<g {attribute}><path d="M-9000 0h19000v1h-19000z"/>{}</g>"#,
                path.repeat(shapes)
            )
        };
        let added_to = |attribute: &str, path: &str, side: u32| {
            let work = |shapes| {
                let filter = r#"<filter id="f"><feFlood/></filter>"#;
                let tree = tree(filter, &layer(attribute, path, shapes));
                count(&tree, side, u64::MAX).unwrap()
            };
            work(11) - work(1)
        };
        let added = |path: &str, side: u32| added_to(r#"filter="url(#f)""#, path, side);
        // At 4,000 pixels the layer is 20,000 pixels wide, which are three tiles. This shape is far
        // smaller than a pixel, so no line of it is in a row.
        let tiny = r#"<path d="M0 0h.001v.001z"/>"#;
        assert!(added(tiny, 4000) >= 3 * 10 * SHAPE);
        assert!(added(tiny, 4000) < 4 * 10 * SHAPE);
        assert!(added(tiny, 100) < 2 * 10 * SHAPE);
        // Without a filter the layer is not larger than the picture.
        assert!(added_to(r#"opacity="0.5""#, tiny, 4000) < 2 * 10 * SHAPE);
        // Two lines cross the 160 rows of this one, and are looked at in each tile.
        let small = r#"<path d="M0 0h1v1z"/>"#;
        assert!(added(small, 4000) >= 10 * 320 * (3 * CROSSED_ROW + OPAQUE.run));
    }

    #[test]
    fn test_strokes() {
        let line = |attributes: &str| {
            each(
                "",
                &format!(
                    r#"<path fill="none" stroke="red" stroke-opacity="0.5" {attributes} d="M0 0L100 100"/>"#
                ),
            )
        };
        let wide = line(r#"stroke-width="10""#);
        assert!(wide >= STROKED_SEGMENT + 4 * OUTLINE_SEGMENT + 1_000 * TRANSLUCENT.pixel);
        // A thin line does not cover the whole box around it.
        let thin = line(r#"stroke-width="2""#);
        assert!(wide - thin >= 1_000 * TRANSLUCENT.pixel, "{wide} {thin}");
        // The outline is made first, and then filled like any other shape.
        let stroked = r#"<path fill="none" stroke="red" stroke-width="10" d="M0 50h100"/>"#;
        let filled = r#"<path fill="red" d="M0 45h100v10h-100z"/>"#;
        let outline = SHAPE + 2 * STROKED_SEGMENT + 4 * OUTLINE_SEGMENT;
        assert!(each("", stroked) >= each("", filled) + outline);
    }

    #[test]
    fn test_dashes() {
        let line = |dash: &str| {
            each(
                "",
                &format!(
                    r#"<path fill="none" stroke="red" stroke-width="2" stroke-dasharray="{dash}" d="M0 50h100"/>"#
                ),
            )
        };
        let solid = line("none");
        // Each dash gets an outline.
        assert!(line("0.5") >= solid + 100 * (DASH + STROKED_SEGMENT));
        // The same dashes from a longer list.
        assert_eq!(
            line("0.5 0.5 0.5 0.5"),
            line("0.5") + 2 * DASH_NUMBER + DASH
        );
        // Beyond a million dashes nothing is drawn, but the dashes until then may be made.
        let many = line("0.00001");
        assert!(many >= 1_000_000 * DASH);
        assert!(many < 1_001_000 * DASH);
        // The same for a curve, and for the line back to the start.
        for path in ["M0 0C100 0 100 0 100 0", "M0 0Q50 0 100 0", "M0 0h50z"] {
            let path = format!(
                r#"<path fill="none" stroke="red" stroke-width="2" stroke-dasharray="0.5" d="{path}"/>"#
            );
            assert!(each("", &path) >= 99 * DASH);
        }
    }

    #[test]
    fn test_long_lists_of_dashes() {
        // The first dash is longer than the line, and nothing is on the picture.
        let line = |numbers: usize, path: &str| {
            let zeros = " 0".repeat(numbers - 2);
            each(
                "",
                &format!(
                    r#"<path fill="none" stroke="red" stroke-width="2" stroke-dasharray="1000000 1{zeros}" d="{path}"/>"#
                ),
            )
        };
        let one = "M0 -900h1";
        assert_eq!(
            line(2002, one) - line(1002, one),
            1000 * DASH_NUMBER + 500 * DASH
        );
        // Each contour begins the list again.
        let two = "M0 -900h1M0 -800h1";
        assert_eq!(
            line(2002, two) - line(1002, two),
            1000 * DASH_NUMBER + 2 * 500 * DASH
        );
    }

    #[test]
    fn test_pieces_of_curves_with_dashes() {
        let pieces = |scale: f32, points: [f32; 6]| {
            let [a, b, c, d, e, f] = points;
            let mut path = PathBuilder::new();
            path.move_to(0.0, 0.0);
            path.cubic_to(a, b, c, d, e, f);
            curve_pieces(&path.finish().unwrap(), scale)
        };
        // A quarter as far from a straight line is half as many pieces.
        let curve = [100.0, 0.0, 0.0, 100.0, 100.0, 100.0];
        assert_eq!(pieces(1.0, curve), 56);
        assert_eq!(pieces(4.0, curve), 113);
        assert_eq!(pieces(1.0, curve.map(|number| 4.0 * number)), 113);
        assert_eq!(pieces(1.0, [1.0, 0.0, 2.0, 0.0, 3.0, 0.0]), 1);
        // A straight one too is cut to the end if its coordinates are too coarse.
        let most = MAX_CURVE_PIECES as u64;
        assert_eq!(pieces(1.0, [1e12, 0.0, 2e12, 0.0, 3e12, 0.0]), most);
        assert_eq!(pieces(1e-9, [1e12, 0.0, 2e12, 0.0, 3e12, 0.0]), 1);
        let mut path = PathBuilder::new();
        path.move_to(0.0, 0.0);
        path.quad_to(100.0, 0.0, 100.0, 100.0);
        path.quad_to(100.0, 0.0, 0.0, 0.0);
        assert_eq!(curve_pieces(&path.finish().unwrap(), 1.0), 2 * 40);

        // They count only if there are dashes, and outside of the picture as well.
        let line = |dash: &str| {
            each(
                "",
                &format!(
                    r#"<path fill="none" stroke="red" stroke-width="2" stroke-dasharray="{dash}" d="M0 -900c100 0 0 100 100 100"/>"#
                ),
            )
        };
        assert!(line("1000000") >= line("none") + 56 * CURVE_PIECE);
    }

    #[test]
    fn test_shapes_have_a_largest_width_and_height() {
        let tile = |width: u32, height: u32| {
            let defs = format!(
                r#"<pattern id="c" width="{width}" height="{height}" patternUnits="userSpaceOnUse">
                <rect width="{width}" height="{height}"/></pattern>"#
            );
            count(&tree(&defs, &shape(r#"fill="url(#c)""#)), 100, u64::MAX)
        };
        assert!(tile(100_000, 1).is_ok());
        assert_eq!(tile(1_100_000, 1), Err(TooMuchWork));
        assert_eq!(tile(1, 1_100_000), Err(TooMuchWork));
    }

    #[test]
    fn test_hairlines() {
        let line = |width: &str, path: &str| {
            each(
                "",
                &format!(r#"<path fill="none" stroke="red" stroke-width="{width}" d="{path}"/>"#),
            )
        };
        let long = line("0.5", "M0 0L100 100");
        let short = line("0.5", "M0 0L10 10");
        assert!(long - short >= 90 * HAIRLINE_PIXEL);
        assert!(line("0.5", "M0 0L100 100z") >= long + 100 * HAIRLINE_PIXEL);
        // Wider lines get an outline.
        assert!(line("1.5", "M0 0L100 100") >= STROKED_SEGMENT + 4 * OUTLINE_SEGMENT);
        // What lies outside costs its lines only, and a long line what is on the picture.
        assert!(line("0.5", "M0 200L100 300") < 5 * SEGMENT + 3 * SHAPE);
        assert!(line("0.5", "M0 0L90000 90000") < long + 200 * (HAIRLINE_PIXEL + 1_000));
        // A curve is made of more lines the larger it is.
        let pixel = HAIRLINE_PIXEL + 2 * OPAQUE.run + OPAQUE.pixel;
        let curve = line("0.5", "M0 0C100 0 0 100 100 100");
        assert!(curve >= 400 * pixel + 82 * HAIRLINE, "{curve}");
        let curve = line("0.5", "M0 0Q100 0 100 100");
        assert!(curve >= 200 * pixel + 58 * HAIRLINE, "{curve}");
        // `shape-rendering` switches them off. Outside of the picture only the outline counts.
        let outside = |rendering: &str| {
            each(
                "",
                &format!(
                    r#"<path shape-rendering="{rendering}" fill="none" stroke="red" stroke-width="0.5" d="M0 200L100 300"/>"#
                ),
            )
        };
        assert!(outside("crispEdges") >= outside("geometricPrecision") + 2 * STROKED_SEGMENT);
    }

    /// An `<image>` of 10 x 10 pixels that shows `data`.
    fn image(mime: &str, data: &[u8]) -> String {
        let data: String = data.iter().map(|byte| format!("%{byte:02x}")).collect();
        format!(r#"<image width="10" height="10" xlink:href="data:{mime},{data}"/>"#)
    }

    #[test]
    fn test_pictures_are_decoded_each_time() {
        let png = |side| {
            let picture = resvg::tiny_skia::Pixmap::new(side, side).unwrap();
            each("", &image("image/png", &picture.encode_png().unwrap()))
        };
        assert!(png(300) - png(100) >= (300 * 300 - 100 * 100) * DECODED_PIXEL);
        let large = r#"<image width="100" height="100""#;
        let picture = resvg::tiny_skia::Pixmap::new(10, 10).unwrap();
        let small = image("image/png", &picture.encode_png().unwrap());
        let drawn = small.replace(r#"<image width="10" height="10""#, large);
        assert!(each("", &drawn) - each("", &small) >= (PIXELS - 11 * 11) * IMAGE_PIXEL);
        // Its bytes count too.
        let mut padded = picture.encode_png().unwrap();
        padded.resize(padded.len() + 1_000, 0);
        assert_eq!(
            each("", &image("image/png", &padded)) - each("", &small),
            1_000 * DECODED_BYTE
        );
    }

    #[test]
    fn test_scans_of_jpeg_and_frames_of_gif() {
        let jpeg = include_bytes!("tests/test.jpeg");
        let one = each("", &image("image/jpeg", jpeg));
        let scan = [0xff, 0xda];
        let scans = jpeg.windows(2).filter(|bytes| *bytes == scan).count() as u64;
        let mut more = jpeg.to_vec();
        more.extend(scan.repeat(3));
        let pixels = tree("", &image("image/jpeg", jpeg));
        let Node::Group(group) = &pixels.root().children()[0] else {
            panic!("no group around the picture");
        };
        let Node::Image(picture) = &group.children()[0] else {
            panic!("no picture");
        };
        let pixels = picture.size().width() as u64 * picture.size().height() as u64;
        assert!(one >= scans * pixels * DECODED_PIXEL);
        let added = each("", &image("image/jpeg", &more)) - one;
        assert_eq!(added, 3 * pixels * DECODED_PIXEL + 6 * DECODED_BYTE);

        // The size of a frame is not the size in the header, which is 1 x 1 here.
        let gif = b"GIF89a\x01\0\x01\0\0\0\0,\0\0\0\0\xff\xff\xff\xff\0";
        assert!(each("", &image("image/gif", gif)) >= GIF_PIXELS * DECODED_PIXEL);
    }

    /// The start of a WebP without loss, which is all that the count reads of it.
    fn webp(width: u32, height: u32) -> Vec<u8> {
        let mut data = b"RIFF\0\0\0\0WEBPVP8L\0\0\0\0\x2f".to_vec();
        data.extend(((width - 1) | ((height - 1) << 14)).to_le_bytes());
        data
    }

    #[test]
    fn test_webp_takes_longer_to_decode() {
        let picture = |side| each("", &image("image/webp", &webp(side, side)));
        assert!(picture(300) - picture(100) >= (300 * 300 - 100 * 100) * DECODED_WEBP_PIXEL);
    }

    /// The cases that counted too little in `docs/measurements/svg-image-limits.md`. Each has to
    /// count at least two thirds of the time that it took there.
    #[test]
    fn test_slowest_cases_count_enough() {
        let enough = |milliseconds: u64| milliseconds * 10_000_000 * 2 / 3;

        let mut masks = format!(r#"<mask id="m0">{SHAPE_100}</mask>"#);
        for level in 1..13 {
            masks += &format!(
                r##"<mask id="m{level}" mask="url(#m{})"><path d="M0 0h1v1zM99 99h1v1z"/></mask>"##,
                level - 1
            );
        }
        let chain = tree(&masks, &shape(r#"mask="url(#m12)""#));
        let chain = count(&chain, 5000, u64::MAX).unwrap();
        assert!(chain >= enough(7_354), "{chain}");

        let matrix = format!(
            r#"<filter id="f" x="0" y="0" width="1" height="1"><feConvolveMatrix order="20"
            edgeMode="wrap" kernelMatrix="{}"/></filter>"#,
            "1 ".repeat(400)
        );
        let matrix = tree(&matrix, &shape(r#"filter="url(#f)""#));
        let matrix = count(&matrix, 1000, u64::MAX).unwrap();
        assert!(matrix >= enough(149), "{matrix}");

        // One shape of 1,000 x 1,000 pixels.
        let gradient = |stops: usize, space: &str| {
            let stops: String = (0..stops)
                .map(|stop| {
                    let colour = ["black", "white"][stop % 2];
                    let offset = stop as f32 / stops as f32;
                    format!(r#"<stop offset="{offset}" stop-color="{colour}"/>"#)
                })
                .collect();
            let defs = format!(
                r#"<linearGradient id="c" color-interpolation="{space}">{stops}</linearGradient>"#
            );
            let shapes = |number: usize| {
                let tree = tree(&defs, &shape(r#"fill="url(#c)""#).repeat(number));
                count(&tree, 1000, u64::MAX).unwrap()
            };
            shapes(2) - shapes(1)
        };
        let plain = gradient(2, "sRGB");
        assert!(plain >= 13 * 10_000_000, "{plain}");
        let (few, many) = (gradient(2, "linearRGB"), gradient(100, "linearRGB"));
        assert!(few >= enough(26), "{few}");
        assert!(many >= enough(1_231), "{many}");
        // A tiny shape with 1,000 stops took 62 microseconds.
        let stops: String = (0..1000)
            .map(|stop| format!(r#"<stop offset="{}"/>"#, stop as f32 / 1000.0))
            .collect();
        let stops = format!(r#"<linearGradient id="c">{stops}</linearGradient>"#);
        let tiny = each(&stops, r#"<path fill="url(#c)" d="M0 0h1v1z"/>"#);
        assert!(tiny >= 620_000, "{tiny}");

        // One of the three pictures of that case, which has 3,644,896 bytes.
        let picture = each("", &image("image/webp", &webp(2560, 1920))) + 3_644_896 * DECODED_BYTE;
        assert!(picture >= enough(170), "{picture}");
    }

    #[test]
    fn test_svg_pictures_inside() {
        let inner = |shapes: usize| {
            let source = format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10">{}</svg>"#,
                r#"<path d="M0 0h1v1z"/>"#.repeat(shapes)
            );
            each("", &image("image/svg+xml", source.as_bytes()))
        };
        // It is drawn on a layer as large as the whole picture.
        assert!(inner(1) >= PIXELS * LAYER_PIXEL + SHAPE);
        assert!(inner(11) - inner(1) >= 10 * SHAPE);
    }

    /// What it costs to draw a shape of 100 x 100 pixels with a filter of these parts.
    fn filter(parts: &str) -> u64 {
        let defs = format!(
            r##"<g id="ten">{}</g>
            <filter id="f" x="0" y="0" width="1" height="1">{parts}</filter>"##,
            SHAPE_100.repeat(10)
        );
        each(&defs, &shape(r#"filter="url(#f)""#))
    }

    #[test]
    fn test_filters() {
        let flood = filter("<feFlood/>");
        assert!(
            flood >=
                PRIMITIVE +
                    PIXELS * (LAYER_PIXEL + FILTER_PIXEL + PRIMITIVE_PIXEL + FLOOD_PIXEL)
        );
        assert!(
            filter("<feFlood/><feFlood/>") >=
                flood + PRIMITIVE + FILTERED * (PRIMITIVE_PIXEL + FLOOD_PIXEL)
        );

        let gamma =
            r#"<feComponentTransfer><feFuncG type="gamma" exponent="2"/></feComponentTransfer>"#;
        let table = r#"<feComponentTransfer><feFuncG type="table" tableValues="0 1"/></feComponentTransfer>"#;
        let light = r#"<feDistantLight azimuth="9"/>"#;
        let diffuse = format!("<feDiffuseLighting>{light}</feDiffuseLighting>");
        let specular = format!("<feSpecularLighting>{light}</feSpecularLighting>");
        let one = INPUT_PIXEL;
        for (part, weight) in [
            ("<feBlend in2='SourceAlpha'/>", 2 * one + BLEND_PIXEL),
            ("<feComposite in2='SourceAlpha'/>", 2 * one + BLEND_PIXEL),
            (
                "<feDisplacementMap scale='5' in2='SourceAlpha'/>",
                2 * one + DISPLACEMENT_PIXEL,
            ),
            (
                "<feColorMatrix type='hueRotate' values='9'/>",
                one + COLOR_MATRIX_PIXEL,
            ),
            (gamma, one + TRANSFER_PIXEL),
            (table, one + TRANSFER_PIXEL),
            (diffuse.as_str(), one + LIGHTING_PIXEL),
            (specular.as_str(), one + LIGHTING_PIXEL),
            (
                "<feDropShadow stdDeviation='3'/>",
                one + BLUR_PIXEL + DROP_SHADOW_PIXEL,
            ),
            ("<feGaussianBlur stdDeviation='3'/>", one + BLUR_PIXEL),
            ("<feGaussianBlur stdDeviation='0 3'/>", one + BLUR_PIXEL),
            ("<feGaussianBlur stdDeviation='1'/>", one + BLUR_PIXEL),
            ("<feOffset dx='3'/>", one + OFFSET_PIXEL),
            ("<feTile/>", one + TILE_PIXEL),
            (
                "<feMerge><feMergeNode/><feMergeNode/><feMergeNode/></feMerge>",
                3 * (one + MERGE_PIXEL),
            ),
        ] {
            // The tables, the inputs, and the rows of a blur count beside the pixels.
            let work = filter(part) - flood;
            let least = FILTERED * weight - FILTERED * FLOOD_PIXEL;
            let blur = BLUR + 100 * (BLUR_ROW + BLUR_COLUMN);
            assert!(
                (least..=least + u64::max(GAMMA, blur) + 3 * INPUT).contains(&work),
                "{part}: {work}, not {least}"
            );
        }
    }

    #[test]
    fn test_filters_whose_work_depends_on_their_values() {
        let flood = filter("<feFlood/>") - FILTERED * FLOOD_PIXEL + FILTERED * INPUT_PIXEL + INPUT;
        for radius in ["2", "2 1", "5000"] {
            let morphology = filter(&format!("<feMorphology radius='{radius}'/>"));
            assert_eq!(morphology - flood, FILTERED * MORPHOLOGY_PIXEL);
        }

        let matrix = |attributes: &str, numbers: usize| {
            let numbers = "1 ".repeat(numbers);
            filter(&format!(
                "<feConvolveMatrix {attributes} kernelMatrix='{numbers}'/>"
            )) - flood
        };
        let numbers = |columns: u64, rows: u64| {
            let count = columns * rows;
            FILTERED * (count * MATRIX_STEP + rows * MATRIX_ROW) +
                rows * (100 + columns + 8) * MATRIX_CELL +
                100 * columns * MATRIX_BORDER +
                count * TABLE_VALUE
        };
        assert_eq!(matrix("order='3'", 9), numbers(3, 3));
        assert_eq!(matrix("order='4 2'", 8), numbers(4, 2));
        assert_eq!(matrix("order='2 4'", 8), numbers(2, 4));
        // With the wrong number of values, the input is only copied.
        for order in ["3", "1 1000000000"] {
            assert_eq!(
                matrix(&format!("order='{order}'"), 8),
                FILTERED * OFFSET_PIXEL + 8 * TABLE_VALUE
            );
        }
        for edge_mode in ["none", "wrap"] {
            let far = format!("order='250 1' targetX='249' edgeMode='{edge_mode}'");
            assert_eq!(matrix(&far, 250), numbers(250, 1));
        }

        let table = |numbers: usize| {
            let numbers = "1 ".repeat(numbers);
            filter(&format!(
                "<feComponentTransfer><feFuncA type='discrete' tableValues='{numbers}'/>
                </feComponentTransfer>"
            ))
        };
        assert_eq!(table(1010) - table(10), 1000 * TABLE_VALUE);

        let turbulence = |octaves: &str| {
            filter(&format!(
                "<feTurbulence baseFrequency='0.1' numOctaves='{octaves}'/>"
            ))
        };
        assert_eq!(turbulence("9") - turbulence("1"), 8 * FILTERED * OCTAVE);
        // It has no input.
        assert_eq!(
            turbulence("1") + FILTERED * INPUT_PIXEL + INPUT,
            flood + TURBULENCE + FILTERED * OCTAVE
        );
        assert!(turbulence("0") >= TURBULENCE);
        assert_eq!(turbulence("-5"), turbulence("1"));
        assert_eq!(turbulence("4294967295"), turbulence("24"));
    }

    /// `PRIMITIVE_PIXEL` and `INPUT_PIXEL` come on top of these, and are more than most of them.
    #[test]
    fn test_pixels_of_filters_count_what_they_take() {
        for (weight, measured) in [
            (BLEND_PIXEL, 40),
            (COLOR_MATRIX_PIXEL, 22),
            (DISPLACEMENT_PIXEL, 118),
            (FLOOD_PIXEL, 17),
            (LIGHTING_PIXEL, 113),
            (MERGE_PIXEL, 4),
            (MORPHOLOGY_PIXEL, 33),
            (OFFSET_PIXEL, 4),
            (TILE_PIXEL, 4),
            (TRANSFER_PIXEL, 99),
        ] {
            assert!(weight >= measured, "{weight} is less than {measured}");
        }
    }

    /// What the parts of filters took when they were measured, in units for each pixel: see
    /// `docs/measurements/svg-image-limits.md`. A small or narrow region takes far more for each.
    #[test]
    fn test_parts_of_filters_count_what_they_take() {
        let matrix = |order: &str| {
            let numbers = "1 ".repeat(400);
            format!("<feConvolveMatrix order='{order}' edgeMode='wrap' kernelMatrix='{numbers}'/>")
        };
        let table = "1 ".repeat(100_000);
        let table = ["R", "G", "B", "A"]
            .map(|channel| format!("<feFunc{channel} type='table' tableValues='{table}'/>"))
            .concat();
        let gamma = ["R", "G", "B", "A"]
            .map(|channel| format!("<feFunc{channel} type='gamma' exponent='0.9'/>"))
            .concat();
        // 1000 x 1000 pixels, 1 x 1000, 1000 x 1, and a single one.
        let sizes = [(100.0, 100.0), (0.09, 100.0), (100.0, 0.09), (0.09, 0.09)];
        for (part, measured) in [
            (
                "<feGaussianBlur stdDeviation='1'/>",
                [177, 5_181, 713, 92_326],
            ),
            ("<feDropShadow stdDeviation='1'/>", [227, 404, 15, 10_684]),
            ("<feTurbulence/>", [122, 753, 265, 161_130]),
            (
                "<feTurbulence numOctaves='9'/>",
                [1_241, 1_855, 1_023, 161_604],
            ),
            (
                &format!("<feComponentTransfer>{gamma}</feComponentTransfer>"),
                [62, 944, 233, 247_190],
            ),
            (
                &format!("<feComponentTransfer>{table}</feComponentTransfer>"),
                [99, 3_214, 1_949, 2_039_743],
            ),
            (
                "<feSpecularLighting><feSpotLight/></feSpecularLighting>",
                [135, 1_371, 116, 4_230],
            ),
            (
                "<feDisplacementMap scale='90' in2='SourceGraphic'/>",
                [118, 603, 62, 3_809],
            ),
            ("<feMorphology radius='9'/>", [62, 656, 141, 3_963]),
            (&matrix("20"), [1_560, 13_782, 1_314, 67_971]),
            (&matrix("400 1"), [1_385, 36_269, 884, 59_451]),
            (&matrix("1 400"), [6_080, 53_866, 12_260, 202_120]),
        ] {
            for ((width, height), measured) in sizes.into_iter().zip(measured) {
                let filter = |parts: &str| {
                    let defs = format!(
                        r#"<filter id="f" filterUnits="userSpaceOnUse" x="0" y="0"
                        width="{width}" height="{height}"><feOffset/>{parts}</filter>"#
                    );
                    let tree = tree(&defs, &shape(r#"filter="url(#f)""#));
                    count(&tree, 1000, u64::MAX).unwrap()
                };
                let pixels = (width * 10.0_f64).ceil() as u64 * (height * 10.0_f64).ceil() as u64;
                let work = filter(part) - filter("");
                assert!(
                    work >= measured * pixels,
                    "{part} on {width} x {height}: {work}"
                );
            }
        }
    }

    #[test]
    fn test_matrix_with_many_rows_is_refused_for_its_memory() {
        // `filtra` keeps 16 bytes for each of the 1,000 pixels, once for each row of the matrix.
        let is_refused = |rows: usize| {
            let defs = format!(
                r#"<filter id="f" filterUnits="userSpaceOnUse" x="0" y="0" width="100"
                height="0.09"><feConvolveMatrix order="1 {rows}" kernelMatrix="{}"/></filter>"#,
                "1 ".repeat(rows)
            );
            let tree = tree(&defs, &shape(r#"filter="url(#f)""#));
            count(&tree, 1000, MAX_SVG_DRAWING).is_err()
        };
        assert!(!is_refused(20_000));
        // This one would take 1.3 GB.
        assert!(is_refused(80_000));
    }

    #[test]
    fn test_results_that_a_filter_keeps_are_bounded() {
        // All the results are needed at the end, each with 100 MB.
        let is_refused = |results: usize| {
            let floods: String = (0..results)
                .map(|index| format!(r#"<feFlood result="r{index}"/>"#))
                .collect();
            let nodes: String = (0..results)
                .map(|index| format!(r#"<feMergeNode in="r{index}"/>"#))
                .collect();
            let defs = format!(
                r#"<filter id="f" x="0" y="0" width="1" height="1">{floods}
                <feMerge>{nodes}</feMerge></filter>"#
            );
            let tree = tree(&defs, &shape(r#"filter="url(#f)""#));
            count(&tree, 5000, MAX_SVG_DRAWING).is_err()
        };
        assert!(!is_refused(5));
        assert!(is_refused(11));
    }

    #[test]
    fn test_pictures_and_many_parts_in_filters() {
        let image = filter(r##"<feImage xlink:href="#ten"/>"##);
        assert!(image >= filter("<feFlood/>") + 10 * (SHAPE + PIXELS * OPAQUE.pixel));

        // The place for the result of each part is looked for among those before it.
        let parts = |parts: usize| filter(&r#"<feOffset dx="1"/>"#.repeat(parts));
        let (second, last) = (parts(2) - parts(1), parts(11) - parts(10));
        assert_eq!(last - second, 9 * EARLIER_PART);
    }

    #[test]
    fn test_filter_counts_also_if_nothing_of_it_can_be_seen() {
        let work = |parts: usize| {
            let parts = "<feTurbulence/>".repeat(parts);
            // The second filter works on the layer of the first one, which its region is not on.
            let defs = format!(
                r#"<filter id="f" x="0" y="0" width="1" height="1"><feFlood/></filter>
                <filter id="g" filterUnits="userSpaceOnUse" x="900" y="900" width="9" height="9">
                {parts}</filter>"#
            );
            each(&defs, &shape(r#"filter="url(#f) url(#g)""#))
        };
        assert!(work(11) - work(1) >= 10 * TURBULENCE);
    }

    #[test]
    fn test_filter_works_on_its_region_only() {
        let work = |width: &str| {
            let defs = format!(
                r#"<filter id="f" x="0" y="0" width="{width}" height="1"><feFlood/></filter>"#
            );
            each(&defs, &shape(r#"filter="url(#f)""#))
        };
        assert!(work("1") >= work("0.5") + PIXELS / 2 * (FILTER_PIXEL + PRIMITIVE_PIXEL));
        // A layer is as large as all its filters together. Each works on its own part.
        let defs = r#"<filter id="a" x="0" y="0" width="1" height="1"><feFlood/></filter>
            <filter id="b" x="0" y="0" width="0.5" height="1"><feFlood/></filter>"#;
        let with_second = |name: &str| {
            let filters = format!(r#"filter="url(#a) url(#{name})""#);
            each(defs, &shape(&filters))
        };
        assert_eq!(
            with_second("a") - with_second("b"),
            PIXELS / 2 * FILTER_PIXEL + (FILTERED - 56 * 100) * (PRIMITIVE_PIXEL + FLOOD_PIXEL)
        );
        // The layer of a filter that is turned is drawn slowly.
        let filter = r#"<filter id="f" x="0" y="0" width="1" height="1"><feFlood/></filter>"#;
        let turned = format!(
            r#"<g transform="rotate(30)">{}</g>"#,
            shape(r#"filter="url(#f)""#)
        );
        assert!(each(filter, &turned) >= work("1") + PIXELS * (SLOW_LAYER_PIXEL - LAYER_PIXEL) / 2);
    }

    #[test]
    fn test_real_pictures_are_far_below_the_limit() {
        let options = Options::default();
        for (name, source) in [
            (
                "a map",
                include_bytes!(
                    "../../tests/blink_perf_tests/perf_tests/svg/resources/WorldIso.svg"
                )
                .as_slice(),
            ),
            (
                "another map",
                include_bytes!(
                    "../../tests/blink_perf_tests/perf_tests/svg/resources/MtSaintHelens.svg"
                ),
            ),
            (
                "a drawing",
                include_bytes!(
                    "../../tests/blink_perf_tests/perf_tests/svg/resources/Worldcup.svg"
                ),
            ),
            ("icons", icon_sheet().as_bytes()),
        ] {
            let tree = Tree::from_data(source, &options, &Resolvers::default()).unwrap();
            let size = tree.size();
            // In a small picture all the lines are close together.
            for side in [16.0, 200.0, 2000.0] {
                let scale = side / size.width().max(size.height());
                let work = svg_drawing_work(
                    &tree,
                    Transform::from_scale(scale, scale),
                    (size.width() * scale).ceil() as u32,
                    (size.height() * scale).ceil() as u32,
                    MAX_SVG_DRAWING / 2,
                );
                // It is really drawn.
                assert!(work.unwrap() >= 100 * SHAPE, "{name} at {side}");
            }
        }
    }

    /// The icons of Font Awesome, side by side in one picture. Its file is a font, which `usvg`
    /// does not draw.
    fn icon_sheet() -> String {
        let font = include_str!("../../tests/wpt/tests/tools/wave/www/webfonts/fa-solid-900.svg");
        let icons: String = font
            .split("\nd=\"")
            .skip(1)
            .enumerate()
            .map(|(index, icon)| {
                let data = icon.split('"').next().unwrap();
                let (x, y) = (index % 32 * 512, index / 32 * 512);
                format!(r#"<path transform="translate({x} {y})" d="{data}"/>"#)
            })
            .collect();
        format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16384 16384">{icons}</svg>"#
        )
    }
}
