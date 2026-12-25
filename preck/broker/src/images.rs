// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Which images a content process has in painting (issue #953).
//!
//! WebRender names an image by a key, and every process that holds a page of a window gets its
//! keys from the same counter. WebRender takes it for granted that an image which is changed is
//! there. So the record follows each key that the first process gave a process, from the moment
//! it is given until its image is deleted, and an update is passed on only for an image that this
//! process added and has not deleted.
//!
//! A key is used once: for an image that the process sends itself (`UpdateImages`), **or** for a
//! canvas or a WebGL context (`SetImageKey`), whose thread then adds, changes and deletes the
//! image. If both could use one key, or two canvases could, one would delete the image that the
//! other goes on to change.

use std::collections::hash_map::Entry;
use std::collections::{HashMap, VecDeque};

use paint_api::ImageUpdate;
use servo_base::id::PainterId;
use webrender_api::ImageKey;

use crate::Refused;
use crate::gpu::MOST_IMAGE_KEYS;

/// How many deleted images of a process its record remembers, so that a message about one that
/// was on its way when the image was deleted is told from one about an image that never was. The
/// oldest is forgotten first.
const MOST_DELETED_IMAGES: usize = 1 << 16;

/// Where the image of a key is that the first process gave the process.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Image {
    /// Nowhere yet: the key was not used.
    Unused,
    /// In painting. The process added it, and may change and delete it.
    Added,
    /// It is the image of a canvas or a WebGL context, whose thread adds, changes and deletes it.
    Drawn,
    /// It was in painting, and is deleted.
    Deleted,
    /// Nowhere, and never: the window is gone. Painting answers every request for a key of a
    /// window that is gone with the same number, so a key that is given twice is such a one.
    WindowGone,
    /// Nowhere: the message that added it was refused, because the process's share of the
    /// descriptors was used up (#744). The process does not know, so what it says of the image
    /// later is left out and is no refusal.
    Lost,
}

/// What may be done with a key that a canvas or a WebGL context is to be given.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ForCanvas {
    /// It is the process's, and not used yet.
    Free,
    /// It was the process's, and its window is gone: the message is dropped, and is no fault.
    Late,
    /// It is not the process's, or it is used already.
    No,
}

/// The images of one process.
#[derive(Default)]
pub(crate) struct Images {
    images: HashMap<ImageKey, Image>,
    /// The deleted ones, the oldest first.
    deleted: VecDeque<ImageKey>,
}

/// What a message does to the images of its process, worked out before any of it is passed on.
#[derive(Default)]
pub(crate) struct Plan {
    images: HashMap<ImageKey, Image>,
    /// For each update of the message, whether it is passed on. One that is not is late.
    passes: Vec<bool>,
}

fn refused(message: &'static str, key: ImageKey, why: &str) -> Refused {
    Refused::new(message, format!("it named the image {key:?}, {why}"))
}

fn of_window(message: &'static str, painter: PainterId, key: ImageKey) -> Result<(), Refused> {
    if PainterId::from(key.0) == painter {
        return Ok(());
    }
    Err(refused(
        message,
        key,
        &format!("which is not one of the window of {painter}"),
    ))
}

impl Images {
    /// The first process gave the process `key`.
    pub(crate) fn give(&mut self, key: ImageKey) {
        let full = self.images.len() >= MOST_IMAGE_KEYS + self.deleted.len();
        match self.images.entry(key) {
            Entry::Occupied(mut image) => {
                image.insert(Image::WindowGone);
            },
            Entry::Vacant(image) if !full => {
                image.insert(Image::Unused);
            },
            Entry::Vacant(_) => {},
        }
    }

    /// Whether the process was given `key`, and the image of it is not deleted.
    pub(crate) fn holds(&self, key: ImageKey) -> bool {
        self.images
            .get(&key)
            .is_some_and(|image| *image != Image::Deleted)
    }

    /// Whether the process was given `key`, whatever became of it (a deleted one is forgotten
    /// in the end).
    pub(crate) fn knows(&self, key: ImageKey) -> bool {
        self.images.contains_key(&key)
    }

    pub(crate) fn for_canvas(&self, key: ImageKey) -> ForCanvas {
        match self.images.get(&key) {
            Some(Image::Unused) => ForCanvas::Free,
            Some(Image::WindowGone) => ForCanvas::Late,
            Some(Image::Added | Image::Drawn | Image::Deleted | Image::Lost) | None => {
                ForCanvas::No
            },
        }
    }

    /// The message with `updates` was refused for the share: the images that it adds do not
    /// come.
    pub(crate) fn lose(&mut self, updates: &[ImageUpdate]) {
        let mut lose = |key| {
            if let Some(image @ Image::Unused) = self.images.get_mut(&key) {
                *image = Image::Lost;
            }
        };
        for update in updates {
            match update {
                ImageUpdate::AddImage(key, ..) => lose(*key),
                ImageUpdate::AddImages(bundle) => {
                    for (key, ..) in bundle.iter() {
                        lose(key);
                    }
                },
                _ => {},
            }
        }
    }

    /// `key` is the image of a canvas or a WebGL context from now on.
    pub(crate) fn draw(&mut self, key: ImageKey) {
        self.images.insert(key, Image::Drawn);
    }

    /// The image of `key` is deleted.
    pub(crate) fn delete(&mut self, key: ImageKey) {
        if self.images.get(&key) == Some(&Image::WindowGone) {
            return;
        }
        if self.images.insert(key, Image::Deleted) != Some(Image::Deleted) {
            self.deleted.push_back(key);
        }
        if self.deleted.len() > MOST_DELETED_IMAGES &&
            let Some(oldest) = self.deleted.pop_front() &&
            self.images.get(&oldest) == Some(&Image::Deleted)
        {
            self.images.remove(&oldest);
        }
    }

