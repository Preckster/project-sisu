// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! The media processes of the content processes (issue #460, `docs/design/process-broker.md`,
//! section 8). The first process starts one when a content process asks, gives the content
//! process its ends of the channel, keeps neither, and ends the media process when the content
//! process reports it or is gone. It reads nothing that a media process says.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use crossbeam_channel::{Receiver, Sender, bounded, select, unbounded};
use ipc_channel::ipc::{self, IpcReceiver, IpcSender};
use log::warn;
use preck_broker::{LifelineRead, ProcessRecord, what_was_read};
use preck_media::{FromMedia, MediaProcessRequest, ToMedia, TypeTable};
use preck_process::{ChildKind, Confinement, Launcher, Lockdown};
use serde::{Deserialize, Serialize};
use servo_base::generic_channel::{self, GenericReceiver, GenericSender};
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
}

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
    /// Held until the process ends; nothing is sent on it.
    pub lifeline: GenericSender<()>,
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
        registry: PathBuf,
        reply: GenericSender<preck_media::MediaChannels>,
    ) {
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
                run(registry, reply, ended, failed);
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

fn run(
    registry: PathBuf,
    reply: GenericSender<preck_media::MediaChannels>,
    ended: Receiver<()>,
    failed: impl Fn(&GenericSender<preck_media::MediaChannels>),
) {
    let channels = (|| {
        let (to_media, from_content) = ipc::channel::<ToMedia>().ok()?;
        let (to_content, from_media) = ipc::channel::<FromMedia>().ok()?;
        let (lifeline, lifeline_receiver) = generic_channel::channel()?;
        let content = MediaProcessContent {
            opts: opts::get().for_content_process(),
            prefs: Box::new(prefs::get().for_content_process()),
            from_content,
            to_content,
            lifeline,
        };
        Some((to_media, from_media, content, lifeline_receiver))
    })();
    let Some((to_media, from_media, content, lifeline)) = channels else {
        warn!("No channels for a media process");
        failed(&reply);
        return;
    };

    let launcher = Launcher::new()
        .program(opts::get().content_process_program.clone())
        .lockdown(media_lockdown(registry));
    let mut process = match launcher.spawn(
        ChildKind::Media,
        Confinement::LockedDown,
        UnprivilegedContent::Media(content),
    ) {
        Ok(process) => process,
        Err(error) => {
            warn!("{error}");
            failed(&reply);
            return;
        },
    };

    let gone = watch_on_own_thread(lifeline);
    // The content process's ends leave this process with the answer: it keeps neither.
    let channels = (to_media, GenericReceiver::from_ipc(from_media));
    if reply.send(Some(channels)).is_ok() {
        select! {
            recv(gone) -> _ => {},
            recv(ended) -> _ => {},
        }
    }
    process.kill();
}

/// What is returned closes when the media process has closed its lifeline or has broken its rule.
/// The lifeline is read on a thread of its own and never by the router, which every process
/// shares and which a media process could hold up with a message that it does not finish (#771).
fn watch_on_own_thread(lifeline: GenericReceiver<()>) -> Receiver<()> {
    let (watching, gone) = bounded::<()>(0);
    let spawned = thread::Builder::new()
        .name("MediaLifeline".to_owned())
        .spawn(move || {
            let tick = Duration::from_secs(5);
            while what_was_read(lifeline.try_recv_timeout(tick)) == LifelineRead::Waiting {}
            drop(watching);
        });
    // Without the thread the sender is dropped already, and the process is ended at once.
    if let Err(error) = spawned {
        warn!("No thread to watch a media process with: {error}");
    }
    gone
}

#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
fn media_lockdown(registry: PathBuf) -> Option<Arc<dyn Lockdown>> {
    Some(Arc::new(
        preck_process::MediaLockdown::new().registry(registry),
    ))
}

/// Only Linux has the lockdown of a media process; without it none is started.
#[cfg(not(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
)))]
fn media_lockdown(_registry: PathBuf) -> Option<Arc<dyn Lockdown>> {
    None
}
