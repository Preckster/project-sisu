// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! What the first process has given a content process of the things that draw: 2D canvases,
//! WebGL contexts and WebXR layer managers (checks 33 and 34, F6 of
//! `docs/design/process-broker.md`).
//!
//! Each of these lives in a thread of the first process, which names it by a number that it makes
//! (a counter) and answers to whoever sends a message with the number in it. Every content
//! process held a copy of the same sender, so a process could draw into another's canvas, read
//! its pixels, or end the thread by naming a number that was never made. Now each process has a
//! gate of its own, and a number is the process's only if the first process saw it in the answer
//! to the process's own request for it ([`interpose`]).
//!
//! The state is kept apart from [`ProcessRecord`]'s `Held`, so that this file and that one do not
//! change together.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, MutexGuard, PoisonError};
use std::thread;

use paint_api::ImageUpdate;
use serde::{Deserialize, Serialize};
use servo_base::generic_channel::{self, GenericSender};
use servo_base::id::PainterId;
use servo_canvas_traits::canvas::CanvasMsg;
use servo_canvas_traits::webgl::WebGLMsg;
use webrender_api::ImageKey;

use crate::Refused;
use crate::images::{ForCanvas, Images};
use crate::record::ProcessRecord;

/// How many answers from the first process's threads (a new canvas, a new WebGL context, a layer
/// manager) a process may be waiting for at once. Each has a thread of the first
/// process that waits for the answer, as a request for a storage bottle has (check 30); a page
/// waits for one answer at a time on each of its threads.
pub const MOST_PENDING_REPLIES: usize = 32;

/// How many 2D canvases one process may have at once (check 33). A canvas is a pixel buffer in the
/// first process's memory: this is a number for the process that is a bound and not what a page
/// needs, which is a few dozen.
pub const MOST_CANVASES: usize = 4096;

/// The largest area, in pixels, of one canvas (check 33): the script's own limit
/// (`adjust_canvas_size` in the canvas state, which gives an empty canvas above it), which a
/// process that has been taken over need not keep.
pub const MOST_CANVAS_AREA: u64 = 32768 * 8192;

/// The largest side of a canvas, as the script keeps it (check 33).
pub const MOST_CANVAS_SIDE: u64 = 65535;

/// The most pixels that all of one process's canvases hold together (check 33): two canvases of the
/// largest size, 2 GiB of pixels at 4 bytes each.
pub const MOST_CANVAS_PIXELS: u64 = 1 << 29;

/// How many WebGL contexts one process may have at once (check 34). Every browser drops the
/// oldest context at a small number (16 in Chromium and Firefox); this is a bound for the first
/// process, not the page's limit.
pub const MOST_WEBGL_CONTEXTS: usize = 256;

/// The largest area of one WebGL context's drawing buffer (check 34): 8192 by 8192.
pub const MOST_WEBGL_AREA: u64 = 1 << 26;

/// The most pixels that all of one process's WebGL contexts hold together (check 34).
pub const MOST_WEBGL_PIXELS: u64 = 1 << 27;

/// How many WebXR layer managers a process may have at once (check 34). A session has one.
pub const MOST_LAYER_MANAGERS: usize = 16;

/// How many image keys the first process records as given to one process (check 33), without
/// those whose image is deleted. A key is one number of 8 bytes in the first process's memory; a
/// page keeps one for each image, canvas and video frame that it shows, and keys that the process
/// is given after this many are not recorded, so that the process cannot use them.
pub const MOST_IMAGE_KEYS: usize = 1 << 20;

/// What the record keeps for these.
#[derive(Default)]
pub(crate) struct Gpu {
    /// The process is gone (or going): nothing more is granted, and the gates are let go.
    closed: bool,
    /// The image keys that the first process gave this process, and what became of each: the
    /// answers to its `GenerateImageKey` and the batches of `GenerateImageKeysForPipeline` that
    /// the constellation sent to its pages. It may add an image only for one of these (check 18),
    /// or give it to a canvas or a WebGL context (checks 33 and 34): a key of the same window that
    /// is another process's is that process's image. They stay when the process ends, for a
    /// message that is read afterwards: it is late, not a fault.
    images: Images,
    /// The key that each canvas was given last.
    canvas_images: HashMap<u64, ImageKey>,
    /// The key that each WebGL context was given last.
    context_images: HashMap<u64, ImageKey>,
    /// How many threads of the first process wait for an answer for this process.
    pending_replies: usize,
    /// The 2D canvases that the canvas thread made for this process, with the pixels of each
    /// (check 33).
    canvases: HashMap<u64, u64>,
    canvas_pixels: u64,
    /// The gate to the canvas thread. Made at the first answer, because the canvas thread's
    /// sender is the constellation's to give (it makes the thread when the first canvas is
    /// asked for).
    canvas_gate: Option<GenericSender<CanvasMsg>>,
    /// The WebGL contexts that the WebGL thread made for this process, with the pixels of each
    /// (check 34).
    contexts: HashMap<u64, u64>,
    context_pixels: u64,
    webgl_gate: Option<GenericSender<WebGLMsg>>,
    /// The WebXR layer managers that the WebGL thread made for this process.
    layer_managers: HashSet<u32>,
}

