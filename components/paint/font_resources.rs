// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How a font is handed to WebRender (#805), and which fonts it has been handed (#968).

use log::warn;
use paint_api::{UNUSED_KEY_NUMBER, unused_font_instance_key, unused_font_key};
use rustc_hash::FxHashSet;
use servo_base::id::PainterId;
use webrender::{AddFont, ResourceUpdate, Transaction};
use webrender_api::{
    FontInstanceKey, FontInstanceOptions, FontInstancePlatformOptions, FontKey, FontVariation,
    IdNamespace,
};

/// The fonts of one painter's WebRender instance. WebRender `assert!`s, in the thread that
/// sends the transaction, that the font of a new instance is one that it knows.
#[derive(Default)]
pub(crate) struct KnownFonts {
    added: FxHashSet<FontKey>,
    /// WebRender forgets a deleted font later, in its own thread, and until then ignores an
    /// addition under the same key. So a key is not used a second time.
    deleted: FxHashSet<FontKey>,
    /// The instances that WebRender has been given. It takes a deletion of a key that it does
    /// not hold for one of its own keys of that number, which may be another page's.
    instances: FxHashSet<FontInstanceKey>,
    /// Not used a second time either, for the same reason as a font's key.
    deleted_instances: FxHashSet<FontInstanceKey>,
    /// The numbers of the keys that [`new_font_keys`] has given out for this window.
    given: FxHashSet<u32>,
}

impl KnownFonts {
    /// The transaction that adds `font`, or `None` for a key that has been deleted and for the
    /// key of no font ([`unused_font_key`]).
    pub(crate) fn add(&mut self, font: AddFont) -> Option<Transaction> {
        let key = match &font {
            AddFont::Raw(key, ..) => *key,
            AddFont::Native(key, _) => *key,
        };
        if key.1 == UNUSED_KEY_NUMBER {
            warn!("Left out a font: {key:?} is the key of no font.");
            return None;
        }
        if self.deleted.contains(&key) {
            warn!("Left out a font: the key {key:?} was deleted before.");
            return None;
        }
        self.added.insert(key);
        Some(transaction_adding_font(font))
    }

    /// The transaction that deletes those of the fonts and instances that WebRender holds, or
    /// `None` if it holds none of them.
    pub(crate) fn remove(
        &mut self,
        keys: Vec<FontKey>,
        instance_keys: Vec<FontInstanceKey>,
    ) -> Option<Transaction> {
        let mut transaction = Transaction::new();
        let mut holds_any = false;
        for instance in instance_keys {
            if self.instances.remove(&instance) {
                self.deleted_instances.insert(instance);
                transaction.delete_font_instance(instance);
                holds_any = true;
            }
        }
        for key in keys {
            if self.added.remove(&key) {
                self.deleted.insert(key);
                transaction.delete_font(key);
                holds_any = true;
            }
        }
        holds_any.then_some(transaction)
    }

    /// The transaction that adds an instance of `font`, or `None` if WebRender has no such font,
    /// or the instance's key has been deleted or is the key of no instance
    /// ([`unused_font_instance_key`]).
    pub(crate) fn add_instance(
        &mut self,
        instance: FontInstanceKey,
        font: FontKey,
        size: f32,
        options: FontInstanceOptions,
        platform_options: FontInstancePlatformOptions,
        variations: Vec<FontVariation>,
    ) -> Option<Transaction> {
        if !self.added.contains(&font) {
            warn!("Left out an instance of a font: there is no font {font:?}.");
            return None;
        }
        if instance.1 == UNUSED_KEY_NUMBER {
            warn!("Left out a font instance: {instance:?} is the key of no instance.");
            return None;
        }
        if self.deleted_instances.contains(&instance) {
            warn!("Left out a font instance: the key {instance:?} was deleted before.");
            return None;
        }
        self.instances.insert(instance);
        let mut transaction = Transaction::new();
        transaction.add_font_instance(
            instance,
            font,
            size,
            Some(options),
            Some(platform_options),
            variations,
        );
        Some(transaction)
    }
}

