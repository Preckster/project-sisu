// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The media processes of the content processes (issue #460,
//! `docs/design/process-broker/454-media-process.md`). The first process starts one when a content
//! process asks, gives the content process its ends of the channel, keeps neither, and ends the
//! media process when the content process reports it or is gone, or when it has more threads than
//! it may have. It reads nothing that a media process says: it sees that one has ended by the
//! process itself (a pidfd).

use std::collections::HashMap;
#[cfg(target_os = "linux")]
use std::os::fd::OwnedFd;
use std::path::PathBuf;
use std::sync::Arc;
use std::{io, thread};

use crossbeam_channel::{Receiver, Sender, bounded, select, unbounded};
use ipc_channel::ipc::{self, IpcReceiver, IpcSender};
use log::warn;
use preck_broker::{LifelineTimes, ProcessRecord, wait_within_thread_limit};
use preck_media::{FromMedia, MediaProcessRequest, ToMedia, TypeTable};
use preck_process::{ChildKind, Confinement, EndWatch, Launcher, Lockdown};
use serde::{Deserialize, Serialize};
use servo_base::generic_channel::{GenericReceiver, GenericSender};
use servo_base::id::ScriptEventLoopId;
use servo_config::opts::{self, Opts};
use servo_config::prefs::{self, Preferences};

use crate::UnprivilegedContent;

/// What the first process made at its start, so that media processes can be started. Without it
/// no content process has a media process.
pub struct MediaProcessSetup {
    /// What `canPlayType` answers from, in every content process.
    pub types: TypeTable,
    /// The media library's registry. A media process reads it and never writes it.
    pub registry: PathBuf,
    /// Opens the device that the sound of a media process is played on.
    #[cfg(target_os = "linux")]
    pub sound_device: OpenSoundDevice,
}

/// Opens a sound device; an error if the computer has none.
#[cfg(target_os = "linux")]
pub type OpenSoundDevice =
    Arc<dyn Fn() -> Result<Box<dyn preck_media::sound::Device>, String> + Send + Sync>;

/// What a new content process is given, so that it can have a media process.
#[derive(Deserialize, Serialize)]
pub struct MediaProcessInfo {
    /// The process's own, checked channel to the first process (check 19).
    pub requests: GenericSender<MediaProcessRequest>,
    pub types: TypeTable,
}

/// What a media process runs with.
#[derive(Deserialize, Serialize)]
pub struct MediaProcessContent {
    pub opts: Opts,
    pub prefs: Box<Preferences>,
    pub from_content: IpcReceiver<ToMedia>,
    pub to_content: IpcSender<FromMedia>,
}

/// The media processes that run, by the event loop of the content process that each is for.
/// Dropping an entry ends its process.
#[derive(Default)]
pub(crate) struct MediaProcesses(HashMap<ScriptEventLoopId, Sender<()>>);

impl MediaProcesses {
    /// Starts a media process on a thread of its own, which answers `reply`, waits for the
    /// process to end or for the entry to be dropped, and ends and collects it.
    pub(crate) fn start(
        &mut self,
        event_loop: ScriptEventLoopId,
        number: u64,
        record: Arc<ProcessRecord>,
        setup: &MediaProcessSetup,
        reply: GenericSender<preck_media::MediaChannels>,
    ) {
        let registry = setup.registry.clone();
        let sound = SoundOfAProcess::new(setup);
        let (end, ended) = unbounded();
        self.0.insert(event_loop, end);
        let failed_reply = reply.clone();
        let failed_record = record.clone();
        let spawned = thread::Builder::new()
            .name("MediaProcess".to_owned())
            .spawn(move || {
                // The end of a start that failed is recorded before it is answered: the content
                // process may ask again as soon as it has the answer.
                let failed = |reply: &GenericSender<preck_media::MediaChannels>| {
                    record.media_ended(number);
                    let _ = reply.send(None);
                };
                run(registry, sound, reply, ended, failed);
                record.media_ended(number);
            });
        if let Err(error) = spawned {
            warn!("No thread to start a media process with: {error}");
            failed_record.media_ended(number);
            let _ = failed_reply.send(None);
        }
    }

    pub(crate) fn end(&mut self, event_loop: ScriptEventLoopId) {
        self.0.remove(&event_loop);
    }
}

/// What the sound of one media process is played with.
struct SoundOfAProcess {
    #[cfg(target_os = "linux")]
    device: OpenSoundDevice,
}

impl SoundOfAProcess {
    #[cfg_attr(not(target_os = "linux"), expect(unused_variables))]
    fn new(setup: &MediaProcessSetup) -> SoundOfAProcess {
        SoundOfAProcess {
            #[cfg(target_os = "linux")]
            device: setup.sound_device.clone(),
        }
    }
}