impl Gpu {
    fn image_key_for_canvas(&self, key: ImageKey) -> ForCanvas {
        if self.closed && self.images.knows(key) {
            return ForCanvas::Late;
        }
        self.images.for_canvas(key)
    }

    /// Give each canvas or context its key: all of them, or none if one may not be given. The
    /// thread deletes the image that it had before.
    fn give_keys(
        &mut self,
        keys: &[(u64, ImageKey)],
        given: impl Fn(&mut Gpu) -> &mut HashMap<u64, ImageKey>,
    ) -> ForCanvas {
        for (_, key) in keys {
            match self.image_key_for_canvas(*key) {
                ForCanvas::Free => {},
                not_free => return not_free,
            }
        }
        for (id, key) in keys {
            self.images.draw(*key);
            if let Some(before) = given(self).insert(*id, *key) {
                self.images.delete(before);
            }
        }
        ForCanvas::Free
    }
}

impl ProcessRecord {
    fn gpu(&self) -> MutexGuard<'_, Gpu> {
        self.gpu.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The process is gone: nothing more is granted, and the gates may end.
    pub(crate) fn close_gpu(&self) {
        let mut gpu = self.gpu();
        gpu.closed = true;
        gpu.canvas_gate = None;
        gpu.webgl_gate = None;
    }

    // -----------------------------------------------------------------------------------------
    // The answers that the first process waits for.

    /// Say that a thread of the first process will wait for an answer for this process. The
    /// caller must call [`end_reply`](ProcessRecord::end_reply) when the thread ends.
    pub(crate) fn begin_reply(&self) -> Result<(), String> {
        let mut gpu = self.gpu();
        if gpu.pending_replies >= MOST_PENDING_REPLIES {
            return Err(format!(
                "it has {MOST_PENDING_REPLIES} requests that are not answered yet"
            ));
        }
        gpu.pending_replies += 1;
        Ok(())
    }

    pub(crate) fn end_reply(&self) {
        let mut gpu = self.gpu();
        gpu.pending_replies = gpu.pending_replies.saturating_sub(1);
    }

    /// How many answers the first process is waiting for for this process.
    pub fn pending_replies(&self) -> usize {
        self.gpu().pending_replies
    }

    // -----------------------------------------------------------------------------------------
    // Image keys (checks 18, 33 and 34).

    /// The first process gave the process these image keys (a pipeline's batch, or an answer to
    /// its request). Keys past [`MOST_IMAGE_KEYS`] are not recorded.
    pub fn hold_image_keys(&self, keys: impl IntoIterator<Item = ImageKey>) {
        let mut gpu = self.gpu();
        for key in keys {
            gpu.images.give(key);
        }
    }

    /// Whether the first process gave the process `key`, and the image of it is not deleted. A
    /// process that has ended holds none.
    pub fn holds_image_key(&self, key: ImageKey) -> bool {
        let gpu = self.gpu();
        !gpu.closed && gpu.images.holds(key)
    }

    /// Whether a canvas or a WebGL context of the process may be given `key`.
    pub(crate) fn image_key_for_canvas(&self, key: ImageKey) -> ForCanvas {
        self.gpu().image_key_for_canvas(key)
    }

    /// Give each canvas its key: all of them, or none if one may not be given.
    pub(crate) fn give_keys_to_canvases(&self, keys: &[(u64, ImageKey)]) -> ForCanvas {
        self.gpu().give_keys(keys, |gpu| &mut gpu.canvas_images)
    }

