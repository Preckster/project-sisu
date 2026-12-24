// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! **Check 18, the display list itself** (issue #1014). Before painting has a list from a content
//! process, the gate goes through it: it is whole, as layout makes it, and it refers only to what it
//! defines itself.
//!
//! The rules are written down in `docs/design/process-broker/1014-whole-display-lists.md`. The numbers in a list are given by
//! WebRender's `DisplayListBuilder`, which counts up. The checks hold a list to that, so "defined
//! before" is one comparison and nothing has to be looked up.
//!
//! Neither `Reader::item` nor `filter` has a wildcard arm: a new kind of item or filter in
//! WebRender does not compile here until someone has said what holds for it.

use paint_api::display_list::{PaintDisplayListInfo, ScrollTree, SpatialTreeNodeInfo};
use webrender_api::units::{LayoutRect, LayoutSize};
use webrender_api::{
    BorderDetails, BuiltDisplayList, ClipChainId, ClipId, CommonItemProperties, DisplayItem,
    DisplayItemRef, ExternalScrollId, FilterOp, MAX_TEXT_RUN_LENGTH, NinePatchBorderSource,
    PipelineId, PrimitiveFlags, PropertyBinding, PropertyBindingKey, RasterSpace, ReferenceFrameKind,
    ReferenceTransformBinding, SpatialId, SpatialTreeItem,
};

/// How deep the spatial nodes, the clips and the stacking contexts of one list may be nested, each
/// counted apart.
pub const MOST_NESTED: usize = 512;

/// The most colour stops of one gradient, so that they fit into one row of WebRender's buffer.
pub const MOST_GRADIENT_STOPS: usize = 720;

/// The spatial nodes that every page has without defining them: its root reference frame and its
/// root scroll frame.
const ROOT_SPATIAL_NODES: usize = 2;

/// The number of a list's first clip. 0 is the clip that WebRender makes for the page itself.
const FIRST_CLIP: usize = 1;

const NOT_LAYOUTS: &str = "asks for something that layout never makes";
const TOO_DEEP: &str = "nests more deeply than painting can follow";

type Checked<T = ()> = Result<T, &'static str>;

/// The pages that the items of `list` embed, by WebRender's two numbers, or what is wrong with the
/// list, which is for `page`.
///
/// Panics, as WebRender's own reader does, if the bytes are no display list.
pub(crate) fn embedded_pages(
    list: &BuiltDisplayList,
    page: PipelineId,
) -> Checked<Vec<(u32, u32)>> {
    let mut reader = Reader::new(page);
    let mut checked = Ok(());
    list.iter_spatial_tree(|node| {
        if checked.is_ok() {
            checked = reader.spatial_node(node);
        }
    });
    checked?;
    let mut items = list.iter();
    while let Some(item) = items.next_raw() {
        reader.item(&item)?;
    }
    reader.end()
}

/// Whether painting can follow what the information of a list says of its scroll frames: the
/// window's thread goes up and down this tree when a page is scrolled or a point is looked up.
pub(crate) fn information(info: &PaintDisplayListInfo) -> Checked {
    let page = info.pipeline_id;
    scroll_tree(&info.scroll_tree, page)?;
    let nodes = info.scroll_tree.nodes.len();
    if info.iframes.values().any(|(node, _)| node.index >= nodes) {
        return Err("has an embedded page in a scroll frame that it does not define");
    }
    match info.caret_property_binding {
        Some((key, _)) if !is_own_key(key, page) => Err("animates something of another page"),
        _ => Ok(()),
    }
}

fn scroll_tree(tree: &ScrollTree, page: PipelineId) -> Checked {
    const NO_TREE: &str = "has scroll frames that are no tree";
    let mut depths: Vec<usize> = Vec::with_capacity(tree.nodes.len());
    let mut children = 0;
    for (index, node) in tree.nodes.iter().enumerate() {
        depths.push(match node.parent {
            None if index == 0 => 1,
            Some(parent) if parent.index < index => deeper(depths[parent.index], 1)?,
            _ => return Err(NO_TREE),
        });
        // Each node but the first is once in the list of the parent that it names itself.
        let mut last = index;
        for child in &node.children {
            let names_this = tree
                .nodes
                .get(child.index)
                .and_then(|child| child.parent)
                .is_some_and(|parent| parent.index == index);
            if child.index <= last || !names_this {
                return Err(NO_TREE);
            }
            last = child.index;
            children += 1;
        }
        match &node.info {
            SpatialTreeNodeInfo::Scroll(scroll) => own_scroll_id(scroll.external_id, page)?,
            SpatialTreeNodeInfo::ReferenceFrame(frame) => reference_frame_kind(frame.kind, page)?,
            SpatialTreeNodeInfo::Sticky(_) => {},
        }
    }
    if children + 1 != tree.nodes.len() {
        return Err(NO_TREE);
    }
    Ok(())
}

