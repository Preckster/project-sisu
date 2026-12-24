// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The messages of section 8.4 of
//! `docs/design/process-broker/454-media-process.md`. A player is named by a number that
//! the content process chooses.

use std::time::Duration;

use data_url::mime::Mime;
use ipc_channel::ipc::IpcSharedMemory;
use serde::{Deserialize, Serialize};
use servo_media::SupportsMediaType;
use servo_media_player::metadata::Metadata;
use servo_media_player::{PlaybackState, StreamType};

/// From the content process to its media process.
#[derive(Debug, Deserialize, Serialize)]
pub enum ToMedia {
    Create {
        player: u32,
        stream_type: StreamType,
        /// Whether the element shows frames.
        video: bool,
    },
    Play {
        player: u32,
    },
    Pause {
        player: u32,
    },
    Stop {
        player: u32,
    },
    Seek {
        player: u32,
        time: f64,
    },
    SetMute {
        player: u32,
        muted: bool,
    },
    SetVolume {
        player: u32,
        volume: f64,
    },
    SetPlaybackRate {
        player: u32,
        rate: f64,
    },
    SetInputSize {
        player: u32,
        size: u64,
    },
    SetSeekable {
        player: u32,
        seekable: bool,
    },
    /// Carries no value: the media process never buffers a download (it has no file to put it in).
    SetDownloadBuffering {
        player: u32,
    },
    SetAudioTrack {
        player: u32,
        index: i32,
        enabled: bool,
    },
    SetVideoTrack {
        player: u32,
        index: i32,
        enabled: bool,
    },
    /// Bytes of the media, at most [`crate::MAX_PUSH`].
    PushData {
        player: u32,
        data: IpcSharedMemory,
        /// Whether more bytes wait behind these in the content process. While they do, the
        /// media process holds the player's `NeedData` back.
        more: bool,
    },
    EndOfStream {
        player: u32,
    },
    /// The answer to [`Event::SeekData`].
    SeekAck {
        player: u32,
        ok: bool,
    },
    /// The content process is done with the block of this slot.
    FrameDone {
        player: u32,
        slot: u8,
    },
    Destroy {
        player: u32,
    },
    /// Are you there? Answered with [`FromMedia::Pong`].
    Ping,
}

/// What a player of the media process says: [`servo_media_player::PlayerEvent`] without the lock
/// of a seek, which is [`ToMedia::SeekAck`] here, and without `VideoFrameUpdated`, which is
/// [`FromMedia::FrameReady`].
#[derive(Debug, Deserialize, Serialize)]
pub enum Event {
    EndOfStream,
    EnoughData,
    Error(String),
    MetadataUpdated(Metadata),
    DurationChanged(Option<Duration>),
    NeedData,
    PositionChanged(f64),
    SeekData(u64),
    SeekDone(f64),
    StateChanged(PlaybackState),
}

/// Time ranges in seconds, as start and end.
pub type TimeRanges = Vec<(f64, f64)>;

/// From the media process to its content process.
#[derive(Debug, Deserialize, Serialize)]
pub enum FromMedia {
    Event {
        player: u32,
        event: Event,
    },
    /// A frame of BGRA8, `width * height * 4` bytes, in the block of this slot. The block is not
    /// written again before [`ToMedia::FrameDone`].
    FrameReady {
        player: u32,
        slot: u8,
        width: u32,
        height: u32,
        block: IpcSharedMemory,
    },
    Buffered {
        player: u32,
        buffered: TimeRanges,
        seekable: TimeRanges,
    },
    /// One `PushData` is done with: given to the player, or dropped because of a stop or a seek.
    Taken {
        player: u32,
    },
    Pong,
}

/// What `canPlayType` is answered from: the container types and codecs of the media process's
/// registry. It is empty without a media process. A codec may end in `*`, which stands for any
/// rest, as in the GStreamer backend's scanner.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub struct TypeTable {
    pub containers: Vec<String>,
    pub codecs: Vec<String>,
}

impl TypeTable {
    /// The answer of the GStreamer backend, from the table.
    pub fn can_play_type(&self, media_type: &str) -> SupportsMediaType {
        let Ok(mime) = media_type.parse::<Mime>() else {
            return SupportsMediaType::No;
        };
        let container = format!("{}/{}", mime.type_, mime.subtype);
        if !self.containers.contains(&container) {
            return SupportsMediaType::No;
        }
        let Some(codecs) = mime.get_parameter("codecs") else {
            return SupportsMediaType::Maybe;
        };
        let supported = |codec: &str| {
            self.codecs
                .iter()
                .any(|entry| match entry.strip_suffix('*') {
                    Some(prefix) => codec.starts_with(prefix),
                    None => codec == entry,
                })
        };
        if codecs.split(',').all(|codec| supported(codec.trim())) {
            SupportsMediaType::Probably
        } else {
            SupportsMediaType::No
        }
    }
}