    /// Give the WebGL context `id` its key, if it may be given.
    pub(crate) fn give_key_to_context(&self, id: u64, key: ImageKey) -> ForCanvas {
        self.gpu()
            .give_keys(&[(id, key)], |gpu| &mut gpu.context_images)
    }

    /// Whether the process may send `updates` to the window of `painter` (check 18).
    pub(crate) fn may_update_images(
        &self,
        painter: PainterId,
        updates: &[ImageUpdate],
    ) -> Result<(), Refused> {
        self.gpu().images.plan(painter, updates).map(|_| ())
    }

    /// The same, and the record says what the process has in painting from now on. Returns, for
    /// each of `updates`, whether it is passed on: a late one is not.
    pub(crate) fn update_images(
        &self,
        painter: PainterId,
        updates: &[ImageUpdate],
    ) -> Result<Vec<bool>, Refused> {
        let mut gpu = self.gpu();
        let plan = gpu.images.plan(painter, updates)?;
        Ok(gpu.images.commit(plan))
    }

    /// Those of `keys` whose next picture painting may wait for (check 18).
    pub(crate) fn images_to_wait_for(
        &self,
        painter: PainterId,
        keys: &[ImageKey],
    ) -> Result<Vec<ImageKey>, Refused> {
        self.gpu().images.to_wait_for(painter, keys)
    }

    // -----------------------------------------------------------------------------------------
    // 2D canvases (check 33).

    /// Whether another canvas of `pixels` may be asked for: not more than [`MOST_CANVASES`], and
    /// not more pixels than [`MOST_CANVAS_PIXELS`] in all. Canvases that are being made are not
    /// counted until the answer comes, so a process may ask for up to
    /// [`MOST_PENDING_REPLIES`] more than this allows at one moment.
    pub(crate) fn may_have_canvas(&self, pixels: u64) -> Result<(), String> {
        let gpu = self.gpu();
        if gpu.canvases.len() >= MOST_CANVASES {
            return Err(format!("it has {MOST_CANVASES} canvases already"));
        }
        if gpu.canvas_pixels.saturating_add(pixels) > MOST_CANVAS_PIXELS {
            return Err(format!(
                "its canvases would hold more than {MOST_CANVAS_PIXELS} pixels"
            ));
        }
        Ok(())
    }

    /// The canvas thread made the canvas `id` for this process. False if the process is gone, or
    /// has more than it may.
    pub(crate) fn grant_canvas(&self, id: u64, pixels: u64) -> bool {
        let mut gpu = self.gpu();
        if gpu.closed ||
            gpu.canvases.len() >= MOST_CANVASES ||
            gpu.canvas_pixels.saturating_add(pixels) > MOST_CANVAS_PIXELS
        {
            return false;
        }
        if let Some(before) = gpu.canvases.insert(id, pixels) {
            gpu.canvas_pixels = gpu.canvas_pixels.saturating_sub(before);
        }
        gpu.canvas_pixels = gpu.canvas_pixels.saturating_add(pixels);
        true
    }

    pub fn holds_canvas(&self, id: u64) -> bool {
        self.gpu().canvases.contains_key(&id)
    }

    /// The pixels that canvas `id` holds, if the process holds it.
    pub(crate) fn canvas_pixels_of(&self, id: u64) -> Option<u64> {
        self.gpu().canvases.get(&id).copied()
    }

    /// The canvas `id` is destroyed. Says whether the process held it.
    pub(crate) fn release_canvas(&self, id: u64) -> bool {
        let mut gpu = self.gpu();
        if let Some(key) = gpu.canvas_images.remove(&id) {
            gpu.images.delete(key);
        }
        match gpu.canvases.remove(&id) {
            Some(pixels) => {
                gpu.canvas_pixels = gpu.canvas_pixels.saturating_sub(pixels);
                true
            },
            None => false,
        }
    }

    /// The canvas `id` is made `pixels` large. Refused if that would make the process's canvases
    /// hold more than they may.
    pub(crate) fn resize_canvas(&self, id: u64, pixels: u64) -> Result<(), String> {
        let mut gpu = self.gpu();
        let Some(&before) = gpu.canvases.get(&id) else {
            return Err("it is not one of its canvases".to_owned());
        };
        let others = gpu.canvas_pixels.saturating_sub(before);
        if others.saturating_add(pixels) > MOST_CANVAS_PIXELS {
            return Err(format!(
                "its canvases would hold more than {MOST_CANVAS_PIXELS} pixels"
            ));
        }
        gpu.canvases.insert(id, pixels);
        gpu.canvas_pixels = others.saturating_add(pixels);
        Ok(())
    }

