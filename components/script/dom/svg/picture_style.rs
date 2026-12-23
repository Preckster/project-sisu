/* Copyright (c) Preck.Dev
 *
 * This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

//! The page's CSS for an inline SVG.
//!
//! An inline SVG is drawn from a picture of its own (see [`SVGSVGElement`]), which knows nothing of
//! the page's style sheets. This module reads the computed values of a few properties from the
//! elements of the page and writes them into the copies of these elements in the picture.
//!
//! A value is written as an attribute, which loses against a `<style>` inside the SVG, because our
//! engine does not read such a `<style>` and so its rules are not part of the computed value. Only
//! a property that is in the `style` attribute already is written there.
//!
//! An inherited property is written only where it differs from the parent's value (or where the
//! element sets it itself). The content of a `<symbol>` has to stay open for what the `<use>` that
//! shows it passes on.
//!
//! The values are those of `ComputedValues` itself, never of its `visited_style()`: a page can read
//! a picture, so it must not show which links were visited.
//!
//! [`SVGSVGElement`]: crate::dom::svg::svgsvgelement::SVGSVGElement

use std::sync::OnceLock;

use cssparser::{BasicParseError, Delimiter, ParseError, Parser};
use html5ever::{LocalName, local_name, ns};
use js::context::JSContext;
use percent_encoding::percent_decode_str;
use style::attr::AttrValue;
use style::color::AbsoluteColor;
use style::properties::{ComputedValues, PropertyDeclarationBlock};
use style::servo_arc::Arc as ServoArc;
use style::values::computed::{Color, SVGPaint, SVGWidth, Visibility};
use style::values::generics::svg::{SVGLength, SVGPaintFallback, SVGPaintKind};
use style_traits::ToCss;

use crate::dom::bindings::codegen::Bindings::NodeBinding::NodeMethods;
use crate::dom::bindings::inheritance::Castable;
use crate::dom::bindings::root::DomRoot;
use crate::dom::element::Element;
use crate::dom::iterators::ShadowIncluding;
use crate::dom::node::{Node, NodeTraits};

/// The properties that are written into the picture.
const PROPERTIES: [&str; 7] = [
    "color",
    "display",
    "fill",
    "opacity",
    "stroke",
    "stroke-width",
    "visibility",
];

/// Whether an element is the outermost `<svg>` of the picture.
#[derive(Clone, Copy, PartialEq)]
pub(crate) enum PictureRoot {
    Yes,
    No,
}

/// What has to be written into one element of the picture.
#[derive(Debug, MallocSizeOf, PartialEq)]
struct ElementStyle {
    /// The place of the element in its tree, in preorder.
    index: usize,
    /// The attributes to set.
    #[ignore_malloc_size_of = "Names are shared"]
    attributes: Vec<(LocalName, String)>,
    /// The new value of the `style` attribute, if that has to change.
    style_attribute: Option<String>,
}

/// What has to be written into the copy of one tree of the page.
#[derive(Debug, Default, MallocSizeOf, PartialEq)]
pub(crate) struct PictureStyle(Vec<ElementStyle>);

impl PictureStyle {
    /// Read what has to be written from the current styles of `root` and its descendants. This
    /// does not cause a reflow. An element without a style (it is in a subtree with
    /// `display: none`) is left as it is.
    pub(crate) fn collect(root: &Node, is_picture_root: PictureRoot) -> Self {
        let elements = root
            .traverse_preorder(ShadowIncluding::No)
            .enumerate()
            .filter_map(|(index, node)| {
                let element = DomRoot::downcast::<Element>(node)?;
                if *element.namespace() != ns!(svg) {
                    return None;
                }
                let is_picture_root = match index {
                    0 => is_picture_root,
                    _ => PictureRoot::No,
                };
                ElementStyle::for_element(index, &element, is_picture_root)
            })
            .collect();
        Self(elements)
    }

    /// Write the values into `copy`, a clone of the tree that they were read from.
    pub(crate) fn apply(&self, cx: &mut JSContext, copy: &Node) {
        if self.0.is_empty() {
            return;
        }
        let nodes: Vec<_> = copy.traverse_preorder(ShadowIncluding::No).collect();
        for style in &self.0 {
            if let Some(element) = nodes
                .get(style.index)
                .and_then(|node| node.downcast::<Element>())
            {
                style.apply(cx, element);
            }
        }
    }
}

impl ElementStyle {
    fn for_element(index: usize, element: &Element, is_picture_root: PictureRoot) -> Option<Self> {
        let style = element.style_without_reflow()?;
        let parent_style = match is_picture_root {
            PictureRoot::Yes => None,
            PictureRoot::No => element
                .upcast::<Node>()
                .GetParentElement()
                .and_then(|parent| parent.style_without_reflow()),
        };

        let inline_style = element.get_attribute_string_value(&local_name!("style"));
        let (other_declarations, inline_properties) = inline_style
            .as_deref()
            .map(split_inline_style)
            .unwrap_or_default();

        let mut attributes = Vec::new();
        let mut inline_style = String::new();
        for (name, value, needed) in values(&style, parent_style.as_deref(), is_picture_root) {
            if inline_properties.contains(&name) {
                inline_style.push_str(&format!("{name}:{};", value()));
                continue;
            }
            let name = LocalName::from(name);
            // `inherit` is right as it is, and what it stands for can depend on a `<use>`.
            let attribute = element
                .get_attribute_string_value(&name)
                .filter(|attribute| !attribute.trim().eq_ignore_ascii_case("inherit"));
            if !needed && attribute.is_none() {
                continue;
            }
            let value = value();
            if attribute.as_ref() != Some(&value) {
                attributes.push((name, value));
            }
        }

        // The picture's parser gives up at the first declaration that it cannot read, so the values
        // from here come first.
        let style_attribute =
            (!inline_properties.is_empty()).then(|| inline_style + &other_declarations);
        if attributes.is_empty() && style_attribute.is_none() {
            return None;
        }
        Some(Self {
            index,
            attributes,
            style_attribute,
        })
    }

    fn apply(&self, cx: &mut JSContext, element: &Element) {
        for (name, value) in &self.attributes {
            element.set_attribute(cx, name, AttrValue::String(value.clone()));
        }
        if let Some(value) = &self.style_attribute {
            // Only the text of the attribute is used. With a parsed block beside it, the engine
            // does not take this for a new `style` attribute that the Content Security Policy has
            // to allow and, if it does not, to report.
            let lock = element.owner_document().style_shared_author_lock().clone();
            let value = AttrValue::Declaration {
                block: ServoArc::new(lock.wrap(PropertyDeclarationBlock::new())),
                lock,
                serialization: OnceLock::from(value.clone()),
            };
            element.set_attribute(cx, &local_name!("style"), value);
        }
    }
}

/// The name of a property, what writes its value, and whether the picture would be wrong without it
/// when the element does not set the property itself.
type PropertyValue<'a> = (&'static str, Box<dyn Fn() -> String + 'a>, bool);

/// The values of [`PROPERTIES`] for one element.
fn values<'a>(
    style: &'a ComputedValues,
    parent: Option<&ComputedValues>,
    is_picture_root: PictureRoot,
) -> [PropertyValue<'a>; 7] {
    let svg = style.get_inherited_svg();
    let parent_svg = parent.map(|parent| parent.get_inherited_svg());
    let color = &style.get_inherited_text().color;
    let visibility = style.get_inherited_box().visibility;
    let opacity = style.get_effects().opacity;
    let is_displayed = !style.get_box().display.is_none();

    let color_needed = *color !=
        parent.map_or(AbsoluteColor::BLACK, |parent| {
            parent.get_inherited_text().color
        });
    let fill_needed = match parent_svg {
        Some(parent) => svg.fill != parent.fill,
        None => svg.fill != SVGPaint::BLACK,
    };
    let stroke_needed = match parent_svg {
        Some(parent) => svg.stroke != parent.stroke,
        None => svg.stroke != SVGPaint::default(),
    };
    let stroke_width_needed = match parent_svg {
        Some(parent) => svg.stroke_width != parent.stroke_width,
        None => svg.stroke_width != SVGWidth::one(),
    };

    // Layout applies these three to the box of the outermost `<svg>`, so the picture must not have
    // them a second time.
    let is_root = is_picture_root == PictureRoot::Yes;
    let (is_displayed, opacity, visibility) = if is_root {
        (true, 1.0, Visibility::Visible)
    } else {
        (is_displayed, opacity, visibility)
    };
    let visibility_needed = !is_root &&
        parent.is_some_and(|parent| visibility != parent.get_inherited_box().visibility);

    [
        ("color", Box::new(|| color_to_svg(color)), color_needed),
        (
            "display",
            Box::new(move || if is_displayed { "inline" } else { "none" }.to_owned()),
            !is_displayed,
        ),
        (
            "fill",
            Box::new(|| paint_to_svg(&svg.fill, color)),
            fill_needed,
        ),
        (
            "opacity",
            Box::new(move || opacity.to_string()),
            opacity != 1.0,
        ),
        (
            "stroke",
            Box::new(|| paint_to_svg(&svg.stroke, color)),
            stroke_needed,
        ),
        (
            "stroke-width",
            Box::new(|| stroke_width_to_svg(&svg.stroke_width)),
            stroke_width_needed,
        ),
        (
            "visibility",
            Box::new(move || visibility.to_css_string()),
            visibility_needed,
        ),
    ]
}

/// The color as `#rrggbb` or `#rrggbbaa`. The parser of the picture does not know the newer ways to
/// write a color, such as `oklch()` or `color()`.
fn color_to_svg(color: &AbsoluteColor) -> String {
    let [red, green, blue, alpha] = color
        .into_srgb_legacy()
        .raw_components()
        .map(|component| (component.clamp(0.0, 1.0) * 255.0).round() as u8);
    match alpha {
        u8::MAX => format!("#{red:02x}{green:02x}{blue:02x}"),
        _ => format!("#{red:02x}{green:02x}{blue:02x}{alpha:02x}"),
    }
}

fn paint_color_to_svg(paint_color: &Color, current_color: &AbsoluteColor) -> String {
    match paint_color {
        // This stays a keyword, because a descendant that inherits it can have another `color`.
        Color::CurrentColor => "currentColor".to_owned(),
        _ => color_to_svg(&paint_color.resolve_to_absolute(current_color)),
    }
}

fn paint_to_svg(paint: &SVGPaint, current_color: &AbsoluteColor) -> String {
    let fallback = match &paint.fallback {
        SVGPaintFallback::Unset => None,
        SVGPaintFallback::None => Some("none".to_owned()),
        SVGPaintFallback::Color(color) => Some(paint_color_to_svg(color, current_color)),
    };
    let paint = match &paint.kind {
        SVGPaintKind::None => "none".to_owned(),
        SVGPaintKind::Color(color) => paint_color_to_svg(color, current_color),
        SVGPaintKind::ContextFill => "context-fill".to_owned(),
        SVGPaintKind::ContextStroke => "context-stroke".to_owned(),
        SVGPaintKind::PaintServer(url) => {
            // The computed URL is absolute, but the picture can only use what is in it.
            let id = url.url().and_then(|url| url.fragment()).map(|fragment| {
                percent_decode_str(fragment)
                    .decode_utf8_lossy()
                    .into_owned()
            });
            match id {
                Some(id) if !id.is_empty() => format!("url('#{id}')"),
                _ => return fallback.unwrap_or_else(|| "none".to_owned()),
            }
        },
    };
    match fallback {
        Some(fallback) => format!("{paint} {fallback}"),
        None => paint,
    }
}

fn stroke_width_to_svg(width: &SVGWidth) -> String {
    match width {
        SVGLength::LengthPercentage(width) => match width.0.to_length() {
            Some(length) => length.px().to_string(),
            None => width.to_css_string(),
        },
        SVGLength::ContextValue => width.to_css_string(),
    }
}

/// Split the text of a `style` attribute into the declarations that stay as they are, and the names
/// of the [`PROPERTIES`] that it also declares. Custom properties are left out: the picture has no
/// use for them, and its parser would not read what comes after one.
fn split_inline_style(style: &str) -> (String, Vec<&'static str>) {
    let mut others = String::new();
    let mut names = Vec::new();

    let mut parser = Parser::new(style);
    while !parser.is_exhausted() {
        let start = parser.position();
        let name = parser.parse_until_before(Delimiter::Semicolon, |parser| {
            let name = parser.expect_ident_cloned()?;
            parser.expect_colon()?;
            while parser.next().is_ok() {}
            Ok::<_, ParseError<BasicParseError>>(name)
        });
        let declaration = parser.slice_from(start);
        let name = name.ok();
        let is_custom = name.as_ref().is_some_and(|name| name.starts_with("--"));
        let property = name.and_then(|name| {
            PROPERTIES
                .into_iter()
                .find(|property| name.eq_ignore_ascii_case(property))
        });
        match property {
            None if is_custom => {},
            Some(property) if names.contains(&property) => {},
            Some(property) => names.push(property),
            None => {
                others.push_str(declaration.trim());
                others.push(';');
            },
        }
        // The semicolon, if there is one.
        let _ = parser.next();
    }
    (others, names)
}