/// A number for a key that no font or instance of the window has had. It is drawn at random:
/// WebRender's own numbers are one count, so a process could tell from the keys that it was
/// given how many the other processes of its window had asked for (#1357).
fn new_key_number(given: &mut FxHashSet<u32>) -> u32 {
    loop {
        let number = rand::random::<u32>();
        if number != UNUSED_KEY_NUMBER && given.insert(number) {
            return number;
        }
    }
}

/// The namespace of the keys that WebRender makes itself, for the fonts and instances that it
/// shares between equal ones. No page's keys are in it: a page's namespace is its painter's
/// number, which starts at 1. With one namespace for both, an instance that the painter did not
/// know was looked up as the shared one of the same number, and text was drawn in another font
/// (#1143).
pub(crate) const SHARED_FONT_NAMESPACE: IdNamespace = IdNamespace(0);

/// New keys for fonts and font instances of the window of `painter_id`, whose namespace and
/// fonts are `window`, or, if the window is gone (`window` is `None`), keys that nothing is
/// drawn with.
pub(crate) fn new_font_keys(
    mut window: Option<(IdNamespace, &mut KnownFonts)>,
    painter_id: PainterId,
    number_of_font_keys: usize,
    number_of_font_instance_keys: usize,
) -> (Vec<FontKey>, Vec<FontInstanceKey>) {
    let font_keys = (0..number_of_font_keys)
        .map(|_| match window.as_mut() {
            Some((namespace, fonts)) => FontKey::new(*namespace, new_key_number(&mut fonts.given)),
            None => unused_font_key(painter_id),
        })
        .collect();
    let font_instance_keys = (0..number_of_font_instance_keys)
        .map(|_| match window.as_mut() {
            Some((namespace, fonts)) => {
                FontInstanceKey::new(*namespace, new_key_number(&mut fonts.given))
            },
            None => unused_font_instance_key(painter_id),
        })
        .collect();
    (font_keys, font_instance_keys)
}

