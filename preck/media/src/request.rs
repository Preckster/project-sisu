// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What a content process says to the first process about its media process (issue #460), on a
//! channel of its own that the first process checks (`docs/design/process-broker.md`, check 19).

use ipc_channel::ipc::{IpcReceiver, IpcSender};
use serde::{Deserialize, Serialize};
use servo_base::generic_channel::GenericSender;
use servo_base::id::ScriptEventLoopId;

use crate::protocol::{FromMedia, ToMedia};

/// The content process's ends of the channel to the media process that was started for it, or
/// `None` if there is none.
pub type MediaChannels = Option<(IpcSender<ToMedia>, IpcReceiver<FromMedia>)>;

/// From a content process to the first process. The process writes neither `event_loop` nor
/// `number` in a way that counts: the first process's gate replaces both with what it knows of
/// the sender, before the constellation reads the message.
#[derive(Debug, Deserialize, Serialize)]
pub enum MediaProcessRequest {
    /// Start a media process for the sender and answer with its channel.
    Start {
        event_loop: Option<ScriptEventLoopId>,
        /// Which of the sender's media processes this is, counted from 1.
        number: u64,
        reply: GenericSender<MediaChannels>,
    },
    /// The sender's media process ended, does not answer or sent what was refused: end it.
    Lost {
        event_loop: Option<ScriptEventLoopId>,
        number: u64,
    },
}