    /// The canvases that the process still holds.
    pub fn canvases_held(&self) -> usize {
        self.gpu().canvases.len()
    }

    /// The pixels that the process's canvases hold.
    pub fn canvas_pixels_held(&self) -> u64 {
        self.gpu().canvas_pixels
    }

    /// Every canvas that the process still held, taken off the record.
    pub(crate) fn take_canvases(&self) -> Vec<u64> {
        let mut gpu = self.gpu();
        gpu.canvas_pixels = 0;
        gpu.canvases.drain().map(|(id, _)| id).collect()
    }

    /// The gate to the canvas thread, made with `make` the first time.
    pub(crate) fn canvas_gate(
        &self,
        make: impl FnOnce() -> GenericSender<CanvasMsg>,
    ) -> Option<GenericSender<CanvasMsg>> {
        let mut gpu = self.gpu();
        if gpu.closed {
            return None;
        }
        Some(gpu.canvas_gate.get_or_insert_with(make).clone())
    }

    // -----------------------------------------------------------------------------------------
    // WebGL contexts and WebXR layer managers (check 34).

    /// Whether another context of `pixels` may be asked for.
    pub(crate) fn may_have_context(&self, pixels: u64) -> Result<(), String> {
        let gpu = self.gpu();
        if gpu.contexts.len() >= MOST_WEBGL_CONTEXTS {
            return Err(format!(
                "it has {MOST_WEBGL_CONTEXTS} WebGL contexts already"
            ));
        }
        if gpu.context_pixels.saturating_add(pixels) > MOST_WEBGL_PIXELS {
            return Err(format!(
                "its WebGL contexts would hold more than {MOST_WEBGL_PIXELS} pixels"
            ));
        }
        Ok(())
    }

    /// The WebGL thread made the context `id` for this process.
    pub(crate) fn grant_context(&self, id: u64, pixels: u64) -> bool {
        let mut gpu = self.gpu();
        if gpu.closed ||
            gpu.contexts.len() >= MOST_WEBGL_CONTEXTS ||
            gpu.context_pixels.saturating_add(pixels) > MOST_WEBGL_PIXELS
        {
            return false;
        }
        if let Some(before) = gpu.contexts.insert(id, pixels) {
            gpu.context_pixels = gpu.context_pixels.saturating_sub(before);
        }
        gpu.context_pixels = gpu.context_pixels.saturating_add(pixels);
        true
    }

    pub fn holds_context(&self, id: u64) -> bool {
        self.gpu().contexts.contains_key(&id)
    }

    /// The pixels that context `id` holds, if the process holds it.
    pub(crate) fn context_pixels_of(&self, id: u64) -> Option<u64> {
        self.gpu().contexts.get(&id).copied()
    }

    /// The pixels that the process's WebGL contexts hold.
    pub(crate) fn context_pixels_held(&self) -> u64 {
        self.gpu().context_pixels
    }

    /// The context `id` is removed. Says whether the process held it.
    pub(crate) fn release_context(&self, id: u64) -> bool {
        let mut gpu = self.gpu();
        if let Some(key) = gpu.context_images.remove(&id) {
            gpu.images.delete(key);
        }
        match gpu.contexts.remove(&id) {
            Some(pixels) => {
                gpu.context_pixels = gpu.context_pixels.saturating_sub(pixels);
                true
            },
            None => false,
        }
    }

    /// The context `id` is made `pixels` large; refused if the process's contexts would hold more
    /// than they may.
    pub(crate) fn resize_context(&self, id: u64, pixels: u64) -> Result<(), String> {
        let mut gpu = self.gpu();
        let Some(&before) = gpu.contexts.get(&id) else {
            return Err("it is not one of its contexts".to_owned());
        };
        let others = gpu.context_pixels.saturating_sub(before);
        if others.saturating_add(pixels) > MOST_WEBGL_PIXELS {
            return Err(format!(
                "its WebGL contexts would hold more than {MOST_WEBGL_PIXELS} pixels"
            ));
        }
        gpu.contexts.insert(id, pixels);
        gpu.context_pixels = others.saturating_add(pixels);
        Ok(())
    }

    /// The contexts that the process still holds.
    pub fn contexts_held(&self) -> usize {
        self.gpu().contexts.len()
    }

