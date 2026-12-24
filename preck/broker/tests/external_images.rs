// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The thread that paints asks a GL video player for its frame and waits for the answer (issue
//! #909). A player that is gone, or that has no frame, must not keep it waiting: the frame is left
//! out.
//!
//! The handler and the thread of the players are the real ones, all in this process, as with GL
//! video in a browser of one process. The window's GL context is set for the whole program, so
//! this test has a program of its own.

use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::Duration;

use euclid::default::Size2D;
use media::{GLPlayerMsg, GLPlayerMsgForward, GlApi, GlContext, NativeDisplay, WindowGLContext};
use paint_api::{
    ExternalImageSource, WebRenderExternalImageHandlers, WebRenderExternalImageIdManager,
    WebRenderImageHandlerType,
};
use servo_base::generic_channel::GenericCallback;
use servo_config::prefs::{self, Preferences};
use webrender_api::{ExternalImageHandler, ExternalImageId};

/// Longer than any answer takes.
const LONG: Duration = Duration::from_secs(30);

/// The texture of the player that has a frame.
const TEXTURE: u32 = 7;

/// The thread that paints. It is sent the images to draw, and says which texture it got for each.
/// It is a thread of its own so that a wait with no end fails the test and does not stop it.
fn painting(
    id_manager: WebRenderExternalImageIdManager,
) -> (Sender<ExternalImageId>, Receiver<Option<u32>>) {
    let (images, to_draw) = mpsc::channel();
    let (drawn, textures) = mpsc::channel();
    let (ready, is_ready) = mpsc::channel();
    thread::spawn(move || {
        let mut handlers = WebRenderExternalImageHandlers::new(id_manager);
        WindowGLContext::initialize_image_handler(&mut handlers);
        ready.send(()).expect("the test waits");
        for image in to_draw {
            let texture = match handlers.lock(image, 0, false).source {
                ExternalImageSource::NativeTexture(texture) => Some(texture),
                _ => None,
            };
            handlers.unlock(image, 0);
            if drawn.send(texture).is_err() {
                break;
            }
        }
    });
    is_ready.recv_timeout(LONG).expect("painting has started");
    (images, textures)
}

/// Register a player. It answers a request for its frame if `has_frame`, and drops it if not.
fn register(has_frame: bool) -> ExternalImageId {
    let (sender, numbers) = mpsc::channel();
    let player = GenericCallback::new(move |message| match message {
        Ok(GLPlayerMsgForward::PlayerId(id)) => sender.send(id).expect("the test waits"),
        Ok(GLPlayerMsgForward::Lock(reply)) if has_frame => reply
            .send((TEXTURE, Size2D::new(4, 3), 0))
            .expect("painting waits"),
        _ => {},
    })
    .expect("a callback");
    WindowGLContext::get().send(GLPlayerMsg::RegisterPlayer(player));
    ExternalImageId(numbers.recv_timeout(LONG).expect("the player's number"))
}

#[test]
fn painting_does_not_wait_for_a_player_that_is_gone_or_has_no_frame() {
    let preferences = Preferences {
        media_glvideo_enabled: true,
        ..prefs::get().clone()
    };
    prefs::set(preferences);
    // The addresses are never followed.
    WindowGLContext::initialize(
        NativeDisplay::Egl(0x2000),
        GlApi::Gles2,
        GlContext::Egl(0x1000),
    );
    let mut id_manager = WebRenderExternalImageIdManager::default();
    let (images, textures) = painting(id_manager.clone());
    let draw = |image: ExternalImageId| {
        images.send(image).expect("painting runs");
        textures.recv_timeout(LONG).expect("painting does not wait")
    };

    let player = register(true);
    assert_eq!(draw(player), Some(TEXTURE), "the control");

    // The number of a player that the thread of the players does not have: what painting asks for
    // if the player is unregistered just after painting has looked its number up.
    let gone = id_manager.next_id(WebRenderImageHandlerType::Media);
    assert_eq!(draw(gone), None);

    // A page that has let go of its frame, or whose task does not run any more, drops the request.
    assert_eq!(draw(register(false)), None);

    assert_eq!(draw(player), Some(TEXTURE), "the next frame is drawn");

    // Without the thread of the players there is no frame either.
    WindowGLContext::get().exit();
    assert_eq!(draw(player), None);
}