/// The transaction that adds a font. It must not wait in the scene builder's queue.
///
/// WebRender notes a font and its instances in shared tables as soon as the transaction is sent,
/// but its glyph rasterizer gets the font only when the transaction reaches the render backend.
/// A display list may arrive before the font it names: the two come from different processes. If
/// such a list is still waiting in the scene builder's queue, it is built with the instance found
/// in the shared tables, while a font that was queued behind the list is not in the rasterizer
/// yet. The render backend then panics (`has_font`), and no frame is ever made again. Sent
/// straight to the render backend, the font is there before any scene that could know of it.
pub(crate) fn transaction_adding_font(font: AddFont) -> Transaction {
    let mut transaction = Transaction::new();
    transaction.update_resources(vec![ResourceUpdate::AddFont(font)]);
    transaction.skip_scene_builder();
    transaction
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::time::Duration;

    use dpi::PhysicalSize;
    use paint_api::rendering_context::{RenderingContext, SoftwareRenderingContext};
    use webrender::{RenderApi, SceneBuilderHooks};
    use webrender_api::units::{
        DeviceIntRect, DeviceIntSize, LayoutPoint, LayoutRect, LayoutSize, LayoutVector2D,
    };
    use webrender_api::{
        ColorF, CommonItemProperties, DocumentId, Epoch, ExternalScrollId, FontInstanceKey,
        FontKey, FramePublishId, FrameReadyParams, GlyphInstance, HasScrollLinkedEffect,
        IdNamespace, PipelineId, RenderNotifier, RenderReasons, SampledScrollOffset,
        SpaceAndClipInfo, SpatialId,
    };

    use super::*;

    const FONT: &[u8] = include_bytes!("../../tests/wpt/tests/fonts/Ahem.ttf");

    struct FrameReady(Sender<()>);

    impl RenderNotifier for FrameReady {
        fn clone(&self) -> Box<dyn RenderNotifier> {
            Box::new(FrameReady(self.0.clone()))
        }

        fn wake_up(&self, _composite_needed: bool) {}

        fn new_frame_ready(&self, _: DocumentId, _: FramePublishId, _: &FrameReadyParams) {
            let _ = self.0.send(());
        }
    }

    /// Keeps the scene builder busy before its next build, as a loaded machine does.
    struct HeldSceneBuilder {
        reached: Sender<()>,
        go_on: Receiver<()>,
    }

    impl SceneBuilderHooks for HeldSceneBuilder {
        fn register(&self) {}
        fn pre_scene_build(&self) {
            let _ = self.reached.send(());
            // Returns at once when the test has dropped the sender.
            let _ = self.go_on.recv();
        }
        fn pre_scene_swap(&self) {}
        fn post_scene_swap(&self, _: &Vec<DocumentId>, _: webrender::PipelineInfo, _: bool) {}
        fn post_resource_update(&self, _: &Vec<DocumentId>) {}
        fn post_empty_scene_build(&self) {}
        fn poke(&self) {}
        fn deregister(&self) {}
    }

    /// A frame with one glyph of a font instance that need not be known yet.
    fn send_text(api: &mut RenderApi, document: DocumentId, instance: FontInstanceKey) {
        send_texts(api, document, &[(instance, 8.0)], 40.0);
    }

    /// A frame with one glyph of each instance, at its distance from the left, all on the
    /// line `line` from the top.
    fn send_texts(
        api: &mut RenderApi,
        document: DocumentId,
        texts: &[(FontInstanceKey, f32)],
        line: f32,
    ) {
        let pipeline = PipelineId(0, 1);
        let mut builder = webrender_api::DisplayListBuilder::new(pipeline);
        builder.begin();
        let space = SpaceAndClipInfo {
            spatial_id: SpatialId::root_reference_frame(pipeline),
            clip_chain_id: webrender_api::ClipChainId::INVALID,
        };
        let bounds = LayoutRect::from_size(LayoutSize::new(64.0, 64.0));
        for &(instance, x) in texts {
            builder.push_text(
                &CommonItemProperties::new(bounds, space),
                bounds,
                &[GlyphInstance {
                    index: 5,
                    point: LayoutPoint::new(x, line),
                }],
                instance,
                ColorF::BLACK,
                None,
            );
        }

        let mut transaction = Transaction::new();
        transaction.set_root_pipeline(pipeline);
        transaction.set_display_list(Epoch(0), builder.end());
        transaction.generate_frame(0, true, false, RenderReasons::empty());
        api.send_transaction(document, transaction);
    }

    #[test]
    fn a_font_added_after_a_queued_display_list_that_names_it_does_not_stop_frames() {
        let context = SoftwareRenderingContext::new(PhysicalSize::new(64, 64))
            .expect("no software rendering context");
        context
            .make_current()
            .expect("cannot make the context current");

        let (frame_sender, frames) = channel();
        let (reached_sender, reached) = channel();
        let (go_on, go_on_receiver) = channel();
        let (renderer, sender) = webrender::create_webrender_instance(
            context.gleam_gl_api(),
            Box::new(FrameReady(frame_sender)),
            webrender::WebRenderOptions {
                scene_builder_hooks: Some(Box::new(HeldSceneBuilder {
                    reached: reached_sender,
                    go_on: go_on_receiver,
                })),
                ..Default::default()
            },
            None,
        )
        .expect("Unable to initialize WebRender.");
        let mut api = sender.create_api();
        let document = api.add_document(DeviceIntSize::new(64, 64));
        let font = FontKey::new(api.get_namespace_id(), 1);
        let instance = FontInstanceKey::new(api.get_namespace_id(), 2);

        // The display list is queued first, and its build waits.
        send_text(&mut api, document, instance);
        reached
            .recv_timeout(Duration::from_secs(30))
            .expect("the scene was not built");

        api.send_transaction(
            document,
            transaction_adding_font(AddFont::Raw(font, Arc::new(FONT.to_vec()), 0)),
        );
        let mut transaction = Transaction::new();
        transaction.add_font_instance(instance, font, 32.0, None, None, Vec::new());
        api.send_transaction(document, transaction);
        drop(go_on);

        // Without the font in the rasterizer the render backend panics and reports nothing.
        frames
            .recv_timeout(Duration::from_secs(30))
            .expect("no frame was reported ready");

        api.shut_down(true);
        renderer.deinit();
    }

    #[test]
    fn an_instance_of_a_font_that_is_not_there_is_left_out() {
        let context = SoftwareRenderingContext::new(PhysicalSize::new(64, 64))
            .expect("no software rendering context");
        context
            .make_current()
            .expect("cannot make the context current");
        let (frame_sender, frames) = channel();
        let (renderer, sender) = webrender::create_webrender_instance(
            context.gleam_gl_api(),
            Box::new(FrameReady(frame_sender)),
            webrender::WebRenderOptions::default(),
            None,
        )
        .expect("Unable to initialize WebRender.");
        let mut api = sender.create_api();
        let document = api.add_document(DeviceIntSize::new(64, 64));
        let font = FontKey::new(api.get_namespace_id(), 1);
        let instance = FontInstanceKey::new(api.get_namespace_id(), 2);
        let raw = || AddFont::Raw(font, Arc::new(FONT.to_vec()), 0);

        let mut fonts = KnownFonts::default();
        let add_instance = |fonts: &mut KnownFonts, api: &mut RenderApi| {
            let transaction = fonts.add_instance(
                instance,
                font,
                32.0,
                Default::default(),
                Default::default(),
                Vec::new(),
            );
            let added = transaction.is_some();
            if let Some(transaction) = transaction {
                // WebRender panics here for a font that it does not know.
                api.send_transaction(document, transaction);
            }
            added
        };

        assert!(!add_instance(&mut fonts, &mut api), "before the font");
        api.send_transaction(document, fonts.add(raw()).expect("a new font"));
        assert!(add_instance(&mut fonts, &mut api), "with the font");

        let deletion = fonts.remove(vec![font], vec![instance]);
        api.send_transaction(document, deletion.expect("both are held"));
        assert!(
            fonts.remove(vec![font], vec![instance]).is_none(),
            "deleted once"
        );
        assert!(
            !add_instance(&mut fonts, &mut api),
            "after the font was deleted"
        );
        assert!(fonts.add(raw()).is_none(), "a key is not used again");
        assert!(
            !add_instance(&mut fonts, &mut api),
            "after the key was named again"
        );

        // Nor is the instance's key used again, with another font.
        let other = FontKey::new(api.get_namespace_id(), 3);
        let added = fonts.add(AddFont::Raw(other, Arc::new(FONT.to_vec()), 0));
        api.send_transaction(document, added.expect("a new font"));
        let again = fonts.add_instance(
            instance,
            other,
            32.0,
            Default::default(),
            Default::default(),
            Vec::new(),
        );
        assert!(again.is_none(), "an instance key is not used again");

        // WebRender still draws.
        send_text(&mut api, document, instance);
        frames
            .recv_timeout(Duration::from_secs(30))
            .expect("no frame was reported ready");

        api.shut_down(true);
        renderer.deinit();
    }

    #[test]
    fn an_instance_that_the_page_never_added_draws_nothing() {
        let context = SoftwareRenderingContext::new(PhysicalSize::new(64, 64))
            .expect("no software rendering context");
        context
            .make_current()
            .expect("cannot make the context current");
        let (frame_sender, frames) = channel();
        // As the painter makes it.
        let namespace = IdNamespace(1);
        let (mut renderer, sender) = webrender::create_webrender_instance(
            context.gleam_gl_api(),
            Box::new(FrameReady(frame_sender)),
            webrender::WebRenderOptions {
                namespace_alloc_by_client: true,
                shared_font_namespace: Some(SHARED_FONT_NAMESPACE),
                ..Default::default()
            },
            None,
        )
        .expect("Unable to initialize WebRender.");
        let mut api = sender.create_api_by_client(namespace);
        let document = api.add_document(DeviceIntSize::new(64, 64));
        let font = FontKey::new(namespace, 7);
        let instance = FontInstanceKey::new(namespace, 7);

        let mut fonts = KnownFonts::default();
        let added = fonts.add(AddFont::Raw(font, Arc::new(FONT.to_vec()), 0));
        api.send_transaction(document, added.expect("a new font"));
        let added = fonts.add_instance(
            instance,
            font,
            32.0,
            Default::default(),
            Default::default(),
            Vec::new(),
        );
        api.send_transaction(document, added.expect("an instance of it"));

        // Sends the text, draws the frame and counts the black pixels of it.
        let mut draw = |instance: FontInstanceKey| {
            send_text(&mut api, document, instance);
            frames
                .recv_timeout(Duration::from_secs(30))
                .expect("no frame was reported ready");
            renderer.update();
            renderer
                .render(DeviceIntSize::new(64, 64), 0)
                .expect("the frame was not drawn");
            let image = context
                .read_to_image(DeviceIntRect::from_size(DeviceIntSize::new(64, 64)))
                .expect("no picture");
            image
                .pixels()
                .filter(|pixel| pixel.0 == [0, 0, 0, 255])
                .count()
        };
        // The glyph is a square of the font's size, on a light ground.
        let square = 500..2000;
        assert!(square.contains(&draw(instance)), "the page's own instance");
        // WebRender numbers its shared keys from 1: this is the number of the one that it made
        // for the instance above, in the page's namespace.
        assert_eq!(draw(FontInstanceKey::new(namespace, 1)), 0);

        api.shut_down(true);
        renderer.deinit();
    }

    #[test]
    fn a_deletion_of_what_was_never_added_deletes_nothing() {
        let context = SoftwareRenderingContext::new(PhysicalSize::new(64, 64))
            .expect("no software rendering context");
        context
            .make_current()
            .expect("cannot make the context current");
        let (frame_sender, frames) = channel();
        // As the painter makes it.
        let namespace = IdNamespace(1);
        let (mut renderer, sender) = webrender::create_webrender_instance(
            context.gleam_gl_api(),
            Box::new(FrameReady(frame_sender)),
            webrender::WebRenderOptions {
                namespace_alloc_by_client: true,
                shared_font_namespace: Some(SHARED_FONT_NAMESPACE),
                ..Default::default()
            },
            None,
        )
        .expect("Unable to initialize WebRender.");
        let mut api = sender.create_api_by_client(namespace);
        let document = api.add_document(DeviceIntSize::new(64, 64));
        // Keys of the page that nothing was added under, but for these.
        let font = FontKey::new(namespace, 7);
        let instance = FontInstanceKey::new(namespace, 7);

        let mut fonts = KnownFonts::default();
        let added = fonts.add(AddFont::Raw(font, Arc::new(FONT.to_vec()), 0));
        api.send_transaction(document, added.expect("a new font"));
        let added = fonts.add_instance(
            instance,
            font,
            32.0,
            Default::default(),
            Default::default(),
            Vec::new(),
        );
        api.send_transaction(document, added.expect("an instance of it"));

        // Sends the text, draws the frame and counts the black pixels of it.
        let mut draw = |api: &mut RenderApi| {
            send_text(api, document, instance);
            frames
                .recv_timeout(Duration::from_secs(30))
                .expect("no frame was reported ready");
            renderer.update();
            renderer
                .render(DeviceIntSize::new(64, 64), 0)
                .expect("the frame was not drawn");
            let image = context
                .read_to_image(DeviceIntRect::from_size(DeviceIntSize::new(64, 64)))
                .expect("no picture");
            image
                .pixels()
                .filter(|pixel| pixel.0 == [0, 0, 0, 255])
                .count()
        };
        // The glyph is a square of the font's size, on a light ground.
        let square = 500..2000;
        assert!(square.contains(&draw(&mut api)), "before the deletions");

        let deletion = fonts.remove(
            vec![FontKey::new(namespace, 1)],
            vec![FontInstanceKey::new(namespace, 1)],
        );
        let sent_nothing = deletion.is_none();
        if let Some(deletion) = deletion {
            api.send_transaction(document, deletion);
        }
        // The rasterizer forgets a font only at the end of the next frame.
        for frame in 1..=2 {
            assert!(
                square.contains(&draw(&mut api)),
                "frame {frame} after the deletions"
            );
        }
        assert!(sent_nothing, "no deletion is sent");

        api.shut_down(true);
        renderer.deinit();
    }

    /// A page that ends takes its fonts back while WebRender's scene still shows its text (#969).
    #[test]
    fn text_of_a_removed_font_is_left_out_of_later_frames() {
        let context = SoftwareRenderingContext::new(PhysicalSize::new(64, 64))
            .expect("no software rendering context");
        context
            .make_current()
            .expect("cannot make the context current");
        let (frame_sender, frames) = channel();
        let (mut renderer, sender) = webrender::create_webrender_instance(
            context.gleam_gl_api(),
            Box::new(FrameReady(frame_sender)),
            webrender::WebRenderOptions::default(),
            None,
        )
        .expect("Unable to initialize WebRender.");
        let mut api = sender.create_api();
        let document = api.add_document(DeviceIntSize::new(64, 64));
        let font = FontKey::new(api.get_namespace_id(), 1);
        let instance = FontInstanceKey::new(api.get_namespace_id(), 2);

        let mut fonts = KnownFonts::default();
        let added = fonts.add(AddFont::Raw(font, Arc::new(FONT.to_vec()), 0));
        api.send_transaction(document, added.expect("a new font"));
        let added = fonts.add_instance(
            instance,
            font,
            32.0,
            Default::default(),
            Default::default(),
            Vec::new(),
        );
        api.send_transaction(document, added.expect("an instance of it"));

        // A line of text every 250 pixels down a scroll frame, so that a scroll draws text
        // again without a new scene.
        let pipeline = PipelineId(0, 1);
        let mut builder = webrender_api::DisplayListBuilder::new(pipeline);
        builder.begin();
        let content = LayoutRect::from_size(LayoutSize::new(64.0, 4000.0));
        let scroll_id = ExternalScrollId(1, pipeline);
        let spatial_id = builder.define_scroll_frame(
            SpatialId::root_reference_frame(pipeline),
            scroll_id,
            content,
            LayoutRect::from_size(LayoutSize::new(64.0, 64.0)),
            Default::default(),
            0,
            HasScrollLinkedEffect::No,
        );
        let space = SpaceAndClipInfo {
            spatial_id,
            clip_chain_id: webrender_api::ClipChainId::INVALID,
        };
        let glyphs: Vec<_> = (0..16)
            .map(|line| GlyphInstance {
                index: 5,
                point: LayoutPoint::new(8.0, 40.0 + 250.0 * line as f32),
            })
            .collect();
        builder.push_text(
            &CommonItemProperties::new(content, space),
            content,
            &glyphs,
            instance,
            ColorF::BLACK,
            None,
        );
        let mut transaction = Transaction::new();
        transaction.set_root_pipeline(pipeline);
        transaction.set_display_list(Epoch(0), builder.end());

        // Draws the next frame and counts the black pixels of it.
        let mut draw = |api: &mut RenderApi, mut transaction: Transaction| {
            transaction.generate_frame(0, true, false, RenderReasons::empty());
            api.send_transaction(document, transaction);
            frames
                .recv_timeout(Duration::from_secs(30))
                .expect("no frame was reported ready");
            renderer.update();
            renderer
                .render(DeviceIntSize::new(64, 64), 0)
                .expect("the frame was not drawn");
            let image = context
                .read_to_image(DeviceIntRect::from_size(DeviceIntSize::new(64, 64)))
                .expect("no picture");
            image
                .pixels()
                .filter(|pixel| pixel.0 == [0, 0, 0, 255])
                .count()
        };
        assert!(draw(&mut api, transaction) > 500, "before the removal");

        let removal = fonts.remove(vec![font], vec![instance]);
        api.send_transaction(document, removal.expect("both are held"));
        // Twice: WebRender's glyph rasterizer forgets a font at the end of a frame.
        for round in 1..=2u8 {
            let mut transaction = Transaction::new();
            transaction.set_scroll_offsets(
                scroll_id,
                vec![SampledScrollOffset {
                    offset: LayoutVector2D::new(0.0, 1000.0 * f32::from(round)),
                    generation: u64::from(round).into(),
                }],
            );
            assert_eq!(draw(&mut api, transaction), 0, "frame {round} after");
        }

        api.shut_down(true);
        renderer.deinit();
    }

    /// The order that #1031 is about: a font is deleted while its instance, and a display
    /// list that draws with it, are still there.
    #[test]
    fn text_of_a_deleted_font_is_left_out_and_the_rest_is_drawn() {
        let context = SoftwareRenderingContext::new(PhysicalSize::new(64, 64))
            .expect("no software rendering context");
        context
            .make_current()
            .expect("cannot make the context current");
        let (frame_sender, frames) = channel();
        let (mut renderer, sender) = webrender::create_webrender_instance(
            context.gleam_gl_api(),
            Box::new(FrameReady(frame_sender)),
            webrender::WebRenderOptions::default(),
            None,
        )
        .expect("Unable to initialize WebRender.");
        let mut api = sender.create_api();
        let document = api.add_document(DeviceIntSize::new(64, 64));

        // Two fonts, which differ in a byte after the end: the same data would be one
        // font for WebRender.
        let mut other_data = FONT.to_vec();
        other_data.push(0);
        let mut fonts = KnownFonts::default();
        let mut add = |api: &mut RenderApi, data: Vec<u8>| {
            let font = api.generate_font_key();
            let instance = api.generate_font_instance_key();
            let added = fonts.add(AddFont::Raw(font, Arc::new(data), 0));
            api.send_transaction(document, added.expect("a new font"));
            let added = fonts.add_instance(
                instance,
                font,
                24.0,
                Default::default(),
                Default::default(),
                Vec::new(),
            );
            api.send_transaction(document, added.expect("an instance of it"));
            (font, instance)
        };
        let (deleted, deleted_instance) = add(&mut api, FONT.to_vec());
        let (_, kept_instance) = add(&mut api, other_data);

        // Draws a frame and counts the black pixels of its left and its right half. The
        // text is on another line each time: WebRender keeps the picture of what has not
        // changed, and would not draw it again.
        let mut line = 40.0;
        let mut draw = |api: &mut RenderApi| {
            line += 1.0;
            send_texts(
                api,
                document,
                &[(deleted_instance, 4.0), (kept_instance, 36.0)],
                line,
            );
            frames
                .recv_timeout(Duration::from_secs(30))
                .expect("no frame was reported ready");
            renderer.update();
            renderer
                .render(DeviceIntSize::new(64, 64), 0)
                .expect("the frame was not drawn");
            let image = context
                .read_to_image(DeviceIntRect::from_size(DeviceIntSize::new(64, 64)))
                .expect("no picture");
            let black = |left: bool| {
                image
                    .enumerate_pixels()
                    .filter(|(x, _, pixel)| (*x < 32) == left && pixel.0 == [0, 0, 0, 255])
                    .count()
            };
            (black(true), black(false))
        };
        let (left, right) = draw(&mut api);
        assert!(
            left > 200 && right > 200,
            "before the deletion: {left}, {right}"
        );

        let deletion = fonts.remove(vec![deleted], vec![]);
        api.send_transaction(document, deletion.expect("the font is held"));
        // The rasterizer drops the font only at the end of the first of these frames.
        for frame in 1..=3 {
            let (left, right) = draw(&mut api);
            assert!(
                left == 0 && right > 200,
                "frame {frame} after the deletion: {left}, {right}"
            );
        }

        api.shut_down(true);
        renderer.deinit();
    }

    /// A process that is out of keys is answered with these, and adds its fonts under them.
    #[test]
    fn a_font_or_instance_under_the_key_of_no_font_is_left_out() {
        let namespace = IdNamespace(1);
        let painter = PainterId::from(namespace);
        let data = || Arc::new(FONT.to_vec());
        let mut fonts = KnownFonts::default();
        let none = unused_font_key(painter);
        assert!(fonts.add(AddFont::Raw(none, data(), 0)).is_none());
        let font = FontKey::new(namespace, 1);
        assert!(fonts.add(AddFont::Raw(font, data(), 0)).is_some());

        let mut add_instance = |instance, font| {
            fonts
                .add_instance(
                    instance,
                    font,
                    32.0,
                    Default::default(),
                    Default::default(),
                    Vec::new(),
                )
                .is_some()
        };
        assert!(!add_instance(unused_font_instance_key(painter), font));
        let instance = FontInstanceKey::new(namespace, 2);
        assert!(!add_instance(instance, none));
        assert!(add_instance(instance, font));
    }

    /// The numbers of the keys of a window say nothing about how many were given before
    /// (#1357): they are not WebRender's count.
    #[test]
    fn the_keys_of_a_window_are_not_numbered_in_order() {
        let namespace = IdNamespace(7);
        let mut known = KnownFonts::default();
        let painter = PainterId::from(namespace);
        let (fonts, instances) = new_font_keys(Some((namespace, &mut known)), painter, 40, 40);
        let numbers: Vec<u32> = fonts
            .iter()
            .map(|key| key.1)
            .chain(instances.iter().map(|key| key.1))
            .collect();
        assert!(fonts.iter().all(|key| key.0 == namespace));
        assert!(instances.iter().all(|key| key.0 == namespace));
        assert_eq!(numbers.iter().collect::<FxHashSet<_>>().len(), 80);
        // 80 numbers drawn at random are in order once in 80! times.
        assert!(!numbers.is_sorted(), "{numbers:?}");
        assert!(!numbers.contains(&UNUSED_KEY_NUMBER));
    }

    #[test]
    fn the_keys_for_a_window_that_is_gone_are_keys_of_no_font() {
        let context = SoftwareRenderingContext::new(PhysicalSize::new(64, 64))
            .expect("no software rendering context");
        context
            .make_current()
            .expect("cannot make the context current");
        let (frame_sender, _frames) = channel();
        // As the painter makes it.
        let namespace = IdNamespace(1);
        let (renderer, sender) = webrender::create_webrender_instance(
            context.gleam_gl_api(),
            Box::new(FrameReady(frame_sender)),
            webrender::WebRenderOptions {
                namespace_alloc_by_client: true,
                shared_font_namespace: Some(SHARED_FONT_NAMESPACE),
                ..Default::default()
            },
            None,
        )
        .expect("Unable to initialize WebRender.");
        let api = sender.create_api_by_client(namespace);
        let painter = PainterId::from(namespace);

        let mut known = KnownFonts::default();
        let window = Some((api.get_namespace_id(), &mut known));
        let (fonts, instances) = new_font_keys(window, painter, 2, 2);
        let (gone_fonts, gone_instances) = new_font_keys(None, painter, 2, 1);

        assert_eq!(gone_fonts, [FontKey::new(namespace, u32::MAX); 2]);
        assert_eq!(gone_instances, [FontInstanceKey::new(namespace, u32::MAX)]);
        assert!(fonts.iter().all(|key| !gone_fonts.contains(key)));
        assert!(instances.iter().all(|key| !gone_instances.contains(key)));

        api.shut_down(true);
        renderer.deinit();
    }
}