    /// Every context that the process still held, taken off the record.
    pub(crate) fn take_contexts(&self) -> Vec<u64> {
        let mut gpu = self.gpu();
        gpu.context_pixels = 0;
        gpu.contexts.drain().map(|(id, _)| id).collect()
    }

    pub(crate) fn set_webgl_gate(&self, gate: GenericSender<WebGLMsg>) {
        let mut gpu = self.gpu();
        if !gpu.closed {
            gpu.webgl_gate = Some(gate);
        }
    }

    pub(crate) fn webgl_gate(&self) -> Option<GenericSender<WebGLMsg>> {
        self.gpu().webgl_gate.clone()
    }

    /// Whether another WebXR layer manager may be asked for.
    pub(crate) fn may_have_layer_manager(&self) -> Result<(), String> {
        if self.gpu().layer_managers.len() >= MOST_LAYER_MANAGERS {
            return Err(format!(
                "it has {MOST_LAYER_MANAGERS} WebXR layer managers already"
            ));
        }
        Ok(())
    }

    pub(crate) fn grant_layer_manager(&self, manager: u32) -> bool {
        let mut gpu = self.gpu();
        if gpu.closed || gpu.layer_managers.len() >= MOST_LAYER_MANAGERS {
            return false;
        }
        gpu.layer_managers.insert(manager);
        true
    }

    pub fn holds_layer_manager(&self, manager: u32) -> bool {
        self.gpu().layer_managers.contains(&manager)
    }

    pub(crate) fn release_layer_manager(&self, manager: u32) -> bool {
        self.gpu().layer_managers.remove(&manager)
    }

    pub(crate) fn take_layer_managers(&self) -> Vec<u32> {
        self.gpu().layer_managers.drain().collect()
    }
}

/// Counts a thread of the first process that waits for an answer, from the moment it is made
/// until it ends, whichever way it ends.
pub(crate) struct PendingReply {
    record: Arc<ProcessRecord>,
}

impl PendingReply {
    /// Count one more thread that waits for an answer, if the process may have one, or say why
    /// not.
    pub(crate) fn begin(record: &Arc<ProcessRecord>) -> Result<PendingReply, String> {
        record.begin_reply()?;
        Ok(PendingReply {
            record: Arc::clone(record),
        })
    }
}

impl Drop for PendingReply {
    fn drop(&mut self) {
        self.record.end_reply();
    }
}

/// Make a reply that goes to a process pass through the first process once more, so that what a
/// thread of the first process answers can be made safe to hand over: the process is given a
/// sender that is its gate's and not the thread's own, and the first process learns the number
/// that was made for it, which is the number that the process may name from now on.
///
/// `answered` gets the answer and says what the process is told: `None` is for an answer that the
/// process may not have (it would hold more than it may), and the process is given nothing, so
/// that what waits for the answer sees the channel close. **Each of these is a thread of the first
/// process** that waits for the answer; a process may have [`MOST_PENDING_REPLIES`] of them at
/// once, and a request past that is refused with the sender dropped, so that what waits for the
/// answer sees the channel close.
pub(crate) fn interpose<T, F>(
    record: &Arc<ProcessRecord>,
    message: &'static str,
    reply: GenericSender<T>,
    answered: F,
) -> Result<GenericSender<T>, Refused>
where
    T: for<'de> Deserialize<'de> + Serialize + Send + 'static,
    F: FnOnce(&Arc<ProcessRecord>, T) -> Option<T> + Send + 'static,
{
    record.begin_reply().map_err(|reason| {
        Refused::new(
            message,
            format!("it asked for something more, and {reason}"),
        )
    })?;
    let pending = PendingReply {
        record: Arc::clone(record),
    };
    let (sender, receiver) =
        generic_channel::channel::<T>().expect("a channel for an answer to a content process");
    let record = Arc::clone(record);
    let spawned = thread::Builder::new()
        .name("Gate:reply".to_owned())
        .spawn(move || {
            // Counted until this thread ends.
            let _pending = pending;
            if let Ok(answer) = receiver.recv() &&
                let Some(answer) = answered(&record, answer)
            {
                let _ = reply.send(answer);
            }
        });
    match spawned {
        Ok(_) => Ok(sender),
        // The system would not give the first process another thread: the request is refused
        // and the first process goes on (`pending` went with the closure).
        Err(error) => Err(Refused::new(
            message,
            format!("the first process could not start a thread for it: {error}"),
        )),
    }
}
