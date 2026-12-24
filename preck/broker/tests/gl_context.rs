// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Check 35 (issues #400 and #840): a content process is not given the window's GL context, nor
//! the channel to the thread of the GL video players.
//!
//! When WebRender draws a frame of a GL video, the thread that paints asks the page's player for
//! the texture and waits for the answer with no limit. A content process that had registered a
//! player and never answered would stop painting for every page. A process that has no channel to
//! the player thread can register no player, so nothing that paints ever waits for it.
//!
//! The channels are real ones between processes, which is switched on for the whole program, so
//! this test has a program of its own.

use media::{GlApi, GlContext, NativeDisplay, WindowGLContext};
use servo_base::generic_channel::{channel, use_ipc};
use servo_config::opts::{self, Opts};

#[test]
fn check_35_the_gl_context_and_the_player_thread_do_not_reach_a_content_process() {
    opts::initialize_options(Opts {
        multiprocess: true,
        ..Opts::default()
    });
    assert!(use_ipc(), "the channels are between processes");

    // The context of a window with GL video on. The addresses are never followed.
    let (player_thread, _players) = channel().expect("a channel");
    let context = WindowGLContext {
        context: GlContext::Egl(0x1000),
        api: GlApi::Gles2,
        display: NativeDisplay::Egl(0x2000),
        glplayer_thread_sender: Some(player_thread),
    };

    // It travels as a field of a larger message (`InitialScriptState`), whose other fields must
    // arrive as they were.
    let (sender, receiver) = channel().expect("a channel");
    sender
        .send((7_u32, context, 9_u32))
        .expect("the message is sent");
    let (before, arrived, after): (u32, WindowGLContext, u32) =
        receiver.recv().expect("the message arrives");
    assert_eq!((before, after), (7, 9));

    assert!(arrived.glplayer_thread_sender.is_none());
    assert!(matches!(arrived.context, GlContext::Unknown));
    assert!(matches!(arrived.display, NativeDisplay::Unknown));
    assert!(matches!(arrived.api, GlApi::None));
}