fn run(
    registry: PathBuf,
    sound: SoundOfAProcess,
    reply: GenericSender<preck_media::MediaChannels>,
    ended: Receiver<()>,
    failed: impl Fn(&GenericSender<preck_media::MediaChannels>),
) {
    let channels = (|| {
        let (to_media, from_content) = ipc::channel::<ToMedia>().ok()?;
        let (to_content, from_media) = ipc::channel::<FromMedia>().ok()?;
        let content = MediaProcessContent {
            opts: opts::get().for_content_process(),
            prefs: Box::new(prefs::get().for_content_process()),
            from_content,
            to_content,
        };
        Some((to_media, from_media, content))
    })();
    let Some((to_media, from_media, content)) = channels else {
        warn!("No channels for a media process");
        failed(&reply);
        return;
    };

    // The pipe of the sound: the writing end is given to the media process alone (check 19).
    #[cfg(target_os = "linux")]
    let (lockdown, read_end) = match preck_media::sound::pipe() {
        Ok((read_end, write_end)) => (media_lockdown(registry, write_end), read_end),
        Err(error) => {
            warn!("No pipe for the sound of a media process: {error}");
            failed(&reply);
            return;
        },
    };
    #[cfg(not(target_os = "linux"))]
    let lockdown = media_lockdown(registry);
    // The launcher is dropped at the end of this statement, and with it the first process's copy
    // of the writing end: the pipe of a media process that kept the end to itself ends with it.
    let spawned = Launcher::new()
        .program(opts::get().content_process_program.clone())
        .lockdown(lockdown)
        .spawn(
            ChildKind::Media,
            Confinement::LockedDown,
            UnprivilegedContent::Media(content),
        );
    let mut process = match spawned {
        Ok(process) => process,
        Err(error) => {
            warn!("{error}");
            failed(&reply);
            return;
        },
    };
    // Stopped when this function returns, by which time the process is killed. The end of the
    // pipe is not waited for: a process that was taken over can have passed the writing end on.
    #[cfg(target_os = "linux")]
    let _playing = {
        let reader = preck_media::sound::Reader::new(read_end);
        match preck_media::sound::start(reader, move || (sound.device)()) {
            Ok(playing) => playing,
            Err(error) => {
                // Without a reader the clock of its players would have no pace.
                warn!("No thread to play the sound of a media process with: {error}");
                process.kill();
                failed(&reply);
                return;
            },
        }
    };
    #[cfg(not(target_os = "linux"))]
    let SoundOfAProcess {} = sound;

    // Before anything can collect the process, so that the number is still its own.
    let gone = match process.end_watch().and_then(watch_on_own_thread) {
        Ok(gone) => gone,
        Err(error) => {
            warn!("Cannot watch a media process: {error}");
            process.kill();
            failed(&reply);
            return;
        },
    };
    // The content process's ends leave this process with the answer: it keeps neither.
    let channels = (to_media, GenericReceiver::from_ipc(from_media));
    if reply.send(Some(channels)).is_ok() {
        // A tick as the lifeline's of a content process, at which the threads are counted.
        let tick = LifelineTimes::default().tick;
        wait_within_thread_limit(&process, tick, |tick| {
            select! {
                recv(gone) -> _ => true,
                recv(ended) -> _ => true,
                default(tick) => false,
            }
        });
    }
    process.kill();
}

/// What is returned closes when the media process has ended. A thread of its own waits for that.
fn watch_on_own_thread(end: EndWatch) -> io::Result<Receiver<()>> {
    let (watching, gone) = bounded::<()>(0);
    thread::Builder::new()
        .name("MediaEnd".to_owned())
        .spawn(move || {
            end.wait();
            drop(watching);
        })?;
    Ok(gone)
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
fn media_lockdown(registry: PathBuf, sound: OwnedFd) -> Option<Arc<dyn Lockdown>> {
    Some(Arc::new(
        preck_process::MediaLockdown::new()
            .registry(registry)
            .sound(sound),
    ))
}

/// Only Linux has the lockdown of a media process; without it none is started.
#[cfg(all(
    target_os = "linux",
    not(any(target_arch = "x86_64", target_arch = "aarch64"))
))]
fn media_lockdown(_registry: PathBuf, _sound: OwnedFd) -> Option<Arc<dyn Lockdown>> {
    None
}

#[cfg(not(target_os = "linux"))]
fn media_lockdown(_registry: PathBuf) -> Option<Arc<dyn Lockdown>> {
    None
}