/// `depth` and `more` below it, if that is not too deep.
fn deeper(depth: usize, more: usize) -> Checked<usize> {
    let depth = depth.saturating_add(more);
    if depth > MOST_NESTED {
        return Err(TOO_DEEP);
    }
    Ok(depth)
}

/// WebRender finds a scroll frame by this number among those of all pages of the window.
fn own_scroll_id(id: ExternalScrollId, page: PipelineId) -> Checked {
    if id.pipeline_id() != page {
        return Err("names a scroll frame of another page");
    }
    Ok(())
}

fn reference_frame_kind(kind: ReferenceFrameKind, page: PipelineId) -> Checked {
    match kind {
        // A promise about the transform, which layout never gives.
        ReferenceFrameKind::Transform {
            is_2d_scale_translation: true,
            ..
        } => Err(NOT_LAYOUTS),
        ReferenceFrameKind::Transform { .. } => Ok(()),
        ReferenceFrameKind::Perspective {
            scrolling_relative_to,
        } => scrolling_relative_to.map_or(Ok(()), |id| own_scroll_id(id, page)),
    }
}

/// The key that layout gives to what is animated in `page`: the page's two numbers.
fn is_own_key<T>(key: PropertyBindingKey<T>, page: PipelineId) -> bool {
    let key: u64 = key.into();
    key == (u64::from(page.0) << 32) + u64::from(page.1)
}

/// The number of entries of an array that belongs to an item. All of them are read, so that they are
/// there.
fn entries(array: impl Iterator) -> usize {
    array.count()
}

fn enough_stops(stops: usize) -> Checked {
    if !(2..=MOST_GRADIENT_STOPS).contains(&stops) {
        return Err("has a gradient with too few or too many colours");
    }
    Ok(())
}

/// That a pattern moves on from one tile to the next, if it covers anything.
fn tiles(bounds: &LayoutRect, tile: LayoutSize, spacing: LayoutSize) -> Checked {
    let step = tile + spacing;
    if bounds.is_empty() || (step.width > 0.0 && step.height > 0.0) {
        return Ok(());
    }
    Err("repeats a tile without a size")
}

fn primitive_flags(flags: PrimitiveFlags) -> Checked {
    // The others are for the parts of a browser's own window.
    if !PrimitiveFlags::IS_BACKFACE_VISIBLE.contains(flags) {
        return Err(NOT_LAYOUTS);
    }
    Ok(())
}

