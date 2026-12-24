// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! **Check 19, the media process of a content process** (issue #460,
//! `docs/design/process-broker/454-media-process.md`, section 8.5).
//!
//! A content process has at most one media process at a time. It is given a new one only after
//! the last has ended, and not more than [`MOST_MEDIA_STARTS`] in [`MEDIA_START_WINDOW`], so
//! that it cannot have the first process start children without end. A report that its media
//! process is lost counts only for a process that has one.

use std::sync::Arc;
use std::time::Duration;

use preck_media::MediaProcessRequest;
use servo_base::generic_channel::GenericSender;

use crate::gate::gate_direct;
use crate::record::ProcessRecord;

pub const CHANNEL: &str = "media-process";

/// How many media processes a content process may have started in [`MEDIA_START_WINDOW`].
pub const MOST_MEDIA_STARTS: usize = 6;
pub const MEDIA_START_WINDOW: Duration = Duration::from_secs(60);

/// The process's own channel for what it says about its media process.
pub fn admit(
    record: &Arc<ProcessRecord>,
    target: GenericSender<MediaProcessRequest>,
) -> GenericSender<MediaProcessRequest> {
    gate_direct(record, CHANNEL, target, rule)
}

/// The rule of the channel. What passes names the sender's event loop and the number of the
/// media process, as the record knows them and not as the sender wrote them. A request to start
/// that is refused is answered at once, with no channel.
pub fn rule(
    record: &Arc<ProcessRecord>,
    message: MediaProcessRequest,
) -> Option<MediaProcessRequest> {
    let event_loop = record.event_loop();
    match message {
        MediaProcessRequest::Start { reply, .. } => match record.start_media() {
            Ok(number) => Some(MediaProcessRequest::Start {
                event_loop,
                number,
                reply,
            }),
            Err(reason) => {
                record.refuse_asked(CHANNEL, "Start", reason);
                let _ = reply.send(None);
                None
            },
        },
        MediaProcessRequest::Lost { .. } => match record.report_media_lost() {
            Ok(Some(number)) => Some(MediaProcessRequest::Lost { event_loop, number }),
            // It ended by itself and the first process has collected it already.
            Ok(None) => None,
            Err(reason) => {
                record.refuse(CHANNEL, "Lost", reason);
                None
            },
        },
    }
}
