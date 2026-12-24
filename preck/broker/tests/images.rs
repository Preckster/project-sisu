// Copyright (c) Preck.Dev
//
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Whose the images are that a content process names to painting (issue #953, check 18 of
//! `docs/design/process-broker.md`, section 4.1x): the record knows which images a process has
//! added and not deleted. What a canvas and a WebGL context do with a key is in `canvas.rs` and
//! `webgl.rs`.

use std::sync::Arc;

use paint_api::{ImageBundle, ImageUpdate, PaintMessage, SerializableImageData};
use preck_broker::{ProcessRecord, paint};
use servo_base::Epoch;
use servo_base::generic_channel::GenericSharedMemory;
use servo_base::id::{PainterId, PipelineId, PipelineNamespace, PipelineNamespaceId, WebViewId};
// The list of public suffixes is read through the resource reader, as in the engine.
use servo_default_resources as _;
use servo_url::ServoUrl;
use webrender_api::{IdNamespace, ImageDescriptor, ImageDescriptorFlags, ImageFormat, ImageKey};

/// The window of the tests, and another one.
const WINDOW: u32 = 3;
const OTHER_WINDOW: u32 = 4;

/// A content process with a page in each of `windows`.
struct Process {
    record: Arc<ProcessRecord>,
    pages: Vec<(WebViewId, PipelineId)>,
}

/// The namespace of ids is one for each thread, and each test runs on a thread of its own.
fn install_namespace() {
    PipelineNamespace::install(PipelineNamespaceId(9));
}

fn process(windows: &[u32]) -> Process {
    let record = ProcessRecord::quiet("test");
    let url = ServoUrl::parse("https://own.example/").expect("an address");
    record.hold_url(&url);
    let pages = windows
        .iter()
        .map(|window| {
            let webview = WebViewId::new(PainterId::from(IdNamespace(*window)));
            let page = PipelineId::new();
            record.hold_pipeline(page, webview, &url);
            (webview, page)
        })
        .collect();
    Process { record, pages }
}

impl Process {
    /// What painting gets of `updates`, sent to `window`: the name and the key of each.
    fn send_to(
        &self,
        window: u32,
        updates: Vec<ImageUpdate>,
    ) -> Option<Vec<(&'static str, ImageKey)>> {
        let painter = PainterId::from(IdNamespace(window));
        let message = PaintMessage::UpdateImages(painter, updates.into());
        let allowed = paint::check(&self.record, &message).is_ok();
        let passed = paint::rule(&self.record, message);
        assert_eq!(passed.is_some(), allowed, "the check and the rule differ");
        let PaintMessage::UpdateImages(to, passed) = passed? else {
            panic!("the message is the same one");
        };
        assert_eq!(to, painter);
        Some(passed.iter().flat_map(names).collect())
    }

    fn send(&self, updates: Vec<ImageUpdate>) -> Option<Vec<(&'static str, ImageKey)>> {
        self.send_to(WINDOW, updates)
    }

    /// Painting is asked to wait for `keys`: the ones that it is told to wait for.
    fn wait_for(&self, keys: &[ImageKey]) -> Option<Vec<ImageKey>> {
        let (webview, page) = self.pages[0];
        let message = PaintMessage::DelayNewFrameForCanvas(webview, page, Epoch(1), keys.to_vec());
        let allowed = paint::check(&self.record, &message).is_ok();
        let passed = paint::rule(&self.record, message);
        assert_eq!(passed.is_some(), allowed, "the check and the rule differ");
        let PaintMessage::DelayNewFrameForCanvas(_, _, _, keys) = passed? else {
            panic!("the message is the same one");
        };
        Some(keys)
    }

    /// Counts the refusals since the last call.
    fn assert_refused(&self, seen: &mut usize, more: usize, what: &str) {
        *seen += more;
        assert_eq!(
            self.record.refused(),
            *seen,
            "{what}: {:?}",
            self.record.refusals()
        );
    }
}

fn names(update: &ImageUpdate) -> Vec<(&'static str, ImageKey)> {
    match update {
        ImageUpdate::AddImage(key, ..) => vec![("add", *key)],
        ImageUpdate::AddImages(bundle) => bundle.iter().map(|(key, ..)| ("add", key)).collect(),
        ImageUpdate::DeleteImage(key) => vec![("delete", *key)],
        ImageUpdate::UpdateImage(key, ..) => vec![("update", *key)],
        ImageUpdate::UpdateImageForAnimation(key, _) => vec![("animate", *key)],
    }
}

fn key(number: u32) -> ImageKey {
    ImageKey::new(IdNamespace(WINDOW), number)
}

/// 4 by 3 pixels of 4 bytes: 48 bytes.
fn descriptor() -> ImageDescriptor {
    ImageDescriptor::new(4, 3, ImageFormat::BGRA8, ImageDescriptorFlags::empty())
}

fn data() -> SerializableImageData {
    SerializableImageData::Raw(GenericSharedMemory::from_byte(0, 48))
}

fn add(key: ImageKey) -> ImageUpdate {
    ImageUpdate::AddImage(key, descriptor(), data(), true)
}

fn add_all(keys: &[ImageKey]) -> ImageUpdate {
    let images = keys.iter().map(|key| (*key, descriptor(), vec![0; 48]));
    ImageUpdate::AddImages(ImageBundle::new(images.collect()))
}

fn update(key: ImageKey) -> ImageUpdate {
    ImageUpdate::UpdateImage(key, descriptor(), data(), None)
}

fn animate(key: ImageKey) -> ImageUpdate {
    ImageUpdate::UpdateImageForAnimation(key, descriptor())
}

fn delete(key: ImageKey) -> ImageUpdate {
    ImageUpdate::DeleteImage(key)
}

type OnAnImage = fn(ImageKey) -> ImageUpdate;

/// Each way to name an image that must be in painting.
const ON_AN_IMAGE: [(&str, OnAnImage); 3] =
    [("update", update), ("animate", animate), ("delete", delete)];

#[test]
fn check_18_only_an_image_that_the_process_added_is_changed_or_deleted() {
    install_namespace();
    let process = process(&[WINDOW]);
    process.record.hold_image_keys([key(1), key(2), key(3)]);
    let mut refused = 0;

    for (name, on_an_image) in ON_AN_IMAGE {
        assert_eq!(process.send(vec![on_an_image(key(1))]), None, "{name}");
        process.assert_refused(&mut refused, 1, "a key that is not used yet");
        assert_eq!(process.send(vec![on_an_image(key(9))]), None, "{name}");
        process.assert_refused(&mut refused, 1, "a key that nobody was given");
    }
    for add_it in [add(key(9)), add_all(&[key(9)])] {
        assert_eq!(process.send(vec![add_it]), None);
        process.assert_refused(&mut refused, 1, "an image with a key that nobody was given");
    }

    // Once it is added, all of them pass, and in one message as well.
    assert_eq!(process.send(vec![add(key(1))]), Some(vec![("add", key(1))]));
    for (name, on_an_image) in ON_AN_IMAGE {
        assert_eq!(
            process.send(vec![on_an_image(key(1))]),
            Some(vec![(name, key(1))])
        );
    }
    let whole_life = vec![add(key(2)), update(key(2)), animate(key(2)), delete(key(2))];
    assert_eq!(process.send(whole_life).map(|passed| passed.len()), Some(4));
    process.assert_refused(&mut refused, 0, "an honest page");

    // A key is used once.
    assert_eq!(process.send(vec![add(key(1))]), None);
    process.assert_refused(&mut refused, 1, "the key of a deleted image");
    assert_eq!(process.send(vec![add(key(3)), add(key(3))]), None);
    process.assert_refused(&mut refused, 1, "one key for two images");

    // Of a message that is refused nothing is passed on, and nothing is kept.
    assert_eq!(process.send(vec![update(key(3))]), None);
    process.assert_refused(&mut refused, 1, "an image of a refused message");
    assert!(process.send(vec![add(key(3))]).is_some());
    assert_eq!(process.send(vec![add(key(3))]), None);
    process.assert_refused(&mut refused, 1, "the key of an image that is there");
}

#[test]
fn check_18_each_image_of_a_bundle_is_added() {
    install_namespace();
    let process = process(&[WINDOW]);
    process.record.hold_image_keys([key(1), key(2)]);
    let mut refused = 0;
    assert_eq!(process.send(vec![add_all(&[key(1), key(9)])]), None);
    process.assert_refused(&mut refused, 1, "the second is not the process's");
    assert_eq!(
        process.send(vec![add_all(&[key(1), key(2)])]),
        Some(vec![("add", key(1)), ("add", key(2))])
    );
    assert!(
        process
            .send(vec![delete(key(1)), delete(key(2))])
            .is_some_and(|passed| passed.len() == 2)
    );
    process.assert_refused(&mut refused, 0, "both were added");
}

#[test]
fn check_18_two_processes_of_one_window_do_not_touch_each_others_images() {
    install_namespace();
    let mine = process(&[WINDOW]);
    let theirs = process(&[WINDOW]);
    mine.record.hold_image_keys([key(1), key(3)]);
    theirs.record.hold_image_keys([key(2)]);
    assert!(mine.send(vec![add(key(1))]).is_some());
    assert!(theirs.send(vec![add(key(2))]).is_some());

    let mut refused = 0;
    for (from, others) in [(&mine, key(2)), (&theirs, key(1))] {
        for (name, on_an_image) in ON_AN_IMAGE {
            assert_eq!(from.send(vec![on_an_image(others)]), None, "{name}");
        }
        assert_eq!(from.send(vec![add(others)]), None);
        assert_eq!(from.wait_for(&[others]), None);
        assert_eq!(from.record.refused(), 5);
    }
    // Each still has its own.
    assert!(mine.send(vec![update(key(1))]).is_some());
    assert!(theirs.send(vec![update(key(2))]).is_some());
    mine.assert_refused(&mut refused, 5, "its own image");
}

#[test]
fn check_18_an_image_is_sent_to_its_own_window() {
    install_namespace();
    // The process has a page in both.
    let process = process(&[WINDOW, OTHER_WINDOW]);
    let elsewhere = ImageKey::new(IdNamespace(OTHER_WINDOW), 1);
    process.record.hold_image_keys([key(1), elsewhere]);
    let mut refused = 0;

    assert_eq!(process.send_to(WINDOW, vec![add(elsewhere)]), None);
    process.assert_refused(&mut refused, 1, "added in the wrong window");
    assert!(
        process
            .send_to(OTHER_WINDOW, vec![add(elsewhere)])
            .is_some()
    );
    for (name, on_an_image) in ON_AN_IMAGE {
        assert_eq!(
            process.send_to(WINDOW, vec![on_an_image(elsewhere)]),
            None,
            "{name}"
        );
        process.assert_refused(&mut refused, 1, name);
    }
}

/// A canvas keeps its key when a script moves it into a document of another window. That document
/// waits for painting's answer, so the message goes on, without the key.
#[test]
fn check_18_a_wait_leaves_out_the_canvas_of_another_window() {
    install_namespace();
    let process = process(&[WINDOW, OTHER_WINDOW]);
    let elsewhere = |number| ImageKey::new(IdNamespace(OTHER_WINDOW), number);
    let [unused, added, deleted, never_given] = [1, 2, 3, 9].map(elsewhere);
    let given = [key(1), unused, added, deleted];
    process.record.hold_image_keys(given);
    let updates = vec![add(added), add(deleted), delete(deleted)];
    assert!(process.send_to(OTHER_WINDOW, updates).is_some());

    let mut refused = 0;
    for other in [unused, added, deleted] {
        assert_eq!(process.wait_for(&[key(1), other]), Some(vec![key(1)]));
        assert_eq!(process.wait_for(&[other]), Some(vec![]));
    }
    process.assert_refused(&mut refused, 0, "its own keys, of another window");
    assert_eq!(process.wait_for(&[key(1), never_given]), None);
    process.assert_refused(&mut refused, 1, "a key that nobody was given");
}

#[test]
fn check_18_a_message_about_an_image_that_was_just_deleted_is_not_a_fault() {
    install_namespace();
    let process = process(&[WINDOW]);
    process.record.hold_image_keys([key(1), key(2)]);
    assert!(
        process
            .send(vec![add(key(1)), add(key(2)), delete(key(1))])
            .is_some()
    );
    for (name, on_an_image) in ON_AN_IMAGE {
        // Painting does not see it, and sees the rest of the message.
        assert_eq!(
            process.send(vec![on_an_image(key(1)), update(key(2))]),
            Some(vec![("update", key(2))]),
            "{name}"
        );
    }
    let mut refused = 0;
    process.assert_refused(&mut refused, 0, "late messages");
}

#[test]
fn check_18_a_process_that_has_ended_still_deletes_its_images() {
    install_namespace();
    let process = process(&[WINDOW]);
    process.record.hold_image_keys([key(1)]);
    assert!(process.send(vec![add(key(1))]).is_some());
    process.record.close();
    let mut refused = 0;
    assert_eq!(
        process.send(vec![delete(key(1))]),
        Some(vec![("delete", key(1))]),
        "painting would keep the image for good"
    );
    process.assert_refused(&mut refused, 0, "its last message");
    // A key that it is given when it is ending is one that it may name.
    process.record.hold_image_keys([key(2)]);
    assert!(process.send(vec![add(key(2))]).is_some());
    process.assert_refused(&mut refused, 0, "a late image");
    assert_eq!(process.send(vec![delete(key(9))]), None);
    process.assert_refused(&mut refused, 1, "an image of another");
}

/// Painting answers a request for a key of a window that is gone with one number, always the
/// same (`Paint::handle_generate_image_key`).
#[test]
fn check_18_a_page_whose_window_is_gone_is_not_at_fault() {
    install_namespace();
    let process = process(&[WINDOW]);
    process.record.hold_image_keys([key(0), key(0), key(0)]);
    for _ in 0..2 {
        assert_eq!(process.send(vec![add(key(0))]), Some(vec![]));
        assert_eq!(process.send(vec![add_all(&[key(0)])]), Some(vec![]));
        assert_eq!(process.send(vec![update(key(0))]), Some(vec![]));
        assert_eq!(process.send(vec![delete(key(0))]), Some(vec![]));
        assert_eq!(process.wait_for(&[key(0)]), Some(vec![]));
    }
    let mut refused = 0;
    process.assert_refused(&mut refused, 0, "a window that is gone");
}

#[test]
fn check_18_painting_waits_only_for_images_that_the_process_has() {
    install_namespace();
    let process = process(&[WINDOW]);
    process.record.hold_image_keys([key(1), key(2), key(3)]);
    assert!(
        process
            .send(vec![add(key(2)), add(key(3)), delete(key(3))])
            .is_some()
    );
    let mut refused = 0;
    // A key that is not used yet passes: the message that gives it to a canvas goes another way,
    // and may be read later. A deleted image does not come: the others are waited for.
    assert_eq!(
        process.wait_for(&[key(1), key(3), key(2)]),
        Some(vec![key(1), key(2)])
    );
    // With none left the message still goes on: the page waits for painting's answer to it.
    assert_eq!(process.wait_for(&[key(3)]), Some(vec![]));
    process.assert_refused(&mut refused, 0, "its own images");
    assert_eq!(process.wait_for(&[key(1), key(9)]), None);
    process.assert_refused(&mut refused, 1, "a key that nobody was given");
}