/// The filters of CSS. Those of SVG are a graph with numbers of its own, and some of the others
/// need data beside them.
fn filter(filter: FilterOp) -> Checked {
    match filter {
        FilterOp::Identity |
        FilterOp::Blur(..) |
        FilterOp::Brightness(_) |
        FilterOp::Contrast(_) |
        FilterOp::Grayscale(_) |
        FilterOp::HueRotate(_) |
        FilterOp::Invert(_) |
        FilterOp::Opacity(PropertyBinding::Value(_), _) |
        FilterOp::Saturate(_) |
        FilterOp::Sepia(_) |
        FilterOp::DropShadow(_) => Ok(()),
        FilterOp::Opacity(PropertyBinding::Binding(..), _) |
        FilterOp::ColorMatrix(_) |
        FilterOp::SrgbToLinear |
        FilterOp::LinearToSrgb |
        FilterOp::ComponentTransfer |
        FilterOp::Flood(_) |
        FilterOp::SVGFESourceGraphic { .. } |
        FilterOp::SVGFESourceAlpha { .. } |
        FilterOp::SVGFEIdentity { .. } |
        FilterOp::SVGFEOpacity { .. } |
        FilterOp::SVGFEToAlpha { .. } |
        FilterOp::SVGFEBlendDarken { .. } |
        FilterOp::SVGFEBlendLighten { .. } |
        FilterOp::SVGFEBlendMultiply { .. } |
        FilterOp::SVGFEBlendNormal { .. } |
        FilterOp::SVGFEBlendScreen { .. } |
        FilterOp::SVGFEBlendOverlay { .. } |
        FilterOp::SVGFEBlendColorDodge { .. } |
        FilterOp::SVGFEBlendColorBurn { .. } |
        FilterOp::SVGFEBlendHardLight { .. } |
        FilterOp::SVGFEBlendSoftLight { .. } |
        FilterOp::SVGFEBlendDifference { .. } |
        FilterOp::SVGFEBlendExclusion { .. } |
        FilterOp::SVGFEBlendHue { .. } |
        FilterOp::SVGFEBlendSaturation { .. } |
        FilterOp::SVGFEBlendColor { .. } |
        FilterOp::SVGFEBlendLuminosity { .. } |
        FilterOp::SVGFEColorMatrix { .. } |
        FilterOp::SVGFEComponentTransfer { .. } |
        FilterOp::SVGFECompositeArithmetic { .. } |
        FilterOp::SVGFECompositeATop { .. } |
        FilterOp::SVGFECompositeIn { .. } |
        FilterOp::SVGFECompositeLighter { .. } |
        FilterOp::SVGFECompositeOut { .. } |
        FilterOp::SVGFECompositeOver { .. } |
        FilterOp::SVGFECompositeXOR { .. } |
        FilterOp::SVGFEConvolveMatrixEdgeModeDuplicate { .. } |
        FilterOp::SVGFEConvolveMatrixEdgeModeNone { .. } |
        FilterOp::SVGFEConvolveMatrixEdgeModeWrap { .. } |
        FilterOp::SVGFEDiffuseLightingDistant { .. } |
        FilterOp::SVGFEDiffuseLightingPoint { .. } |
        FilterOp::SVGFEDiffuseLightingSpot { .. } |
        FilterOp::SVGFEDisplacementMap { .. } |
        FilterOp::SVGFEDropShadow { .. } |
        FilterOp::SVGFEFlood { .. } |
        FilterOp::SVGFEGaussianBlur { .. } |
        FilterOp::SVGFEImage { .. } |
        FilterOp::SVGFEMorphologyDilate { .. } |
        FilterOp::SVGFEMorphologyErode { .. } |
        FilterOp::SVGFEOffset { .. } |
        FilterOp::SVGFESpecularLightingDistant { .. } |
        FilterOp::SVGFESpecularLightingPoint { .. } |
        FilterOp::SVGFESpecularLightingSpot { .. } |
        FilterOp::SVGFETile { .. } |
        FilterOp::SVGFETurbulenceWithFractalNoiseWithNoStitching { .. } |
        FilterOp::SVGFETurbulenceWithFractalNoiseWithStitching { .. } |
        FilterOp::SVGFETurbulenceWithTurbulenceNoiseWithNoStitching { .. } |
        FilterOp::SVGFETurbulenceWithTurbulenceNoiseWithStitching { .. } => Err(NOT_LAYOUTS),
    }
}

/// What was pushed and is not popped yet.
enum Open {
    ReferenceFrame,
    /// With the depth of the stacking contexts outside it.
    StackingContext(usize),
}

/// What a list has defined up to the item that is read.
struct Reader {
    page: PipelineId,
    /// How deep each spatial node is. The place in here is the node's number.
    spatial_nodes: Vec<usize>,
    /// The number of the next clip.
    next_clip: usize,
    /// How many clips each clip chain has, with those of its parents. The place in here is the
    /// chain's number.
    clip_chains: Vec<usize>,
    open: Vec<Open>,
    /// How deep the stacking contexts are that are open, each counted with its filters.
    depth: usize,
    /// Whether there is a shadow that is not popped yet.
    in_shadow: bool,
    /// The colour stops and the filters that belong to the next item.
    stops: usize,
    filters: usize,
    embedded: Vec<(u32, u32)>,
}

impl Reader {
    fn new(page: PipelineId) -> Self {
        Self {
            page,
            spatial_nodes: (1..=ROOT_SPATIAL_NODES).collect(),
            next_clip: FIRST_CLIP,
            clip_chains: Vec::new(),
            open: Vec::new(),
            depth: 0,
            in_shadow: false,
            stops: 0,
            filters: 0,
            embedded: Vec::new(),
        }
    }

    fn spatial_node(&mut self, node: &SpatialTreeItem) -> Checked {
        let (id, parent) = match node {
            SpatialTreeItem::ScrollFrame(frame) => {
                own_scroll_id(frame.external_id, self.page)?;
                (frame.scroll_frame_id, frame.parent_space)
            },
            SpatialTreeItem::ReferenceFrame(frame) => {
                reference_frame_kind(frame.reference_frame.kind, self.page)?;
                match frame.reference_frame.transform {
                    ReferenceTransformBinding::Static {
                        binding: PropertyBinding::Value(_),
                    } => {},
                    ReferenceTransformBinding::Static {
                        binding: PropertyBinding::Binding(..),
                    } |
                    ReferenceTransformBinding::Computed { .. } => return Err(NOT_LAYOUTS),
                }
                (frame.reference_frame.id, frame.parent_spatial_id)
            },
            SpatialTreeItem::StickyFrame(frame) => {
                if frame.transform.is_some() {
                    return Err(NOT_LAYOUTS);
                }
                (frame.id, frame.parent_spatial_id)
            },
            SpatialTreeItem::Invalid => return Err(NOT_LAYOUTS),
        };
        self.space(parent)?;
        if id != SpatialId::new(self.spatial_nodes.len(), self.page) {
            return Err("defines a spatial node out of turn");
        }
        self.spatial_nodes
            .push(deeper(self.spatial_nodes[parent.0], 1)?);
        Ok(())
    }

