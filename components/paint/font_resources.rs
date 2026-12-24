// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! How a font is handed to WebRender (#805).

use webrender::{AddFont, ResourceUpdate, Transaction};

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
    use webrender_api::units::{DeviceIntSize, LayoutPoint, LayoutRect, LayoutSize};
    use webrender_api::{
        ColorF, CommonItemProperties, DocumentId, Epoch, FontInstanceKey, FontKey, FramePublishId,
        FrameReadyParams, GlyphInstance, PipelineId, RenderNotifier, RenderReasons,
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
        let pipeline = PipelineId(0, 1);
        let mut builder = webrender_api::DisplayListBuilder::new(pipeline);
        builder.begin();
        let space = SpaceAndClipInfo {
            spatial_id: SpatialId::root_reference_frame(pipeline),
            clip_chain_id: webrender_api::ClipChainId::INVALID,
        };
        let bounds = LayoutRect::from_size(LayoutSize::new(64.0, 64.0));
        builder.push_text(
            &CommonItemProperties::new(bounds, space),
            bounds,
            &[GlyphInstance {
                index: 5,
                point: LayoutPoint::new(8.0, 40.0),
            }],
            instance,
            ColorF::BLACK,
            None,
        );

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
}