    /// What `updates` do, for the window of `painter`, in their order. Refused if one of them is
    /// for an image that the process does not have there: then none is passed on.
    pub(crate) fn plan(
        &self,
        painter: PainterId,
        updates: &[ImageUpdate],
    ) -> Result<Plan, Refused> {
        let mut plan = Plan::default();
        for update in updates {
            let passes = match update {
                ImageUpdate::AddImage(key, ..) => self.add(&mut plan, painter, *key)?,
                ImageUpdate::AddImages(bundle) => {
                    let mut passes = true;
                    for (key, ..) in bundle.iter() {
                        passes &= self.add(&mut plan, painter, key)?;
                    }
                    passes
                },
                ImageUpdate::UpdateImage(key, ..) |
                ImageUpdate::UpdateImageForAnimation(key, _) => {
                    self.is_there(&plan, painter, *key)?
                },
                ImageUpdate::DeleteImage(key) => {
                    let there = self.is_there(&plan, painter, *key)?;
                    // A lost one is deleted like one that is there, and painting hears nothing.
                    if there || self.after(&plan, *key) == Some(Image::Lost) {
                        plan.images.insert(*key, Image::Deleted);
                    }
                    there
                },
            };
            plan.passes.push(passes);
        }
        Ok(plan)
    }

    /// Do what `plan` says. Returns, for each update of the message, whether painting is to get
    /// it.
    pub(crate) fn commit(&mut self, plan: Plan) -> Vec<bool> {
        for (key, image) in plan.images {
            match image {
                Image::Deleted => self.delete(key),
                image => {
                    self.images.insert(key, image);
                },
            }
        }
        plan.passes
    }

    fn after(&self, plan: &Plan, key: ImageKey) -> Option<Image> {
        plan.images
            .get(&key)
            .or_else(|| self.images.get(&key))
            .copied()
    }

    /// The process adds the image of `key`. False if its window is gone.
    fn add(&self, plan: &mut Plan, painter: PainterId, key: ImageKey) -> Result<bool, Refused> {
        const MESSAGE: &str = "UpdateImages";
        of_window(MESSAGE, painter, key)?;
        match self.after(plan, key) {
            Some(Image::Unused) => {
                plan.images.insert(key, Image::Added);
                Ok(true)
            },
            Some(Image::WindowGone) => Ok(false),
            Some(Image::Added | Image::Drawn | Image::Deleted | Image::Lost) => {
                Err(refused(MESSAGE, key, "whose key it has used already"))
            },
            None => Err(refused(
                MESSAGE,
                key,
                "whose key the first process did not give it",
            )),
        }
    }

    /// Whether the image of `key`, which the process changes or deletes, is in painting. False
    /// if it was: the message was on its way when the image was deleted.
    fn is_there(&self, plan: &Plan, painter: PainterId, key: ImageKey) -> Result<bool, Refused> {
        const MESSAGE: &str = "UpdateImages";
        of_window(MESSAGE, painter, key)?;
        match self.after(plan, key) {
            Some(Image::Added) => Ok(true),
            Some(Image::Deleted | Image::WindowGone | Image::Lost) => Ok(false),
            Some(Image::Unused) => Err(refused(MESSAGE, key, "which it has not added")),
            Some(Image::Drawn) => Err(refused(
                MESSAGE,
                key,
                "which is a canvas's, and its thread's to change",
            )),
            None => Err(refused(
                MESSAGE,
                key,
                "whose key the first process did not give it",
            )),
        }
    }

    /// Those of `keys` that painting may wait for, in the window of `painter`: the ones that are
    /// deleted are left out, because their next picture does not come.
    ///
    /// So are those of another window, if the process was given them. A canvas keeps its key when
    /// a script moves it into a document of another window, and its pictures go to the first one.
    /// If the message were refused, that document would never be drawn again, because it waits for
    /// painting's answer.
    ///
    /// A key that is not used yet stays in. The message that gives it to a canvas goes to another
    /// thread, through another gate, and may be read after this one.
    pub(crate) fn to_wait_for(
        &self,
        painter: PainterId,
        keys: &[ImageKey],
    ) -> Result<Vec<ImageKey>, Refused> {
        const MESSAGE: &str = "DelayNewFrameForCanvas";
        let mut there = Vec::new();
        for &key in keys {
            match self.images.get(&key) {
                Some(_) if PainterId::from(key.0) != painter => {},
                Some(Image::Unused | Image::Added | Image::Drawn) => there.push(key),
                Some(Image::Deleted | Image::WindowGone | Image::Lost) => {},
                None => {
                    return Err(refused(
                        MESSAGE,
                        key,
                        "whose key the first process did not give it",
                    ));
                },
            }
        }
        Ok(there)
    }
}

#[cfg(test)]
mod tests {
    use webrender_api::IdNamespace;

    use super::*;

    #[test]
    fn deleted_images_make_room_and_the_oldest_is_forgotten() {
        let key = |number: usize| ImageKey::new(IdNamespace(3), number as u32);
        let mut images = Images::default();
        let all = MOST_IMAGE_KEYS + 1;
        for number in 0..all {
            images.give(key(number));
        }
        assert!(images.holds(key(all - 2)));
        assert!(!images.holds(key(all - 1)), "past the bound");

        images.delete(key(0));
        images.give(key(all));
        assert!(images.holds(key(all)), "a deleted image makes room");

        // One more than are remembered, with the one above.
        for number in 1..=MOST_DELETED_IMAGES {
            images.delete(key(number));
        }
        assert!(!images.knows(key(0)));
        assert!(images.knows(key(1)));
        assert_eq!(images.deleted.len(), MOST_DELETED_IMAGES);
    }
}