    fn space(&self, id: SpatialId) -> Checked {
        if id.pipeline_id() != self.page || id.0 >= self.spatial_nodes.len() {
            return Err("names a spatial node that it does not define");
        }
        Ok(())
    }

    /// How many clips the chain has. The number of no chain is refused.
    fn clip_chain(&self, id: ClipChainId) -> Checked<usize> {
        usize::try_from(id.0)
            .ok()
            .filter(|_| id.1 == self.page)
            .and_then(|index| self.clip_chains.get(index).copied())
            .ok_or("names a clip chain that it has not defined")
    }

    /// The same where an item may have no clip chain.
    fn clip_chain_or_none(&self, id: ClipChainId) -> Checked {
        if id != ClipChainId::INVALID {
            self.clip_chain(id)?;
        }
        Ok(())
    }

    fn define_clip(&mut self, id: ClipId, space: SpatialId) -> Checked {
        self.space(space)?;
        if id != ClipId(self.next_clip, self.page) {
            return Err("defines a clip out of turn");
        }
        self.next_clip += 1;
        Ok(())
    }

    fn define_clip_chain(
        &mut self,
        id: ClipChainId,
        parent: Option<ClipChainId>,
        clips: impl Iterator<Item = ClipId>,
    ) -> Checked {
        let mut depth = parent.map_or(Ok(0), |parent| self.clip_chain(parent))?;
        // A chain without a clip is a step too.
        depth = deeper(depth, 1)?;
        for (index, clip) in clips.enumerate() {
            if clip.1 != self.page || !(FIRST_CLIP..self.next_clip).contains(&clip.0) {
                return Err("names a clip that it has not defined");
            }
            depth = deeper(depth, usize::from(index > 0))?;
        }
        if id != ClipChainId(self.clip_chains.len() as u64, self.page) {
            return Err("defines a clip chain out of turn");
        }
        self.clip_chains.push(depth);
        Ok(())
    }

    fn common(&self, common: &CommonItemProperties) -> Checked {
        self.space(common.spatial_id)?;
        self.clip_chain_or_none(common.clip_chain_id)?;
        primitive_flags(common.flags)
    }

    /// Nothing that begins or ends a layer is between a shadow and its end.
    fn not_in_shadow(&self) -> Checked {
        if self.in_shadow {
            return Err("has a shadow that does not end where it began");
        }
        Ok(())
    }

    fn item(&mut self, item: &DisplayItemRef<'_, '_>) -> Checked {
        match item.item() {
            // Arrays for the item that follows.
            DisplayItem::SetGradientStops => {
                self.stops = entries(item.gradient_stops().iter());
                return Ok(());
            },
            DisplayItem::SetFilterOps => {
                self.filters = 0;
                for op in item.filters().iter() {
                    filter(op)?;
                    self.filters += 1;
                }
                return Ok(());
            },
            DisplayItem::SetFilterData | DisplayItem::SetPoints => return Err(NOT_LAYOUTS),

            DisplayItem::Rectangle(rectangle) => {
                self.common(&rectangle.common)?;
                if let PropertyBinding::Binding(key, _) = rectangle.color &&
                    !is_own_key(key, self.page)
                {
                    return Err("animates something of another page");
                }
            },
            DisplayItem::HitTest(area) => {
                self.space(area.spatial_id)?;
                self.clip_chain_or_none(area.clip_chain_id)?;
                primitive_flags(area.flags)?;
            },
            DisplayItem::Text(text) => {
                self.common(&text.common)?;
                if entries(item.glyphs().iter()) > MAX_TEXT_RUN_LENGTH {
                    return Err("has too many glyphs in one piece");
                }
            },
            DisplayItem::Line(line) => self.common(&line.common)?,
            DisplayItem::Border(border) => {
                self.common(&border.common)?;
                if let BorderDetails::NinePatch(patch) = &border.details {
                    if patch.width <= 0 || patch.height <= 0 {
                        return Err("has a border of an image without a size");
                    }
                    match patch.source {
                        NinePatchBorderSource::Image(..) => {},
                        NinePatchBorderSource::Gradient(_) |
                        NinePatchBorderSource::RadialGradient(_) |
                        NinePatchBorderSource::ConicGradient(_) => enough_stops(self.stops)?,
                    }
                }
            },
            DisplayItem::BoxShadow(shadow) => self.common(&shadow.common)?,
            DisplayItem::Gradient(gradient) => {
                self.common(&gradient.common)?;
                enough_stops(self.stops)?;
                tiles(&gradient.bounds, gradient.tile_size, gradient.tile_spacing)?;
            },
            DisplayItem::RadialGradient(gradient) => {
                self.common(&gradient.common)?;
                enough_stops(self.stops)?;
                tiles(&gradient.bounds, gradient.tile_size, gradient.tile_spacing)?;
            },
            DisplayItem::ConicGradient(gradient) => {
                self.common(&gradient.common)?;
                enough_stops(self.stops)?;
                tiles(&gradient.bounds, gradient.tile_size, gradient.tile_spacing)?;
            },
            DisplayItem::Image(image) => self.common(&image.common)?,
            DisplayItem::RepeatingImage(image) => {
                self.common(&image.common)?;
                tiles(&image.bounds, image.stretch_size, image.tile_spacing)?;
            },
            DisplayItem::BackdropFilter(backdrop) => {
                self.common(&backdrop.common)?;
                self.not_in_shadow()?;
                deeper(self.depth, 1 + self.filters)?;
            },

            DisplayItem::RectClip(clip) => self.define_clip(clip.id, clip.spatial_id)?,
            DisplayItem::RoundedRectClip(clip) => self.define_clip(clip.id, clip.spatial_id)?,
            DisplayItem::ImageMaskClip(clip) => self.define_clip(clip.id, clip.spatial_id)?,
            DisplayItem::ClipChain(chain) => {
                self.define_clip_chain(chain.id, chain.parent, item.clip_chain_items().iter())?
            },

            DisplayItem::Iframe(frame) => {
                self.space(frame.space_and_clip.spatial_id)?;
                self.clip_chain_or_none(frame.space_and_clip.clip_chain_id)?;
                self.not_in_shadow()?;
                if !frame.ignore_missing_pipeline {
                    return Err(NOT_LAYOUTS);
                }
                self.embedded
                    .push((frame.pipeline_id.0, frame.pipeline_id.1));
            },
            DisplayItem::PushReferenceFrame(_) => {
                self.not_in_shadow()?;
                self.open.push(Open::ReferenceFrame);
            },
            DisplayItem::PushStackingContext(pushed) => {
                let context = &pushed.stacking_context;
                self.space(pushed.spatial_id)?;
                // "No clip" is `None` here.
                if let Some(chain) = context.clip_chain_id {
                    self.clip_chain(chain)?;
                }
                primitive_flags(pushed.prim_flags)?;
                self.not_in_shadow()?;
                if pushed.snapshot.is_some() || context.raster_space != RasterSpace::Screen {
                    return Err(NOT_LAYOUTS);
                }
                self.open.push(Open::StackingContext(self.depth));
                self.depth = deeper(self.depth, 1 + self.filters)?;
            },
            DisplayItem::PopReferenceFrame => {
                self.not_in_shadow()?;
                let Some(Open::ReferenceFrame) = self.open.pop() else {
                    return Err("pops a reference frame that it did not push last");
                };
            },
            DisplayItem::PopStackingContext => {
                self.not_in_shadow()?;
                let Some(Open::StackingContext(outside)) = self.open.pop() else {
                    return Err("pops a stacking context that it did not push last");
                };
                self.depth = outside;
            },
            DisplayItem::PushShadow(shadow) => {
                self.space(shadow.space_and_clip.spatial_id)?;
                self.clip_chain_or_none(shadow.space_and_clip.clip_chain_id)?;
                self.in_shadow = true;
            },
            DisplayItem::PopAllShadows => {
                if !std::mem::take(&mut self.in_shadow) {
                    return Err("pops a shadow that it did not push");
                }
            },
            DisplayItem::YuvImage(_) | DisplayItem::DebugMarker(_) => return Err(NOT_LAYOUTS),
        }
        // The arrays were for this item.
        self.stops = 0;
        self.filters = 0;
        Ok(())
    }

    fn end(self) -> Checked<Vec<(u32, u32)>> {
        self.not_in_shadow()?;
        if !self.open.is_empty() {
            return Err("ends before everything that it pushed is popped");
        }
        Ok(self.embedded)
    }
}

#[cfg(test)]
mod tests;
